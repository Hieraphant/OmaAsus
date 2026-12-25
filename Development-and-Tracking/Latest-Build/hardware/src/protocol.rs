//! The helper accepts semantic FA617NT requests only. The system bus provides
//! the sender identity. No client can name a file, executable or action ID.
use super::*;
use fa617nt_execution::Item;
use fa617nt_telemetry::GpuMode;
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
};
use zbus::{Connection, fdo, message::Header, zvariant::Value as Variant};

const NAME: &str = "com.omaasus.Helper1";
const PATH: &str = "/com/omaasus/Helper1";
const CONTROL: &str = "com.omaasus.helper.control";
const EXPLICIT_SMT: &str = "com.omaasus.helper.processor-smt";
const ADVANCED: &str = "com.omaasus.helper.advanced";
const SMT: &str = "CPU · SMT";
type Rows = Vec<(String, String)>;
type Reply = Vec<(String, String, String, String, bool)>;

pub const USAGE: &str = r#"oma-cli [--mock] COMMAND
  status                             Show the build interlock
  apply KEY=VALUE ...                Explicit native edits
  profile KEY=VALUE ...              Only the supplied saved settings
  panel on|off                       Panel overdrive
  gpu-mode FROM TO --confirm         Integrated, Hybrid or Ultimate
  verify-restart                     Check an earlier MUX request
  os-mode power-saver|balanced|performance
KEY is a quoted profile field or one of governor, epp, boost, smt, floor,
ceiling, igpu-mode, rx-mode, rx-cap, cpu-fan, gpu-fan, brightness, effect,
speed, ryzen-mode or the RyzenAdj switch name without the leading dashes.
Use W, A, MHz, seconds and °C. A GPU mode request may interrupt RX workloads.
--mock uses a disposable virtual device. This build rejects physical requests."#;

fn key(name: &str) -> String {
    let known = match name {
        "governor" => "CPU · Governor",
        "epp" => "CPU · EPP",
        "boost" => "CPU · Core boost",
        "smt" => SMT,
        "floor" => "CPU · Frequency floor (MHz)",
        "ceiling" => "CPU · Frequency ceiling (MHz)",
        "igpu-mode" => "Radeon 680M (0000:78:00.0) · Performance mode",
        "rx-mode" => "RX 7700S (0000:03:00.0) · Performance mode",
        "rx-cap" => "RX 7700S (0000:03:00.0) · Power cap (W)",
        "cpu-fan" => "Cooling · CPU fan",
        "gpu-fan" => "Cooling · GPU fan",
        "brightness" => "Keyboard · Brightness",
        "effect" => "Keyboard · Effect",
        "speed" => "Keyboard · Speed",
        "ryzen-mode" => "RyzenAdj · Performance mode",
        _ => {
            for (label, source) in fa617nt_execution::RYZEN {
                if ryzen::flag(source).ok().and_then(|s| s.strip_prefix("--")) == Some(name) {
                    return format!("RyzenAdj · {label}");
                }
            }
            name
        }
    };
    known.into()
}
fn bad() -> Error {
    Error::new(ErrorKind::InvalidInput, "Invalid FA617NT request")
}
fn mode(name: &str) -> Result<GpuMode> {
    GpuMode::ALL
        .into_iter()
        .find(|m| m.label().eq_ignore_ascii_case(name))
        .ok_or_else(bad)
}
fn rows(v: &Rows) -> Result<()> {
    if v.len() > 64
        || v.iter().any(|(k, v)| {
            k.is_empty()
                || k.len() > 256
                || v.len() > 1024
                || k.chars().chain(v.chars()).any(char::is_control)
        })
    {
        return Err(bad());
    }
    Ok(())
}
/// No raw sysfs, command-line or per-core address escape hatch.
pub fn parse_args(args: &[String]) -> Result<Request> {
    let (verb, tail) = args.split_first().ok_or_else(bad)?;
    match (verb.as_str(), tail) {
        ("apply" | "profile", args) => {
            let items = args
                .iter()
                .map(|a| {
                    let (k, v) = a.split_once('=').ok_or_else(bad)?;
                    Ok((key(k), v.to_owned()))
                })
                .collect::<Result<Rows>>()?;
            decode(verb, items)
        }
        ("gpu-mode", [from, to, confirm]) if confirm == "--confirm" => Ok(Request::GpuMode {
            from: mode(from)?,
            to: mode(to)?,
        }),
        ("verify-restart", []) => Ok(Request::Restart),
        ("panel", [state]) if matches!(state.as_str(), "on" | "off") => {
            Ok(Request::Panel(state == "on"))
        }
        ("os-mode", [s]) if valid_os(s) => Ok(Request::PowerMode(s.clone())),
        _ => Err(bad()),
    }
}
fn valid_os(s: &str) -> bool {
    matches!(s, "power-saver" | "balanced" | "performance")
}
fn encode(request: Request) -> Result<(&'static str, Rows)> {
    Ok(match request {
        Request::Apply(v) => ("apply", v),
        Request::Profile(v) => ("profile", v),
        Request::Retry(v) => ("retry", v),
        Request::Panel(on) => (
            "panel",
            vec![("panel".into(), if on { "on" } else { "off" }.into())],
        ),
        Request::GpuMode { from, to } => {
            ("gpu-mode", vec![(from.label().into(), to.label().into())])
        }
        Request::Restart => ("verify-restart", vec![]),
        Request::PowerMode(_) => return Err(bad()),
    })
}
fn decode(verb: &str, mut v: Rows) -> Result<Request> {
    match (verb, v.as_slice()) {
        ("apply" | "profile" | "retry", _) => {
            rows(&v)?;
            v.retain(|(_, value)| !value.trim().is_empty());
            if v.iter()
                .any(|(k, value)| k == SMT && !matches!(value.as_str(), "On" | "Off"))
            {
                return Err(bad());
            }
            Ok(match verb {
                "apply" => Request::Apply(v),
                "profile" => Request::Profile(v),
                _ => Request::Retry(v),
            })
        }
        ("panel", [(k, s)]) if k == "panel" && matches!(s.as_str(), "on" | "off") => {
            Ok(Request::Panel(s == "on"))
        }
        ("gpu-mode", [(from, to)]) => Ok(Request::GpuMode {
            from: mode(from)?,
            to: mode(to)?,
        }),
        ("verify-restart", []) => Ok(Request::Restart),
        _ => Err(bad()),
    }
}

fn action(request: &Request, key: &str) -> &'static str {
    match request {
        Request::GpuMode { .. } | Request::Restart => ADVANCED,
        Request::Apply(_) if key == SMT => EXPLICIT_SMT,
        _ if key == SMT => ADVANCED,
        _ => CONTROL,
    }
}
fn actions(request: &Request) -> BTreeSet<&'static str> {
    match request {
        Request::Apply(v) | Request::Retry(v) | Request::Profile(v) => {
            v.iter().map(|(k, _)| action(request, k)).collect()
        }
        _ => [action(request, "")].into(),
    }
}

// Never elevate an entire saved profile because it contains a single
// native edit. Return denied rows separately and retain eligible settings.
fn permitted(mut request: Request, denied: &BTreeSet<&str>) -> (Option<Request>, Vec<Item>) {
    let mut errors = vec![];
    let smt = action(&request, SMT);
    match &mut request {
        Request::Apply(v) | Request::Retry(v) | Request::Profile(v) => {
            v.retain(|(k, val)| {
                let id = if k == SMT { smt } else { CONTROL };
                if !denied.contains(id) {
                    return true;
                }
                errors.push(Item {
                    key: k.clone(),
                    value: val.clone(),
                    outcome: Outcome::Failed,
                    reason: format!("Permission denied · {id}"),
                    retryable: false,
                });
                false
            });
            if v.is_empty() {
                return (None, errors);
            }
        }
        _ if !denied.is_empty() => return (None, errors),
        _ => {}
    }
    (Some(request), errors)
}

async fn authorize(bus: &Connection, sender: &str, id: &str) -> zbus::Result<bool> {
    let subject = (
        "system-bus-name",
        HashMap::from([("name", Variant::from(sender))]),
    );
    let check = bus
        .call_method(
            Some("org.freedesktop.PolicyKit1"),
            "/org/freedesktop/PolicyKit1/Authority",
            Some("org.freedesktop.PolicyKit1.Authority"),
            "CheckAuthorization",
            &(
                subject,
                id,
                HashMap::<&str, &str>::new(),
                u32::from(id == ADVANCED),
                "",
            ),
        )
        .await?;
    let (yes, _, _): (bool, bool, HashMap<String, String>) = check.body().deserialize()?;
    Ok(yes)
}

fn pack(report: Report) -> Reply {
    report
        .items
        .into_iter()
        .map(|r| {
            (
                r.key,
                r.value,
                format!("{:?}", r.outcome),
                r.reason,
                r.retryable,
            )
        })
        .collect()
}
fn unpack(rows: Reply) -> Result<Report> {
    let mut report = Report::default();
    for (key, value, status, reason, retryable) in rows {
        let outcome = match status.as_str() {
            "Applied" => Outcome::Applied,
            "Pending" => Outcome::Pending,
            "Failed" => Outcome::Failed,
            "Skipped" => Outcome::Skipped,
            "Mismatch" => Outcome::Mismatch,
            "Unverified" => Outcome::Unverified,
            _ => return Err(bad()),
        };
        report.items.push(Item {
            key,
            value,
            outcome,
            reason,
            retryable,
        });
    }
    Ok(report)
}

type Submit = fn(Request) -> Result<Report>;
struct Service {
    lane: Arc<tokio::sync::Mutex<()>>,
    run: Submit,
}
#[zbus::interface(name = "com.omaasus.Helper1")]
impl Service {
    #[zbus(name = "ExecuteFA617NT")]
    async fn submit(
        &self,
        verb: String,
        fields: Rows,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
    ) -> fdo::Result<Reply> {
        let sender = header
            .sender()
            .ok_or_else(|| fdo::Error::AccessDenied("No bus sender".into()))?;
        let request = decode(&verb, fields).map_err(|e| fdo::Error::InvalidArgs(e.to_string()))?;
        if actions(&request).is_empty() {
            return Ok(Vec::new());
        }
        let guard = self.lane.clone().lock_owned().await;
        let mut denied = BTreeSet::new();
        for action in actions(&request) {
            if !authorize(bus, sender.as_str(), action)
                .await
                .unwrap_or(false)
            {
                denied.insert(action);
            }
        }
        let (request, errors) = permitted(request, &denied);
        if request.is_none() && errors.is_empty() {
            return Err(fdo::Error::AccessDenied(
                "Hardware permission denied".into(),
            ));
        }
        // A caller may have disappeared while waiting for authentication.
        if !fdo::DBusProxy::new(bus)
            .await?
            .name_has_owner(sender.clone().into())
            .await?
        {
            return Err(fdo::Error::AccessDenied("Caller disconnected".into()));
        }
        let run = self.run;
        tokio::task::spawn_blocking(move || {
            let _guard = guard;
            let mut report = if let Some(r) = request {
                run(r).map_err(|e| fdo::Error::Failed(e.to_string()))?
            } else {
                Report::default()
            };
            report.items.extend(errors);
            Ok(pack(report))
        })
        .await
        .map_err(|_| fdo::Error::Failed("Hardware worker terminated".into()))?
    }
}
pub async fn serve() -> Result<()> {
    require_enabled()?;
    let service = Service {
        lane: Arc::default(),
        run: io_linux::submit,
    };
    let _connection = zbus::connection::Builder::system()
        .map_err(Error::other)?
        .serve_at(PATH, service)
        .map_err(Error::other)?
        .name(NAME)
        .map_err(Error::other)?
        .build()
        .await
        .map_err(Error::other)?;
    std::future::pending().await
}

/// User-session client. A manual OS mode goes directly to power-profiles-daemon
/// with the original caller's identity. It is never routed through the helper.
pub struct Client;

/// Keep the operation type alongside the response. Profile Retry must never
/// gain the explicit SMT action. Panel Retry is a panel request, not a key.
#[derive(Debug)]
pub struct Response {
    pub report: Report,
    origin: Origin,
}
#[derive(Debug, Clone, Copy)]
enum Origin {
    Panel(bool),
    Explicit,
    Profile,
    Single,
}
impl Origin {
    fn of(r: &Request) -> Self {
        match r {
            Request::Panel(on) => Self::Panel(*on),
            Request::Apply(_) => Self::Explicit,
            Request::Retry(_) | Request::Profile(_) => Self::Profile,
            _ => Self::Single,
        }
    }
}
impl Response {
    /// Pass the current draft or the current profile. A cleared saved key
    /// is never revived. Firmware and write-only commands cannot be retried.
    pub fn retry(&self, current: &std::collections::BTreeMap<String, String>) -> Option<Request> {
        match self.origin {
            Origin::Panel(on) => self
                .report
                .items
                .iter()
                .any(|r| r.retryable)
                .then_some(Request::Panel(on)),
            Origin::Single => None,
            Origin::Profile => self.report.retry(Some(current)),
            Origin::Explicit => match self.report.retry(Some(current))? {
                Request::Retry(v) => Some(Request::Apply(v)),
                _ => None,
            },
        }
    }
}
impl Client {
    pub async fn submit(request: Request) -> Result<Response> {
        if matches!(&request, Request::Apply(v)|Request::Profile(v)|Request::Retry(v) if v.iter().all(|(_,s)|s.trim().is_empty()))
        {
            return Ok(Response {
                report: Report::default(),
                origin: Origin::of(&request),
            });
        }
        require_enabled()?;
        let bus = Connection::system().await.map_err(Error::other)?;
        let origin = Origin::of(&request);
        Ok(Response {
            origin,
            report: Self::on_bus(&bus, request).await?,
        })
    }
    async fn on_bus(bus: &Connection, request: Request) -> Result<Report> {
        if let Request::PowerMode(mode) = request {
            if !valid_os(&mode) {
                return Err(bad());
            }
            let name = "net.hadess.PowerProfiles";
            // Send one Set directly. No property cache, value lookup or subscription.
            bus.call_method(
                Some(name),
                "/net/hadess/PowerProfiles",
                Some("org.freedesktop.DBus.Properties"),
                "Set",
                &(name, "ActiveProfile", Variant::from(mode.as_str())),
            )
            .await
            .map_err(Error::other)?;
            let mut result = Report::default();
            result.items.push(Item {
                key: "OS power mode".into(),
                value: String::new(),
                outcome: Outcome::Unverified,
                reason: "Manual request sent · untracked".into(),
                retryable: false,
            });
            return Ok(result);
        }
        let body = encode(request)?;
        let result = bus
            .call_method(Some(NAME), PATH, Some(NAME), "ExecuteFA617NT", &body)
            .await
            .map_err(Error::other)?;
        unpack(result.body().deserialize().map_err(Error::other)?)
    }
}
#[cfg(test)]
mod tests;
