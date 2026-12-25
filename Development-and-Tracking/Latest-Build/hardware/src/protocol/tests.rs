use super::*;
fn parse(args: &[&str]) -> Result<Request> {
    parse_args(&args.iter().map(|s| s.to_string()).collect::<Vec<_>>())
}
#[test]
fn cli_and_wire_reject_raw_commands_and_malformed_requests() {
    for args in [
        &["gpu-mode", "Integrated", "Ultimate"][..],
        &["gpu-mode", "Unknown", "Ultimate", "--confirm"],
        &["apply", "smt=forceoff"],
        &["profile", "boost=On\nsmt=Off"],
        &["apply", "=empty"],
        &["panel", "2"],
        &["os-mode", "automatic"],
        &["verify-restart", "anything"],
        &["write", "/sys/test"],
    ] {
        assert!(parse(args).is_err(), "{args:?}");
    }
    let mut mock = Mock::default();
    for field in [
        "GPU Mode=Ultimate",
        "/sys/kernel/ryzen_smu_drv/smn=1",
        "SAG=0",
        "OS power mode=performance",
        "CPU · SMT.extra=Off",
        "CPU · Frequency floor (MHz)=1e6",
        "Keyboard · Effect=0 0 0 0 0 0",
    ] {
        let r = mock.execute(parse(&["profile", field]).unwrap());
        assert_eq!(r.items[0].outcome, Outcome::Skipped);
    }
    assert!(mock.writes.is_empty());
    assert!(decode("verify-restart", vec![("path".into(), "test".into())]).is_err());
    assert!(decode("sag", vec![]).is_err());
    assert!(decode("profile", vec![("foo".into(), "v".into()); 65]).is_err());
    assert!(encode(Request::PowerMode("balanced".into())).is_err());
}

#[test]
fn permissions_are_derived_from_request_fields_and_origin() {
    for (args, expected) in [
        (&["apply", "smt=On"][..], vec![EXPLICIT_SMT]),
        (&["profile", "smt=Off"], vec![ADVANCED]),
        (
            &["apply", "rx-cap=100", "governor=powersave"],
            vec![CONTROL],
        ),
        (
            &["apply", "boost=On", "smt=Off"],
            vec![CONTROL, EXPLICIT_SMT],
        ),
        (
            &["profile", "rx-cap=115", "smt=On"],
            vec![CONTROL, ADVANCED],
        ),
        (
            &["gpu-mode", "Ultimate", "Integrated", "--confirm"],
            vec![ADVANCED],
        ),
        (&["verify-restart"], vec![ADVANCED]),
        (&["panel", "on"], vec![CONTROL]),
    ] {
        let request = parse(args).unwrap();
        assert_eq!(actions(&request), expected.into_iter().collect());
        let (op, fields) = encode(request.clone()).unwrap();
        assert_eq!(decode(op, fields).unwrap(), request);
    }
    let retry = Request::Retry(vec![(SMT.into(), "On".into())]);
    assert_eq!(actions(&retry), BTreeSet::from([ADVANCED]));
    let profile = parse(&["profile", "smt=Off", "boost=Off"]).unwrap();
    let (allowed, denied) = permitted(profile, &BTreeSet::from([ADVANCED]));
    assert_eq!(denied[0].key, SMT);
    assert_eq!(allowed.unwrap(), parse(&["profile", "boost=Off"]).unwrap());
    assert!(permitted(retry, &BTreeSet::from([ADVANCED])).0.is_none());
}
#[tokio::test(flavor = "current_thread")]
async fn sealed_build_rejects_every_physical_entry_before_opening_the_bus() {
    for r in [
        Request::Panel(true),
        Request::PowerMode("balanced".into()),
        Request::Restart,
        parse(&["apply", "smt=On"]).unwrap(),
    ] {
        assert_eq!(
            Client::submit(r.clone()).await.unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
        assert_eq!(
            io_linux::submit(r).unwrap_err().kind(),
            ErrorKind::PermissionDenied
        );
    }
    assert_eq!(
        serve().await.unwrap_err().kind(),
        ErrorKind::PermissionDenied
    );
}

type Subject = (String, HashMap<String, zbus::zvariant::OwnedValue>);
struct TestAuthority(String);
#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl TestAuthority {
    fn check_authorization(
        &self,
        subject: Subject,
        action: String,
        details: HashMap<String, String>,
        flags: u32,
        cancellation: String,
    ) -> ((bool, bool, HashMap<String, String>),) {
        let ok = subject.0 == "system-bus-name"
            && subject.1.len() == 1
            && subject.1.get("name").and_then(|s| <&str>::try_from(s).ok())
                == Some(self.0.as_str())
            && details.is_empty()
            && cancellation.is_empty()
            && flags == u32::from(action == ADVANCED)
            && matches!(action.as_str(), CONTROL | EXPLICIT_SMT);
        ((ok, false, HashMap::new()),)
    }
}
struct ManualMode(Arc<std::sync::Mutex<Vec<String>>>);
#[zbus::interface(name = "net.hadess.PowerProfiles")]
impl ManualMode {
    #[zbus(property)]
    fn set_active_profile(&mut self, value: String) -> fdo::Result<()> {
        self.0.lock().unwrap().push(value);
        Ok(())
    }
}
/// Use only a new, private guest session. Never connect to the system bus.
#[tokio::test(flavor = "current_thread")]
#[ignore = "requires an isolated dbus-run-session with simulated authority"]
async fn private_session_mock_helper() {
    assert_eq!(std::env::var("FA617NT_PRIVATE_TEST").as_deref(), Ok("1"));
    let bus = Connection::session().await.unwrap();
    let sender = bus.unique_name().unwrap().as_str().to_owned();
    let _authority = zbus::connection::Builder::session()
        .unwrap()
        .serve_at(
            "/org/freedesktop/PolicyKit1/Authority",
            TestAuthority(sender),
        )
        .unwrap()
        .name("org.freedesktop.PolicyKit1")
        .unwrap()
        .build()
        .await
        .unwrap();
    let service = Service {
        lane: Arc::default(),
        run: |r| Ok(Mock::default().execute(r)),
    };
    let _helper = zbus::connection::Builder::session()
        .unwrap()
        .serve_at(PATH, service)
        .unwrap()
        .name(NAME)
        .unwrap()
        .build()
        .await
        .unwrap();
    let sent = Arc::new(std::sync::Mutex::new(Vec::new()));
    let _manual_mode = zbus::connection::Builder::session()
        .unwrap()
        .serve_at("/net/hadess/PowerProfiles", ManualMode(sent.clone()))
        .unwrap()
        .name("net.hadess.PowerProfiles")
        .unwrap()
        .build()
        .await
        .unwrap();
    let os = Client::on_bus(&bus, Request::PowerMode("balanced".into()))
        .await
        .unwrap();
    assert_eq!(os.items[0].outcome, Outcome::Unverified);
    assert!(os.items[0].value.is_empty() && !os.items[0].retryable);
    assert!(
        Client::on_bus(&bus, Request::PowerMode("invalid".into()))
            .await
            .is_err()
    );
    assert_eq!(*sent.lock().unwrap(), ["balanced"]);
    let manual = Client::on_bus(&bus, parse(&["apply", "smt=Off", "rx-cap=104"]).unwrap())
        .await
        .unwrap();
    assert_eq!(manual.items.len(), 2);
    assert!(
        manual.items.iter().all(|i| i.outcome == Outcome::Applied),
        "{manual:?}"
    );
    let profile = Client::on_bus(&bus, parse(&["profile", "smt=Off", "rx-cap=104"]).unwrap())
        .await
        .unwrap();
    assert_eq!(profile.summary(), "1 applied · 1 failed");
    assert_eq!(profile.items[1].key, SMT);
    assert!(Client::on_bus(&bus, Request::Restart).await.is_err());
    let stranger = Connection::session().await.unwrap();
    assert!(
        Client::on_bus(&stranger, Request::Panel(true))
            .await
            .is_err()
    );
    drop(_authority);
    assert!(Client::on_bus(&bus, Request::Panel(true)).await.is_err());
}

#[tokio::test(flavor = "current_thread")]
async fn empty_settings_do_nothing_and_do_not_require_access() {
    let req = parse(&["apply", "rx-cap=", "rx-mode=low", "smt="]).unwrap();
    assert_eq!(req, parse(&["apply", "rx-mode=low"]).unwrap());
    let mut mock = Mock::default();
    mock.execute(req);
    assert_eq!(mock.writes.len(), 1);
    assert!(
        mock.writes[0]
            .0
            .ends_with("/power_dpm_force_performance_level")
    );
    let empty = Client::submit(Request::Profile(vec![])).await.unwrap();
    assert!(empty.report.items.is_empty());
}
#[test]
fn wire_preserves_selective_recovery_scope_without_replaying_firmware() {
    let smt = vec![(SMT.to_string(), "Off".to_string())];
    let current = smt.clone().into_iter().collect();
    for original in [
        Request::Apply(smt.clone()),
        Request::Profile(smt.clone()),
        Request::Panel(true),
        Request::GpuMode {
            from: GpuMode::Hybrid,
            to: GpuMode::Ultimate,
        },
    ] {
        let mut m = Mock::default();
        m.fail_next(match original {
            Request::Panel(_) => "/sys/devices/platform/asus-nb-wmi/panel_od",
            Request::GpuMode { .. } => "/sys/devices/platform/asus-nb-wmi/gpu_mux_mode",
            _ => "/sys/devices/system/cpu/smt/control",
        });
        let report = unpack(pack(m.execute(original.clone()))).unwrap();
        let reply = Response {
            report,
            origin: Origin::of(&original),
        };
        let r = reply.retry(&current);
        match original {
            Request::GpuMode { .. } => assert!(r.is_none()),
            Request::Profile(_) => {
                assert_eq!(r, Some(Request::Retry(smt.clone())));
                assert!(reply.retry(&Default::default()).is_none());
            }
            _ => assert_eq!(r.as_ref(), Some(&original)),
        }
        if let Some(next) = r {
            assert_eq!(actions(&next), actions(&original));
        }
    }
}
