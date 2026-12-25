//! The only RyzenAdj arguments accepted by the hardware adapter. Names are
//! internal telemetry keys, never paths, shell fragments or client flags.
use super::Io;
use fa617nt_telemetry::parse_ryzen_limits;
use std::{
    collections::BTreeMap,
    io::{Error, ErrorKind, Read, Result},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

pub(super) const SWITCHES: [(&str, &str); 15] = [
    ("apu.stapm.limit", "--stapm-limit"),
    ("apu.fast.limit", "--fast-limit"),
    ("apu.slow.limit", "--slow-limit"),
    ("apu.apu.limit", "--apu-slow-limit"),
    ("apu.stt_min", "--skin-temp-limit"),
    ("apu.stapm_time", "--stapm-time"),
    ("apu.slow_time", "--slow-time"),
    ("apu.core.limit", "--tctl-temp"),
    ("apu.skin_apu.limit", "--apu-skin-temp"),
    ("apu.skin_dgpu.limit", "--dgpu-skin-temp"),
    ("apu.tdc_vdd.limit", "--vrm-current"),
    ("apu.tdc_soc.limit", "--vrmsoc-current"),
    ("apu.edc_vdd.limit", "--vrmmax-current"),
    ("apu.edc_soc.limit", "--vrmsocmax-current"),
    ("", "--prochot-deassertion-ramp"),
];

pub(super) fn flag(source: &str) -> Result<&'static str> {
    SWITCHES
        .iter()
        .find_map(|&(key, flag)| (source == key).then_some(flag))
        .ok_or_else(|| Error::new(ErrorKind::InvalidInput, "Unknown RyzenAdj setting"))
}

pub(super) fn set(io: &mut dyn Io, source: &str, native: u32) -> Result<()> {
    if native == u32::MAX {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "RyzenAdj unset sentinel",
        ));
    }
    io.ryzen(&format!("{}={native}", flag(source)?))?;
    Ok(())
}

pub(super) fn behavior(io: &mut dyn Io, mode: &str) -> Result<()> {
    let switch = match mode {
        "Max performance" => "--max-performance",
        "Power saving" => "--power-saving",
        _ => {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "Unknown RyzenAdj behavior",
            ));
        }
    };
    io.ryzen(switch)?;
    Ok(())
}

pub(super) fn read_limits(io: &mut dyn Io) -> Result<BTreeMap<String, f64>> {
    let mut values = parse_ryzen_limits(&io.ryzen("--info")?);
    values.retain(|key, _| key.ends_with(".limit"));
    Ok(values)
}

pub(super) fn read(io: &mut dyn Io, source: &str) -> Result<f64> {
    let limits = match source {
        "" => {
            return Err(Error::new(
                ErrorKind::Unsupported,
                "PROCHOT has no readback",
            ));
        }
        "apu.stt_min" => {
            return match io.pmf() {
                Ok(n) if n.is_finite() && n >= 0.0 => Ok(n),
                _ => skin_mailbox(io),
            };
        }
        "apu.stapm_time" | "apu.slow_time" => parse_ryzen_limits(&io.ryzen("--dump-table")?),
        _ => {
            flag(source)?;
            read_limits(io)?
        }
    };
    limits.get(source).copied().ok_or_else(|| {
        Error::new(
            ErrorKind::InvalidData,
            format!("Missing or invalid {source} readback"),
        )
    })
}

// For explicit execution only. The read-only telemetry worker never uses SMN.
// The caller serializes the complete query under the same lock as other writes.
fn skin_mailbox(io: &mut dyn Io) -> Result<f64> {
    let board = ["board_name", "product_name"].into_iter().any(|name| {
        io.read(&format!("/sys/class/dmi/id/{name}"))
            .is_ok_and(|s| {
                s.split(|c: char| !c.is_ascii_alphanumeric())
                    .any(|part| part.eq_ignore_ascii_case("FA617NT"))
            })
    });
    if !board || io.table_version()? != 0x450005_u32.to_le_bytes() {
        return Err(Error::new(
            ErrorKind::InvalidData,
            "No verified FA617NT PM table for mailbox read",
        ));
    }
    const RSP: u32 = 0x03B1_0A78;
    const ARG: u32 = 0x03B1_0A58;
    const MSG: u32 = 0x03B1_0A18;
    for (address, value) in [(RSP, 0u32), (ARG, 0), (MSG, 0x1F)] {
        let mut packet = [0u8; 8];
        packet[..4].copy_from_slice(&address.to_le_bytes());
        packet[4..].copy_from_slice(&value.to_le_bytes());
        io.smn_write(&packet)?;
    }
    io.smn_write(&RSP.to_le_bytes())?;
    let response = u32::from_le_bytes(io.smn_read()?);
    if response != 1 {
        return Err(Error::other(format!(
            "STT_MIN_LIMIT mailbox response {response}"
        )));
    }
    io.smn_write(&ARG.to_le_bytes())?;
    let mw = u32::from_le_bytes(io.smn_read()?);
    if mw == u32::MAX {
        return Err(Error::new(ErrorKind::InvalidData, "Invalid STT_MIN_LIMIT"));
    }
    Ok(f64::from(mw) / 1000.0)
}

fn valid(arg: &str) -> bool {
    matches!(
        arg,
        "--info" | "--dump-table" | "--power-saving" | "--max-performance"
    ) || arg.split_once('=').is_some_and(|(key, value)| {
        SWITCHES.iter().any(|&(_, switch)| key == switch)
            && value.bytes().all(|b| b.is_ascii_digit())
            && value
                .parse::<u32>()
                .is_ok_and(|n| n != u32::MAX && value == n.to_string())
    })
}

/// Used solely by the sealed system transport. No PATH lookup, shell, client
/// environment, password input or arbitrary register argument.
pub(super) fn command(arg: &str) -> Result<String> {
    super::require_enabled()?;
    if !valid(arg) {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Invalid RyzenAdj argument",
        ));
    }
    let mut cmd = Command::new("/usr/local/bin/ryzenadj");
    if arg == "--dump-table" {
        // The decoder needs both family and table metadata to use 0x0A80/84.
        cmd.arg("--info");
    }
    let mut child = cmd
        .arg(arg)
        .current_dir("/")
        .env_clear()
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let deadline = Instant::now() + Duration::from_millis(2500);
    // Drain while polling so the table dump cannot fill a pipe and deadlock.
    let stdout = child.stdout.take().expect("piped RyzenAdj stdout");
    const MAX: u64 = 1024 * 1024;
    let drain = thread::Builder::new().spawn(move || {
        let mut bytes = Vec::new();
        stdout.take(MAX + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX {
            return Err(Error::new(
                ErrorKind::InvalidData,
                "RyzenAdj output too large",
            ));
        }
        String::from_utf8(bytes).map_err(|e| Error::new(ErrorKind::InvalidData, e))
    });
    let result = (|| -> Result<String> {
        let drain = drain?;
        loop {
            if let Some(status) = child.try_wait()? {
                if !status.success() {
                    return Err(Error::other(format!("RyzenAdj {status}")));
                }
                if drain.is_finished() {
                    return drain
                        .join()
                        .map_err(|_| Error::other("RyzenAdj output reader stopped"))?;
                }
            }
            if Instant::now() >= deadline {
                return Err(Error::new(ErrorKind::TimedOut, "RyzenAdj timed out"));
            }
            thread::sleep(Duration::from_millis(5));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Default)]
    struct Mock {
        calls: Vec<String>,
        report: String,
        fail: Option<ErrorKind>,
        wrong_table: bool,
        power: Option<f64>,
        packets: Vec<Vec<u8>>,
        words: VecDeque<u32>,
    }

    impl Io for Mock {
        fn ryzen(&mut self, arg: &str) -> Result<String> {
            assert!(valid(arg));
            self.calls.push(arg.to_owned());
            if let Some(kind) = self.fail {
                return Err(kind.into());
            }
            Ok(self.report.clone())
        }
        fn read(&mut self, _: &str) -> Result<String> {
            Ok("FA617NT".into())
        }
        fn table_version(&mut self) -> Result<Vec<u8>> {
            Ok(if self.wrong_table {
                vec![0; 4]
            } else {
                0x450005_u32.to_le_bytes().to_vec()
            })
        }
        fn pmf(&mut self) -> Result<f64> {
            self.power.ok_or_else(|| ErrorKind::NotFound.into())
        }
        fn smn_write(&mut self, data: &[u8]) -> Result<()> {
            self.packets.push(data.to_vec());
            Ok(())
        }
        fn smn_read(&mut self) -> Result<[u8; 4]> {
            self.words
                .pop_front()
                .map(u32::to_le_bytes)
                .ok_or_else(|| ErrorKind::UnexpectedEof.into())
        }
    }

    #[test]
    fn fixed_arguments_only_and_write_only_commands_are_never_queried() {
        let mut io = Mock::default();
        for arg in [
            "",
            "--info --max-performance",
            "--dump-table=1",
            "--power-saving=0",
            "--stapm-limit=",
            "--fast-limit=-1",
            "--fast-limit=01",
            "--fast-limit=+1",
            "--fast-limit=1.2",
            "--fast-limit=4294967295",
            "--tctl-temp=2\n",
            "--other=1",
            "--fast-limit=40;echo xyz",
        ] {
            assert!(!valid(arg), "{arg}");
        }
        for source in [
            "apu.fast.value",
            "apu.fast.limit ",
            "--fast-limit",
            "apu.unknown",
        ] {
            assert!(read(&mut io, source).is_err());
            assert!(set(&mut io, source, 10).is_err());
        }
        assert!(set(&mut io, "apu.fast.limit", u32::MAX).is_err());
        assert!(behavior(&mut io, "--power-saving").is_err());
        assert_eq!(
            read(&mut io, "").unwrap_err().kind(),
            ErrorKind::Unsupported
        );
        assert!(io.calls.is_empty());
        behavior(&mut io, "Power saving").unwrap();
        behavior(&mut io, "Max performance").unwrap();
        set(&mut io, "", 2).unwrap();
        assert_eq!(
            io.calls,
            [
                "--power-saving",
                "--max-performance",
                "--prochot-deassertion-ramp=2"
            ]
        );
    }

    #[test]
    fn eleven_limits_use_a_single_report_and_never_use_consumption() {
        let mut io = Mock::default();
        let cases = [
            ("stapm", "STAPM LIMIT", "stapm-limit"),
            ("fast", "PPT LIMIT FAST", "fast-limit"),
            ("slow", "PPT LIMIT SLOW", "slow-limit"),
            ("apu", "PPT LIMIT APU", "apu-slow-limit"),
            ("core", "THM LIMIT CORE", "tctl-temp"),
            ("skin_apu", "STT LIMIT APU", "apu-skin-temp"),
            ("skin_dgpu", "STT LIMIT dGPU", "dgpu-skin-temp"),
            ("tdc_vdd", "TDC LIMIT VDD", "vrm-current"),
            ("tdc_soc", "TDC LIMIT SoC", "vrmsoc-current"),
            ("edc_vdd", "EDC LIMIT VDD", "vrmmax-current"),
            ("edc_soc", "EDC LIMIT SoC", "vrmsocmax-current"),
        ];
        for (i, (_, label, _)) in cases.iter().enumerate() {
            io.report += &format!(
                "| {label} | {i}.125 |\n| {} | 999 |\n",
                label.replace("LIMIT", "VALUE")
            );
        }
        let readings = read_limits(&mut io).unwrap();
        assert_eq!(io.calls, ["--info"]);
        assert_eq!(readings.len(), cases.len());
        for (i, (key, _, switch)) in cases.iter().enumerate() {
            let source = format!("apu.{key}.limit");
            assert_eq!(readings[&source], i as f64 + 0.125);
            set(&mut io, &source, 40000).unwrap();
            assert_eq!(io.calls.last().unwrap(), &format!("--{switch}=40000"));
        }
        for bad in [
            "| PPT VALUE FAST | 40 |",
            "| PPT LIMIT FAST | nan |",
            "| PPT LIMIT FAST | -3 |",
            "| PPT LIMIT FAST | 40 |\n| PPT LIMIT FAST | 41 |",
        ] {
            io.report = bad.into();
            assert_eq!(
                read(&mut io, "apu.fast.limit").unwrap_err().kind(),
                ErrorKind::InvalidData
            );
        }
    }

    #[test]
    fn time_readback_uses_validated_table_offsets_even_if_set_succeeded() {
        let mut io = Mock::default();
        io.report="CPU Family: Rembrandt\nPM Table Version: 450005\nPM Table Dump of Version: 450005\n| 0x0A80 | 0x3F800000 |\n| 0x0A84 | 0x40A00000 |".into();
        set(&mut io, "apu.stapm_time", 15).unwrap();
        assert_eq!(read(&mut io, "apu.stapm_time").unwrap(), 1.);
        set(&mut io, "apu.slow_time", 5).unwrap();
        assert_eq!(read(&mut io, "apu.slow_time").unwrap(), 5.);
        assert_eq!(
            io.calls,
            [
                "--stapm-time=15",
                "--dump-table",
                "--slow-time=5",
                "--dump-table"
            ]
        );
        io.report = io.report.replace("450005", "450004");
        assert!(read(&mut io, "apu.slow_time").is_err());
    }

    #[test]
    fn prefer_readable_pmf_then_check_little_endian_fixed_mailbox_sequence() {
        let mut io = Mock {
            power: Some(124.5),
            ..Default::default()
        };
        set(&mut io, "apu.stt_min", 124500).unwrap();
        assert_eq!(io.calls, ["--skin-temp-limit=124500"]);
        assert_eq!(read(&mut io, "apu.stt_min").unwrap(), 124.5);
        assert!(io.packets.is_empty());
        io.power = None;
        io.wrong_table = true;
        assert!(read(&mut io, "apu.stt_min").is_err());
        assert!(io.packets.is_empty());
        io.wrong_table = false;
        io.words = VecDeque::from([1, 145125]);
        assert_eq!(read(&mut io, "apu.stt_min").unwrap(), 145.125);
        assert_eq!(
            io.packets,
            [
                vec![0x78, 0x0a, 0xb1, 0x03, 0, 0, 0, 0],
                vec![0x58, 0x0a, 0xb1, 0x03, 0, 0, 0, 0],
                vec![0x18, 0x0a, 0xb1, 0x03, 0x1f, 0, 0, 0],
                vec![0x78, 0x0a, 0xb1, 0x03],
                vec![0x58, 0x0a, 0xb1, 0x03],
            ]
        );
        for response in [0, 2, u32::MAX] {
            io.packets.clear();
            io.words = VecDeque::from([response, 145125]);
            assert!(read(&mut io, "apu.stt_min").is_err());
            assert_eq!(io.packets.len(), 4);
            assert_eq!(io.words.len(), 1);
        }
        io.words = VecDeque::from([1, u32::MAX]);
        assert!(read(&mut io, "apu.stt_min").is_err());
        io.words = VecDeque::from([1]);
        assert_eq!(
            read(&mut io, "apu.stt_min").unwrap_err().kind(),
            ErrorKind::UnexpectedEof
        );
    }

    #[test]
    fn response_errors_are_preserved_and_failed_requests_are_never_replayed() {
        for kind in [
            ErrorKind::PermissionDenied,
            ErrorKind::TimedOut,
            ErrorKind::NotFound,
        ] {
            let mut io = Mock {
                fail: Some(kind),
                ..Default::default()
            };
            assert_eq!(
                set(&mut io, "apu.fast.limit", 45000).unwrap_err().kind(),
                kind
            );
            assert_eq!(read(&mut io, "apu.fast.limit").unwrap_err().kind(), kind);
            assert_eq!(io.calls, ["--fast-limit=45000", "--info"]);
        }
    }
}
