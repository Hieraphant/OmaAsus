//! Only the system service can construct Linux transport. The installation
//! directory is set by the service manager, never by an IPC caller.
use super::*;
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

const SMN: &str = "/sys/kernel/ryzen_smu_drv/smn";
const STATE: &str = "/var/lib/omaasus";

/// Consume requests on one serialized worker. Do not register a live
/// transport at all in a physical-execution-disabled build.
pub(super) fn submit(request: Request) -> Result<Report> {
    require_enabled()?;
    Ok(execute(&mut Linux, request))
}
struct Linux;
fn write_once(path: &str, buf: &[u8]) -> Result<()> {
    require_enabled()?;
    let mut f = OpenOptions::new().write(true).open(path)?;
    if f.write(buf)? != buf.len() {
        return Err(Error::new(
            ErrorKind::WriteZero,
            format!("Short device write at {path}"),
        ));
    }
    Ok(())
}

impl Io for Linux {
    fn read(&mut self, path: &str) -> Result<String> {
        Ok(fs::read_to_string(path)?.trim().to_owned())
    }
    fn list(&mut self, path: &str) -> Result<Vec<String>> {
        fs::read_dir(path)?
            .map(|e| Ok(e?.file_name().to_string_lossy().into_owned()))
            .collect()
    }
    fn write(&mut self, path: &str, value: &str) -> Result<()> {
        write_once(path, format!("{value}\n").as_bytes())
            .map_err(|e| Error::new(e.kind(), format!("{path} · {e}")))
    }
    fn ryzen(&mut self, arg: &str) -> Result<String> {
        require_enabled()?;
        ryzen::command(arg)
    }
    fn pmf(&mut self) -> Result<f64> {
        fa617nt_telemetry::read_stt_min().map_err(Error::other)
    }
    fn table_version(&mut self) -> Result<Vec<u8>> {
        fs::read("/sys/kernel/ryzen_smu_drv/pm_table_version")
    }
    fn smn_write(&mut self, data: &[u8]) -> Result<()> {
        write_once(SMN, data)
    }
    fn smn_read(&mut self) -> Result<[u8; 4]> {
        require_enabled()?;
        let mut bytes = [0; 4];
        File::open(SMN)?.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    fn checkpoint(&mut self) -> Result<Option<String>> {
        load(Path::new(STATE))
    }
    fn save_checkpoint(&mut self, value: Option<&str>) -> Result<()> {
        require_enabled()?;
        persist(Path::new(STATE), value)
    }
}
fn load(dir: &Path) -> Result<Option<String>> {
    match fs::read_to_string(dir.join("gpu-mode")) {
        Ok(record) => Ok(Some(record)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn persist(dir: &Path, value: Option<&str>) -> Result<()> {
    let path = dir.join("gpu-mode");
    if let Some(record) = value {
        let tmp = dir.join("gpu-mode.new");
        // The sole serialized writer can discard an interrupted preparation.
        match fs::remove_file(&tmp) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let mut f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)?;
        f.write_all(record.as_bytes())?;
        f.sync_all()?;
        fs::rename(tmp, path)?;
    } else {
        fs::remove_file(path)?;
    }
    File::open(dir)?.sync_all()
}

#[cfg(test)]
#[test]
fn journal_recovers_only_complete_records() {
    let dir = std::env::temp_dir().join(format!("omaasus-journal-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    assert_eq!(load(&dir).unwrap(), None);
    persist(&dir, Some("preparing")).unwrap();
    fs::write(dir.join("gpu-mode.new"), "interrupted").unwrap();
    assert_eq!(load(&dir).unwrap().as_deref(), Some("preparing"));
    persist(&dir, Some("pending")).unwrap();
    assert_eq!(load(&dir).unwrap().as_deref(), Some("pending"));
    persist(&dir, None).unwrap();
    assert!(load(&dir).unwrap().is_none());
    fs::remove_dir(dir).unwrap();
}
