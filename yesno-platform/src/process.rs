//! Whether a process id still names a running process.

/// Whether `pid` names a running process, as far as this process can tell.
///
/// **Every ambiguity answers "live".** The caller is deciding whether a reader
/// that recorded this pid has gone, and declaring a live reader gone is the
/// data-losing direction. So a process that exists but may not be signalled or
/// opened by this user is live.
///
/// - Unix: `kill( pid, 0 )`, which sends nothing. Success or `EPERM` means the
///   process exists.
/// - Windows: `OpenProcess` refusing with `ERROR_INVALID_PARAMETER` means no
///   such process. Any other refusal, typically access denied for another
///   user's process, answers live, for the reason `EPERM` does. A process that
///   has exited but whose handle is still held somewhere opens successfully, so
///   its exit code decides.
///
/// Pid 0, and a pid the platform cannot represent, answer "not live".
pub fn is_live(pid: u64) -> bool {
    crate::sys::process_is_live(pid)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_is_live_and_impossible_pids_are_not() {
        assert!(is_live(std::process::id() as u64));
        assert!(!is_live(0));
        assert!(!is_live(u64::MAX));
    }

    /// A child that has been waited for is gone. Asserted while `child` still
    /// holds its handle: on Windows that keeps the pid from being reused and
    /// takes the exit-code branch, and on Unix the pid was reaped by `wait`.
    #[test]
    fn a_reaped_child_is_not_live() {
        let mut child = if cfg!(windows) {
            std::process::Command::new("cmd")
                .args(["/C", "exit 0"])
                .spawn()
        } else {
            std::process::Command::new("true").spawn()
        }
        .unwrap();
        let pid = child.id() as u64;
        child.wait().unwrap();
        // A reused pid would answer live, which is the safe direction and would
        // fail this test rather than hide a bug.
        assert!(!is_live(pid));
        drop(child);
    }
}
