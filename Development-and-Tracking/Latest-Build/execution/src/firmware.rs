//! GPU Mode is a confirmed manual action only. The firmware pair is the
//! sole authority. A staged MUX change never masquerades as current mode.
use super::*;
use fa617nt_telemetry::GpuStep;

#[derive(Clone, Copy, Debug)]
pub(super) struct Checkpoint {
    from: GpuMode,
    pub step: GpuStep,
    pub destination: GpuMode,
    fault: Option<Fault>,
}

impl Batch<'_> {
    fn mode(&self) -> Option<GpuMode> {
        let label = self.text("asus.gpu_mode")?;
        GpuMode::ALL.into_iter().find(|mode| mode.label() == label)
    }

    pub(super) fn transition(&mut self, from: GpuMode, to: GpuMode) -> Report {
        let result = if self.engine.pending.is_some() {
            ResultInfo::invalid("Finish the pending restart first")
        } else if self.mode() != Some(from) {
            ResultInfo::invalid("GPU Mode changed or unavailable. Review and confirm again.")
        } else if from == to {
            ResultInfo::invalid("GPU Mode already selected")
        } else {
            return self.advance(from, to);
        };
        Report::manual(
            "GPU Mode",
            to.label(),
            result,
            Request::GpuMode { from, to },
        )
    }

    fn advance(&mut self, mut from: GpuMode, to: GpuMode) -> Report {
        while let Some(step) = from.next_step(to) {
            let fault = self.engine.fault.take();
            if step.restart_required && !matches!(fault, Some(Fault::Fail | Fault::Unavailable)) {
                self.engine.pending = Some(Checkpoint {
                    from,
                    step,
                    destination: to,
                    fault,
                });
                let result = ResultInfo::new(
                    Outcome::Pending,
                    format!("Simulate restart to verify {}", step.target.label()),
                    false,
                );
                return Report::manual("GPU Mode", to.label(), result, Request::Restart);
            }
            if let Err(result) = self.change(from, step, fault) {
                return Report::manual(
                    "GPU Mode",
                    to.label(),
                    result,
                    Request::GpuMode { from, to },
                );
            }
            from = step.target;
        }
        let result = ResultInfo::applied(format!("Verified {} {:?}", to.label(), to.pair()));
        Report::manual(
            "GPU Mode",
            to.label(),
            result,
            Request::GpuMode { from, to },
        )
    }

    pub(super) fn restart(&mut self) -> Report {
        let Some(p) = self.engine.pending else {
            return Report::manual(
                "GPU Mode",
                "Restart",
                ResultInfo::invalid("No pending GPU Mode"),
                Request::Restart,
            );
        };
        // No other firmware transition may supersede this checkpoint.
        if self.mode() != Some(p.from) {
            self.engine.pending = None;
            return Report::manual(
                "GPU Mode",
                p.destination.label(),
                ResultInfo::invalid("Unexpected starting mode. Stopped before changing the RX."),
                Request::Restart,
            );
        }
        let fault = self.engine.fault.take().or(p.fault);
        if let Err(result) = self.change(p.from, p.step, fault) {
            // An unavailable restart remains pending. A verified mismatch
            // requires reissuing the original MUX request, never the next step.
            let retry = if result.outcome == Outcome::Mismatch {
                self.engine.pending = None;
                Request::GpuMode {
                    from: p.from,
                    to: p.destination,
                }
            } else {
                Request::Restart
            };
            return Report::manual("GPU Mode", p.destination.label(), result, retry);
        }
        self.engine.pending = None;
        // ASUS temporary lighting reverts to the simulated startup values.
        self.engine
            .overlay
            .extend(self.engine.initial_animation.clone());
        self.advance(p.step.target, p.destination)
    }

    fn change(
        &mut self,
        from: GpuMode,
        step: GpuStep,
        fault: Option<Fault>,
    ) -> Result<(), ResultInfo> {
        let (mut disable, mut mux) = from.pair();
        match fault {
            Some(Fault::Fail) => return Err(ResultInfo::failed()),
            Some(Fault::Unavailable) => {
                return Err(ResultInfo::blocked("Firmware readback unavailable"));
            }
            Some(Fault::Mismatch) => {}
            None if step.restart_required => mux = step.target.pair().1,
            None => disable = step.target.pair().0,
        }
        let actual = step
            .verify(GpuMode::from_pair(disable, mux))
            .map_err(ResultInfo::mismatch)?;
        let status = if actual == GpuMode::Integrated {
            "suspended"
        } else {
            "active"
        };
        for (key, raw) in [("asus.gpu_mode", actual.label()), ("rx.status", status)] {
            self.live.insert(key.into(), Value::Text(raw.into()));
            self.engine
                .overlay
                .insert(key.into(), Value::Text(raw.into()));
        }
        Ok(())
    }
}
