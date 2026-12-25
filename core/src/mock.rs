//! H009 offline hardware session. Mock owns the only command path.
//! Export its synthetic files into a private, disposable fixture for the
//! SAME telemetry Feed that services both Qt windows. No caller can select
//! this directory, inject a filename or use an existing fixture as a target.
use super::*;
use fa617nt_execution::{Outcome, Report, Request};
use fa617nt_hardware::Mock;
use fa617nt_telemetry::DGPU;
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    os::unix::fs::DirBuilderExt,
    path::{Component, PathBuf},
    time::SystemTime,
};

// A future upstream change must never silently enable live execution here.
const _: () = assert!(!fa617nt_hardware::PHYSICAL_ENABLED);

pub(super) struct Lab {
    root: PathBuf,
    device: Mock,
    exported: BTreeMap<String, String>,
    pending: bool,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

impl Lab {
    fn new() -> io::Result<Self> {
        let stamp = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .map_err(io::Error::other)?
            .as_nanos();
        let root =
            std::env::temp_dir().join(format!("omaasus-mock-{}-{stamp}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&root)?;
        let mut lab = Self {
            root,
            device: Mock::default(),
            exported: BTreeMap::new(),
            pending: false,
        };
        lab.publish()?;
        Ok(lab)
    }

    // Feed::Fixture accepts files, while Mock is entirely in memory. Publish
    // only changed entries, with complete contents visible on each rename.
    fn publish(&mut self) -> io::Result<()> {
        for (id, data) in &self.device.files {
            if self.exported.get(id) == Some(data) {
                continue;
            }
            let relative = Path::new(id).strip_prefix("/").map_err(io::Error::other)?;
            if relative.as_os_str().is_empty()
                || !relative
                    .components()
                    .all(|c| matches!(c, Component::Normal(_)))
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            let dest = self.root.join(relative);
            fs::create_dir_all(dest.parent().ok_or(io::ErrorKind::InvalidData)?)?;
            let temp = self.root.join(".export");
            fs::File::create_new(&temp)?.write_all(data.as_bytes())?;
            fs::rename(temp, dest)?;
            self.exported.insert(id.clone(), data.clone());
        }
        Ok(())
    }

    pub(super) fn submit(
        &mut self,
        request: Request,
        scenario: &[u8],
    ) -> io::Result<(Report, bool)> {
        // Faults affect this virtual transaction only. All validation, path
        // resolution, writes and readback still belong to H009.
        let m = &mut self.device;
        m.writes.clear();
        let mut overrides = Vec::new();
        let mut change = |id: String, value: &str| {
            if let Some(old) = m.files.get_mut(&id) {
                overrides.push((id, std::mem::replace(old, value.into())));
            }
        };
        const ASUS: &str = "/sys/devices/platform/asus-nb-wmi";
        const MUX: &str = "/sys/devices/platform/asus-nb-wmi/gpu_mux_mode";
        let disable = format!("{ASUS}/dgpu_disable");
        let rx = format!("{DGPU}/hwmon/hwmon4");
        let items = match &request {
            Request::Apply(v) | Request::Profile(v) | Request::Retry(v) => v.as_slice(),
            _ => &[],
        };
        let has = |key: &str| items.iter().any(|(k, _)| k == key);
        match scenario {
            b"sleep" | b"missing" => change(format!("{DGPU}/power/runtime_status"), "suspended"),
            b"sensor" => change(format!("{rx}/power1_label"), "SoC"),
            b"limit" => change(format!("{rx}/power1_cap_max"), ""),
            b"lower" => change(format!("{rx}/power1_cap_max"), "100000000"),
            b"changed" => change(disable.clone(), "1"),
            _ => {}
        }
        let mut reject_mux = false;
        match &request {
            Request::GpuMode { from, to } => {
                if let Some(step) = from.next_step(*to) {
                    let field = if step.restart_required { MUX } else { &disable };
                    if scenario == b"fail" {
                        m.fail_next(field);
                        reject_mux = step.restart_required;
                    } else if scenario == b"mismatch" {
                        m.ignore_next(field);
                    }
                }
            }
            Request::Restart => {
                let prior = m.files.get(MUX).cloned();
                m.reboot();
                if scenario == b"mismatch"
                    && let Some(value) = prior
                {
                    m.files.insert(MUX.into(), value);
                }
            }
            _ if scenario == b"cpu-fan" && has("Cooling · CPU fan") => {
                m.fail_next(&format!("{ASUS}/hwmon/hwmon2/pwm1_enable"))
            }
            _ if scenario == b"gpu-fan" && has("Cooling · GPU fan") => {
                m.fail_next(&format!("{ASUS}/hwmon/hwmon2/pwm2_enable"))
            }
            _ if scenario == b"cap-mismatch" && has("RX 7700S (0000:03:00.0) · Power cap (W)") => {
                m.ignore_next(&format!("{rx}/power1_cap"))
            }
            _ if scenario == b"cpu-partial" && has("CPU · Core boost") => {
                m.fail_next("/sys/devices/system/cpu/cpu10/cpufreq/boost")
            }
            _ if scenario == b"ryzen-fail"
                && items.iter().any(|(k, _)| k.starts_with("RyzenAdj · ")) =>
            {
                m.fail_next("/usr/local/bin/ryzenadj")
            }
            _ => {}
        }
        let firmware = matches!(request, Request::GpuMode { .. } | Request::Restart);
        let report = m.execute(request);
        // A no-op validation can bypass the intended write. Disarm any
        // unfired one-shot by replacing its target with the empty string.
        // No Mock operation has an empty device path or service name.
        m.fail_next("");
        for (id, old) in overrides {
            m.files.insert(id, old);
        }
        if firmware {
            // A rejected MUX submission can leave an interrupted journal.
            // Verification is explicit and can never authorize general Retry.
            self.pending = report.items.iter().any(|i| i.outcome == Outcome::Pending)
                || (reject_mux && m.writes.iter().any(|(path, _)| path == MUX));
        }
        self.publish()?;
        Ok((report, self.pending))
    }
}

#[unsafe(no_mangle)]
extern "C" fn feed_open_mock() -> *mut FeedHandle {
    let Ok(lab) = Lab::new() else {
        return ptr::null_mut();
    };
    let Some(mut state) = open(Mode::Fixture(lab.root.clone())) else {
        return ptr::null_mut();
    };
    state.lab = Some(lab);
    Box::into_raw(Box::new(state))
}

#[unsafe(no_mangle)]
extern "C" fn feed_is_mock(state: &FeedHandle) -> bool {
    state.lab.is_some()
}
