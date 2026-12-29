//! The platform contract.
//!
//! Each OS module (`unix/`, `windows/`) implements every trait defined here on
//! its own [`Sys`](super) handle. Because the traits are shared, the compiler
//! rejects a Windows build that is missing a method the Unix side has (and
//! vice-versa) — the two platforms can never silently drift out of sync.
//!
//! This file, plus the two `#[cfg_attr]` lines in [`mod.rs`](super), is the
//! entire cross-platform surface of frms. Behaviour lives in the OS modules;
//! `cfg` lives only in `mod.rs`.

use std::path::PathBuf;

/// Filesystem locations for frms' per-user data.
///
/// These return directories, they do not create them — callers `create_dir_all`
/// as needed, matching the previous inline `$HOME/.frms` behaviour.
pub trait Dirs {
    /// The user's home directory: `$HOME` on unix, `%USERPROFILE%` on Windows.
    fn home() -> Option<PathBuf>;
    /// frms' config dir: `$HOME/.frms` on unix, `%APPDATA%\frms` on Windows.
    fn config() -> Option<PathBuf>;
    /// frms' cache dir: `$HOME/.cache/frms` on unix, `%LOCALAPPDATA%\frms` on Windows.
    fn cache() -> Option<PathBuf>;
}

/// One-time process fixups that must run before frms spawns any child process.
pub trait Startup {
    /// Guarantee file descriptors 0, 1 and 2 are open.
    ///
    /// A GUI process launched from a desktop environment can start with
    /// stdin/stdout/stderr closed. When such a process later forks+execs a
    /// child with piped stdio, libstd's internal CLOEXEC error-reporting pipe
    /// can be assigned fd 0/1/2 and is then clobbered by the child's own
    /// `dup2` stdio setup — so the write-back fails and the child aborts with
    /// `fatal runtime error: assertion failed: output.write(&bytes).is_ok()`.
    /// Occupying 0/1/2 up front (pointing them at the null device) prevents it.
    /// Idempotent and best-effort: a slot already open is left untouched.
    fn ensure_std_streams();
}

/// Spawning shells and locating executables — everything about *how* frms runs
/// child programs in its PTYs.
pub trait Shell {
    /// The interactive login shell as `(program, args)`. `$SHELL`/`/bin/sh` on
    /// unix; `%ComSpec%`/`cmd.exe` on Windows. Args are usually empty but exist
    /// so a shell that needs flags (e.g. PowerShell) can supply them.
    fn login_shell() -> (String, Vec<String>);

    /// A `(program, args)` that prints each line of `lines`, then hands the
    /// user an interactive shell. Used for the agent-pane fallback shown when
    /// the `claude` CLI isn't installed. Each platform builds this in its own
    /// shell language (`sh -c 'printf …; exec …'` vs `cmd /c "echo …& cmd"`).
    fn guidance_shell(lines: &[&str]) -> (String, Vec<String>);

    /// A `(program, args)` that runs the one-shot install `command`, then drops
    /// the user into an interactive shell so they can see the result and sign
    /// in. Drives the Profile tab's "Install" button. `command` is a full shell
    /// line (may contain pipes) run by the platform shell — `sh -c 'CMD; exec
    /// $SHELL'` on unix, `cmd /c "CMD & cmd"` on Windows.
    fn install_shell(command: &str) -> (String, Vec<String>);

    /// Extra environment variables every PTY child should inherit. `TERM` /
    /// `COLORTERM` on unix so children emit colour; empty on Windows, where the
    /// ConPTY provides the capability and native consoles ignore `TERM`.
    fn terminal_env() -> Vec<(String, String)>;

    /// Whether `cmd` resolves to an executable on `PATH`. Honours `PATHEXT` on
    /// Windows (so `claude` matches `claude.cmd`/`claude.exe`).
    fn on_path(cmd: &str) -> bool;

    /// Drop any cached [`on_path`](Self::on_path) result for `cmd`, so the next
    /// probe re-checks. Needed after frms installs a tool mid-session (the
    /// in-app Claude Code installer), since the Flatpak host-PATH probe caches.
    /// Default is a no-op — only the caching (unix/Flatpak) impl overrides it.
    fn forget_on_path(_cmd: &str) {}
}

/// System clipboard access, off the UI thread.
///
/// frms deliberately shells out rather than using iced's built-in clipboard
/// (see `unix/clipboard.rs` for the Wayland deadlock that forced this); the
/// Windows impl follows the same shell-out shape via `clip.exe` / `Get-Clipboard`.
#[allow(async_fn_in_trait)] // crate-internal trait, only ever called directly
pub trait Clipboard {
    /// Read the clipboard, or `None` when empty / no backend is available.
    async fn read() -> Option<String>;
    /// Write `text` to the clipboard.
    async fn write(text: String);
}

/// One running process's resource usage, as sampled by [`Proc`].
pub struct ProcSample {
    /// Resident set size in KiB.
    pub rss_kb: u64,
    /// CPU utilisation percentage. `0.0` where the platform can't sample it
    /// cheaply (currently Windows).
    pub cpu_pct: f32,
}

/// Inspecting the system process table and memory.
pub trait Proc {
    /// RSS + CPU for every running `claude` process except this one. Empty when
    /// the platform can't enumerate processes.
    fn claude_procs() -> Vec<ProcSample>;
    /// Total physical RAM in KiB, or `0` if unknown.
    fn mem_total_kb() -> u64;
    /// Current working directory of process `pid`, if it can be read cheaply.
    /// `None` when the process is gone or the platform can't inspect it (e.g.
    /// Windows today). Used to persist where a pinned terminal's shell was left.
    fn process_cwd(pid: u32) -> Option<std::path::PathBuf>;
}

/// Filesystem operations whose mechanism differs by platform.
pub trait Fs {
    /// Restrict `path` so only the owning user can read it. Used for files that
    /// hold plaintext credentials. `chmod 600` on unix; on Windows a no-op today
    /// (profile-directory ACLs already exclude other standard users).
    fn restrict_to_owner(path: &std::path::Path);
}

/// A ready-to-spawn command: program, arguments, and extra environment.
pub struct CopyCommand {
    pub program: String,
    pub args:    Vec<String>,
    pub envs:    Vec<(String, String)>,
}

/// Copying local files to a receiver over SSH with password auth. The transport
/// differs by platform: `sshpass + scp` on unix (password in the environment,
/// out of the argv), PuTTY's `pscp -pw` on Windows (no sshpass there).
pub trait Transfer {
    /// Build the command that copies `files` to `dest` on `host` as
    /// `user`/`password` on `port`. `Err` carries a user-facing message when the
    /// platform can't do non-interactive password scp (e.g. no PuTTY on Windows).
    fn scp_command(
        host: &str,
        user: &str,
        password: &str,
        port: u16,
        files: &[std::path::PathBuf],
        dest: &str,
    ) -> Result<CopyCommand, String>;
}

/// Locating a Chromium-family browser for headless CDP / screenshots.
pub trait Browser {
    /// Ordered Chromium-family executables to try launching directly — package
    /// names on unix (`chromium`, `google-chrome`, …); absolute Edge/Chrome
    /// install paths (plus bare names) on Windows. All accept the same
    /// `--headless=new` / `--remote-debugging-port` flags.
    fn chromium_binaries() -> Vec<String>;
}

/// Platform-specific window configuration applied at startup.
pub trait Window {
    /// Apply any platform tweaks to the iced window settings. On Linux this
    /// sets the Wayland app_id / X11 `WM_CLASS` so the window binds to its
    /// `.desktop` launcher; a no-op on other platforms.
    fn configure(settings: &mut iced::window::Settings);
}

/// Desktop notifications — the OS toast/banner frms raises when an agent needs
/// the user's attention while frms isn't the focused window.
///
/// Like the clipboard and networking seams, this shells out rather than linking
/// a notification library: `notify-send` (libnotify) on unix. It is best-effort
/// and fire-and-forget — a missing backend is silently a no-op, never an error
/// the caller has to handle.
pub trait Notify {
    /// Raise a notification titled `summary` with detail `body`. Returns
    /// immediately; the delivery happens off the UI thread.
    fn send(summary: &str, body: &str);
}
