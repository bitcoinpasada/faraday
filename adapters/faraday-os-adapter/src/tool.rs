//! Running one of the system's own programs: no shell, standard input and error closed, killed
//! when it runs past its time.

use std::io::Read;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// The most of a program's output read.
const CAP: u64 = 4096;

/// How often a running program is looked at.
const LOOK: Duration = Duration::from_millis(20);

/// What a program printed when it exits with success before `deadline`; `None` when it cannot be
/// started, fails, or is still running then (it is killed).
#[cfg_attr(windows, allow(dead_code, reason = "the Linux readings run programs"))]
pub(crate) fn output(mut command: Command, deadline: Instant) -> Option<String> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => break,
            Ok(Some(_)) | Err(_) => return None,
            Ok(None) if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            Ok(None) => std::thread::sleep(LOOK),
        }
    }
    let mut out = Vec::new();
    child.stdout.take()?.take(CAP).read_to_end(&mut out).ok()?;
    String::from_utf8(out).ok()
}

/// Runs a program to its end, and says how it ended: `Err` with the exit status or why it could
/// not be started, as the system's detail.
pub(crate) fn status(mut command: Command) -> Result<(), String> {
    match command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
    {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(s.to_string()),
        Err(e) => Err(e.to_string()),
    }
}
