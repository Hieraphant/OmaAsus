//! Borrow one complete framework snapshot on Qt's thread. No parsing, hardware
//! access, scheduling, data merging or history accumulation lives in this ABI.
mod execution;
mod mock;
use fa617nt_telemetry::{Demand, Feed, Mode, Page, Store, Value};
use std::{
    ffi::{CStr, c_char, c_void},
    path::Path,
    ptr,
    sync::Arc,
    time::{Duration, Instant},
};

#[repr(C)]
struct TextView {
    data: *const u8,
    size: usize,
}

impl From<&str> for TextView {
    fn from(s: &str) -> Self {
        Self {
            data: s.as_ptr(),
            size: s.len(),
        }
    }
}

#[repr(C)]
struct FieldView {
    key: TextView,
    label: TextView,
    unit: TextView,
    source: TextView,
    text: TextView,
    error: TextView,
    number: f64,
    peak: f64,
    age_ms: i64,
    last_good_ms: i64,
    stale: bool,
    sleeping: bool,
}

#[repr(C)]
struct PointView {
    ms: i64,
    value: f64,
}

#[repr(C)]
struct Visitor {
    context: *mut c_void,
    field: extern "C" fn(*mut c_void, &FieldView),
    section: extern "C" fn(*mut c_void, i32, bool, TextView, *const TextView, usize),
    trace: extern "C" fn(*mut c_void, TextView, *const PointView, usize),
}

#[repr(C)]
struct SnapshotInfo {
    revision: u64,
    native_sample: u64,
    now_ms: i64,
    apu_age_ms: i64,
    native_age_us: i64,
    apu_stale: bool,
    routes_changed: bool,
}

struct FeedHandle {
    feed: Feed,
    simulator: Option<fa617nt_execution::Engine>,
    demand: Demand,
    start: Instant,
    previous: Option<Arc<Store>>,
    last_visit: Option<Instant>,
    revision: u64,
    // Dropped after the demand channel. One runtime per application, never per window.
    _runtime: tokio::runtime::Runtime,
    // Drop the private fixture only after all reader tasks have exited.
    lab: Option<mock::Lab>,
}

fn demand(main: i32, quick: i32, hz: i32) -> Demand {
    let page = |index: i32| Page::ALL.get(index as usize).copied();
    Demand {
        main: page(main),
        quick: page(quick),
        hz: if (1..=5).contains(&hz) { hz as u8 } else { 2 },
    }
}

fn open(mode: Mode) -> Option<FeedHandle> {
    let start = Instant::now();
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .ok()?;
    let simulator = (mode == Mode::Simulation).then(Default::default);
    let mut feed = Feed::new(mode);
    let demand = demand(-1, -1, 2);
    runtime.spawn(feed.start(demand)?);
    Some(FeedHandle {
        feed,
        simulator,
        demand,
        start,
        previous: None,
        last_visit: None,
        revision: 0,
        _runtime: runtime,
        lab: None,
    })
}

// Qt supplies a null pointer or a NUL-terminated local path. An invalid fixture
// must fail closed. It must never select the live or simulated backend.
#[unsafe(no_mangle)]
unsafe extern "C" fn feed_open(live: bool, fixture: *const c_char) -> *mut FeedHandle {
    let mode = if fixture.is_null() {
        if live { Mode::Live } else { Mode::Simulation }
    } else {
        use std::os::unix::ffi::OsStrExt;
        let raw = unsafe { CStr::from_ptr(fixture) }.to_bytes();
        let Ok(root) = Path::new(std::ffi::OsStr::from_bytes(raw)).canonicalize() else {
            return ptr::null_mut();
        };
        if live || raw.is_empty() || !root.is_dir() || root.parent().is_none() {
            return ptr::null_mut();
        }
        Mode::Fixture(root)
    };
    open(mode).map_or(ptr::null_mut(), |state| Box::into_raw(Box::new(state)))
}

// The unique owner calls this once, after the last visit.
#[unsafe(no_mangle)]
unsafe extern "C" fn feed_close(state: *mut FeedHandle) {
    if !state.is_null() {
        drop(unsafe { Box::from_raw(state) });
    }
}

#[unsafe(no_mangle)]
extern "C" fn feed_demand(state: &mut FeedHandle, main: i32, quick: i32, hz: i32) {
    let next = demand(main, quick, hz);
    if state.demand != next {
        state.demand = next;
        state.feed.update(next);
        state.last_visit = None;
    }
}

// A manual refresh only marks existing source groups due on the next
// native scan. Both windows can request it without initiating extra polling.
#[unsafe(no_mangle)]
extern "C" fn feed_refresh(state: &FeedHandle, page: i32) {
    match Page::ALL.get(page as usize) {
        Some(Page::Asus) => state.feed.refresh_platform(),
        Some(Page::Graphics) => state.feed.refresh_graphics(),
        Some(Page::Settings) => state.feed.refresh_inventory(),
        _ => {}
    }
}

fn ms(interval: Duration) -> i64 {
    interval.as_millis() as i64
}

#[unsafe(no_mangle)]
extern "C" fn feed_visit(
    state: &mut FeedHandle,
    visitor: &Visitor,
    info: &mut SnapshotInfo,
) -> bool {
    let snapshot = state.feed.snapshot();
    let now = Instant::now();
    // Two groups can have the same acquisition time or native sequence.
    // The published immutable store, not either timestamp, identifies a change.
    let changed = state
        .previous
        .as_ref()
        .is_none_or(|old| !Arc::ptr_eq(old, &snapshot));
    if !changed
        && state
            .last_visit
            .is_some_and(|last| now.duration_since(last) < Duration::from_millis(500))
    {
        return false;
    }
    state.last_visit = Some(now);
    if changed {
        state.revision += 1;
    }
    let age = snapshot.apu_age(now, state.demand);
    // Sections depend on field IDs only. Avoid rebuilding and sorting
    // every route while the published hardware inventory is unchanged.
    let routes_changed = changed
        && state
            .previous
            .as_ref()
            .is_none_or(|old| !old.keys().eq(snapshot.keys()));
    *info = SnapshotInfo {
        revision: state.revision,
        native_sample: snapshot.sample_number(),
        now_ms: ms(now.duration_since(state.start)),
        apu_age_ms: age.map_or(-1, |(d, _)| ms(d)),
        native_age_us: snapshot
            .trace("cpu.tctl")
            .and_then(|points| points.back())
            .map_or(-1, |p| {
                now.saturating_duration_since(p.at).as_micros() as i64
            }),
        routes_changed,
        apu_stale: age.is_some_and(|(_, stale)| stale),
    };
    let context = visitor.context;
    for key in snapshot.keys() {
        let Some(reading) = snapshot.reading(key, now, state.demand) else {
            continue;
        };
        let field = reading.field;
        let (number, text, error) = match &field.value {
            Ok(Value::Number(n)) => (*n, "", ""),
            Ok(Value::Text(s)) => (f64::NAN, s.as_str(), ""),
            Err(e) => (f64::NAN, "", e.as_str()),
        };
        (visitor.field)(
            context,
            &FieldView {
                key: key.into(),
                label: field.label.as_str().into(),
                unit: field.unit.as_str().into(),
                source: field.source.as_str().into(),
                text: text.into(),
                error: error.into(),
                number,
                peak: snapshot.peak(key).unwrap_or(f64::NAN),
                age_ms: ms(reading.age),
                last_good_ms: reading.last_good_age.map_or(-1, ms),
                stale: reading.stale,
                sleeping: reading.sleeping,
            },
        );
        if changed && let Some(points) = snapshot.trace(key) {
            let points: Vec<_> = points
                .iter()
                .map(|p| PointView {
                    ms: ms(p.at.saturating_duration_since(state.start)),
                    value: p.value.unwrap_or(f64::NAN),
                })
                .collect();
            (visitor.trace)(context, key.into(), points.as_ptr(), points.len());
        }
    }
    if routes_changed {
        for (index, page) in Page::ALL.into_iter().enumerate() {
            // Quick shares every device section. Only Dashboard has extra fields.
            for &quick in if page == Page::Dashboard {
                &[false, true][..]
            } else {
                &[false][..]
            } {
                for section in snapshot.sections(page, quick) {
                    let keys: Vec<_> = section.keys.into_iter().map(TextView::from).collect();
                    (visitor.section)(
                        context,
                        index as i32,
                        quick,
                        section.name.into(),
                        keys.as_ptr(),
                        keys.len(),
                    );
                }
            }
        }
    }
    if changed {
        state.previous = Some(snapshot);
    }
    true
}

#[repr(C)]
struct ModeStep {
    target: i32,
    restart: bool,
}

// Bit 1 is dgpu_disable, bit 0 is gpu_mux_mode. Invalid combinations
// must never turn into a confirmed mode or a command.
#[unsafe(no_mangle)]
extern "C" fn gpu_pair_bits(mode: i32) -> i32 {
    fa617nt_telemetry::GpuMode::ALL
        .get(mode as usize)
        .map_or(-1, |m| {
            let (disable, mux) = m.pair();
            (2 * disable + mux) as i32
        })
}

#[unsafe(no_mangle)]
extern "C" fn gpu_pair_mode(bits: i32) -> i32 {
    use fa617nt_telemetry::GpuMode;
    GpuMode::from_pair((bits >> 1) as u64, (bits & 1) as u64)
        .and_then(|m| GpuMode::ALL.iter().position(|v| *v == m))
        .map_or(-1, |index| index as i32)
}

#[unsafe(no_mangle)]
extern "C" fn gpu_preview_step(current: i32, target: i32) -> ModeStep {
    use fa617nt_telemetry::GpuMode;
    let mode = |n: i32| GpuMode::ALL.get(n as usize).copied();
    match mode(current)
        .zip(mode(target))
        .and_then(|(a, b)| a.next_step(b))
    {
        Some(step) => ModeStep {
            target: GpuMode::ALL
                .iter()
                .position(|m| *m == step.target)
                .map_or(-1, |n| n as i32),
            restart: step.restart_required,
        },
        None => ModeStep {
            target: -1,
            restart: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn both_pages_and_the_shared_rate_are_independent() {
        for hz in 1..=5 {
            for (index, page) in Page::ALL.iter().enumerate() {
                let d = demand(index as i32, 5 - index as i32, hz);
                assert_eq!(d.main, Some(*page));
                assert_eq!(d.quick, Some(Page::ALL[5 - index]));
                assert_eq!(d.hz, hz as u8);
            }
        }
        assert_eq!(
            demand(-1, 6, 99),
            Demand {
                main: None,
                quick: None,
                hz: 2
            }
        );
    }
    #[test]
    fn firmware_preview_uses_hybrid_and_restart_boundaries() {
        for (source, target, first, restart) in [
            (0, 2, 1, false),
            (2, 0, 1, true),
            (1, 2, 2, true),
            (1, 0, 0, false),
            (0, 0, -1, false),
            (-1, 1, -1, false),
        ] {
            let step = gpu_preview_step(source, target);
            assert_eq!((step.target, step.restart), (first, restart));
        }
    }
    #[test]
    fn invalid_fixture_never_falls_back() {
        for path in [c"", c"/", c"/does-not-exist/omaasus-qt"] {
            assert!(unsafe { feed_open(false, path.as_ptr()) }.is_null());
        }
    }
}
