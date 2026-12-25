//! One read-only acquisition pipeline for both windows. Readers never depend on
//! the selected profile or on a UI widget. A frame replaces its entire source,
//! so a disappearing channel or missing limit cannot survive as a live value.
mod apu;
mod asus;
mod cpu;
mod gpu;
mod inventory;
mod routes;
mod scan;
mod simulation;
mod worker;

pub use apu::{parse_ryzen_limits, read_stt_min};
pub use asus::{GpuMode, GpuStep};
pub use routes::Section;
use scan::Scan;
pub use simulation::files as simulated_files;
use std::{
    collections::{BTreeMap, VecDeque},
    path::PathBuf,
    time::{Duration, Instant},
};
pub use worker::Feed;

/// Consumer identities used for scheduling and projections, independent of the renderer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    Dashboard,
    Processor,
    Graphics,
    Cooling,
    Asus,
    Settings,
}

impl Page {
    pub const ALL: [Self; 6] = [
        Self::Dashboard,
        Self::Processor,
        Self::Graphics,
        Self::Cooling,
        Self::Asus,
        Self::Settings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Processor => "Processor",
            Self::Graphics => "Graphics",
            Self::Cooling => "Cooling",
            Self::Asus => "ASUS",
            Self::Settings => "Settings",
        }
    }
}

pub const IGPU: &str = "/sys/bus/pci/devices/0000:78:00.0";
pub const DGPU: &str = "/sys/bus/pci/devices/0000:03:00.0";

#[derive(Clone, Default, Debug, PartialEq)]
pub enum Mode {
    #[default]
    Live,
    Simulation,
    Fixture(PathBuf),
}

impl Mode {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Live => "Read-only",
            Self::Simulation => "Simulation",
            Self::Fixture(_) => "Fixture",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    pub label: String,
    pub source: String,
    pub unit: String,
    pub value: Result<Value, String>,
}

impl Field {
    pub fn numeric(&self) -> Option<f64> {
        match self.value {
            Ok(Value::Number(n)) => Some(n),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Batch(BTreeMap<String, Field>);

impl Batch {
    fn get(&self, key: &str) -> Option<&Field> {
        self.0.get(key)
    }

    fn number(&mut self, key: &str, label: &str, source: &str, unit: &str, n: Result<f64, String>) {
        self.insert(
            key,
            label,
            source,
            unit,
            n.and_then(|n| {
                if n.is_finite() {
                    Ok(Value::Number(n))
                } else {
                    Err("Invalid reading".into())
                }
            }),
        )
    }
    fn text(&mut self, key: &str, label: &str, source: &str, s: Result<String, String>) {
        self.insert(key, label, source, "", s.map(Value::Text))
    }
    fn insert(
        &mut self,
        key: &str,
        label: &str,
        source: &str,
        unit: &str,
        value: Result<Value, String>,
    ) {
        let previous = self.0.insert(
            key.into(),
            Field {
                label: label.into(),
                source: source.into(),
                unit: unit.into(),
                value,
            },
        );
        debug_assert!(previous.is_none(), "Duplicate reading {key}");
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Native,
    Processor,
    Graphics,
    Cooling,
    Platform,
    Inventory,
    Apu,
    Services,
}

impl Group {
    fn interval(self, demand: &Demand) -> Duration {
        use Group::*;
        let visible = match self {
            Native => return Duration::from_secs_f64(1.0 / f64::from(demand.hz.clamp(1, 5))),
            Apu => demand.has(Page::Dashboard) || demand.has(Page::Processor),
            Processor => demand.has(Page::Processor) || demand.has(Page::Settings),
            Graphics => demand.has(Page::Graphics) || demand.has(Page::Settings),
            Cooling => demand.has(Page::Cooling) || demand.has(Page::Settings),
            Platform => {
                demand.has(Page::Asus)
                    || demand.has(Page::Settings)
                    || demand.quick == Some(Page::Dashboard)
            }
            Inventory => demand.has(Page::Settings),
            Services => demand.main.is_some() || demand.quick.is_some(),
        };
        Duration::from_secs(if visible { 3 } else { 15 })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Demand {
    pub main: Option<Page>,
    pub quick: Option<Page>,
    pub hz: u8,
}

impl Demand {
    fn has(&self, page: Page) -> bool {
        self.main == Some(page) || self.quick == Some(page)
    }
    pub fn period(self) -> Duration {
        Group::Native.interval(&self)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Frame {
    group: Group,
    sequence: u64,
    at: Instant,
    fields: Batch,
}

#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub at: Instant,
    pub value: Option<f64>,
}

#[derive(Default, Clone)]
pub struct Store {
    frames: BTreeMap<Group, Frame>,
    history: BTreeMap<&'static str, VecDeque<Point>>,
    peaks: BTreeMap<&'static str, f64>,
    successes: BTreeMap<String, LastGood>,
}

#[derive(Clone, Copy)]
struct LastGood {
    at: Instant,
    // Count completed refresh attempts, never repaints or changes to the rate.
    misses: u8,
}

pub const CPU_FAN: &str = "fan.cpu.rpm";
pub const GPU_FAN: &str = "fan.gpu.rpm";
const NATIVE_TRACES: &[&str] = &[
    "cpu.tctl",
    "igpu.edge",
    "rx.edge",
    "cpu.load",
    "rx.busy",
    CPU_FAN,
    GPU_FAN,
];

pub struct Reading<'a> {
    pub field: &'a Field,
    pub age: Duration,
    pub stale: bool,
    /// A fresh runtime report confirms the owning GPU is suspended.
    pub sleeping: bool,
    pub last_good_age: Option<Duration>,
}

impl Frame {
    fn simulate(&mut self, values: &BTreeMap<String, Value>) {
        let asleep =
            matches!(values.get("rx.status"),Some(Value::Text(state)) if state=="suspended");
        for (key, field) in &mut self.fields.0 {
            if asleep && key.starts_with("rx.") && key != "rx.status" && key != "rx.identity" {
                field.value = Err("Discrete GPU sleeping".into());
            } else if field.value.is_ok()
                && let Some(value) = values.get(key)
            {
                field.value = Ok(value.clone());
            }
        }
    }
}

impl Store {
    /// Project simulated register updates without advancing the sampling
    /// clock, inserting history or fabricating a missing source.
    pub fn with_simulated(&self, values: &BTreeMap<String, Value>) -> Self {
        let mut store = self.clone();
        for frame in store.frames.values_mut() {
            frame.simulate(values);
        }
        store
    }

    fn apply(&mut self, frame: Frame) {
        let group = frame.group;
        if self
            .frames
            .get(&group)
            .is_some_and(|old| old.sequence >= frame.sequence)
        {
            return;
        }
        // Drop cached driver values immediately on a runtime loss. A later
        // wake must not resurrect tables captured before suspend.
        if group == Group::Native
            && let Some(detail) = self.frames.get_mut(&Group::Graphics)
        {
            for device in ["igpu", "rx"] {
                let status = frame.fields.get(&format!("{device}.status"));
                if !matches!(status.map(|s|&s.value),Some(Ok(Value::Text(s))) if s=="active") {
                    let prefix = format!("{device}.");
                    for (key, field) in &mut detail.fields.0 {
                        if key.starts_with(&prefix) {
                            field.value = Err("GPU inactive or runtime unknown".into());
                            if let Some(last) = self.successes.get_mut(key) {
                                // These tables can no longer be used after wake.
                                last.misses = 2;
                            }
                        }
                    }
                }
            }
        }
        let traces = match group {
            Group::Native => NATIVE_TRACES,
            Group::Apu => &["apu.fast.value"][..],
            _ => &[],
        };
        for &key in traces {
            let value = frame.fields.get(key).and_then(Field::numeric);
            let history = self.history.entry(key).or_default();
            if history.len() >= 120 {
                history.pop_front();
            }
            history.push_back(Point {
                at: frame.at,
                value,
            });
            if let (CPU_FAN | GPU_FAN, Some(rpm)) = (key, value) {
                let peak = self.peaks.entry(key).or_default();
                *peak = peak.max(rpm);
            }
        }
        for (key, field) in &frame.fields.0 {
            if field.value.is_ok() {
                self.successes.insert(
                    key.clone(),
                    LastGood {
                        at: frame.at,
                        misses: 0,
                    },
                );
            } else if let Some(last) = self.successes.get_mut(key) {
                // A missed input from an identified fan is transient. A scan
                // without a unique provider has no valid channel to age.
                if asus::unresolved_fan_source(&field.source) {
                    last.misses = 2;
                } else {
                    last.misses = last.misses.saturating_add(1);
                }
            }
        }
        self.frames.insert(group, frame);
    }

    // Use the report as a whole for the header. One absent channel must
    // not hide successful peers, and PMF alone cannot refresh RyzenAdj.
    pub fn apu_age(&self, now: Instant, demand: Demand) -> Option<(Duration, bool)> {
        let frame = self.frames.get(&Group::Apu)?;
        let last = self
            .successes
            .iter()
            .filter(|(k, _)| {
                k.starts_with("apu.") && (k.ends_with(".value") || k.ends_with(".limit"))
            })
            .filter(|(_, last)| last.misses < 2)
            .map(|(_, last)| last.at)
            .max()?;
        let age = now.saturating_duration_since(last);
        Some((
            age,
            last < frame.at || age > Group::Apu.interval(&demand).saturating_mul(2),
        ))
    }

    /// Only a fresh, recognized firmware pair can be used for transition planning.
    /// SAG and driver runtime never participate in this decision.
    pub fn gpu_mode(&self, now: Instant, demand: Demand) -> Option<GpuMode> {
        let reading = self.reading("asus.gpu_mode", now, demand)?;
        let Value::Text(label) = reading.field.value.as_ref().ok()? else {
            return None;
        };
        GpuMode::ALL
            .into_iter()
            .find(|m| !reading.stale && m.label() == label)
    }

    pub fn sample_number(&self) -> u64 {
        self.frames.get(&Group::Native).map_or(0, |s| s.sequence)
    }

    pub fn peak(&self, key: &str) -> Option<f64> {
        self.peaks.get(key).copied()
    }

    pub fn trace(&self, key: &str) -> Option<&VecDeque<Point>> {
        self.history.get(key)
    }

    pub fn reading(&self, key: &str, now: Instant, demand: Demand) -> Option<Reading<'_>> {
        self.frames.values().find_map(|frame| {
            let field = frame.fields.get(key)?;
            let age = now.saturating_duration_since(frame.at);
            let last = self.successes.get(key);
            let last_good_age = last.map(|sample| now.saturating_duration_since(sample.at));
            let sleeping = self.gpu_sleeping(key, now, demand);
            // Do not turn a first-time absence into a stale measurement just
            // because time has elapsed. One miss after success is stale. Two
            // consecutive failures mean unavailable until a new good sample.
            let stale = !sleeping
                && if field.value.is_ok() {
                    age > frame.group.interval(&demand).saturating_mul(2)
                } else {
                    last.is_some_and(|sample| sample.misses == 1)
                };
            Some(Reading {
                field,
                age,
                stale,
                sleeping,
                last_good_age,
            })
        })
    }

    fn gpu_sleeping(&self, key: &str, now: Instant, demand: Demand) -> bool {
        let status = match key.split_once('.') {
            Some((_, "identity" | "status")) => return false,
            Some(("rx", _)) => "rx.status",
            Some(("igpu", _)) => "igpu.status",
            _ => return false,
        };
        let Some(native) = self.frames.get(&Group::Native) else {
            return false;
        };
        now.saturating_duration_since(native.at) <= demand.period().saturating_mul(2)
            && matches!(
                native.fields.get(status).map(|field| &field.value),
                Some(Ok(Value::Text(state))) if state == "suspended"
            )
    }

    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.frames
            .values()
            .flat_map(|f| f.fields.0.keys().map(String::as_str))
    }
}

#[cfg(test)]
mod tests;
