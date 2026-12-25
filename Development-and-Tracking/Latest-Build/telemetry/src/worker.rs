use super::*;
use std::{
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
use tokio::{process::Command, task::spawn_blocking, time::timeout};
use tokio::{
    sync::watch,
    task::JoinSet,
    time::{MissedTickBehavior, interval},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Lane {
    Native,
    Apu,
    Bus,
}

impl Lane {
    fn groups(self) -> &'static [Group] {
        use Group::*;
        match self {
            Self::Native => &[Native, Processor, Graphics, Cooling, Platform, Inventory],
            Self::Apu => &[Apu],
            Self::Bus => &[Services],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Job {
    lane: Lane,
    sequence: u64,
    at: Instant,
    groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq)]
struct Delivery {
    job: Job,
    result: Result<Vec<Frame>, String>,
}

#[derive(Default)]
struct Refresh {
    simulated: Mutex<BTreeMap<String, Value>>,
    platform: AtomicBool,
    graphics: AtomicBool,
    inventory: AtomicBool,
}

/// The caller owns the demand sender and reads only the most recent snapshot.
/// Rendering may miss a publication without delaying acquisition or replaying
/// a backlog of old readings. History is updated before publishing.
#[derive(Default)]
pub struct Feed {
    mode: Mode,
    refresh: Arc<Refresh>,
    demand: Option<watch::Sender<Demand>>,
    latest: Option<watch::Receiver<Arc<Store>>>,
}

impl Feed {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            ..Self::default()
        }
    }

    /// Only the synthetic reader accepts virtual device state. A live or
    /// fixture feed cannot be converted into a writer through this API.
    pub fn simulate(&self, values: &BTreeMap<String, Value>) -> bool {
        if self.mode != Mode::Simulation {
            return false;
        }
        self.refresh.simulated.lock().unwrap().clone_from(values);
        true
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// Drive this future on a Tokio runtime. Only the first call creates a worker.
    /// Dropping the feed closes its control channel and stops the worker.
    pub fn start(
        &mut self,
        demand: Demand,
    ) -> Option<impl Future<Output = ()> + Send + 'static + use<>> {
        if self.demand.is_some() {
            return None;
        }
        let (control, settings) = watch::channel(demand);
        let (publish, latest) = watch::channel(Arc::new(Store::default()));
        self.demand = Some(control);
        self.latest = Some(latest);
        Some(serve(
            self.mode.clone(),
            settings,
            publish,
            self.refresh.clone(),
        ))
    }

    /// Coalesce explicit refreshes from any consumer into the next native poll.
    pub fn refresh_platform(&self) {
        self.refresh.platform.store(true, Ordering::Relaxed);
    }

    /// Refresh driver details alongside the next live readings for both GPUs.
    pub fn refresh_graphics(&self) {
        self.refresh.graphics.store(true, Ordering::Relaxed);
    }

    /// Refresh file presence and bus name ownership once, without starting any service.
    pub fn refresh_inventory(&self) {
        self.refresh.inventory.store(true, Ordering::Relaxed);
    }

    pub fn update(&self, demand: Demand) {
        if let Some(control) = &self.demand {
            control.send_if_modified(|old| {
                let changed = *old != demand;
                *old = demand;
                changed
            });
        }
    }

    /// Subscribe after starting the feed. Consumers can skip intermediate
    /// publications without stalling collection or allocating a sample queue.
    pub fn subscribe(&self) -> Option<watch::Receiver<Arc<Store>>> {
        self.latest.clone()
    }

    pub fn snapshot(&self) -> Arc<Store> {
        self.latest
            .as_ref()
            .map(|r| r.borrow().clone())
            .unwrap_or_default()
    }
}

async fn serve(
    mode: Mode,
    mut settings: watch::Receiver<Demand>,
    publish: watch::Sender<Arc<Store>>,
    refresh: Arc<Refresh>,
) {
    let mut engine = Engine::default();
    let mut demand = *settings.borrow_and_update();
    let mut clock = interval(demand.period());
    clock.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut pending = JoinSet::new();
    let mut active = BTreeMap::new();
    loop {
        tokio::select! {
            changed=settings.changed()=>{
                if changed.is_err(){break}
                let next=*settings.borrow_and_update();
                if next.hz!=demand.hz {
                    clock=interval(next.period());
                    clock.set_missed_tick_behavior(MissedTickBehavior::Skip);
                }
                demand=next;
            }
            at=clock.tick()=>{
                let jobs = engine.poll(at.into_std(), demand, &refresh);
                if jobs.is_empty(){continue}
                let scan=Arc::new(Scan::new(&mode,engine.sequence));
                for job in jobs {
                    let (mode,scan,cpu)=(mode.clone(),scan.clone(),engine.cpu.clone());
                    let task_job = job.clone();
                    let task = pending.spawn(async move { run(&task_job, mode, scan, cpu).await });
                    active.insert(task.id(), job);
                }
            }
            Some(joined)=pending.join_next_with_id(), if !pending.is_empty()=>{
                let (id, mut result) = joined.unwrap_or_else(|e| (e.id(), Err(e.to_string())));
                let job = active.remove(&id).expect("registered telemetry job");
                if mode == Mode::Simulation && let Ok(frames)=&mut result {
                    let values=refresh.simulated.lock().unwrap();
                    if !values.is_empty() {
                        for frame in frames { frame.simulate(&values); }
                    }
                }
                engine.receive(Delivery { job, result });
                if publish.send(Arc::new(engine.store.clone())).is_err(){break}
            }
        }
    }
}

#[derive(Default)]
struct Engine {
    store: Store,
    cpu: Arc<Mutex<cpu::Cpu>>,
    sequence: u64,
    last: BTreeMap<Group, Instant>,
    busy: BTreeMap<Lane, u64>,
}

impl Engine {
    fn poll(&mut self, at: Instant, demand: Demand, refresh: &Refresh) -> Vec<Job> {
        if refresh.platform.swap(false, Ordering::Relaxed) {
            // A busy native job retains its slot. Removing this deadline
            // keeps the request due until a later poll can accept it.
            self.last.remove(&Group::Platform);
        }
        if refresh.graphics.swap(false, Ordering::Relaxed) {
            self.last.remove(&Group::Graphics);
        }
        if refresh.inventory.swap(false, Ordering::Relaxed) {
            self.last.remove(&Group::Inventory);
            self.last.remove(&Group::Services);
        }
        self.plan(at, demand)
    }

    // One timer for the process. Collect only due sources, never queue a second
    // invocation behind a slow one. The native lane shares a single Scan with
    // the GPU detail, platform and inventory readers on coincident ticks.
    fn plan(&mut self, at: Instant, demand: Demand) -> Vec<Job> {
        let mut jobs = Vec::new();
        self.sequence += 1;
        for lane in [Lane::Native, Lane::Apu, Lane::Bus] {
            if self.busy.contains_key(&lane) {
                continue;
            }
            let groups: Vec<_> = lane
                .groups()
                .iter()
                .copied()
                .filter(|g| {
                    self.last.get(g).is_none_or(|last| {
                        let elapsed = at.saturating_duration_since(*last);
                        // Accommodate timer rounding without doubling the interval.
                        elapsed + Duration::from_millis(3) >= g.interval(&demand)
                    })
                })
                .collect();
            if groups.is_empty() {
                continue;
            }
            for &group in &groups {
                self.last.insert(group, at);
            }
            self.busy.insert(lane, self.sequence);
            jobs.push(Job {
                lane,
                sequence: self.sequence,
                at,
                groups,
            });
        }
        jobs
    }

    fn receive(&mut self, Delivery { job, result }: Delivery) {
        if self.busy.get(&job.lane) != Some(&job.sequence) {
            return;
        }
        self.busy.remove(&job.lane);
        match result {
            Ok(frames) => {
                for frame in frames {
                    self.store.apply(frame)
                }
            }
            Err(error) => {
                for group in job.groups {
                    let mut fields = self
                        .store
                        .frames
                        .remove(&group)
                        .map(|f| f.fields)
                        .unwrap_or_default();
                    for field in fields.0.values_mut() {
                        field.value = Err(error.clone());
                    }
                    fields.0.remove(&format!("error.{group:?}"));
                    fields.text(
                        &format!("error.{group:?}"),
                        "Worker",
                        "Telemetry",
                        Err(error.clone()),
                    );
                    self.store.apply(Frame {
                        group,
                        sequence: job.sequence,
                        at: job.at,
                        fields,
                    });
                }
            }
        }
    }
}

fn native(scan: &Scan, cpu: &mut cpu::Cpu, now: Instant) -> Batch {
    let mut fields = Batch::default();
    cpu.sample(scan, &mut fields, now);
    gpu::sample(scan, &mut fields);
    asus::fans(scan, &mut fields);
    // RAPL is preferred. Reuse the validated iGPU package channel on machines
    // without an energy counter. Never substitute RX draw or RyzenAdj PPT fast.
    if fields.get("cpu.package").is_none_or(|f| f.value.is_err()) {
        for key in ["igpu.power_average", "igpu.power"] {
            if let Some(fallback) = fields.get(key).filter(|f| f.value.is_ok()) {
                let mut field = fallback.clone();
                field.label = "Native package · APU PPT fallback".into();
                fields.0.insert("cpu.package".into(), field);
                break;
            }
        }
    }
    fields
}

fn read_group(group: Group, scan: &Scan, cpu: &Mutex<cpu::Cpu>, at: Instant) -> Batch {
    let mut fields = Batch::default();
    match group {
        Group::Native => {
            return native(scan, &mut cpu.lock().unwrap_or_else(|e| e.into_inner()), at);
        }
        Group::Processor => cpu::Cpu::details(scan, &mut fields),
        Group::Graphics => gpu::details(scan, &mut fields),
        Group::Cooling => asus::cooling(scan, &mut fields),
        Group::Platform => asus::platform(scan, &mut fields),
        Group::Inventory => inventory::collect(scan, &mut fields),
        Group::Services | Group::Apu => unreachable!("independent lane"),
    }
    fields
}

async fn ryzenadj() -> Result<String, String> {
    let mut command = Command::new("/usr/local/bin/ryzenadj");
    command
        .args(["--info", "--dump-table"])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .kill_on_drop(true);
    let output = timeout(Duration::from_millis(2500), command.output())
        .await
        .map_err(|_| "RyzenAdj timed out".to_string())?
        .map_err(|e| format!("RyzenAdj · {e}"))?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        return Err(format!(
            "RyzenAdj {} · {}",
            output.status,
            reason.trim().chars().take(120).collect::<String>()
        ));
    }
    String::from_utf8(output.stdout).map_err(|_| "Invalid RyzenAdj output".to_owned())
}

async fn run(
    job: &Job,
    mode: Mode,
    scan: Arc<Scan>,
    cpu: Arc<Mutex<cpu::Cpu>>,
) -> Result<Vec<Frame>, String> {
    let (at, sequence) = (job.at, job.sequence);
    let group_list = job.groups.clone();
    let lane = job.lane;
    if lane == Lane::Bus {
        let fields = inventory::services(&mode, &scan).await;
        return Ok(vec![Frame {
            group: Group::Services,
            sequence,
            at,
            fields,
        }]);
    }
    let report = if lane == Lane::Apu && mode == Mode::Live {
        Some(ryzenadj().await)
    } else {
        None
    };
    spawn_blocking(move || {
        if lane == Lane::Apu {
            let report = report.unwrap_or_else(|| scan.read("/ryzenadj.txt"));
            let mut fields = Batch::default();
            apu::collect(&scan, &mut fields, report.as_deref().map_err(Clone::clone));
            return vec![Frame {
                group: Group::Apu,
                sequence,
                at,
                fields,
            }];
        }
        group_list
            .into_iter()
            .map(|group| Frame {
                group,
                sequence,
                at,
                fields: read_group(group, &scan, &cpu, at),
            })
            .collect()
    })
    .await
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests;
