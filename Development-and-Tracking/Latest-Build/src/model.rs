//! Shared for the lifetime of the process, including when neither window is open.
pub use fa617nt_telemetry::Page;
use fa617nt_telemetry::{Feed, GpuMode};
use std::{collections::BTreeMap, path::PathBuf};
mod config;

type Values = BTreeMap<String, String>;
#[derive(Clone, Default)]
pub struct Profile {
    pub name: String,
    pub saved: Values,
    pub draft: Values,
    pub previous: Values,
    pub applied_cpu: Values,
    pub last: Option<crate::dispatch::Run>,
    undo: Option<Values>,
}
impl Profile {
    fn new(name: String, saved: Values) -> Self {
        Self {
            name,
            saved,
            ..Default::default()
        }
    }
    fn edit(&mut self, key: String, value: String) {
        if value.trim().is_empty() {
            self.draft.remove(&key);
        } else {
            self.draft.insert(key, value);
        }
    }
    /// Validate the proposed saved pairs independently of the live CPU limits.
    /// An unrelated edit (e.g. SMT) must still work with an older, invalid pair.
    pub fn cpu_conflict(&self) -> Option<String> {
        const GOV: &str = "CPU · Governor";
        const EPP: &str = "CPU · EPP";
        const FLOOR: &str = "CPU · Frequency floor (MHz)";
        const CEILING: &str = "CPU · Frequency ceiling (MHz)";
        let pending =
            |key: &str| self.draft.contains_key(key) || self.applied_cpu.contains_key(key);
        let merged = |key: &str| {
            self.draft
                .get(key)
                .or_else(|| self.applied_cpu.get(key))
                .or_else(|| self.saved.get(key))
                .map(String::as_str)
        };
        if (pending(GOV) || pending(EPP))
            && merged(GOV) == Some("performance")
            && merged(EPP).is_some()
        {
            return Some("EPP requires Powersave. Select Powersave or clear the conflicting profile setting before saving.".into());
        }
        if pending(FLOOR) || pending(CEILING) {
            let parse = |key| merged(key).map(|v| v.parse::<u32>().ok().filter(|n| *n > 0));
            match (parse(FLOOR), parse(CEILING)) {
                (Some(None), _) | (_, Some(None)) => {
                    return Some("Frequency limits must be positive whole MHz. Check both saved and requested values.".into());
                }
                (Some(Some(lo)), Some(Some(hi))) if lo > hi => {
                    return Some(format!(
                        "Profile floor {lo} MHz exceeds ceiling {hi} MHz. Adjust or clear one of the limits."
                    ));
                }
                _ => {}
            }
        }
        None
    }
    fn save(&mut self, key: String, value: String) {
        self.undo = None;
        if self.saved.get(&key) == Some(&value) {
            return;
        }
        let old = self.saved.remove(&key).unwrap_or_default();
        self.previous.insert(key.clone(), old);
        if !value.is_empty() {
            self.saved.insert(key, value);
        }
    }
    fn clear(&mut self, key: Option<String>) -> &'static str {
        if self.saved.is_empty() || key.as_ref().is_some_and(|k| !self.saved.contains_key(k)) {
            return "";
        }
        self.undo = Some(self.saved.clone());
        if let Some(key) = key {
            self.saved.remove(&key);
        } else {
            self.saved.clear();
        }
        "Saved settings cleared. Hardware and unsaved edits are unchanged."
    }
    fn undo_clear(&mut self) {
        if let Some(old) = self.undo.take() {
            self.saved = old;
        }
    }
    pub fn cleared_in(&self, prefix: &str) -> bool {
        self.undo.as_ref().is_some_and(|old| {
            old.keys()
                .any(|key| key.starts_with(prefix) && !self.saved.contains_key(key))
        })
    }
    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }
}
pub const BUILTINS: [&str; 3] = ["Power saver", "Balanced", "Performance"];
#[derive(Clone)]
pub struct Profiles {
    pub startup: bool,
    pub reapply: bool,
    pub list: Vec<Profile>,
    pub active: usize,
    pub selected: usize,
    pub fallback: usize,
    pub editing: String,
}
impl Default for Profiles {
    fn default() -> Self {
        Self {
            startup: false,
            reapply: false,
            list: BUILTINS
                .iter()
                .map(|s| Profile::new(s.to_string(), Values::new()))
                .collect(),
            active: 1,
            selected: 1,
            fallback: 1,
            editing: BUILTINS[1].into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Manage {
    Inspect(usize),
    New,
    Duplicate,
    Name(String),
    Rename,
    Default,
    SetDefault(usize),
    Delete,
    Clear(Option<String>),
    Undo,
    ClearActive(String),
    ClearActiveAll,
    UndoActive,
}
impl Profiles {
    pub fn current(&self) -> &Profile {
        &self.list[self.active]
    }
    pub fn current_mut(&mut self) -> &mut Profile {
        &mut self.list[self.active]
    }
    pub fn menu(&self) -> (Vec<String>, usize) {
        (
            self.list.iter().map(|p| p.name.clone()).collect(),
            self.active,
        )
    }
    pub fn select(&mut self, name: &str) {
        if let Some(i) = self.list.iter().position(|p| p.name == name) {
            self.active = i;
            self.inspect(i);
        }
    }
    fn inspect(&mut self, i: usize) {
        if let Some(p) = self.list.get(i) {
            self.selected = i;
            self.editing = p.name.clone()
        }
    }
    fn name_available(&self, name: &str, except: Option<usize>) -> bool {
        valid_name(name)
            && self
                .list
                .iter()
                .enumerate()
                .all(|(index, p)| Some(index) == except || !p.name.eq_ignore_ascii_case(name))
    }
    fn manage(&mut self, op: Manage) -> &'static str {
        use Manage::*;
        let i = self.selected;
        match op {
            Inspect(index) => self.inspect(index),
            Name(s) => self.editing = s,
            New | Duplicate => {
                let copy = op == Duplicate;
                let saved = if copy {
                    self.list[i].saved.clone()
                } else {
                    Values::new()
                };
                let base = if copy { "Profile copy" } else { "New profile" };
                let mut name = String::from(base);
                for n in 2.. {
                    if self.name_available(&name, None) {
                        break;
                    }
                    name = format!("{base} {n}");
                }
                self.list.push(Profile::new(name, saved));
                self.inspect(self.list.len() - 1);
            }
            Rename => {
                let name = self.editing.trim();
                if !self.name_available(name, Some(i)) {
                    return "Choose a unique name with 1–32 printable characters.";
                }
                self.list[i].name = name.to_owned();
                self.inspect(i)
            }
            Default => self.fallback = i,
            SetDefault(index) => {
                if index < self.list.len() {
                    self.fallback = index;
                }
            }
            Delete => {
                if i < BUILTINS.len() || self.list.len() == 1 {
                    return "Built-in profiles are protected.";
                }
                self.list.remove(i);
                if self.fallback == i {
                    self.fallback = 1
                } else if self.fallback > i {
                    self.fallback -= 1
                }
                if self.active == i {
                    self.active = self.fallback
                } else if self.active > i {
                    self.active -= 1
                }
                self.inspect(self.active);
            }
            Clear(key) => return self.list[i].clear(key),
            Undo => self.list[i].undo_clear(),
            ClearActive(key) => return self.current_mut().clear(Some(key)),
            ClearActiveAll => return self.current_mut().clear(None),
            UndoActive => self.current_mut().undo_clear(),
        }
        ""
    }
}
fn valid_name(name: &str) -> bool {
    !name.is_empty() && name.chars().count() <= 32 && !name.chars().any(char::is_control)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Preference {
    Anchor(usize),
    Width(u16),
    Height(u16),
    Margin(u16),
    Opacity(u16),
}
#[derive(Clone, Debug, PartialEq)]
pub struct Quick {
    pub anchor: usize,
    pub width: u16,
    pub height: u16,
    pub margin: u16,
    pub opacity: u16,
    pub shortcut: String,
}
impl Default for Quick {
    fn default() -> Self {
        Self {
            anchor: 2,
            width: 460,
            height: 1040,
            margin: 16,
            opacity: 97,
            shortcut: String::new(),
        }
    }
}
impl Quick {
    pub fn adjust(&mut self, p: Preference) {
        match p {
            Preference::Anchor(x) => self.anchor = x.min(2),
            Preference::Width(x) => self.width = x.clamp(360, 640),
            Preference::Height(x) => self.height = x.clamp(390, 1600),
            Preference::Margin(x) => self.margin = x.min(64),
            Preference::Opacity(x) => self.opacity = x.clamp(50, 100),
        }
    }
    pub fn maximum(&self, monitor: Option<iced::Size>) -> iced::Size {
        // 390 is the checklist's "Screen" detent. Reserve both margins.
        let available = monitor.map_or(1600., |s| {
            (s.height - 2. * f32::from(self.margin)).max(300.)
        });
        let height = if self.height == 390 {
            available
        } else {
            available.min(self.height.into())
        };
        iced::Size::new(640., height)
    }
    pub fn position(&self, screen: iced::Size, size: iced::Size) -> iced::Point {
        let m = f32::from(self.margin);
        let w = (screen.width - size.width).max(0.);
        let h = (screen.height - size.height).max(0.);
        iced::Point::new(
            match self.anchor {
                0 => m.min(w),
                1 => w / 2.,
                _ => (w - m).max(0.),
            },
            m.min(h),
        )
    }
}
pub struct Session {
    pub simulation: crate::dispatch::Simulation,
    pub profiles: Profiles,
    pub hz: u8,
    pub telemetry: Feed,
    pub presented: Option<std::sync::Arc<fa617nt_telemetry::Store>>,
    pub frame_at: Option<std::time::Instant>,
    pub qa_marker: bool,
    pub quick: Quick,
    pub gpu_preview: Option<(GpuMode, GpuMode)>,
    pub recording: Option<String>,
    pub recording_surface: Option<crate::Surface>,
    pub notice: String,
    pub error: Option<String>,
    path: Option<PathBuf>,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            simulation: Default::default(),
            profiles: Profiles::default(),
            hz: 2,
            telemetry: Feed::default(),
            presented: None,
            frame_at: None,
            qa_marker: false,
            quick: Quick::default(),
            gpu_preview: None,
            recording: None,
            recording_surface: None,
            notice: String::new(),
            error: None,
            path: None,
        }
    }
}
impl Session {
    pub fn frame_time(&self) -> std::time::Instant {
        self.frame_at.unwrap_or_else(std::time::Instant::now)
    }
    pub fn snapshot(&self) -> std::sync::Arc<fa617nt_telemetry::Store> {
        self.presented
            .clone()
            .unwrap_or_else(|| self.telemetry.snapshot())
    }
    /// Keep saved settings, previous values, Undo and the tray selection in sync
    /// with the file. Failed saves retain pending drafts for a later retry.
    fn commit_profiles(&mut self, change: impl FnOnce(&mut Profiles) -> String) {
        let previous = self.path.as_ref().map(|_| self.profiles.clone());
        self.notice = change(&mut self.profiles);
        if let Some(previous) = previous {
            match self.write_preferences() {
                Ok(()) => self.error = None,
                Err(err) => {
                    self.profiles = previous;
                    self.notice.clear();
                    self.error = Some(format!("{err}. Profile change cancelled."));
                }
            }
        }
    }
    pub fn set_auto(&mut self, startup: bool, value: bool) {
        if self.simulated() {
            self.commit_profiles(|profiles| {
                if startup {
                    profiles.startup = value;
                } else {
                    profiles.reapply = value;
                }
                String::new()
            });
        }
    }
    pub fn manage(&mut self, op: Manage) {
        if matches!(op, Manage::Inspect(_) | Manage::Name(_)) {
            self.notice = self.profiles.manage(op).into();
        } else {
            self.commit_profiles(|profiles| profiles.manage(op).into());
        }
    }
    pub fn select_profile(&mut self, name: &str) {
        self.commit_profiles(|profiles| {
            profiles.select(name);
            "Local profile selected · Hardware unchanged".into()
        });
    }
    fn update_active(&mut self, save: impl FnOnce(&mut Profile)) {
        self.commit_profiles(|profiles| {
            let p = profiles.current_mut();
            save(p);
            format!("Saved to {} · Hardware unchanged", p.name)
        });
    }
    pub fn edit(&mut self, key: String, value: String) {
        self.notice.clear();
        if !value.chars().any(char::is_control) {
            self.profiles.current_mut().edit(key, value);
        }
    }
    pub fn save_one(&mut self, key: String, value: String) {
        self.update_active(|p| {
            if !key.starts_with("Cooling · ") {
                p.edit(key.clone(), value.clone());
            }
            p.save(key, value);
        });
    }
    pub fn save_keyboard(&mut self, entries: Vec<(String, String)>) {
        // The temporary firmware command is independent of these local
        // overrides. Missing RGB readback must never clear a saved selection.
        self.update_active(|p| {
            for (key, value) in entries {
                if key.starts_with("Keyboard · ") && !value.trim().is_empty() {
                    // Consume only the submitted edits. Otherwise a later
                    // brightness save can resurrect a cleared effect.
                    if p.draft.get(&key) == Some(&value) {
                        p.draft.remove(&key);
                    }
                    p.save(key, value);
                }
            }
        });
    }
    pub fn save_group(&mut self, group: &str) {
        if group == "CPU · "
            && let Some(reason) = self.profiles.current().cpu_conflict()
        {
            self.notice = reason;
            return;
        }
        self.update_active(|p| {
            if group == "CPU · " {
                for (key, value) in std::mem::take(&mut p.applied_cpu) {
                    if !p.draft.contains_key(&key) {
                        p.save(key, value);
                    }
                }
            }
            for (key, value) in p.draft.clone() {
                if key.starts_with(group) {
                    p.save(key, value);
                }
            }
        });
    }
    pub fn reset_group(&mut self, group: &str, load: bool) {
        self.notice.clear();
        let p = self.profiles.current_mut();
        if group == "CPU · " {
            p.applied_cpu.clear();
        }
        p.draft.retain(|key, _| !key.starts_with(group));
        if load {
            p.draft.extend(
                p.saved
                    .iter()
                    .filter(|(key, _)| key.starts_with(group))
                    .map(|(k, v)| (k.clone(), v.clone())),
            );
        }
    }
}
