use super::Sys;
use crate::port::api::Shell;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Whether `cmd` resolves on the **host** PATH, probed via `flatpak-spawn --host`
/// and cached. Used only inside a Flatpak, where the sandbox PATH is not the
/// host's and the tools frms drives (`claude`, `devin`, `node`, `cloud-sql-proxy`)
/// live on the host. `command -v` is a POSIX builtin; the host `sh` inherits the
/// host login PATH (so an npm/nvm-installed `claude` is found). Cached because
/// `on_path` is called from view/render paths — one `flatpak-spawn` per binary,
/// not per frame. (A tool installed mid-session is picked up on restart, exactly
/// as frms' own "restart frms" guidance already tells the user.)
static HOST_PATH_CACHE: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();

fn host_path_cache() -> &'static Mutex<HashMap<String, bool>> {
    HOST_PATH_CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn host_on_path(cmd: &str) -> bool {
    let cache = host_path_cache();
    if let Ok(c) = cache.lock() {
        if let Some(&hit) = c.get(cmd) {
            return hit;
        }
    }
    let found = std::process::Command::new("flatpak-spawn")
        .args(["--host", "sh", "-c", "command -v \"$1\" >/dev/null 2>&1", "frms", cmd])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if let Ok(mut c) = cache.lock() {
        c.insert(cmd.to_string(), found);
    }
    found
}

impl Shell for Sys {
    fn login_shell() -> (String, Vec<String>) {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        (shell, Vec::new())
    }

    fn guidance_shell(lines: &[&str]) -> (String, Vec<String>) {
        // Single-quote a string for safe inclusion in a `sh -c` script: wrap in
        // quotes and replace each embedded quote with the '\'' idiom.
        fn sq(s: &str) -> String {
            format!("'{}'", s.replace('\'', "'\\''"))
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        let script = format!(
            "printf '%s\\n' {}; exec {}",
            lines.iter().map(|l| sq(l)).collect::<Vec<_>>().join(" "),
            sq(&shell),
        );
        ("/bin/sh".to_string(), vec!["-c".to_string(), script])
    }

    fn install_shell(command: &str) -> (String, Vec<String>) {
        // Single-quote a string for safe inclusion in a `sh -c` script.
        fn sq(s: &str) -> String {
            format!("'{}'", s.replace('\'', "'\\''"))
        }
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_string());
        // Run the install command, print a divider, then hand off to an
        // interactive login shell so the user lands ready to sign in. The
        // command itself is *not* quoted — it's meant to be interpreted by the
        // shell (pipes, redirects); only the trailing `exec <shell>` is quoted.
        let script = format!(
            "{command}; printf '\\n%s\\n' '--- install finished; you can sign in now ---'; exec {}",
            sq(&shell),
        );
        ("/bin/sh".to_string(), vec!["-c".to_string(), script])
    }

    fn terminal_env() -> Vec<(String, String)> {
        // CommandBuilder inherits the parent env verbatim and sets no TERM of
        // its own. When the IDE is launched from a desktop entry (rather than a
        // shell), TERM is unset — children then assume a dumb terminal: no
        // colour anywhere, and terminfo users like `clear` fail outright. So
        // advertise the same xterm flavor children saw when the IDE was run
        // from a terminal during development.
        vec![
            ("TERM".to_string(), "xterm-256color".to_string()),
            ("COLORTERM".to_string(), "truecolor".to_string()),
        ]
    }

    fn on_path(cmd: &str) -> bool {
        // Inside a Flatpak the sandbox PATH is not the host's, and the tools
        // frms drives live on the host — probe there, or every agent pane would
        // wrongly report its CLI missing and fall back to the install shell.
        if crate::port::spawn::in_flatpak() {
            return host_on_path(cmd);
        }
        std::env::var_os("PATH").is_some_and(|paths| {
            std::env::split_paths(&paths)
                .any(|dir| std::fs::metadata(dir.join(cmd)).map(|m| m.is_file()).unwrap_or(false))
        })
    }

    fn forget_on_path(cmd: &str) {
        // Only the Flatpak host-PATH probe caches; drop the entry so the next
        // on_path re-probes the host (the native path reads $PATH live anyway).
        if let Ok(mut c) = host_path_cache().lock() {
            c.remove(cmd);
        }
    }
}
