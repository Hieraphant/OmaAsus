//! In-memory Linux adapter. It exercises the real device discovery, command
//! construction and comparison paths without opening files or starting tools.
use super::{ASUS, Io, KEYBOARD, execute, ryzen};
use fa617nt_execution::{Report, Request};
use fa617nt_telemetry::{DGPU, simulated_files};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Error, ErrorKind, Result},
};

const BOOT: &str = "/proc/sys/kernel/random/boot_id";
const PMF: &str = "/sys/kernel/debug/amd_pmf/current_power_limits";
const TOOL: &str = "/usr/local/bin/ryzenadj";
const REPORT: &str = "/ryzenadj.txt";

pub struct Mock {
    /// Only the virtual path namespace is visible to the adapter.
    pub files: BTreeMap<String, String>,
    /// Attempted commands and sysfs writes, including rejected attempts.
    pub writes: Vec<(String, String)>,
    checkpoint: Option<String>,
    pending_mux: Option<String>,
    boots: u64,
    temporary: Option<String>,
    fault: Option<(String, bool)>,
}

impl Default for Mock {
    fn default() -> Self {
        let mut files = simulated_files(1);
        files.insert(BOOT.into(), "mock-0".into());
        Self {
            files,
            writes: Vec::new(),
            checkpoint: None,
            pending_mux: None,
            boots: 0,
            temporary: None,
            fault: None,
        }
    }
}

impl Mock {
    pub fn execute(&mut self, request: Request) -> Report {
        execute(self, request)
    }

    /// Fail only the next write to this virtual path.
    pub fn fail_next(&mut self, path: &str) {
        self.fault = Some((path.into(), true));
    }

    /// Acknowledge the next write without changing the stored setting.
    pub fn ignore_next(&mut self, path: &str) {
        self.fault = Some((path.into(), false));
    }

    /// Boot the virtual firmware. A subsequent explicit Restart request
    /// checks the resulting pair using the same journal as the system adapter.
    pub fn reboot(&mut self) {
        self.boots += 1;
        self.files
            .insert(BOOT.into(), format!("mock-{}", self.boots));
        if let Some(mux) = self.pending_mux.take() {
            self.files.insert(format!("{ASUS}/gpu_mux_mode"), mux);
        }
        if let Some(old) = self.temporary.take() {
            self.files.insert(format!("{KEYBOARD}/kbd_rgb_mode"), old);
        }
    }

    fn attempt(&mut self, path: &str, value: &str) -> Result<bool> {
        self.writes.push((path.into(), value.into()));
        if let Some((target, reject)) = &self.fault
            && target == path
        {
            let fail = *reject;
            self.fault = None;
            if fail {
                return Err(ErrorKind::PermissionDenied.into());
            }
            return Ok(false);
        }
        Ok(true)
    }

    fn update_limit(&mut self, key: &str, native: u32) -> Result<()> {
        if key == "apu.stt_min" {
            self.files.insert(PMF.into(), format!("stt_min:{native}"));
            return Ok(());
        }
        let report = self.files.get_mut(REPORT).ok_or(ErrorKind::NotFound)?;
        let (name, value) = match key {
            // STT is active in the FA617NT snapshot, so this command succeeds
            // but the independent readback stays at one second.
            "apu.stapm_time" => return Ok(()),
            "apu.slow_time" => ("0x0A84", format!("0x{:08X}", (native as f32).to_bits())),
            "apu.stapm.limit" => ("STAPM LIMIT", milli(native)),
            "apu.fast.limit" => ("PPT LIMIT FAST", milli(native)),
            "apu.slow.limit" => ("PPT LIMIT SLOW", milli(native)),
            "apu.apu.limit" => ("PPT LIMIT APU", milli(native)),
            "apu.core.limit" => ("THM LIMIT CORE", native.to_string()),
            "apu.skin_apu.limit" => ("STT LIMIT APU", native.to_string()),
            "apu.skin_dgpu.limit" => ("STT LIMIT dGPU", native.to_string()),
            "apu.tdc_vdd.limit" => ("TDC LIMIT VDD", milli(native)),
            "apu.tdc_soc.limit" => ("TDC LIMIT SOC", milli(native)),
            "apu.edc_vdd.limit" => ("EDC LIMIT VDD", milli(native)),
            "apu.edc_soc.limit" => ("EDC LIMIT SOC", milli(native)),
            _ => return Err(ErrorKind::InvalidInput.into()),
        };
        // Only rewrite a reported setting. Missing rows remain missing and
        // the independent VALUE rows keep their original measurements.
        let mut lines = report.lines().map(String::from).collect::<Vec<_>>();
        if let Some(row) = lines.iter_mut().find(|line| {
            line.split('|')
                .nth(1)
                .is_some_and(|label| label.trim().eq_ignore_ascii_case(name))
        }) {
            *row = format!("| {name} | {value} |");
            *report = lines.join("\n");
        }
        Ok(())
    }
}

fn milli(n: u32) -> String {
    format!("{}.{:03}", n / 1000, n % 1000)
}

impl Io for Mock {
    fn read(&mut self, path: &str) -> Result<String> {
        self.files
            .get(path)
            .map(|v| v.trim().to_owned())
            .ok_or_else(|| Error::new(ErrorKind::NotFound, path.to_owned()))
    }
    fn list(&mut self, path: &str) -> Result<Vec<String>> {
        let prefix = format!("{path}/");
        let names: BTreeSet<_> = self
            .files
            .keys()
            .filter_map(|k| k.strip_prefix(&prefix)?.split('/').next())
            .collect();
        if names.is_empty() {
            return Err(ErrorKind::NotFound.into());
        }
        Ok(names.into_iter().map(str::to_owned).collect())
    }
    fn write(&mut self, path: &str, value: &str) -> Result<()> {
        if !self.attempt(path, value)? {
            return Ok(());
        }
        let old = self.files.get(path).ok_or(ErrorKind::NotFound)?;
        if path == format!("{ASUS}/gpu_mux_mode") {
            self.pending_mux = Some(value.into());
            return Ok(());
        }
        if path == format!("{KEYBOARD}/kbd_rgb_mode") && self.temporary.is_none() {
            self.temporary = Some(old.clone());
        }
        if path == format!("{ASUS}/dgpu_disable") {
            self.files.insert(
                format!("{DGPU}/power/runtime_status"),
                if value == "1" { "suspended" } else { "active" }.into(),
            );
        }
        self.files.insert(path.into(), value.into());
        Ok(())
    }
    fn ryzen(&mut self, arg: &str) -> Result<String> {
        if matches!(arg, "--info" | "--dump-table") {
            return self.read(REPORT);
        }
        if self.attempt(TOOL, arg)? && !matches!(arg, "--power-saving" | "--max-performance") {
            let (switch, value) = arg.split_once('=').ok_or(ErrorKind::InvalidInput)?;
            let (source, _) = ryzen::SWITCHES
                .into_iter()
                .find(|(_, s)| *s == switch)
                .ok_or(ErrorKind::InvalidInput)?;
            let n = value.parse::<u32>().map_err(|_| ErrorKind::InvalidInput)?;
            if !source.is_empty() {
                self.update_limit(source, n)?;
            }
        }
        Ok(String::new())
    }
    fn pmf(&mut self) -> Result<f64> {
        let field = self.read(PMF)?;
        let mw = field
            .strip_prefix("stt_min:")
            .and_then(|s| s.trim().parse::<u32>().ok())
            .filter(|n| *n != u32::MAX)
            .ok_or(ErrorKind::InvalidData)?;
        Ok(f64::from(mw) / 1000.)
    }
    fn power_mode(&mut self, value: &str) -> Result<()> {
        self.attempt("net.hadess.PowerProfiles.ActiveProfile", value)?;
        Ok(())
    }
    fn checkpoint(&mut self) -> Result<Option<String>> {
        Ok(self.checkpoint.clone())
    }
    fn save_checkpoint(&mut self, value: Option<&str>) -> Result<()> {
        self.checkpoint = value.map(str::to_owned);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
