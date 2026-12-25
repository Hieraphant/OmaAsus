//! Local preferences only. Decode a complete, versioned document before
//! updating the session. Simulation has an isolated preferences directory.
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
    if s.simulated() && (p.startup || p.reapply) {
        text.push_str(&format!(
            "events\t{}\t{}\n",
            u8::from(p.startup),
            u8::from(p.reapply)
        ));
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
    let (startup, reapply) = match lines.next() {
        None | Some("events\t0\t0") => (false, false),
        Some("events\t1\t0") => (true, false),
        Some("events\t0\t1") => (false, true),
        Some("events\t1\t1") => (true, true),
        _ => return None,
    };
    if lines.next().is_some() {
        return None;
    }
    let editing = list[active].name.clone();
    Some((
        hz,
        quick,
        Profiles {
            startup,
            reapply,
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
            Some(path)=>self.restore_from(if self.simulated(){path.with_file_name("simulation").join("fa617nt-v1.tsv")} else {path}),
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

    pub(super) fn write_preferences(&self) -> Result<(), String> {
        let Some(path) = self.path.as_deref() else {
            return Ok(());
        };
        replace(path, &encode(self))
            .map_err(|err| format!("Could not save {}. {err}", path.display()))
    }

    pub fn persist(&mut self) {
        if self.path.is_none() {
            return;
        }
        match self.write_preferences() {
            Ok(()) => self.error = None,
            Err(err) => {
                self.notice.clear();
                self.error = Some(format!("{err}. Changes stay in this session."));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Manage;
    use std::os::unix::fs::PermissionsExt;

    /// Use an explicit disposable XDG root. Never change the process environment
    /// or touch the user's real preferences, including in parallel runs.
    fn isolated(label: &str, run: impl FnOnce(&mut Session, &Path)) {
        let dir = env::temp_dir().join(format!(
            "fa617nt-{label}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir(&dir).unwrap();
        let file = location(Some(dir.clone()), None).unwrap();
        let mut session = Session::default();
        session.restore_from(file.clone());
        assert!(session.error.is_none());
        run(&mut session, &file);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn case_collisions_do_not_break_creation_duplication_or_future_saves() {
        isolated("generated-names", |s, file| {
            s.manage(Manage::New);
            s.manage(Manage::Name("NEW PROFILE".into()));
            s.manage(Manage::Rename);
            s.manage(Manage::New);
            assert_eq!(s.profiles.editing, "New profile 2");
            s.manage(Manage::Duplicate);
            s.manage(Manage::Name("PROFILE COPY".into()));
            s.manage(Manage::Rename);
            s.manage(Manage::Duplicate);
            assert_eq!(s.profiles.editing, "Profile copy 2");
            s.manage(Manage::Name("new PROFILE".into()));
            s.manage(Manage::Rename);
            assert!(s.notice.contains("unique"));
            assert_eq!(s.profiles.list[s.profiles.selected].name, "Profile copy 2");
            s.select_profile("Profile copy 2");
            s.hz = 5;
            s.persist();
            assert!(s.error.is_none());
            let mut after = Session::default();
            after.restore_from(file.to_owned());
            assert!(after.error.is_none());
            assert_eq!(after.profiles.menu(), s.profiles.menu());
            assert_eq!(after.profiles.current().name, "Profile copy 2");
            assert_eq!(after.hz, 5);
        });
    }

    #[test]
    fn partial_lighting_save_preserves_unknown_rgb_and_profile_scope() {
        isolated("partial-keyboard", |s, file| {
            const EFFECT: &str = "Keyboard · Effect";
            const SPEED: &str = "Keyboard · Speed";
            const LEVEL: &str = "Keyboard · Brightness";
            s.save_keyboard(vec![
                (EFFECT.into(), "Strobing".into()),
                (SPEED.into(), "Fast".into()),
            ]);
            s.save_keyboard(vec![(LEVEL.into(), "High".into())]);
            let mut after = Session::default();
            after.restore_from(file.to_owned());
            let saved = &after.profiles.current().saved;
            assert_eq!(saved.len(), 3);
            assert_eq!(saved[LEVEL], "High");
            assert_eq!(saved[EFFECT], "Strobing");
            assert_eq!(saved[SPEED], "Fast");
            after.manage(Manage::Inspect(0));
            after.edit(LEVEL.into(), "Low".into());
            after.manage(Manage::SetDefault(2));
            after.manage(Manage::ClearActive(SPEED.into()));
            assert!(!after.profiles.current().saved.contains_key(SPEED));
            after.manage(Manage::UndoActive);
            assert_eq!(after.profiles.current().saved[SPEED], "Fast");
            after.manage(Manage::ClearActiveAll);
            assert!(after.profiles.current().saved.is_empty());
            assert_eq!(after.profiles.current().draft[LEVEL], "Low");
            assert!(after.profiles.list[0].saved.is_empty());
            assert_eq!(after.profiles.selected, 0);
            assert_eq!(after.profiles.active, 1);
            assert_eq!(after.profiles.fallback, 2);
        });
    }

    #[test]
    fn later_brightness_save_cannot_reinstate_a_cleared_effect() {
        isolated("cleared-keyboard", |s, file| {
            let effect = "Keyboard · Effect";
            let level = "Keyboard · Brightness";
            s.edit(effect.into(), "Strobing".into());
            s.edit(level.into(), "High".into());
            // The brightness maximum was unreadable, so only RGB was submitted.
            s.save_keyboard(vec![(effect.into(), "Strobing".into())]);
            assert_eq!(s.profiles.current().draft[level], "High");
            s.manage(Manage::ClearActive(effect.into()));
            let pending = s.profiles.current().draft.clone();
            assert!(!pending.contains_key(effect));
            s.save_keyboard(pending.into_iter().collect());
            let mut after = Session::default();
            after.restore_from(file.to_owned());
            assert_eq!(after.profiles.current().saved[level], "High");
            assert!(!after.profiles.current().saved.contains_key(effect));
        });
    }
    #[test]
    fn invalid_cpu_merges_leave_the_saved_profile_and_draft_intact() {
        isolated("cpu-merge", |s, file| {
            const CPU: &str = "CPU · ";
            const LO: &str = "CPU · Frequency floor (MHz)";
            const HI: &str = "CPU · Frequency ceiling (MHz)";
            const GOV: &str = "CPU · Governor";
            const EPP: &str = "CPU · EPP";
            s.edit(LO.into(), "4200".into());
            s.edit(GOV.into(), "performance".into());
            s.save_group(CPU);
            let initial = fs::read(file).unwrap();
            s.reset_group(CPU, false);
            s.edit(HI.into(), "3000".into());
            s.save_group(CPU);
            assert!(s.notice.contains("4200") && s.notice.contains("3000"));
            assert_eq!(s.profiles.current().draft[HI], "3000");
            assert!(!s.profiles.current().saved.contains_key(HI));
            assert_eq!(fs::read(file).unwrap(), initial);
            s.reset_group(CPU, false);
            s.edit(EPP.into(), "power".into());
            s.save_group(CPU);
            assert!(s.notice.contains("Powersave"));
            assert_eq!(fs::read(file).unwrap(), initial);
            s.edit(GOV.into(), "powersave".into());
            s.edit(HI.into(), "4500".into());
            s.save_group(CPU);
            let (_, _, profiles) = read(file).unwrap().unwrap();
            assert_eq!(profiles.current().saved[EPP], "power");
            assert_eq!(profiles.current().saved[GOV], "powersave");
            assert_eq!(profiles.current().saved[HI], "4500");
            assert_eq!(profiles.current().saved[LO], "4200");
        });
    }

    #[test]
    fn failed_profile_save_rolls_back_and_recovers_after_file_repair() {
        isolated("rollback", |s, file| {
            let key = "CPU · Core boost";
            s.edit(key.into(), "On".into());
            s.save_group("CPU · ");
            let previous = fs::read(file).unwrap();
            fs::write(file, "corrupt").unwrap();
            s.edit(key.into(), "Off".into());
            s.save_group("CPU · ");
            assert!(s.error.is_some() && s.notice.is_empty());
            assert_eq!(s.profiles.current().saved[key], "On");
            assert_eq!(s.profiles.current().draft[key], "Off");
            s.manage(Manage::New);
            s.select_profile("Performance");
            assert_eq!(s.profiles.list.len(), 3);
            assert_eq!(s.profiles.active, 1);
            assert_eq!(fs::read_to_string(file).unwrap(), "corrupt");
            fs::write(file, previous).unwrap();
            s.save_group("CPU · ");
            assert!(s.error.is_none());
            let (_, _, profiles) = read(file).unwrap().unwrap();
            assert_eq!(profiles.current().saved[key], "Off");
            assert!(profiles.current().draft.is_empty());
        });
    }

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
