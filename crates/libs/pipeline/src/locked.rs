//! A step on a folder just written, tried again while another process holds one of its files.

use std::io;
use std::time::Duration;

/// `step` retried while it fails with `PermissionDenied` — 20 attempts,
/// 100 ms apart: on Windows a folder whose files were just written can stay
/// open for a moment in another process (an antivirus scan holds it
/// briefly), and the work done should not be lost to a lock that clears by
/// itself. Any other error kind returns at once.
pub fn retry_while_locked(mut step: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for attempt in 1..=20 {
        match step() {
            Err(error) if error.kind() == io::ErrorKind::PermissionDenied && attempt < 20 => {
                std::thread::sleep(Duration::from_millis(100));
            }
            result => return result,
        }
    }
    unreachable!("every attempt returns or retries")
}

#[cfg(test)]
mod tests {
    use super::*;

    // The lock is dropped by the step itself after its first refusal, not by a
    // thread after a delay: a delayed release raced the 1.9 s retry window and
    // lost it on a loaded machine.
    #[cfg(windows)]
    #[test]
    fn a_locked_rename_is_retried_until_the_lock_clears() {
        use std::fs;
        use std::os::windows::fs::OpenOptionsExt;

        let root = test_scratch::fresh(&test_scratch::build_folder(), "locked_once");
        fs::create_dir_all(root.join("staging")).unwrap();
        let held = root.join("staging/held.txt");
        fs::write(&held, b"held").unwrap();
        let mut lock = Some(
            fs::File::options()
                .read(true)
                .share_mode(0)
                .open(&held)
                .unwrap(),
        );
        let mut attempts = 0;

        retry_while_locked(|| {
            attempts += 1;
            let renamed = fs::rename(root.join("staging"), root.join("output"));
            if renamed.is_err() {
                drop(lock.take());
            }
            renamed
        })
        .unwrap();
        assert_eq!(attempts, 2, "refused while locked, then renamed");
        assert_eq!(fs::read(root.join("output/held.txt")).unwrap(), b"held");
    }

    #[test]
    fn any_other_error_returns_at_once() {
        let mut attempts = 0;
        let error = retry_while_locked(|| {
            attempts += 1;
            Err(io::ErrorKind::NotFound.into())
        })
        .unwrap_err();
        assert_eq!((attempts, error.kind()), (1, io::ErrorKind::NotFound));
    }
}
