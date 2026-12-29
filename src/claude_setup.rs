//! The in-app "Install Claude Code" flow behind the `claude`-missing startup
//! notice.
//!
//! frms drives every agent pane through the `claude` CLI, which ships via npm
//! (not a distro package), so a fresh machine won't have it. The notice offers a
//! one-click install: this runs `scripts/setup-claude.sh` (embedded in the
//! binary) with `FRMS_USER_LOCAL=1`, which fetches Node.js + Claude Code into
//! `~/.frms` and symlinks them into `~/.local/bin` — no root, no reboot, nothing
//! touched outside the user's home. Works the same natively and inside the
//! Flatpak (routed to the host via [`crate::port::spawn`]), and on any distro,
//! so we don't need the system package manager (which would need sudo, and on an
//! atomic host an rpm-ostree layer + reboot).
//!
//! Sign-in is deliberately left to the first Build pane: the script skips the
//! interactive login when its stdin isn't a TTY (it always is here, since we
//! feed the script in on stdin), and `claude`'s own first run prompts for it.

use std::io::Write;
use std::process::{Command, Stdio};

/// The setup script, baked into the binary so the install needs no file on disk
/// (the Flatpak doesn't ship `frms-setup-claude` to the host).
const SETUP_SCRIPT: &str = include_str!("../scripts/setup-claude.sh");

/// `Ok(log)` on success, `Err(log-or-reason)` on failure — the combined
/// stdout+stderr either way, for the notice to show.
pub type InstallResult = Result<String, String>;

/// In-progress UI state the `claude`-missing notice renders while/after an
/// install. Success isn't represented: on success frms marks `claude` installed
/// and the notice's view gate closes on its own.
pub enum Install {
    /// The install is running (download + npm).
    Running,
    /// It failed; the string is the combined log / reason to show.
    Failed(String),
}

/// Run the user-local install off the UI thread.
pub async fn install() -> InstallResult {
    tokio::task::spawn_blocking(install_sync)
        .await
        .unwrap_or_else(|_| Err("the installer was interrupted".into()))
}

fn install_sync() -> InstallResult {
    // `bash -s` reads the script from stdin. FRMS_USER_LOCAL=1 selects the
    // no-root, user-local path in the script. Inside a Flatpak this is routed
    // to the host (where node/npm/curl and the user's ~/.local live); natively
    // it runs directly. The env is passed both as `--env=` (what the host
    // command sees under flatpak-spawn) and `.env()` (the native path).
    let env = [("FRMS_USER_LOCAL".to_string(), "1".to_string())];
    let (prog, lead) = crate::port::spawn::host_env("bash", &env);

    let mut child = Command::new(&prog)
        .args(&lead)
        .arg("-s")
        .env("FRMS_USER_LOCAL", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("couldn't start the installer: {e}"))?;

    // Feed the script, then drop stdin so bash sees EOF and runs.
    {
        let mut stdin = child.stdin.take().ok_or("installer stdin unavailable")?;
        stdin
            .write_all(SETUP_SCRIPT.as_bytes())
            .map_err(|e| format!("couldn't send the install script: {e}"))?;
    }

    let out = child
        .wait_with_output()
        .map_err(|e| format!("the installer did not complete: {e}"))?;

    let mut log = String::from_utf8_lossy(&out.stdout).into_owned();
    let err = String::from_utf8_lossy(&out.stderr);
    if !err.trim().is_empty() {
        if !log.is_empty() && !log.ends_with('\n') {
            log.push('\n');
        }
        log.push_str(&err);
    }

    if out.status.success() {
        Ok(log)
    } else if log.trim().is_empty() {
        Err("the installer failed (no output)".into())
    } else {
        Err(log)
    }
}
