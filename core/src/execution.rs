//! Translate a complete Qt batch into one shared execution transaction.
//! No executable path, caller-supplied device path or authorization flag
//! crosses this boundary. Live and fixture feeds have no executor.
use super::*;
use fa617nt_execution::{Fault, Outcome, Request};
use fa617nt_telemetry::GpuMode;

#[repr(C)]
struct SettingView {
    key: *const c_char,
    value: *const c_char,
}

#[repr(C)]
struct OperationView {
    kind: i32,
    from: i32,
    to: i32,
    items: *const SettingView,
    count: usize,
    scenario: *const c_char,
}

#[repr(C)]
struct ExecutionVisitor {
    context: *mut c_void,
    result: extern "C" fn(*mut c_void, TextView, i32, TextView, bool),
    setting: extern "C" fn(*mut c_void, TextView, f64, TextView),
}

// The Qt owner supplies count valid entries and keeps the UTF-8 buffers
// alive until the synchronous operation completes.
unsafe fn decode(input: &OperationView) -> Option<Request> {
    let mode = |n: i32| GpuMode::ALL.get(n as usize).copied();
    match input.kind {
        0..=2 if !input.items.is_null() && input.count > 0 => {
            let items = unsafe { std::slice::from_raw_parts(input.items, input.count) };
            let mut settings = Vec::new();
            for item in items {
                let key = unsafe { CStr::from_ptr(item.key) }.to_str().ok()?;
                let value = unsafe { CStr::from_ptr(item.value) }.to_str().ok()?;
                settings.push((key.to_owned(), value.to_owned()));
            }
            Some(match input.kind {
                0 => Request::Apply(settings),
                1 => Request::Profile(settings),
                _ => Request::Retry(settings),
            })
        }
        3 => Some(Request::PowerMode(
            ["power-saver", "balanced", "performance"]
                .get(input.to as usize)?
                .to_string(),
        )),
        4 if matches!(input.to, 0 | 1) => Some(Request::Panel(input.to != 0)),
        5 => Some(Request::GpuMode {
            from: mode(input.from)?,
            to: mode(input.to)?,
        }),
        6 => Some(Request::Restart),
        _ => None,
    }
}

#[unsafe(no_mangle)]
unsafe extern "C" fn simulate_batch(
    state: &mut FeedHandle,
    input: &OperationView,
    visitor: &ExecutionVisitor,
    pending: &mut bool,
) -> bool {
    let Some(request) = (unsafe { decode(input) }) else {
        return false;
    };
    let scenario = unsafe { CStr::from_ptr(input.scenario) }.to_bytes();
    let firmware = matches!(request, Request::GpuMode { .. } | Request::Restart);
    if let Some(lab) = state.lab.as_mut() {
        let Ok((report, restart)) = lab.submit(request, scenario) else {
            return false;
        };
        *pending = restart;
        send(report, visitor, firmware);
        state.feed.refresh_platform();
        state.feed.refresh_graphics();
        return true;
    }
    let Some(engine) = state.simulator.as_mut() else {
        return false;
    };
    // Inject faults only into the temporary view used for this transaction.
    // In particular a failed fan must still participate in batch planning.
    let mut registers = engine.overlay().clone();
    let mut mask = |key: &str, value: &str| {
        registers.insert(key.to_string(), Value::Text(value.to_string()));
    };
    let before_fault =
        (firmware && matches!(scenario, b"mismatch" | b"fail")).then(|| engine.clone());
    match scenario {
        b"sleep" => mask("rx.status", "suspended"),
        b"missing" => mask("rx.identity", ""),
        b"sensor" => mask("rx.power_label", "SoC"),
        b"limit" => mask("rx.cap_max", ""),
        b"lower" => {
            registers.insert("rx.cap_max".into(), Value::Number(100.0));
        }
        b"cpu-fan" => mask("fan.cpu.mode", ""),
        b"gpu-fan" => mask("fan.gpu.mode", ""),
        b"changed" => mask("asus.gpu_mode", "Integrated"),
        b"mismatch" if firmware => engine.inject(Fault::Mismatch),
        b"fail" if firmware => engine.inject(Fault::Fail),
        _ => {}
    }
    let snapshot = state.feed.snapshot().with_simulated(&registers);
    let report = engine.execute(request, &snapshot, state.demand);
    // A rejected preview must not arm an injected fault for another batch.
    if let Some(before) = before_fault
        && report.items.iter().any(|i| i.outcome == Outcome::Skipped)
    {
        *engine = before;
    }
    *pending = engine.pending().is_some();
    send(report, visitor, firmware);
    for (key, value) in engine.overlay() {
        let (number, text) = match value {
            Value::Number(n) => (*n, ""),
            Value::Text(s) => (f64::NAN, s.as_str()),
        };
        (visitor.setting)(visitor.context, key.as_str().into(), number, text.into());
    }
    true
}

fn send(report: fa617nt_execution::Report, visitor: &ExecutionVisitor, firmware: bool) {
    for item in report.items {
        let code = match item.outcome {
            Outcome::Applied => 0,
            Outcome::Skipped => 1,
            Outcome::Failed => 2,
            Outcome::Mismatch => 3,
            Outcome::Unverified => 4,
            Outcome::Pending => 5,
        };
        (visitor.result)(
            visitor.context,
            item.key.as_str().into(),
            code,
            item.reason.as_str().into(),
            !firmware && item.retryable,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fa617nt_execution::Engine;
    use std::{fs, path::PathBuf, thread};

    struct Tree(PathBuf);
    impl Drop for Tree {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    extern "C" fn ignore_result(_: *mut c_void, _: TextView, _: i32, _: TextView, _: bool) {}
    extern "C" fn ignore_setting(_: *mut c_void, _: TextView, _: f64, _: TextView) {}

    #[test]
    fn explicit_and_saved_recovery_retain_distinct_authorization_origins() {
        let row = SettingView {
            key: c"CPU · SMT".as_ptr(),
            value: c"Off".as_ptr(),
        };
        let mut input = OperationView {
            kind: 0,
            from: -1,
            to: -1,
            items: &row,
            count: 1,
            scenario: c"".as_ptr(),
        };
        let cli =
            |verb: &str| fa617nt_hardware::parse_args(&[verb.into(), "smt=Off".into()]).unwrap();
        assert_eq!(unsafe { decode(&input) }.unwrap(), cli("apply"));
        input.kind = 1;
        assert_eq!(unsafe { decode(&input) }.unwrap(), cli("profile"));
        input.kind = 2;
        assert!(matches!(unsafe { decode(&input) }, Some(Request::Retry(_))));
        // The linked H009 client refuses the request before bus discovery.
        const _: () = assert!(!fa617nt_hardware::PHYSICAL_ENABLED);
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let error = rt
            .block_on(fa617nt_hardware::Client::submit(cli("apply")))
            .unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn fixture_cannot_execute_but_its_snapshot_can_drive_isolated_engine_tests() {
        let root = std::env::temp_dir().join(format!("qh09-test-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let tree = Tree(root);
        let put = |relative: &str, contents: &str| {
            let path = tree.0.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, contents).unwrap();
        };
        let card = "sys/bus/pci/devices/0000:03:00.0";
        let hwmon = format!("{card}/hwmon/hwmon72");
        let asus = "sys/devices/platform/asus-nb-wmi";
        put(&format!("{card}/power/runtime_status"), "active");
        put(&format!("{card}/power_dpm_force_performance_level"), "auto");
        for (name, value) in [
            ("name", "amdgpu"),
            ("power1_label", "PPT"),
            ("power1_average", "38000000"),
            ("power1_cap", "105000000"),
            ("power1_cap_min", "93000000"),
            ("power1_cap_max", "115000000"),
        ] {
            put(&format!("{hwmon}/{name}"), value);
        }
        put(&format!("{asus}/dgpu_disable"), "0");
        put(&format!("{asus}/gpu_mux_mode"), "1");
        put(&format!("{asus}/panel_od"), "0");
        put(
            "ryzenadj.txt",
            "| PPT LIMIT FAST | 174 |\n| PPT VALUE FAST | 17.5 |\n",
        );
        let mut handle = open(Mode::Fixture(tree.0.clone())).unwrap();
        feed_demand(&mut handle, 1, 2, 5);
        let input = OperationView {
            kind: 4,
            from: -1,
            to: 1,
            items: ptr::null(),
            count: 0,
            scenario: c"".as_ptr(),
        };
        let sink = ExecutionVisitor {
            context: ptr::null_mut(),
            result: ignore_result,
            setting: ignore_setting,
        };
        assert!(handle.simulator.is_none());
        assert!(!unsafe { simulate_batch(&mut handle, &input, &sink, &mut false) });
        let until = Instant::now() + Duration::from_secs(5);
        let sample = loop {
            let sample = handle.feed.snapshot();
            if sample.sample_number() > 0 && sample.apu_age(Instant::now(), handle.demand).is_some()
            {
                break sample;
            }
            assert!(Instant::now() < until, "missing fixture reading");
            thread::sleep(Duration::from_millis(10));
        };
        // Only this test can hand a fixture snapshot to a detached, in-memory
        // engine. No device file or process handle is passed to the engine.
        let mut engine = Engine::default();
        let d = handle.demand;
        let cap = "RX 7700S (0000:03:00.0) · Power cap (W)";
        let fast = "RyzenAdj · PPT fast (W)";
        let settings = Request::Profile(vec![
            (cap.into(), "116".into()),
            (fast.into(), "42.125".into()),
        ]);
        let report = engine.execute(settings, &sample, d);
        assert_eq!(
            report.items.iter().find(|i| i.key == cap).unwrap().outcome,
            Outcome::Skipped
        );
        assert_eq!(engine.overlay()["apu.fast.limit"], Value::Number(42.125));
        let current = [(cap.to_owned(), "110".to_owned())].into();
        let retry = report.retry(Some(&current)).unwrap();
        assert_eq!(retry, Request::Retry(vec![(cap.into(), "110".into())]));
        engine.inject(Fault::Fail);
        let failed = engine.execute(retry, &sample, d);
        assert_eq!(failed.items[0].outcome, Outcome::Failed);
        let recovered = engine.execute(failed.retry(Some(&current)).unwrap(), &sample, d);
        assert_eq!(recovered.items[0].outcome, Outcome::Applied);
        assert_eq!(engine.overlay()["rx.cap"], Value::Number(110.));
        engine.inject(Fault::Mismatch);
        let mismatch = engine.execute(Request::Panel(true), &sample, d);
        assert_eq!(mismatch.items[0].outcome, Outcome::Mismatch);
        assert_eq!(
            engine.execute(Request::Panel(true), &sample, d).items[0].outcome,
            Outcome::Applied
        );
        assert_eq!(
            fs::read_to_string(tree.0.join(format!("{hwmon}/power1_cap"))).unwrap(),
            "105000000"
        );
        assert_eq!(
            fs::read_to_string(tree.0.join(format!("{asus}/panel_od"))).unwrap(),
            "0"
        );
        assert_eq!(
            fs::read_to_string(tree.0.join("ryzenadj.txt")).unwrap(),
            "| PPT LIMIT FAST | 174 |\n| PPT VALUE FAST | 17.5 |\n"
        );
    }
}
