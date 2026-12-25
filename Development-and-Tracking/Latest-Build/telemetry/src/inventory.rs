//! Settings inventory and non-activating system bus probes.
use super::{Batch, Mode, Scan};
use std::{env, path::PathBuf, time::Duration};

const DMI: &str = "/sys/class/dmi/id";
const SUPPLY: &str = "/sys/class/power_supply";
const HWMON: &str = "/sys/class/hwmon";

pub(super) fn collect(scan: &Scan, out: &mut Batch) {
    for (key, label, file) in [
        ("machine", "Machine", "product_name"),
        ("board", "Board", "board_name"),
        ("bios", "BIOS", "bios_version"),
    ] {
        let path = format!("{DMI}/{file}");
        out.text(&format!("system.{key}"), label, &path, scan.read(&path));
    }
    let kernel = "/proc/sys/kernel/osrelease";
    out.text("system.kernel", "Kernel", kernel, scan.read(kernel));
    let mut battery = false;
    for name in scan.list(SUPPLY).unwrap_or_default() {
        let root = format!("{SUPPLY}/{name}");
        let Ok(kind) = scan.read(&format!("{root}/type")) else {
            continue;
        };
        if kind == "Battery" {
            battery = true;
            out.text(
                &format!("system.battery.{name}"),
                "Battery",
                &root,
                Ok(name.clone()),
            );
            for (file, label) in [
                ("capacity", "Charge"),
                ("charge_control_end_threshold", "Charge limit"),
            ] {
                let path = format!("{root}/{file}");
                out.number(
                    &format!("system.battery.{name}.{file}"),
                    &format!("{name} · {label}"),
                    &path,
                    "%",
                    scan.number(&path).and_then(|n| {
                        if (0.0..=100.0).contains(&n) {
                            Ok(n)
                        } else {
                            Err("Invalid charge percentage".into())
                        }
                    }),
                );
            }
            let status = format!("{root}/status");
            out.text(
                &format!("system.battery.{name}.status"),
                &format!("{name} · Status"),
                &status,
                scan.read(&status),
            );
        } else {
            let path = format!("{root}/online");
            out.text(
                &format!("system.power.{name}"),
                &format!("{name} · {kind}"),
                &path,
                scan.read(&path).and_then(|v| match v.as_str() {
                    "1" => Ok("Online".into()),
                    "0" => Ok("Offline".into()),
                    _ => Err("Unknown power state".into()),
                }),
            );
        }
    }
    if !battery {
        out.text(
            "system.battery",
            "Battery",
            SUPPLY,
            Err("No battery identified".into()),
        );
    }

    let names = scan.list(HWMON).and_then(|entries| {
        let names: Vec<_> = entries
            .into_iter()
            .filter_map(|dir| {
                scan.read(&format!("{HWMON}/{dir}/name"))
                    .ok()
                    .map(|name| format!("{dir} · {name}"))
            })
            .collect();
        if names.is_empty() {
            Err("No readable sensors".into())
        } else {
            Ok(names.join("\n"))
        }
    });
    out.text("system.sensors", "Sensor sources", HWMON, names);

    let home = env::var_os("HOME").map(PathBuf::from);
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.as_ref().map(|h| h.join(".config")));
    out.text(
        "system.config",
        "Configuration path",
        "XDG_CONFIG_HOME",
        config
            .map(|root| root.join("omaasus/fa617nt-v1.tsv").display().to_string())
            .ok_or("Home directory unavailable".into()),
    );
    let mut files = vec![
        ("helper", "Helper binary", "/usr/bin/oma-helper".to_owned()),
        (
            "policy",
            "Helper policy",
            "/usr/share/polkit-1/actions/com.omaasus.helper.policy".to_owned(),
        ),
        (
            "bus",
            "Bus policy",
            "/usr/share/dbus-1/system.d/com.omaasus.Helper1.conf".to_owned(),
        ),
        (
            "unit",
            "Helper unit",
            "/usr/lib/systemd/system/oma-helper.service".to_owned(),
        ),
        (
            "activation",
            "Activation file",
            "/usr/share/dbus-1/system-services/com.omaasus.Helper1.service".to_owned(),
        ),
        (
            "guide",
            "Installation guide",
            "/usr/share/doc/omaasus/INSTALL.md".to_owned(),
        ),
    ];
    if let Some(home) = home {
        for (id, label, path) in [
            ("local", "Local helper", "root/usr/bin/oma-helper"),
            ("manual", "Local guide", "INSTALL.md"),
        ] {
            files.push((
                id,
                label,
                home.join(".local/share/omaasus")
                    .join(path)
                    .display()
                    .to_string(),
            ));
        }
    }
    for (key, label, path) in files {
        out.text(
            &format!("system.files.{key}"),
            label,
            &path,
            scan.file_status(&path),
        );
    }
}

type Status = Result<String, String>;

async fn owner(bus: &zbus::Connection, name: &str) -> Status {
    let reply = bus
        .call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &(name,),
        )
        .await
        .map_err(|e| e.to_string())?;
    let running: bool = reply.body().deserialize().map_err(|e| e.to_string())?;
    Ok(if running { "Running" } else { "Offline" }.into())
}

pub(super) async fn services(mode: &Mode, scan: &Scan) -> Batch {
    let helper = "com.omaasus.Helper1";
    let ppd = "net.hadess.PowerProfiles";
    let (h, p) = if *mode != Mode::Live {
        (scan.read("/services/helper"), scan.read("/services/ppd"))
    } else {
        let result = tokio::time::timeout(Duration::from_secs(2), async {
            let bus = zbus::Connection::system()
                .await
                .map_err(|err| err.to_string())?;
            let h = owner(&bus, helper).await;
            let mut p = owner(&bus, ppd).await;
            if p.as_deref() == Ok("Offline") {
                p = owner(&bus, "org.freedesktop.UPower.PowerProfiles").await;
            }
            Ok::<_, String>((h, p))
        })
        .await
        .unwrap_or_else(|_| Err("System bus timed out".into()));
        result.unwrap_or_else(|err| (Err(err.clone()), Err(err)))
    };
    let mut fields = Batch::default();
    fields.text("system.helper", "Helper bus name", helper, h);
    fields.text("system.ppd", "power-profiles-daemon", ppd, p);
    fields
}
