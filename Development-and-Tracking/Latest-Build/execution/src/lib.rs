//! Shared FA617NT request rules. The simulator owns an in-memory bank.
//! Hardware adapters supply their own fresh state and readback through Device.
//! No windows, permissions, file operations or IPC live in this crate.
#![forbid(unsafe_code)]

mod devices;
mod firmware;
mod processor;
pub use processor::{RYZEN, native as ryzen_native};

use fa617nt_telemetry::{Demand, GpuMode, Store, Value};
use std::{collections::BTreeMap, time::Instant};

pub type Registers = BTreeMap<String, Value>;
type Settings = BTreeMap<String, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Apply(Vec<(String, String)>),
    Profile(Vec<(String, String)>),
    Retry(Vec<(String, String)>),
    PowerMode(String),
    Panel(bool),
    GpuMode { from: GpuMode, to: GpuMode },
    Restart,
}

/// One-shot failure on the next eligible command. A mismatch holds the old
/// setting, as if firmware had acknowledged but ignored a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fault {
    Fail,
    Mismatch,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Applied,
    Skipped,
    Failed,
    Mismatch,
    Unverified,
    Pending,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub key: String,
    pub value: String,
    pub outcome: Outcome,
    pub reason: String,
    pub retryable: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Report {
    pub items: Vec<Item>,
    manual_retry: Option<Request>,
}

impl Report {
    pub fn summary(&self) -> String {
        if self.items.is_empty() {
            return "No settings requested".to_owned();
        }
        use Outcome::*;
        [
            (Applied, "applied"),
            (Pending, "pending"),
            (Skipped, "skipped"),
            (Failed, "failed"),
            (Mismatch, "mismatched"),
            (Unverified, "unverified"),
        ]
        .into_iter()
        .filter_map(|(status, label)| {
            let n = self.items.iter().filter(|i| i.outcome == status).count();
            (n > 0).then(|| format!("{n} {label}"))
        })
        .collect::<Vec<_>>()
        .join(" · ")
    }

    /// For profiles, resolve only previously affected keys against the latest
    /// saved settings. A cleared key must never be resurrected by Retry.
    pub fn retry(&self, current: Option<&BTreeMap<String, String>>) -> Option<Request> {
        if self.manual_retry.is_some() {
            return self.manual_retry.clone();
        }
        let items: Vec<_> = self
            .items
            .iter()
            .filter(|item| item.retryable)
            .filter_map(|item| {
                let value = match current {
                    Some(saved) => saved.get(&item.key)?,
                    None => &item.value,
                };
                (!value.trim().is_empty()).then(|| (item.key.clone(), value.clone()))
            })
            .collect();
        (!items.is_empty()).then_some(Request::Retry(items))
    }

    fn add(&mut self, key: &str, value: &str, result: &ResultInfo) {
        self.items.push(Item {
            key: key.into(),
            value: value.into(),
            outcome: result.outcome,
            reason: result.reason.clone(),
            retryable: result.retryable,
        });
    }
    /// A firmware failure always requires explicit review or restart verification.
    pub fn firmware(value: &str, mut result: ResultInfo) -> Self {
        result.retryable = false;
        let mut report = Self::default();
        report.add("GPU Mode", value, &result);
        report
    }

    fn manual(key: &str, value: &str, result: ResultInfo, retry: Request) -> Self {
        let mut report = Self::default();
        if result.retryable {
            report.manual_retry = Some(retry);
        }
        report.add(key, value, &result);
        report
    }
}

#[derive(Debug, Clone)]
pub struct ResultInfo {
    outcome: Outcome,
    reason: String,
    retryable: bool,
}

impl ResultInfo {
    pub fn new(outcome: Outcome, reason: impl Into<String>, retryable: bool) -> Self {
        Self {
            outcome,
            reason: reason.into(),
            retryable,
        }
    }
    pub fn applied(reason: impl Into<String>) -> Self {
        Self::new(Outcome::Applied, reason, false)
    }
    pub fn invalid(reason: impl Into<String>) -> Self {
        Self::new(Outcome::Skipped, reason, false)
    }
    pub fn blocked(reason: impl Into<String>) -> Self {
        Self::new(Outcome::Skipped, reason, true)
    }
    pub fn mismatch(reason: impl Into<String>) -> Self {
        Self::new(Outcome::Mismatch, reason, true)
    }
    fn failed() -> Self {
        Self::new(
            Outcome::Failed,
            "Simulated device rejected the command",
            true,
        )
    }
    pub fn unverified(reason: impl Into<String>) -> Self {
        Self::new(Outcome::Unverified, reason, false)
    }
    fn verified(&self) -> bool {
        self.outcome == Outcome::Applied
    }
}

#[derive(Debug, Clone, Default)]
pub struct Engine {
    overlay: Registers,
    initial_animation: Registers,
    pending: Option<firmware::Checkpoint>,
    fault: Option<Fault>,
}

impl Engine {
    pub fn overlay(&self) -> &BTreeMap<String, Value> {
        &self.overlay
    }
    /// The mode to verify on simulated restart, followed by the final goal.
    pub fn pending(&self) -> Option<(GpuMode, GpuMode)> {
        self.pending.map(|p| (p.step.target, p.destination))
    }
    pub fn inject(&mut self, fault: Fault) {
        self.fault = Some(fault);
    }

    /// The caller supplies the same immutable, already overlaid sample shown
    /// in both windows. Never revive stale, sleeping or missing prerequisites
    /// from an earlier execution. There is no additional acquisition here.
    pub fn execute(&mut self, request: Request, store: &Store, demand: Demand) -> Report {
        let now = Instant::now();
        let fresh = store
            .keys()
            .filter_map(|key| {
                let r = store.reading(key, now, demand)?;
                if r.stale || r.sleeping {
                    return None;
                }
                Some((key.to_owned(), r.field.value.as_ref().ok()?.clone()))
            })
            .collect();
        self.run(request, fresh)
    }

    fn run(&mut self, request: Request, fresh: Registers) -> Report {
        Batch {
            engine: self,
            live: fresh,
            device: None,
        }
        .dispatch(request)
    }
}

/// Commands whose effects cannot always be read from a hardware register.
pub enum Command<'a> {
    OsMode(&'a str),
    Behavior(&'a str),
    Prochot(u32),
    Animation(u8, u8),
}

pub trait Device {
    fn commit(&mut self, live: &Registers, writes: &[(String, Value)]) -> ResultInfo;
    fn once(&mut self, command: Command<'_>) -> ResultInfo;
}

/// Device adapters recheck volatile bounds at the point of use. Firmware
/// changes need their own reboot checkpoint and never enter a settings batch.
pub fn execute_device(request: Request, fresh: Registers, device: &mut dyn Device) -> Report {
    if matches!(request, Request::GpuMode { .. } | Request::Restart) {
        return Report::firmware(
            "Manual",
            ResultInfo::invalid("Use the firmware transaction"),
        );
    }
    Batch {
        engine: &mut Engine::default(),
        live: fresh,
        device: Some(device),
    }
    .dispatch(request)
}

impl Batch<'_> {
    fn dispatch(mut self, request: Request) -> Report {
        match request {
            Request::GpuMode { from, to } => self.transition(from, to),
            Request::Restart => self.restart(),
            Request::Panel(on) => {
                let value = if on { "On" } else { "Off" };
                let result = if matches!(self.number("asus.panel_od"), Some(0.0 | 1.0)) {
                    self.commit(
                        vec![("asus.panel_od".into(), Value::Number(u8::from(on).into()))],
                        "Panel Overdrive read back",
                    )
                } else {
                    ResultInfo::blocked("Panel Overdrive readback unavailable")
                };
                Report::manual("Panel Overdrive", value, result, Request::Panel(on))
            }
            Request::PowerMode(value) => {
                // Manual one-shot command. Never infer or retain an OS mode
                // from a profile name or the independently sampled fan table.
                let result = if matches!(value.as_str(), "power-saver" | "balanced" | "performance")
                {
                    self.write_only(
                        Command::OsMode(&value),
                        "Manual OS power mode sent · untracked",
                    )
                } else {
                    ResultInfo::invalid("Unknown OS power mode")
                };
                let mut report = Report::default();
                report.add("OS power mode", "", &result);
                report
            }
            Request::Apply(items) | Request::Profile(items) | Request::Retry(items) => {
                self.settings(items)
            }
        }
    }
}

struct Batch<'a> {
    engine: &'a mut Engine,
    live: Registers,
    device: Option<&'a mut dyn Device>,
}

impl Batch<'_> {
    fn number(&self, key: &str) -> Option<f64> {
        match self.live.get(key)? {
            Value::Number(n) if n.is_finite() => Some(*n),
            _ => None,
        }
    }
    fn text(&self, key: &str) -> Option<&str> {
        match self.live.get(key)? {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    fn write_only(&mut self, command: Command<'_>, reason: &str) -> ResultInfo {
        if let Some(device) = self.device.as_deref_mut() {
            let mut r = device.once(command);
            r.retryable = false;
            return r;
        }
        let mut result = match self.engine.fault.take() {
            Some(Fault::Fail) => ResultInfo::failed(),
            Some(Fault::Unavailable) => ResultInfo::blocked("Simulated device unavailable"),
            Some(Fault::Mismatch) | None => ResultInfo::unverified(reason),
        };
        // There is no state to compare. Never replay a one-shot command.
        result.retryable = false;
        result
    }

    /// One simulated transaction. Commit the ordered writes to the bank,
    /// then inspect the resulting registers, independently of the draft.
    fn commit(&mut self, writes: Vec<(String, Value)>, reason: impl Into<String>) -> ResultInfo {
        if let Some(device) = self.device.as_deref_mut() {
            let result = device.commit(&self.live, &writes);
            if result.verified() {
                self.live.extend(writes);
            }
            return result;
        }
        let fault = self.engine.fault.take();
        match fault {
            Some(Fault::Fail) => return ResultInfo::failed(),
            Some(Fault::Unavailable) => return ResultInfo::blocked("Simulated device unavailable"),
            _ => {}
        }
        for (key, value) in &writes {
            // The verified FA617NT firmware accepts writes to this constant
            // but keeps it at one second while skin tracking is active.
            let actual = if key == "apu.stapm_time" && self.number("apu.skin_apu.limit").is_some() {
                Value::Number(1.0)
            } else {
                value.clone()
            };
            if fault != Some(Fault::Mismatch) {
                self.live.insert(key.clone(), actual.clone());
                self.engine.overlay.insert(key.clone(), actual);
            }
        }
        for (key, expected) in &writes {
            let Some(actual) = self.live.get(key) else {
                return ResultInfo::blocked(format!("{key} readback unavailable"));
            };
            if actual != expected {
                return ResultInfo::mismatch(
                    if key == "apu.stapm_time" && self.number("apu.skin_apu.limit").is_some() {
                        "STT holds STAPM time at 1 s".to_owned()
                    } else {
                        format!(
                            "{key} read back {}, expected {}",
                            show(actual),
                            show(expected)
                        )
                    },
                );
            }
        }
        if fault == Some(Fault::Mismatch) {
            return ResultInfo::mismatch("Injected readback mismatch");
        }
        ResultInfo::applied(reason)
    }
}

fn show(v: &Value) -> String {
    match v {
        Value::Text(s) => s.clone(),
        Value::Number(n) => n.to_string(),
    }
}

#[cfg(test)]
mod tests;
