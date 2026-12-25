use super::*;
use fa617nt_execution::{Outcome::*, RYZEN};
use fa617nt_telemetry::GpuMode::*;

fn apply(fields: &[(&str, &str)]) -> Request {
    Request::Apply(
        fields
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
    )
}

#[test]
fn all_ryzen_writes_reach_the_correct_native_command_and_compare_limit_fields() {
    let mut mock = Mock::default();
    let values = [
        "40.125", "55", "43", "21.003", "42.125", "12", "6", "80", "48", "50", "45.678", "11.001",
        "86", "13", "7",
    ];
    let mut inputs: Vec<_> = RYZEN
        .into_iter()
        .zip(values)
        .map(|((name, _), v)| (format!("RyzenAdj · {name}"), v.into()))
        .collect();
    // Ask for the behavior last and verify it runs first.
    inputs.push((
        "RyzenAdj · Performance mode".into(),
        "Max performance".into(),
    ));
    let report = mock.execute(Request::Profile(inputs));
    let commands: Vec<_> = mock
        .writes
        .iter()
        .map(|(path, value)| {
            assert_eq!(path, TOOL);
            value.as_str()
        })
        .collect();
    assert_eq!(
        commands,
        [
            "--max-performance",
            "--stapm-limit=40125",
            "--fast-limit=55000",
            "--slow-limit=43000",
            "--apu-slow-limit=21003",
            "--skin-temp-limit=42125",
            "--stapm-time=12",
            "--slow-time=6",
            "--tctl-temp=80",
            "--apu-skin-temp=48",
            "--dgpu-skin-temp=50",
            "--vrm-current=45678",
            "--vrmsoc-current=11001",
            "--vrmmax-current=86000",
            "--vrmsocmax-current=13000",
            "--prochot-deassertion-ramp=7"
        ]
    );
    assert_eq!(report.items.len(), 16);
    for item in &report.items {
        let expected = match item.key.as_str() {
            "RyzenAdj · Performance mode" | "RyzenAdj · PROCHOT recovery (raw)" => Unverified,
            "RyzenAdj · STAPM time (s)" => Mismatch,
            _ => Applied,
        };
        assert_eq!(item.outcome, expected, "{item:?}");
    }
    // STT held STAPM time at 1 s. Retry uses the latest saved value and
    // does not replay the behavior or write-only PROCHOT command.
    let saved = BTreeMap::from([("RyzenAdj · STAPM time (s)".into(), "1".into())]);
    let retry = report.retry(Some(&saved)).unwrap();
    assert_eq!(mock.execute(retry).items[0].outcome, Applied);
    assert_eq!(mock.writes.len(), 17);
    assert_eq!(mock.writes[16].1, "--stapm-time=1");
    assert!(mock.files[REPORT].contains("| STAPM VALUE | 18.253 |"));
    assert_eq!(mock.pmf().unwrap(), 42.125);
}

#[test]
fn attempted_ryzen_changes_fail_or_mismatch_without_replaying_successes() {
    let mut mock = Mock::default();
    let fast = "RyzenAdj · PPT fast (W)";
    let slow = "RyzenAdj · PPT slow (W)";
    mock.fail_next(TOOL);
    let report = mock.execute(apply(&[(slow, "30"), (fast, "40")]));
    assert_eq!(report.items[0].outcome, Failed);
    assert_eq!(report.items[1].outcome, Applied);
    mock.ignore_next(TOOL);
    let ignored = mock.execute(report.retry(None).unwrap());
    assert_eq!(ignored.items[0].outcome, Mismatch);
    let applied = mock.execute(ignored.retry(None).unwrap());
    assert_eq!(applied.items[0].outcome, Applied);
    assert_eq!(
        mock.writes
            .iter()
            .filter(|(_, v)| v == "--slow-limit=30000")
            .count(),
        1
    );
    assert_eq!(ryzen::read(&mut mock, "apu.fast.limit").unwrap(), 40.);
}

#[test]
fn malformed_or_missing_inputs_never_turn_into_command_arguments() {
    let mut mock = Mock::default();
    for value in [
        "",
        " NaN",
        "-1",
        "43.0001",
        "42 --max-performance",
        "4294967.295",
        "1e4",
    ] {
        let result = mock.execute(apply(&[("RyzenAdj · PPT fast (W)", value)]));
        assert!(result.items.iter().all(|i| i.outcome == Skipped));
    }
    mock.files
        .insert(REPORT.into(), "| PPT VALUE FAST | 18.5 |".into());
    let result = mock.execute(apply(&[
        ("RyzenAdj · PPT fast (W)", "42"),
        ("CPU · Core boost", "Off"),
    ]));
    assert_eq!(result.items[0].outcome, Applied);
    assert_eq!(result.items[1].outcome, Skipped);
    assert!(
        mock.writes
            .iter()
            .all(|(path, _)| path.ends_with("/cpufreq/boost"))
    );
}

#[test]
fn staged_restart_keeps_temporary_lighting_local_and_requires_explicit_recovery() {
    let mut mock = Mock::default();
    let effect = format!("{KEYBOARD}/kbd_rgb_mode");
    let original = mock.files[&effect].clone();
    let report = mock.execute(apply(&[
        ("Keyboard · Effect", "Strobing"),
        ("Keyboard · Speed", "Slow"),
    ]));
    assert!(report.items.iter().all(|i| i.outcome == Applied));
    assert_eq!(mock.files[&effect], "0 10 0 0 0 0");
    let mux = format!("{ASUS}/gpu_mux_mode");
    let report = mock.execute(Request::GpuMode {
        from: Hybrid,
        to: Ultimate,
    });
    assert_eq!(report.items[0].outcome, Pending);
    assert!(report.retry(None).is_none());
    assert_eq!(mock.files[&mux], "1");
    assert_eq!(mock.execute(Request::Restart).items[0].outcome, Pending);
    mock.reboot();
    assert_eq!(mock.files[&effect], original);
    assert_eq!(mock.files[&mux], "0");
    assert_eq!(mock.execute(Request::Restart).items[0].outcome, Applied);
    assert_eq!(mock.execute(Request::Restart).items[0].outcome, Skipped);
}
