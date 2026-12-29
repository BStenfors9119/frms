use super::Sys;
use crate::port::api::Startup;
use std::fs::OpenOptions;
use std::os::unix::io::{AsRawFd, IntoRawFd};

impl Startup for Sys {
    fn ensure_std_streams() {
        // `open(2)` always returns the lowest-numbered free descriptor. So
        // opening the null device repeatedly fills any closed slot among
        // 0/1/2 in order: a handle that lands on 0/1/2 is leaked on purpose
        // (via `into_raw_fd`, which skips the `close` in `File`'s `Drop`) so
        // the descriptor stays occupied pointing at /dev/null. The first
        // handle that lands at fd >= 3 means 0/1/2 are all open now — drop it
        // (closing fd >= 3) and stop.
        //
        // Bounded by construction: at most three descriptors are ever <= 2, so
        // at most three iterations leak before one lands at >= 3 (or the open
        // fails, e.g. no /dev/null, in which case there's nothing to do).
        loop {
            match OpenOptions::new().read(true).write(true).open("/dev/null") {
                Ok(f) if f.as_raw_fd() <= 2 => {
                    let _ = f.into_raw_fd();
                }
                _ => break,
            }
        }
    }
}
