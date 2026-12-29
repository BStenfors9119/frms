//! Routing child-process spawns through the host when frms runs inside a
//! Flatpak sandbox.
//!
//! frms drives host tools — the `claude`/`devin` CLIs, `curl`, a Chromium
//! browser, `wl-copy`, `ssh`, `cloud-sql-proxy` — by spawning them. Inside a
//! Flatpak those binaries are not on the sandbox `PATH`; the sandbox reaches
//! them with `flatpak-spawn --host` (granted by `--talk-name=org.freedesktop.Flatpak`
//! in the manifest). Outside a Flatpak — the ordinary native / `.deb` / `.rpm`
//! install — spawns run directly, with **zero** change in behaviour.
//!
//! This module is the single choke-point: every site that spawns a *host* tool
//! builds its command through [`host`] (or [`host_env`]), so the Flatpak-vs-native
//! split lives in exactly one place.
//!
//! What `flatpak-spawn --host` does and does not carry (verified on the target):
//! - **cwd**: inherited from the `flatpak-spawn` process, so `.current_dir()` /
//!   `.cwd()` keep working — no translation needed.
//! - **stdio**: forwarded, so pipes / `Stdio::piped()` keep working.
//! - **host session env**: the host command already inherits the host login
//!   environment (`PATH`, `HOME`, `WAYLAND_DISPLAY`, `DISPLAY`, `XDG_RUNTIME_DIR`,
//!   `DBUS_SESSION_BUS_ADDRESS`), so display / clipboard / browser tools work
//!   without any help.
//! - **the sandbox's own env is NOT forwarded**: any variable frms sets *for the
//!   child* — the scp `SSHPASS`, the PTY `TERM`/`COLORTERM` — must be passed here
//!   via [`host_env`] and is injected as `--env=K=V`.
//!
//! This file is deliberately free of `cfg`: `in_flatpak()` is a runtime check
//! that is simply always false on a non-Flatpak platform, so no platform seam is
//! needed and the native path is a true no-op everywhere.

use std::sync::OnceLock;

/// True when frms is running inside a Flatpak sandbox. Detected once from the
/// `/.flatpak-info` file the runtime always mounts into the sandbox, then cached.
pub fn in_flatpak() -> bool {
    static IN: OnceLock<bool> = OnceLock::new();
    *IN.get_or_init(|| std::path::Path::new("/.flatpak-info").exists())
}

/// `(program, leading_args)` for running host tool `program` directly (native)
/// or via `flatpak-spawn --host` (Flatpak). No extra child environment.
///
/// Callers build their `Command` / `CommandBuilder` with the returned program,
/// push the leading args, then push the tool's own args:
///
/// ```ignore
/// let (prog, lead) = crate::port::spawn::host("curl");
/// let mut cmd = std::process::Command::new(prog);
/// cmd.args(&lead);
/// cmd.args(["-sS", url]);
/// ```
///
/// Outside a Flatpak this returns `(program, [])`, so `cmd.args(&lead)` is a
/// no-op and behaviour is byte-for-byte unchanged.
pub fn host(program: &str) -> (String, Vec<String>) {
    host_env(program, &[])
}

/// Like [`host`], but also carries child-environment variables the tool needs.
///
/// `envs` are injected as `--env=K=V` ahead of the program in a Flatpak. The
/// caller should *also* apply them with `.env()` for the native path (where
/// `host_env` injects nothing); the redundant `.env()` on the `flatpak-spawn`
/// process in a Flatpak is harmless, as that env is not what the host command
/// sees — only `--env=` reaches it.
pub fn host_env(program: &str, envs: &[(String, String)]) -> (String, Vec<String>) {
    if !in_flatpak() {
        return (program.to_string(), Vec::new());
    }
    let mut lead = Vec::with_capacity(2 + envs.len());
    lead.push("--host".to_string());
    for (k, v) in envs {
        lead.push(format!("--env={k}={v}"));
    }
    lead.push(program.to_string());
    ("flatpak-spawn".to_string(), lead)
}
