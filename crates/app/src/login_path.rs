use std::ffi::{CStr, OsString};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

const MARKER: &str = "__DIVE_LOGIN_PATH__";
const TIMEOUT: Duration = Duration::from_secs(3);
const FALLBACK_SHELL: &str = "/bin/zsh";

pub fn adopt() {
    let current = std::env::var("PATH").unwrap_or_default();
    let shells = candidate_shells();
    let found = shells
        .iter()
        .find_map(|shell| read_path(shell).map(|path| (shell, path)));
    let merged = match &found {
        Some((shell, path)) => {
            eprintln!("PATH from login shell {}", shell.display());
            merge(&[path.as_str(), current.as_str()])
        }
        None => {
            eprintln!("no login shell gave a PATH; adding common install directories");
            merge(&[current.as_str(), &fallback_dirs().join(":")])
        }
    };
    std::env::set_var("PATH", merged);
}

fn candidate_shells() -> Vec<PathBuf> {
    let mut shells = Vec::new();
    if let Some(shell) = account_shell().or_else(|| std::env::var_os("SHELL").map(PathBuf::from)) {
        shells.push(shell);
    }
    let fallback = PathBuf::from(FALLBACK_SHELL);
    if !shells.contains(&fallback) {
        shells.push(fallback);
    }
    shells
}

fn account_shell() -> Option<PathBuf> {
    let entry = unsafe { libc::getpwuid(libc::getuid()) };
    if entry.is_null() {
        return None;
    }
    let shell = unsafe { (*entry).pw_shell };
    if shell.is_null() {
        return None;
    }
    let bytes = unsafe { CStr::from_ptr(shell) }.to_bytes();
    if bytes.is_empty() {
        return None;
    }
    use std::os::unix::ffi::OsStringExt;
    Some(PathBuf::from(OsString::from_vec(bytes.to_vec())))
}

fn read_path(shell: &Path) -> Option<String> {
    let script = format!(
        "/usr/bin/printf '\\n{MARKER}\\n'; /usr/bin/printenv PATH; /usr/bin/printf '\\n{MARKER}\\n'"
    );
    let mut child = Command::new(shell)
        .args(["-l", "-i", "-c", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        let mut output = String::new();
        let _ = stdout.read_to_string(&mut output);
        let _ = send.send(output);
    });
    let output = receive.recv_timeout(TIMEOUT);
    if output.is_err() {
        eprintln!("login shell {} took over {TIMEOUT:?}", shell.display());
        let _ = child.kill();
    }
    let _ = child.wait();
    extract(&output.ok()?)
}

fn extract(output: &str) -> Option<String> {
    let start = output.find(MARKER)? + MARKER.len();
    let end = start + output[start..].find(MARKER)?;
    let path = output[start..end].trim();
    (!path.is_empty() && !path.contains('\n')).then(|| path.to_string())
}

fn fallback_dirs() -> Vec<String> {
    let mut dirs = vec![
        "/opt/homebrew/bin".to_string(),
        "/usr/local/bin".to_string(),
        "/run/current-system/sw/bin".to_string(),
        "/nix/var/nix/profiles/default/bin".to_string(),
    ];
    if let Ok(user) = std::env::var("USER") {
        dirs.insert(2, format!("/etc/profiles/per-user/{user}/bin"));
    }
    if let Some(home) = dirs::home_dir() {
        dirs.push(home.join(".nix-profile/bin").display().to_string());
        dirs.push(home.join(".local/bin").display().to_string());
    }
    dirs
}

fn merge(paths: &[&str]) -> String {
    let mut seen = Vec::new();
    for dir in paths.iter().flat_map(|path| path.split(':')) {
        if !dir.is_empty() && !seen.contains(&dir) {
            seen.push(dir);
        }
    }
    seen.join(":")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_ignores_shell_noise_around_the_markers() {
        let output =
            format!("Last login: today\nwelcome\n\n{MARKER}\n/a/bin:/usr/bin\n\n{MARKER}\n");
        assert_eq!(extract(&output).as_deref(), Some("/a/bin:/usr/bin"));
    }

    #[test]
    fn extract_rejects_missing_or_empty_output() {
        assert_eq!(extract("no markers"), None);
        assert_eq!(extract(&format!("{MARKER}\n\n{MARKER}")), None);
        assert_eq!(extract(&format!("{MARKER}\n/a\n/b\n{MARKER}")), None);
    }

    #[test]
    fn merge_keeps_first_occurrence_order() {
        assert_eq!(
            merge(&["/a:/b", "/b:/usr/bin::/a"]),
            "/a:/b:/usr/bin".to_string()
        );
    }

    #[test]
    fn reads_path_from_a_posix_shell() {
        let path = read_path(Path::new("/bin/sh")).expect("sh prints PATH");
        assert!(path.contains("/usr/bin"));
    }
}
