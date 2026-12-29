use super::Sys;
use crate::port::api::Startup;

impl Startup for Sys {
    fn ensure_std_streams() {
        // No-op on Windows. A GUI process receives valid standard handles (or
        // none, which `CreateProcess` handles explicitly), and child-process
        // stdio is wired with `STARTUPINFO` handles rather than inherited unix
        // fd numbers — so libstd's unix fork+exec error-pipe fd collision that
        // this guards against on Unix cannot occur here.
    }
}
