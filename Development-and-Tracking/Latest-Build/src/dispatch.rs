//! One execution lane for every surface and the tray. Only a simulated
//! session can enter this lane. Device rules live in fa617nt-execution.
use crate::{Message, Mode, Session, telemetry::Demand};
use fa617nt_execution::{Engine, Outcome, Report, Request};
use iced::Task;
use std::{sync::Arc, time::Duration};

#[derive(Default)]
pub struct Simulation {
    pub engine: Engine,
    pub manual: Option<Run>,
    pending: Option<Job>,
    serial: u64,
    startup_checked: bool,
}

#[derive(Clone)]
pub struct Run {
    pub label: &'static str,
    pub report: Report,
    scope: Scope,
}
#[derive(Clone, Copy, PartialEq)]
pub enum Scope {
    Profile,
    Draft(&'static str),
    Immediate,
    Fan,
}
struct Job {
    request: Request,
    label: &'static str,
    scope: Scope,
    retry: bool,
}

impl Session {
    pub fn simulated(&self) -> bool {
        self.telemetry.mode() == &Mode::Simulation
    }
    pub fn busy(&self) -> bool {
        self.simulation.pending.is_some()
    }
    pub fn pending_action(&self) -> Option<&'static str> {
        self.simulation.pending.as_ref().map(|job| job.label)
    }
    pub fn pending_restart(&self) -> Option<String> {
        let (next, target) = self.simulation.engine.pending()?;
        Some(if next == target {
            format!("Restart required to verify {}.", next.label())
        } else {
            format!(
                "Restart required. Verify {} before continuing to {}.",
                next.label(),
                target.label()
            )
        })
    }
    pub fn just_applied_cpu(&self) -> bool {
        !self.profiles.current().applied_cpu.is_empty()
    }
    pub fn issue_for(&self, key: &str) -> Option<String> {
        for run in [
            self.simulation.manual.as_ref(),
            self.profiles.current().last.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if let Some(item) = run.report.items.iter().find(|item| item.key == key) {
                return (!matches!(item.outcome, Outcome::Applied | Outcome::Pending))
                    .then(|| item.reason.clone());
            }
        }
        None
    }
    pub fn publish(&mut self) {
        let raw = self.telemetry.snapshot();
        self.frame_at = Some(std::time::Instant::now());
        let values = self.simulation.engine.overlay();
        self.presented = Some(if self.simulated() && !values.is_empty() {
            Arc::new(raw.with_simulated(values))
        } else {
            raw
        });
    }
    fn begin(
        &mut self,
        request: Request,
        label: &'static str,
        scope: Scope,
        retry: bool,
    ) -> Task<Message> {
        if !self.simulated() || self.busy() {
            return Task::none();
        }
        if self.notice.starts_with("Next simulated command") || matches!(scope, Scope::Profile) {
            self.notice.clear();
        }
        let s = &mut self.simulation;
        s.serial += 1;
        let id = s.serial;
        s.pending = Some(Job {
            request,
            label,
            scope,
            retry,
        });
        // A separate completion event lets either window display pending work.
        Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(120)).await;
                id
            },
            Message::Finish,
        )
    }
    pub fn immediate(&mut self, request: Request, label: &'static str) -> Task<Message> {
        self.begin(request, label, Scope::Immediate, false)
    }
    pub fn keyboard(&mut self, key: String, value: String) -> Task<Message> {
        if value.is_empty() {
            return Task::none();
        }
        let mut fields = vec![];
        let peer = match key.as_str() {
            "Keyboard · Effect" => Some("Keyboard · Speed"),
            "Keyboard · Speed" => Some("Keyboard · Effect"),
            _ => None,
        };
        if let Some(peer) = peer
            && let Some(setting) = self.profiles.current().draft.get(peer)
        {
            fields.push((peer.to_owned(), setting.clone()));
        }
        fields.push((key, value));
        self.immediate(Request::Apply(fields), "Keyboard")
    }
    pub fn fan(&mut self, key: String, value: String) -> Task<Message> {
        self.begin(
            Request::Apply(vec![(key, value)]),
            "Fan update",
            Scope::Fan,
            false,
        )
    }
    pub fn apply_group(&mut self, group: &'static str, mode_only: bool) -> Task<Message> {
        let entries: Vec<_> = self
            .profiles
            .current()
            .draft
            .iter()
            .filter(|(k, _)| {
                k.starts_with(group)
                    && (!mode_only || k.strip_prefix(group) == Some("Performance mode"))
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if entries.is_empty() {
            return Task::none();
        }
        self.begin(
            Request::Apply(entries),
            group.trim_end_matches(" · "),
            Scope::Draft(group),
            false,
        )
    }
    pub fn startup(&mut self, demand: Demand) -> Task<Message> {
        if !self.simulated() || self.simulation.startup_checked || self.busy() {
            return Task::none();
        }
        let sample = self.snapshot();
        if sample.sample_number() == 0
            || (sample.apu_age(self.frame_time(), demand).is_none()
                && sample.sample_number() <= u64::from(self.hz) * 2)
        {
            return Task::none();
        }
        self.simulation.startup_checked = true;
        if self.profiles.startup {
            self.activate("Startup")
        } else {
            Task::none()
        }
    }
    pub fn activate(&mut self, label: &'static str) -> Task<Message> {
        self.begin(Request::Profile(Vec::new()), label, Scope::Profile, false)
    }
    pub fn result(&self, profile: bool) -> Option<&Run> {
        if profile {
            self.profiles.current().last.as_ref()
        } else {
            self.simulation.manual.as_ref()
        }
    }
    pub fn retry_request(&self, run: &Run) -> Option<Request> {
        let current = self.profiles.current();
        run.report.retry(match run.scope {
            Scope::Profile | Scope::Fan => Some(&current.saved),
            Scope::Draft(_) => Some(&current.draft),
            Scope::Immediate => None,
        })
    }
    pub fn retry(&mut self, profile: bool) -> Task<Message> {
        let Some(run) = self.result(profile) else {
            return Task::none();
        };
        let Some(request) = self.retry_request(run) else {
            return Task::none();
        };
        self.begin(request, run.label, run.scope, true)
    }
    pub fn finish(&mut self, id: u64, demand: Demand) {
        if !self.simulated() || self.simulation.serial != id {
            return;
        }
        let Some(job) = self.simulation.pending.take() else {
            return;
        };
        let profile = job.scope == Scope::Profile;
        // Re-resolve saved requests immediately before executing, even if a
        // clear occurred in the other window during the pending indicator.
        let request = if job.retry {
            let Some(next) = self.result(profile).and_then(|run| self.retry_request(run)) else {
                return;
            };
            next
        } else if profile {
            Request::Profile(self.profiles.current().saved.clone().into_iter().collect())
        } else {
            job.request
        };
        // Validate against the freshest available device state. Completion
        // must not move the visible sample forward in the middle of a pair.
        let sample = self
            .telemetry
            .snapshot()
            .with_simulated(self.simulation.engine.overlay());
        let firmware = matches!(request, Request::GpuMode { .. } | Request::Restart);
        let mut report = self.simulation.engine.execute(request, &sample, demand);
        if job.scope == Scope::Draft("CPU · ") {
            let p = self.profiles.current_mut();
            if !job.retry {
                p.applied_cpu.clear();
            }
            for item in &report.items {
                if item.outcome == Outcome::Applied && p.draft.get(&item.key) == Some(&item.value) {
                    p.draft.remove(&item.key);
                    p.applied_cpu.insert(item.key.clone(), item.value.clone());
                }
            }
        }
        if job.retry
            && let Some(previous) = self.result(profile)
        {
            // Retain successful/unverified results without replaying them.
            for item in &previous.report.items {
                if !item.retryable && !report.items.iter().any(|new| new.key == item.key) {
                    report.items.push(item.clone());
                }
            }
        }
        let run = Run {
            label: job.label,
            report,
            scope: job.scope,
        };
        if profile {
            self.profiles.current_mut().last = Some(run);
            self.simulation.manual = None;
        } else {
            self.simulation.manual = Some(run);
        }
        self.telemetry.simulate(self.simulation.engine.overlay());
        if firmware {
            self.telemetry.refresh_graphics();
            self.telemetry.refresh_platform();
        }
        self.presented = Some(Arc::new(
            self.snapshot()
                .with_simulated(self.simulation.engine.overlay()),
        ));
    }
}
