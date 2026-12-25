//! Read-through cache with one lifetime per scheduled poll. A failed read is
//! memoized too. No filesystem adapter exposes an open-for-write operation.
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock},
};

use super::{DGPU, IGPU, Mode};

// A class alias can point at the same monitor as the PCI reader. Identify
// the device from the resolved path before opening even the name attribute.
fn gpu_monitor(file: &Path) -> Option<&'static str> {
    let owner = file
        .ancestors()
        .find(|p| p.ends_with("hwmon"))?
        .parent()?
        .file_name()?;
    [IGPU, DGPU]
        .into_iter()
        .find(|pci| Path::new(pci).file_name() == Some(owner))
}

type Files = BTreeMap<String, String>;
type ResultOf<T> = Result<T, String>;
type Cell<T> = Arc<OnceLock<ResultOf<T>>>;
struct Cache<T>(Mutex<HashMap<String, Cell<T>>>);

impl<T> Default for Cache<T> {
    fn default() -> Self {
        Self(Mutex::new(HashMap::new()))
    }
}

impl<T: Clone> Cache<T> {
    fn once(&self, key: &str, read: impl FnOnce() -> ResultOf<T>) -> ResultOf<T> {
        let cell = self
            .0
            .lock()
            .unwrap()
            .entry(key.into())
            .or_default()
            .clone();
        cell.get_or_init(read).clone()
    }
}

#[derive(Default)]
pub(super) struct Scan {
    root: Option<PathBuf>,
    memory: Option<Files>,
    aliases: Cache<PathBuf>,
    files: Cache<Vec<u8>>,
    dirs: Cache<Vec<String>>,
    #[cfg(test)]
    calls: Mutex<HashMap<String, usize>>,
}

impl Scan {
    pub(super) fn new(mode: &Mode, tick: u64) -> Self {
        match mode {
            Mode::Live => Self::default(),
            Mode::Fixture(path) => Self {
                root: Some(path.clone()),
                ..Self::default()
            },
            Mode::Simulation => Self {
                memory: Some(super::simulation::files(tick)),
                ..Self::default()
            },
        }
    }

    #[cfg(test)]
    pub(super) fn fixture(files: &[(&str, &str)]) -> Self {
        Self {
            memory: Some(
                files
                    .iter()
                    .map(|(k, v)| (k.to_string(), v.to_string()))
                    .collect(),
            ),
            ..Self::default()
        }
    }

    fn path(&self, raw: &str) -> ResultOf<PathBuf> {
        if let Some(root) = &self.root {
            let path = root
                .join(raw.trim_start_matches('/'))
                .canonicalize()
                .map_err(|e| e.to_string())?;
            if !path.starts_with(root) {
                return Err("Outside the fixture root".into());
            }
            Ok(path)
        } else {
            Ok(PathBuf::from(raw))
        }
    }

    pub(super) fn file_status(&self, path: &str) -> ResultOf<String> {
        if let Some(files) = &self.memory {
            return Ok(if files.contains_key(path) {
                "Present"
            } else {
                "Missing"
            }
            .into());
        }
        let p = if let Some(root) = &self.root {
            root.join(path.trim_start_matches('/'))
        } else {
            PathBuf::from(path)
        };
        match fs::symlink_metadata(p) {
            Ok(meta) if meta.is_file() || meta.is_symlink() => Ok("Present".into()),
            Ok(_) => Err("Unexpected file type".into()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok("Missing".into()),
            Err(e) => Err(e.to_string()),
        }
    }

    pub(super) fn read(&self, path: &str) -> ResultOf<String> {
        let bytes = self.bytes(path)?;
        let s = std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())?
            .trim();
        if s.is_empty() {
            Err("Empty reading".into())
        } else {
            Ok(s.to_owned())
        }
    }

    // EFI variables contain a binary attribute header and payload. Decode
    // text only on request so both forms share one cached read per poll.
    pub(super) fn bytes(&self, path: &str) -> ResultOf<Vec<u8>> {
        // A class symlink and a PCI/platform path can be the same sensor.
        // Multiple logical CPUs can also point at one frequency policy.
        let resolved =
            if self.memory.is_none() && (path.contains("/hwmon/") || path.contains("/cpufreq/")) {
                Some(self.aliases.once(path, || {
                    let p = self.path(path)?;
                    if self.root.is_some() {
                        Ok(p)
                    } else {
                        p.canonicalize().map_err(|e| e.to_string())
                    }
                })?)
            } else {
                None
            };
        if path.starts_with("/sys/class/hwmon/")
            && let Some(pci) = resolved.as_deref().and_then(gpu_monitor)
            && self.read(&format!("{pci}/power/runtime_status"))? != "active"
        {
            return Err("GPU monitor is inactive".into());
        }
        let key = resolved.as_deref().and_then(Path::to_str).unwrap_or(path);
        self.files.once(key, || {
            #[cfg(test)]
            {
                *self.calls.lock().unwrap().entry(key.into()).or_default() += 1;
            }
            if let Some(files) = &self.memory {
                return files
                    .get(path)
                    .map(|s| s.as_bytes().to_vec())
                    .ok_or_else(|| "Missing fixture field".into());
            }
            let file = match resolved.as_ref() {
                Some(p) => p.clone(),
                None => self.path(path)?,
            };
            fs::read(file).map_err(|e| e.to_string())
        })
    }

    pub(super) fn list(&self, path: &str) -> ResultOf<Vec<String>> {
        self.dirs.once(path, || {
            if let Some(files) = &self.memory {
                let prefix = format!("{path}/");
                let names = files
                    .keys()
                    .filter_map(|s| s.strip_prefix(&prefix)?.split('/').next())
                    .map(String::from)
                    .collect::<BTreeSet<_>>();
                if names.is_empty() {
                    return Err("Directory unavailable".into());
                }
                return Ok(names.into_iter().collect());
            }
            let mut result = Vec::new();
            for entry in fs::read_dir(self.path(path)?).map_err(|e| e.to_string())? {
                let name = entry.map_err(|e| e.to_string())?.file_name();
                if let Ok(name) = name.into_string() {
                    result.push(name);
                }
            }
            result.sort();
            Ok(result)
        })
    }

    pub(super) fn number(&self, path: &str) -> ResultOf<f64> {
        self.read(path)?
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(|| "Invalid number".into())
    }

    pub(super) fn integer(&self, path: &str) -> ResultOf<u64> {
        self.read(path)?
            .parse::<u64>()
            .map_err(|_| "Invalid unsigned integer".into())
    }

    #[cfg(test)]
    pub(super) fn calls(&self, path: &str) -> usize {
        self.calls.lock().unwrap().get(path).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_alias_respects_gpu_runtime_status_before_opening_name() {
        let alias = "/sys/class/hwmon/hwmon7/name";
        for pci in [IGPU, DGPU] {
            let name = format!("{pci}/hwmon/hwmon7/name");
            let status = format!("{pci}/power/runtime_status");
            for state in [Some("active"), Some("suspended"), None] {
                let scan = Scan::default();
                scan.aliases
                    .once(alias, || Ok(PathBuf::from(&name)))
                    .unwrap();
                let _ = scan.files.once(&status, || {
                    state.map(|s| s.as_bytes().to_vec()).ok_or("missing".into())
                });
                scan.files.once(&name, || Ok(b"amdgpu".to_vec())).unwrap();
                assert_eq!(scan.read(alias).is_ok(), state == Some("active"));
            }
        }
        assert!(
            gpu_monitor(Path::new(
                "/sys/devices/platform/asus-nb-wmi/hwmon/hwmon4/name"
            ))
            .is_none()
        );
    }
}
