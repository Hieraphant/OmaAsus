//! Manual GPU Mode operations. Only the firmware pair establishes the mode.
//! The caller holds the device lock across the entire request. No operation
//! here reboots the machine or schedules itself for automatic execution.
use super::{ASUS, Io};
use fa617nt_execution::{Outcome, Report, ResultInfo};
use fa617nt_telemetry::{GpuMode, GpuStep};

const BOOT: &str = "/proc/sys/kernel/random/boot_id";
type Check<T> = Result<T, ResultInfo>;

fn fail(context: &str, error: impl std::fmt::Display) -> ResultInfo {
    ResultInfo::new(Outcome::Failed, format!("{context} · {error}"), false)
}

fn pair(io: &mut dyn Io) -> Check<GpuMode> {
    let disable = io
        .read(&format!("{ASUS}/dgpu_disable"))
        .map_err(|e| fail("Read dgpu_disable", e))?;
    let mux = io
        .read(&format!("{ASUS}/gpu_mux_mode"))
        .map_err(|e| fail("Read gpu_mux_mode", e))?;
    let bit = |value: &str| match value {
        "0" => Some(0),
        "1" => Some(1),
        _ => None,
    };
    bit(&disable)
        .zip(bit(&mux))
        .and_then(|(d, m)| GpuMode::from_pair(d, m))
        .ok_or_else(|| ResultInfo::mismatch("Invalid GPU Mode pair. Stopped."))
}

fn verify(io: &mut dyn Io, expected: GpuMode) -> Check<()> {
    let actual = pair(io)?;
    if actual != expected {
        return Err(ResultInfo::mismatch(format!(
            "Expected {}, read {}. Stopped.",
            expected.label(),
            actual.label()
        )));
    }
    Ok(())
}

fn boot_id(io: &mut dyn Io) -> Check<String> {
    let id = io.read(BOOT).map_err(|e| fail("Read boot ID", e))?;
    if !valid_id(&id) {
        return Err(ResultInfo::invalid("Boot ID unavailable"));
    }
    Ok(id)
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

struct Checkpoint {
    boot: String,
    from: GpuMode,
    to: GpuMode,
    step: GpuStep,
    accepted: bool,
}

impl Checkpoint {
    fn save(&self, io: &mut dyn Io) -> Check<()> {
        let state = if self.accepted {
            "pending"
        } else {
            "preparing"
        };
        let record = format!(
            "GPU1 {state} {} {} {}",
            self.boot,
            self.from.label(),
            self.to.label()
        );
        io.save_checkpoint(Some(&record))
            .map_err(|e| fail("Save GPU Mode checkpoint", e))
    }

    fn parse(record: &str) -> Option<Self> {
        let mut fields = record.split_ascii_whitespace();
        if fields.next()? != "GPU1" {
            return None;
        }
        let accepted = match fields.next()? {
            "pending" => true,
            "preparing" => false,
            _ => return None,
        };
        let boot = fields.next()?;
        let mode = |s: &str| GpuMode::ALL.into_iter().find(|m| m.label() == s);
        let from = mode(fields.next()?)?;
        let to = mode(fields.next()?)?;
        let step = from.next_step(to)?;
        if !valid_id(boot) || !step.restart_required || fields.next().is_some() {
            return None;
        }
        Some(Self {
            boot: boot.into(),
            from,
            to,
            step,
            accepted,
        })
    }

    fn pending(&self) -> ResultInfo {
        let status = if self.accepted {
            "Restart required"
        } else {
            "Interrupted MUX request. Restart to check the pair. No automatic continuation"
        };
        ResultInfo::new(
            Outcome::Pending,
            format!(
                "{} confirmed. {status}. Verify {} after restart.",
                self.from.label(),
                self.step.target.label()
            ),
            false,
        )
    }
}

fn clear(io: &mut dyn Io) -> Check<()> {
    io.save_checkpoint(None)
        .map_err(|e| fail("Clear GPU Mode checkpoint", e))
}

fn stage_mux(io: &mut dyn Io, from: GpuMode, to: GpuMode, step: GpuStep) -> Check<ResultInfo> {
    let mut checkpoint = Checkpoint {
        boot: boot_id(io)?,
        from,
        to,
        step,
        accepted: false,
    };
    checkpoint.save(io)?;
    // A loss of power between journal preparation and acknowledgement must
    // never authorize another write. Only an accepted request may continue.
    if let Err(error) = verify(io, from) {
        clear(io)?;
        return Err(error);
    }
    let mux = step.target.pair().1.to_string();
    if let Err(e) = io.write(&format!("{ASUS}/gpu_mux_mode"), &mux) {
        // A short write can still have reached firmware. Keep the preparing
        // journal so another request cannot race an uncertain staged MUX.
        return Err(fail("MUX outcome unknown. Restart and verify manually", e));
    }
    // Firmware may expose either the active or staged MUX bit. Neither one
    // confirms a completed switch until the boot ID changes.
    let now = pair(io)?;
    if now != from && now != step.target {
        return Err(ResultInfo::mismatch(
            "Unexpected pair after MUX request. Restart and verify manually.",
        ));
    }
    checkpoint.accepted = true;
    checkpoint.save(io)?;
    Ok(checkpoint.pending())
}

fn advance(io: &mut dyn Io, mut from: GpuMode, to: GpuMode) -> Check<ResultInfo> {
    while let Some(step) = from.next_step(to) {
        verify(io, from)?;
        if step.restart_required {
            return stage_mux(io, from, to, step);
        }
        let disable = step.target.pair().0.to_string();
        io.write(&format!("{ASUS}/dgpu_disable"), &disable)
            .map_err(|e| fail("Set dgpu_disable", e))?;
        verify(io, step.target)?;
        from = step.target;
    }
    Ok(ResultInfo::applied(format!(
        "Verified {} {:?}",
        to.label(),
        to.pair()
    )))
}

pub(super) fn transition(io: &mut dyn Io, from: GpuMode, to: GpuMode) -> Report {
    let result = match io.checkpoint() {
        Err(e) => fail("Read GPU Mode checkpoint", e),
        Ok(Some(_)) => ResultInfo::invalid("Verify the pending GPU Mode request first"),
        Ok(None) if from == to => ResultInfo::invalid("GPU Mode already selected"),
        Ok(None) => advance(io, from, to).unwrap_or_else(|e| e),
    };
    Report::firmware(to.label(), result)
}

fn resume(io: &mut dyn Io, mut cp: Checkpoint) -> Check<ResultInfo> {
    let boot = boot_id(io)?;
    // Spend the continuation before checking the new boot. If the helper
    // stops mid-verification, the next invocation must ask for confirmation.
    let continue_now = cp.accepted && cp.step.target != cp.to && boot != cp.boot;
    if continue_now {
        cp.accepted = false;
        cp.save(io)?;
    }
    let actual = match pair(io) {
        Ok(actual) => actual,
        Err(error) => {
            // A failed verification cancels the permission to continue. The
            // next verification may inspect the MUX but never disable the RX.
            if cp.accepted && cp.step.target != cp.to {
                cp.accepted = false;
                cp.save(io)?;
            }
            return Err(error);
        }
    };
    if boot == cp.boot && (actual == cp.from || actual == cp.step.target) {
        return Ok(cp.pending());
    }
    // Consume the journal before any next command. A failed cleanup or a
    // second recovery attempt cannot replay an already attempted command.
    clear(io)?;
    cp.step.verify(Some(actual)).map_err(ResultInfo::mismatch)?;
    if !continue_now && actual != cp.to {
        return Err(ResultInfo::invalid(format!(
            "{} verified. Interrupted request. Confirm {} again.",
            actual.label(),
            cp.to.label()
        )));
    }
    advance(io, actual, cp.to)
}

/// Called only by an explicit firmware verification request after restart.
pub(super) fn recover(io: &mut dyn Io) -> Report {
    let result = match io.checkpoint() {
        Err(e) => fail("Read GPU Mode checkpoint", e),
        Ok(None) => ResultInfo::invalid("No pending GPU Mode"),
        Ok(Some(record)) => match Checkpoint::parse(&record) {
            Some(cp) => {
                let destination = cp.to.label();
                return Report::firmware(destination, resume(io, cp).unwrap_or_else(|e| e));
            }
            None => ResultInfo::invalid("Invalid GPU Mode checkpoint. Stopped without writing."),
        },
    };
    Report::firmware("Restart", result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use GpuMode::{Hybrid, Integrated, Ultimate};
    use Outcome::*;
    use std::io::{ErrorKind, Result};

    struct Mock {
        current: (u64, u64),
        boot: String,
        staged: Option<u64>,
        record: Option<String>,
        writes: Vec<(String, String)>,
        // These inject failures in the isolated mock only.
        instant: bool,
        ignore: bool,
        fail_write: bool,
        short: bool,
        fail_save: usize,
        saves: usize,
        change_after_save: Option<GpuMode>,
        inaccessible: bool,
    }
    impl Mock {
        fn new(mode: GpuMode) -> Self {
            Self {
                current: mode.pair(),
                boot: "boot-A".into(),
                staged: None,
                record: None,
                writes: Vec::new(),
                instant: false,
                ignore: false,
                fail_write: false,
                short: false,
                fail_save: 0,
                saves: 0,
                change_after_save: None,
                inaccessible: false,
            }
        }
        // A new helper process has no in-memory continuation or request.
        fn reboot(&self) -> Self {
            let mut next = Self::new(Hybrid);
            next.current = (self.current.0, self.staged.unwrap_or(self.current.1));
            next.record = self.record.clone();
            next.boot = "boot-B".into();
            next
        }
    }

    impl Io for Mock {
        fn read(&mut self, path: &str) -> Result<String> {
            if path == BOOT {
                return Ok(self.boot.clone());
            }
            if self.inaccessible {
                return Err(ErrorKind::PermissionDenied.into());
            }
            let n = match path.strip_prefix(ASUS) {
                Some("/dgpu_disable") => self.current.0,
                Some("/gpu_mux_mode") => self.current.1,
                _ => panic!("Unexpected read {path}"),
            };
            Ok(n.to_string())
        }

        fn write(&mut self, path: &str, value: &str) -> Result<()> {
            assert!(matches!(value, "0" | "1"));
            let n = value.parse::<u64>().unwrap();
            let name = path.strip_prefix(ASUS).unwrap();
            self.writes.push((name.into(), value.into()));
            if self.fail_write {
                return Err(ErrorKind::PermissionDenied.into());
            }
            if self.ignore {
                return Ok(());
            }
            match name {
                "/dgpu_disable" => self.current.0 = n,
                "/gpu_mux_mode" => {
                    assert!(self.record.as_ref().unwrap().starts_with("GPU1 preparing "));
                    self.staged = Some(n);
                    if self.short {
                        return Err(ErrorKind::WriteZero.into());
                    }
                    if self.instant {
                        self.current.1 = n;
                    }
                }
                _ => panic!("Unexpected write {path}"),
            }
            assert_ne!(self.current, (1, 0));
            Ok(())
        }

        fn checkpoint(&mut self) -> Result<Option<String>> {
            Ok(self.record.clone())
        }
        fn save_checkpoint(&mut self, value: Option<&str>) -> Result<()> {
            self.saves += 1;
            if self.fail_save == self.saves {
                return Err(ErrorKind::Other.into());
            }
            self.record = value.map(str::to_owned);
            if let Some(mode) = self.change_after_save.take() {
                self.current = mode.pair();
            }
            Ok(())
        }
    }

    fn check(report: Report, expected: Outcome) {
        assert_eq!(report.items.len(), 1);
        assert_eq!(report.items[0].outcome, expected, "{report:?}");
        assert!(!report.items[0].retryable);
        assert!(report.retry(None).is_none());
    }

    #[test]
    fn all_six_routes_verify_hybrid_and_never_replay_a_step() {
        for (from, to, path) in [
            (Integrated, Hybrid, "D0"),
            (Hybrid, Integrated, "D1"),
            (Hybrid, Ultimate, "M0"),
            (Ultimate, Hybrid, "M1"),
            (Integrated, Ultimate, "D0 M0"),
            (Ultimate, Integrated, "M1 D1"),
        ] {
            // Some firmware publishes the staged MUX immediately, other
            // firmware keeps the old bit until the next boot.
            for instant in [false, true] {
                let mut io = Mock::new(from);
                io.instant = instant;
                let first = transition(&mut io, from, to);
                if path.contains('M') {
                    check(first, Pending);
                    assert!(io.record.as_ref().unwrap().starts_with("GPU1 pending "));
                    assert_eq!(io.writes.last().unwrap().0, "/gpu_mux_mode");
                    check(transition(&mut io, from, to), Skipped);
                    check(recover(&mut io), Pending);
                    assert_eq!(io.current.0, 0, "no disable before boot");
                    let mut fresh = io.reboot();
                    check(recover(&mut fresh), Applied);
                    check(recover(&mut fresh), Skipped);
                    io.writes.extend(fresh.writes);
                    io.current = fresh.current;
                    io.record = fresh.record;
                } else {
                    check(first, Applied);
                    assert_eq!(io.saves, 0);
                }
                assert_eq!(io.current, to.pair());
                assert!(io.record.is_none());
                let actual = io
                    .writes
                    .iter()
                    .map(|(k, v)| format!("{}{v}", if k == "/dgpu_disable" { "D" } else { "M" }))
                    .collect::<Vec<_>>();
                assert_eq!(actual.join(" "), path);
            }
        }
    }

    #[test]
    fn missing_changed_invalid_and_mismatched_pairs_stop_before_next_command() {
        let mut io = Mock::new(Integrated);
        check(transition(&mut io, Hybrid, Ultimate), Mismatch);
        io.current = (1, 0);
        check(transition(&mut io, Integrated, Ultimate), Mismatch);
        io.inaccessible = true;
        check(transition(&mut io, Integrated, Ultimate), Failed);
        assert!(io.writes.is_empty());
        let mut io = Mock::new(Hybrid);
        io.change_after_save = Some(Integrated);
        check(transition(&mut io, Hybrid, Ultimate), Mismatch);
        assert!(io.writes.is_empty());
        assert!(io.record.is_none());
        let mut io = Mock::new(Integrated);
        io.ignore = true;
        check(transition(&mut io, Integrated, Ultimate), Mismatch);
        assert_eq!(io.writes.len(), 1);
        assert_eq!(io.writes[0].0, "/dgpu_disable");
        assert!(io.record.is_none());
    }

    #[test]
    fn restart_mismatch_does_not_disable_the_rx() {
        let mut io = Mock::new(Ultimate);
        io.ignore = true;
        check(transition(&mut io, Ultimate, Integrated), Pending);
        let mut fresh = io.reboot();
        check(recover(&mut fresh), Mismatch);
        assert!(fresh.writes.is_empty());
        assert!(fresh.record.is_none());
        check(recover(&mut fresh), Skipped);
    }

    #[test]
    fn failed_journal_or_command_stops_without_authorizing_a_follow_up() {
        let mut io = Mock::new(Ultimate);
        io.fail_save = 1;
        check(transition(&mut io, Ultimate, Integrated), Failed);
        assert!(io.writes.is_empty());
        io.fail_write = true;
        check(transition(&mut io, Ultimate, Integrated), Failed);
        assert!(io.record.as_ref().unwrap().starts_with("GPU1 preparing "));
        let mut io = Mock::new(Ultimate);
        io.short = true;
        check(transition(&mut io, Ultimate, Integrated), Failed);
        check(transition(&mut io, Ultimate, Hybrid), Skipped);
        let mut fresh = io.reboot();
        check(recover(&mut fresh), Skipped);
        assert_eq!(fresh.current, Hybrid.pair());
        assert!(fresh.writes.is_empty());
        let mut io = Mock::new(Ultimate);
        io.fail_save = 2;
        check(transition(&mut io, Ultimate, Integrated), Failed);
        assert!(io.record.as_ref().unwrap().starts_with("GPU1 preparing "));
        check(recover(&mut io), Pending);
        let mut fresh = io.reboot();
        check(recover(&mut fresh), Skipped);
        assert!(fresh.writes.is_empty());
        assert!(fresh.record.is_none());
        assert_eq!(fresh.current, Hybrid.pair());
    }

    #[test]
    fn journal_must_be_valid_and_consumed_before_final_write() {
        let mut io = Mock::new(Hybrid);
        for record in [
            "",
            "GPU1 pending boot-A Integrated Ultimate",
            "GPU1 pending boot-A Hybrid Integrated",
            "GPU1 pending boot-A Ultimate Integrated extra",
            "GPU1 pending boot-A Unexpected Integrated",
            "GPU2 pending boot-A Ultimate Integrated",
        ] {
            io.record = Some(record.into());
            check(recover(&mut io), Skipped);
        }
        io.record = Some("GPU1 pending boot-A Ultimate Integrated".into());
        io.boot = "boot-B".into();
        io.fail_save = 1;
        check(recover(&mut io), Failed);
        assert!(io.writes.is_empty());
        io.change_after_save = Some(Ultimate);
        check(recover(&mut io), Mismatch);
        assert!(io.writes.is_empty());
        assert!(io.record.is_none());
    }

    #[test]
    fn failed_post_restart_readback_revokes_the_remaining_disable_step() {
        let mut io = Mock::new(Ultimate);
        check(transition(&mut io, Ultimate, Integrated), Pending);
        let mut fresh = io.reboot();
        fresh.inaccessible = true;
        check(recover(&mut fresh), Failed);
        fresh.inaccessible = false;
        check(recover(&mut fresh), Skipped);
        assert!(fresh.writes.is_empty());
        assert_eq!(fresh.current, Hybrid.pair());
        check(transition(&mut fresh, Hybrid, Integrated), Applied);
    }
}
