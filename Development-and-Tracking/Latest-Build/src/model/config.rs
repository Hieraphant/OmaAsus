//! Local preferences only. Decode a complete, versioned document before
//! updating the session. Settings remain inert strings until a user loads them.
use super::{BUILTINS, Profile, Profiles, Quick, Session, Values, valid_name};
use std::{
    collections::BTreeSet,
    env, fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

const HEADER: &str = "FA617NT\t1";
const MAX_BYTES: usize = 1024 * 1024;

fn location(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    xdg.filter(|p| p.is_absolute())
        .or_else(|| home.filter(|p| p.is_absolute()).map(|p| p.join(".config")))
        .map(|base| base.join("omaasus/fa617nt-v1.tsv"))
}

fn encode(s: &Session) -> String {
    let p = &s.profiles;
    let q = &s.quick;
    let mut text = format!(
        "{HEADER}\napp\t{}\t{}\t{}\t{}\nquick\t{}\t{}\t{}\t{}\t{}\t{}\n",
        s.hz,
        p.active,
        p.fallback,
        p.list.len(),
        q.anchor,
        q.width,
        q.height,
        q.margin,
        q.opacity,
        q.shortcut
    );
    for profile in &p.list {
        text.push_str(&format!(
            "profile\t{}\t{}\n",
            profile.name,
            profile.saved.len()
        ));
        for (key, value) in &profile.saved {
            text.push_str(&format!("set\t{key}\t{value}\n"));
        }
    }
    text
}

// Only device override groups are part of the file format. In particular,
// OS power mode, firmware GPU mode and hardware state are never profile data.
fn known_group(key: &str) -> bool {
    matches!(key.split_once(" · "), Some(("CPU"|"RyzenAdj"|"Keyboard"|"Cooling"|
        "Radeon 680M (0000:78:00.0)"|"RX 7700S (0000:03:00.0)", field)) if !field.trim().is_empty())
}

fn decode(text: &str) -> Option<(u8, Quick, Profiles)> {
    if text.len() > MAX_BYTES
        || !text.ends_with('\n')
        || text
            .chars()
            .any(|c| c.is_control() && !matches!(c, '\t' | '\n'))
    {
        return None;
    }
    let mut lines = text.lines();
    if lines.next()? != HEADER {
        return None;
    }
    let mut fields = || Some(lines.next()?.split('\t').collect::<Vec<_>>());
    let app = fields()?;
    let ["app", hz, active, fallback, count] = app.as_slice() else {
        return None;
    };
    let hz: u8 = hz.parse().ok()?;
    let active: usize = active.parse().ok()?;
    let fallback: usize = fallback.parse().ok()?;
    let count: usize = count.parse().ok()?;
    if !(1..=5).contains(&hz) || count < BUILTINS.len() || active >= count || fallback >= count {
        return None;
    }
    let prefs = fields()?;
    let ["quick", anchor, width, height, margin, opacity, shortcut] = prefs.as_slice() else {
        return None;
    };
    let quick = Quick {
        anchor: anchor.parse().ok()?,
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        margin: margin.parse().ok()?,
        opacity: opacity.parse().ok()?,
        shortcut: shortcut.to_string(),
    };
    if quick.anchor > 2
        || !(360..=640).contains(&quick.width)
        || !(390..=1600).contains(&quick.height)
        || quick.margin > 64
        || !(50..=100).contains(&quick.opacity)
        || quick.shortcut.len() > 256
    {
        return None;
    }

    let mut list = Vec::new();
    let mut names = BTreeSet::new();
    for _ in 0..count {
        let profile = fields()?;
        let ["profile", name, entries] = profile.as_slice() else {
            return None;
        };
        if !valid_name(name) || name.trim() != *name || !names.insert(name.to_ascii_lowercase()) {
            return None;
        }
        let mut saved = Values::new();
        for _ in 0..entries.parse::<usize>().ok()? {
            let setting = fields()?;
            let ["set", key, value] = setting.as_slice() else {
                return None;
            };
            if !known_group(key)
                || value.trim().is_empty()
                || saved.insert(key.to_string(), value.to_string()).is_some()
            {
                return None;
            }
        }
        list.push(Profile::new(name.to_string(), saved));
    }
    if lines.next().is_some() {
        return None;
    }
    let editing = list[active].name.clone();
    Some((
        hz,
        quick,
        Profiles {
            list,
            active,
            selected: active,
            fallback,
            editing,
        },
    ))
}

fn read(path: &Path) -> io::Result<Option<(u8, Quick, Profiles)>> {
    let metadata = match path.symlink_metadata() {
        Ok(m) => m,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    };
    if !metadata.is_file() || metadata.len() > MAX_BYTES as u64 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Expected a regular preferences file up to 1 MiB",
        ));
    }
    decode(&fs::read_to_string(path)?).map(Some).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid or unsupported preferences file",
        )
    })
}

fn replace(path: &Path, content: &str) -> io::Result<()> {
    if decode(content).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Invalid profile or preferences",
        ));
    }
    let dir = path.parent().ok_or(io::ErrorKind::InvalidInput)?;
    fs::create_dir_all(dir)?;
    // A damaged file may have appeared while the window was open.
    read(path)?;
    let tmp = dir.join(format!(".fa617nt-v1-{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    let result = (|| {
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

impl Session {
    pub fn restore(&mut self) {
        let path = location(
            env::var_os("XDG_CONFIG_HOME").map(PathBuf::from),
            env::var_os("HOME").map(PathBuf::from),
        );
        match path {
            Some(path)=>self.restore_from(path),
            None=>self.error=Some("Preferences are session-only. Set XDG_CONFIG_HOME or HOME to an absolute directory.".into()),
        }
    }

    fn restore_from(&mut self, path: PathBuf) {
        match read(&path) {
            Ok(config) => {
                if let Some((hz, quick, profiles)) = config {
                    self.hz = hz;
                    self.quick = quick;
                    self.profiles = profiles;
                }
                self.path = Some(path);
                self.error = None;
            }
            Err(err) => {
                self.path = None;
                self.error = Some(format!(
                    "Could not load {}. {err}. Changes stay in this session.",
                    path.display()
                ));
            }
        }
    }

    pub fn persist(&mut self) {
        let Some(path) = self.path.as_deref() else {
            return;
        };
        match replace(path, &encode(self)) {
            Ok(()) => self.error = None,
            Err(err) => {
                self.notice.clear();
                self.error = Some(format!(
                    "Could not save {}. {err}. Changes stay in this session.",
                    path.display()
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn xdg_paths_must_be_absolute() {
        for xdg in [None, Some("".into()), Some("relative".into())] {
            assert_eq!(
                location(xdg, Some("/user".into())),
                Some("/user/.config/omaasus/fa617nt-v1.tsv".into())
            );
        }
        assert_eq!(
            location(Some("/config".into()), None),
            Some("/config/omaasus/fa617nt-v1.tsv".into())
        );
        assert_eq!(location(None, None), None);
    }

    #[test]
    fn only_saved_values_and_preferences_round_trip() {
        let mut session = Session::default();
        session.hz = 5;
        session.quick.width = 640;
        session.quick.shortcut = "Alt+D".into();
        let p = &mut session.profiles;
        p.list.push(Profile::new("Création".into(), Values::new()));
        p.select("Création");
        p.fallback = 0;
        p.current_mut().save("CPU · Core boost".into(), "On".into());
        p.current_mut().edit("CPU · SMT".into(), "Off".into());
        let text = encode(&session);
        assert!(!text.contains("SMT"));
        let (hz, quick, profiles) = decode(&text).unwrap();
        assert_eq!(hz, 5);
        assert_eq!(quick, session.quick);
        assert_eq!(profiles.current().name, "Création");
        assert_eq!(profiles.fallback, 0);
        assert_eq!(profiles.selected, profiles.active);
        assert_eq!(profiles.current().saved["CPU · Core boost"], "On");
        assert!(profiles.current().draft.is_empty());
        assert!(profiles.current().previous.is_empty());
    }

    #[test]
    fn unsupported_duplicate_and_truncated_records_fail_as_a_whole() {
        let good = encode(&Session::default());
        for bad in [
            good.replace(HEADER, "FA617NT\t2"),
            good.replace("app\t2", "app\t0"),
            good.replace("app\t2\t1", "app\t2\t3"),
            good.replace("460", "900"),
            good.replace("Balanced", "PERFORMANCE"),
            good.replace("Balanced", "Broken\tname"),
            good.replace(
                "Balanced\t0",
                "Balanced\t1\nset\tOS power mode\tPerformance",
            ),
            good.replace(
                "Balanced\t0",
                "Balanced\t2\nset\tCPU · SMT\tOff\nset\tCPU · SMT\tOn",
            ),
            good.trim_end().to_string(),
            format!("{good}unknown\n"),
        ] {
            assert!(decode(&bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn private_file_and_invalid_input_remain_protected() {
        let dir = env::temp_dir().join(format!("fa617nt-config-test-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let file = dir.join("prefs.tsv");
        let mut s = Session::default();
        s.restore_from(file.clone());
        assert!(!file.exists());
        s.persist();
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
        s.hz = 4;
        s.persist();
        let mut t = Session::default();
        t.restore_from(file.clone());
        assert_eq!(t.hz, 4);
        fs::write(&file, "corrupted").unwrap();
        s.persist();
        assert!(s.error.is_some());
        t.restore_from(file.clone());
        assert!(t.error.is_some());
        assert!(t.path.is_none());
        t.persist();
        assert_eq!(fs::read_to_string(&file).unwrap(), "corrupted");
        fs::remove_file(file).unwrap();
        fs::remove_dir(dir).unwrap();
    }
}
