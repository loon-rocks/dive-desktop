use std::ffi::OsStr;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const VAR: &str = "LOON_DIVE_LOG";
const ROTATE_BYTES: u64 = 10 * 1024 * 1024;

pub fn default_path(home: &Path) -> PathBuf {
    home.join("Library/Logs/cool.davis.loondive/dev.log")
}

pub fn resolve(value: Option<&OsStr>, debug: bool, home: Option<&Path>) -> Option<PathBuf> {
    match value {
        Some(value) if value.is_empty() || value == "off" => None,
        Some(value) => Some(graph_config::expand_tilde(Path::new(value))),
        None if debug => home.map(default_path),
        None => None,
    }
}

pub fn start() {
    let home = dirs::home_dir();
    let Some(path) = resolve(
        std::env::var_os(VAR).as_deref(),
        cfg!(debug_assertions),
        home.as_deref(),
    ) else {
        return;
    };
    match open(&path).and_then(|file| tee(&file).map(|_| file)) {
        Ok(_) => eprintln!("Loon Dive is logging to {}", path.display()),
        Err(error) => eprintln!("Loon Dive can't log to {}: {error}", path.display()),
    }
}

fn open(path: &Path) -> std::io::Result<File> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let rotate = std::fs::metadata(path).is_ok_and(|meta| meta.len() > ROTATE_BYTES);
    let mut file = OpenOptions::new()
        .create(true)
        .append(!rotate)
        .write(true)
        .truncate(rotate)
        .open(path)?;
    let started = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default();
    writeln!(
        file,
        "==== Loon Dive pid {} started at unix {started} ====",
        std::process::id()
    )?;
    Ok(file)
}

#[cfg(unix)]
fn tee(log: &File) -> std::io::Result<()> {
    use std::io::Read;
    use std::os::fd::FromRawFd;

    for fd in [libc::STDOUT_FILENO, libc::STDERR_FILENO] {
        let original = unsafe { libc::dup(fd) };
        if original < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mut ends = [0; 2];
        if unsafe { libc::pipe(ends.as_mut_ptr()) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        if unsafe { libc::dup2(ends[1], fd) } < 0 {
            return Err(std::io::Error::last_os_error());
        }
        unsafe { libc::close(ends[1]) };
        let mut reader = unsafe { File::from_raw_fd(ends[0]) };
        let mut terminal = unsafe { File::from_raw_fd(original) };
        let mut log = log.try_clone()?;
        std::thread::spawn(move || {
            let mut buffer = [0u8; 8192];
            while let Ok(read) = reader.read(&mut buffer) {
                if read == 0 {
                    break;
                }
                let _ = terminal.write_all(&buffer[..read]);
                let _ = log.write_all(&buffer[..read]);
            }
        });
    }
    Ok(())
}

#[cfg(not(unix))]
fn tee(_: &File) -> std::io::Result<()> {
    Err(std::io::Error::other(
        "logging to a file needs macOS or Linux",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_builds_log_by_default_and_release_builds_only_when_asked() {
        let home = Path::new("/Users/me");
        assert_eq!(
            resolve(None, true, Some(home)),
            Some(home.join("Library/Logs/cool.davis.loondive/dev.log"))
        );
        assert_eq!(resolve(None, false, Some(home)), None);
        assert_eq!(
            resolve(Some(OsStr::new("/tmp/loon.log")), false, Some(home)),
            Some(PathBuf::from("/tmp/loon.log"))
        );
    }

    #[test]
    fn off_or_empty_turns_logging_off() {
        let home = Path::new("/Users/me");
        assert_eq!(resolve(Some(OsStr::new("off")), true, Some(home)), None);
        assert_eq!(resolve(Some(OsStr::new("")), true, Some(home)), None);
    }

    #[test]
    fn opening_appends_a_header_per_launch() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("logs/dev.log");
        drop(open(&path).unwrap());
        drop(open(&path).unwrap());
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.matches("==== Loon Dive pid").count(), 2, "{text}");
    }
}
