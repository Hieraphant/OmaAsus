//! FA617NT hardware execution, shared with non-graphical clients.
//! Only the isolated virtual filesystem can be exercised in this build.
//! No caller supplies paths, program names, raw sysfs bytes or mailbox commands.
#![forbid(unsafe_code)]
mod devices;
mod firmware;
mod io_linux;
mod mock;
mod protocol;
mod ryzen;
pub use mock::Mock;
pub use protocol::{Client, Response, USAGE, parse_args, serve};

use fa617nt_execution::{
    Command, Device, Outcome, Registers, Report, Request, ResultInfo, execute_device,
};
use fa617nt_telemetry::Value;
use std::io::{Error, ErrorKind, Result};

const ASUS: &str = "/sys/devices/platform/asus-nb-wmi";
const CPU: &str = "/sys/devices/system/cpu";
const KEYBOARD: &str = "/sys/devices/platform/asus-nb-wmi/leds/asus::kbd_backlight";

/// Source-level interlock. No environment, D-Bus, fixture or CLI override.
pub const PHYSICAL_ENABLED: bool = false;
fn require_enabled() -> Result<()> {
    PHYSICAL_ENABLED.then_some(()).ok_or_else(|| {
        Error::new(
            ErrorKind::PermissionDenied,
            "Physical execution disabled in this build",
        )
    })
}

fn unsupported<T>() -> Result<T> {
    Err(ErrorKind::Unsupported.into())
}
trait Io {
    fn read(&mut self, _path: &str) -> Result<String> {
        unsupported()
    }
    fn list(&mut self, _path: &str) -> Result<Vec<String>> {
        unsupported()
    }
    fn write(&mut self, _path: &str, _value: &str) -> Result<()> {
        unsupported()
    }
    fn ryzen(&mut self, _arg: &str) -> Result<String> {
        unsupported()
    }
    fn pmf(&mut self) -> Result<f64> {
        unsupported()
    }
    fn table_version(&mut self) -> Result<Vec<u8>> {
        unsupported()
    }
    fn smn_write(&mut self, _data: &[u8]) -> Result<()> {
        unsupported()
    }
    fn smn_read(&mut self) -> Result<[u8; 4]> {
        unsupported()
    }
    fn checkpoint(&mut self) -> Result<Option<String>> {
        unsupported()
    }
    fn save_checkpoint(&mut self, _value: Option<&str>) -> Result<()> {
        unsupported()
    }
    fn power_mode(&mut self, _value: &str) -> Result<()> {
        unsupported()
    }
}

fn execute(io: &mut dyn Io, request: Request) -> Report {
    match request {
        Request::GpuMode { from, to } => firmware::transition(io, from, to),
        Request::Restart => firmware::recover(io),
        _ => {
            let snapshot = devices::collect(io, &request);
            execute_device(request, snapshot, &mut Transaction(io))
        }
    }
}

struct Transaction<'a>(&'a mut dyn Io);

fn failed(e: Error, retry: bool) -> ResultInfo {
    ResultInfo::new(Outcome::Failed, e.to_string(), retry)
}

impl Device for Transaction<'_> {
    fn commit(&mut self, live: &Registers, writes: &[(String, Value)]) -> ResultInfo {
        devices::commit(self.0, live, writes).unwrap_or_else(|e| failed(e, true))
    }
    fn once(&mut self, command: Command<'_>) -> ResultInfo {
        let result = match command {
            Command::Behavior(mode) => ryzen::behavior(self.0, mode),
            Command::Prochot(n) => ryzen::set(self.0, "", n),
            Command::Animation(e, s) => self.0.write(
                &format!("{KEYBOARD}/kbd_rgb_mode"),
                &format!("0 {e} 0 0 0 {s}"),
            ),
            Command::OsMode(m) => self.0.power_mode(m),
        };
        match result {
            Ok(()) => ResultInfo::unverified("Command sent without queryable confirmation"),
            Err(e) => failed(e, false),
        }
    }
}

#[cfg(test)]
mod tests;
