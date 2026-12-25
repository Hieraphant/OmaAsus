//! Shared for the lifetime of the process, including when neither window is open.
pub use fa617nt_telemetry::Page;
use fa617nt_telemetry::{Feed, GpuMode};
use std::{collections::BTreeMap, path::PathBuf};
mod config;

type Values = BTreeMap<String, String>;
#[derive(Default)]
pub struct Profile {
    pub name: String,
    pub saved: Values,
    pub draft: Values,
    pub previous: Values,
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
        if key == "CPU · Governor" && value == "performance" {
            self.draft.remove("CPU · EPP");
        }
        if value.trim().is_empty() {
            self.draft.remove(&key);
        } else {
            self.draft.insert(key, value);
        }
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
    fn clear(&mut self, key: Option<String>) {
        self.undo = Some(self.saved.clone());
        if let Some(key) = key {
            self.saved.remove(&key);
        } else {
            self.saved.clear();
        }
    }
    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }
}
pub const BUILTINS: [&str; 3] = ["Power saver", "Balanced", "Performance"];
pub struct Profiles {
    pub list: Vec<Profile>,
    pub active: usize,
    pub selected: usize,
    pub fallback: usize,
    pub editing: String,
}
impl Default for Profiles {
    fn default() -> Self {
        Self {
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
    Delete,
    Clear(Option<String>),
    Undo,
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
    pub fn manage(&mut self, op: Manage) -> &'static str {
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
                    if self.list.iter().all(|p| p.name != name) {
                        break;
                    }
                    name = format!("{base} {n}");
                }
                self.list.push(Profile::new(name, saved));
                self.inspect(self.list.len() - 1);
            }
            Rename => {
                let name = self.editing.trim();
                if !valid_name(name)
                    || self
                        .list
                        .iter()
                        .enumerate()
                        .any(|(j, p)| j != i && p.name.eq_ignore_ascii_case(name))
                {
                    return "Choose a unique name with 1–32 printable characters.";
                }
                self.list[i].name = name.to_owned();
                self.inspect(i)
            }
            Default => self.fallback = i,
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
            Clear(key) => {
                self.list[i].clear(key);
                return "Saved settings cleared. Hardware and unsaved edits are unchanged.";
            }
            Undo => {
                if let Some(old) = self.list[i].undo.take() {
                    self.list[i].saved = old;
                }
            }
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
    pub profiles: Profiles,
    pub hz: u8,
    pub telemetry: Feed,
    pub quick: Quick,
    pub gpu_preview: Option<(GpuMode, GpuMode)>,
    pub recording: Option<String>,
    pub notice: String,
    pub error: Option<String>,
    path: Option<PathBuf>,
}
impl Default for Session {
    fn default() -> Self {
        Self {
            profiles: Profiles::default(),
            hz: 2,
            telemetry: Feed::default(),
            quick: Quick::default(),
            gpu_preview: None,
            recording: None,
            notice: String::new(),
            error: None,
            path: None,
        }
    }
}
impl Session {
    pub fn edit(&mut self, key: String, value: String) {
        self.notice.clear();
        if !value.chars().any(char::is_control) {
            self.profiles.current_mut().edit(key, value);
        }
    }
    pub fn save_one(&mut self, key: String, value: String) {
        let p = self.profiles.current_mut();
        if !key.starts_with("Cooling · ") {
            p.edit(key.clone(), value.clone());
        }
        p.save(key, value);
        self.saved();
    }
    pub fn save_keyboard(&mut self, entries: Vec<(String, String)>) {
        let p = self.profiles.current_mut();
        p.saved.retain(|key, _| !key.starts_with("Keyboard · "));
        p.undo = None;
        for (key, value) in entries {
            p.save(key, value);
        }
        self.saved();
    }
    pub fn save_group(&mut self, group: &str) {
        let p = self.profiles.current_mut();
        // Only explicitly requested values are merged. Removing a saved setting is a separate action.
        for (key, value) in p.draft.clone() {
            if key.starts_with(group) {
                p.save(key, value);
            }
        }
        if group == "CPU · "
            && p.saved
                .get("CPU · Governor")
                .is_some_and(|s| s == "performance")
        {
            p.saved.remove("CPU · EPP");
        }
        self.saved();
    }
    pub fn reset_group(&mut self, group: &str, load: bool) {
        self.notice.clear();
        let p = self.profiles.current_mut();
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
    fn saved(&mut self) {
        self.notice = format!(
            "Saved to {} · Hardware unchanged",
            self.profiles.current().name
        );
        self.persist();
    }
}
