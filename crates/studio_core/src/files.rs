//! File writes that must not leave a half-written file behind, and a folder opened, or a file
//! shown in its folder, in the system's file manager.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Opens `folder` in the system's file manager (`folder_command`), without waiting on it. A
/// file manager that cannot start is a warning in the log: the member still has the folder's
/// path on screen. The browser build has no file manager and only logs the request.
pub fn open_folder(folder: &Path) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        refuse_under_nextest();
        // Not waited on: the file manager runs on its own, and explorer exits with 1 even
        // when it opened the folder.
        if let Err(error) = folder_command(folder).spawn() {
            log::warn!(
                "cannot open the folder {} in the file manager: {error}",
                folder.display()
            );
        }
    }
    #[cfg(target_arch = "wasm32")]
    log::debug!(
        "the browser build has no file manager for {}",
        folder.display()
    );
}

/// A test that reaches the file manager fails instead of opening a window on the desktop.
/// Not `#[cfg(test)]`: the callers are other crates, whose tests build this one without it.
/// Keyed on nextest, which runs the mutation runs (`.cargo/mutants.toml`), where a mutant
/// that turns a click check around would open a window on every frame; `cargo run` and
/// `cargo test` set no `NEXTEST_RUN_ID`.
#[cfg(not(target_arch = "wasm32"))]
fn refuse_under_nextest() {
    if std::env::var_os("NEXTEST_RUN_ID").is_some() {
        panic!("a test reached the file manager");
    }
}

/// The command that opens `folder` in the system's file manager: `explorer` on Windows,
/// `open` on macOS, `xdg-open` elsewhere.
#[cfg(not(target_arch = "wasm32"))]
fn folder_command(folder: &Path) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let folder = explorer_path(folder);
        let mut command = std::process::Command::new("explorer");
        // The `\` that ends a drive's root would escape the closing quote.
        if folder.as_os_str().as_encoded_bytes().ends_with(b"\\") {
            command.arg(folder);
        } else {
            command.raw_arg(quoted(&folder));
        }
        command
    }
    #[cfg(not(windows))]
    {
        let program = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let mut command = std::process::Command::new(program);
        command.arg(folder);
        command
    }
}

/// `path` as explorer can take it, whole and with `\` alone, none of them at its end but for a
/// root's. For a path that holds a `/` or a `..`, or that is relative, explorer opens another
/// folder (Documents, or This PC) and reports nothing. A path the system cannot make whole
/// stays relative.
#[cfg(windows)]
fn explorer_path(path: &Path) -> PathBuf {
    let whole = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    whole.components().collect()
}

/// `path` in quotes, for explorer's command line: it splits an unquoted path at a comma, and
/// the standard quoting adds quotes only for a space.
#[cfg(windows)]
fn quoted(path: &Path) -> std::ffi::OsString {
    let mut quoted = std::ffi::OsString::from("\"");
    quoted.push(path);
    quoted.push("\"");
    quoted
}

/// Opens the folder holding `file` in the system's file manager, with `file` selected where
/// the file manager can select one (`select_command`), without waiting on it. A file manager
/// that cannot start is a warning in the log, as for `open_folder`.
pub fn show_in_folder(file: &Path) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        refuse_under_nextest();
        // Not waited on, as in `open_folder`.
        if let Err(error) = select_command(file).spawn() {
            log::warn!(
                "cannot show the file {} in the file manager: {error}",
                file.display()
            );
        }
    }
    #[cfg(target_arch = "wasm32")]
    log::debug!(
        "the browser build has no file manager for {}",
        file.display()
    );
}

/// The command that shows `file` in its folder: `explorer /select,` on Windows and
/// `open -R` on macOS, which select it; elsewhere `xdg-open` on its folder, since no option
/// selects a file in every Linux file manager.
#[cfg(not(target_arch = "wasm32"))]
fn select_command(file: &Path) -> std::process::Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // explorer reads the path only when the quotes come after `/select,`; the standard
        // quoting would wrap the whole argument once the path has a space.
        let mut argument = std::ffi::OsString::from("/select,");
        argument.push(quoted(&explorer_path(file)));
        let mut command = std::process::Command::new("explorer");
        command.raw_arg(argument);
        command
    }
    #[cfg(target_os = "macos")]
    {
        let mut command = std::process::Command::new("open");
        command.arg("-R").arg(file);
        command
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    folder_command(file.parent().unwrap_or(file))
}

/// Writes `path` through a sibling `<file name>.tmp`: `write` fills the temporary file, which
/// is then renamed onto `path`, so a failure part-way never leaves a half-written file under
/// the real name. On any error the temporary file is removed and the error returned.
pub fn replace_file(path: &Path, write: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let write_and_swap = || -> io::Result<()> {
        write(&tmp)?;
        fs::rename(&tmp, path)
    };
    if let Err(error) = write_and_swap() {
        // Best effort: the original error is the one to report.
        if let Err(removal) = fs::remove_file(&tmp) {
            log::debug!("{}: kept: {removal}", tmp.display());
        }
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::shell::test_harness::test_dir;

    /// A fresh scratch folder for `test`, `test_dir("files_<test>")`.
    fn scratch(test: &str) -> PathBuf {
        test_dir(&format!("files_{test}"))
    }

    /// Under nextest the file manager's guard panics; under `cargo test`, which sets no
    /// `NEXTEST_RUN_ID`, it has nothing to refuse and the test checks nothing.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn under_nextest_the_file_managers_guard_panics() {
        if std::env::var_os("NEXTEST_RUN_ID").is_none() {
            return;
        }
        assert!(std::panic::catch_unwind(refuse_under_nextest).is_err());
    }

    /// The write lands under `path`'s name, the temporary sibling renamed
    /// away, not left beside it.
    #[test]
    fn a_write_lands_at_the_path_and_the_temporary_is_gone() {
        let dir = scratch("write_lands");
        let path = dir.join("f.txt");
        replace_file(&path, |tmp| fs::write(tmp, "new bytes")).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new bytes");
        assert!(!dir.join("f.txt.tmp").exists());
    }

    /// A `write` that fails before it writes anything: the error is
    /// returned, `path`'s bytes are as they were, and no temporary stays.
    #[test]
    fn a_failed_write_leaves_the_old_file_and_no_temporary() {
        let dir = scratch("write_fails");
        let path = dir.join("f.txt");
        fs::write(&path, "old bytes").unwrap();
        let error = replace_file(&path, |_| Err(io::Error::other("the write's own failure")))
            .expect_err("the write's error is returned");
        assert_eq!(error.to_string(), "the write's own failure");
        assert_eq!(fs::read_to_string(&path).unwrap(), "old bytes");
        assert!(!dir.join("f.txt.tmp").exists());
    }

    /// A `write` that fills half the temporary then fails: the temporary's
    /// partial bytes never reach `path`, and the temporary is removed.
    #[test]
    fn a_half_written_temporary_never_replaces_the_file() {
        let dir = scratch("half_write");
        let path = dir.join("f.txt");
        fs::write(&path, "old bytes").unwrap();
        replace_file(&path, |tmp| {
            fs::write(tmp, "half")?;
            Err(io::Error::other("full"))
        })
        .expect_err("the write's error is returned");
        assert_eq!(fs::read_to_string(&path).unwrap(), "old bytes");
        assert!(!dir.join("f.txt.tmp").exists());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn open_folder_runs_the_system_s_file_manager_on_the_folder() {
        #[cfg(windows)]
        let program = "explorer";
        #[cfg(target_os = "macos")]
        let program = "open";
        #[cfg(not(any(windows, target_os = "macos")))]
        let program = "xdg-open";
        // The third, on Windows, is the command as Windows gets it (its `Debug` text):
        // `get_args` gives the same text for an argument that Windows gets as it stands
        // and for one that it gets quoted and escaped again.
        #[cfg(windows)]
        let cases = [
            (
                "C:/Data/UTW/formations",
                r#""C:\Data\UTW\formations""#,
                Some(r#""explorer" "C:\Data\UTW\formations""#),
            ),
            (
                "C:/Data/UTW/exports,old",
                r#""C:\Data\UTW\exports,old""#,
                Some(r#""explorer" "C:\Data\UTW\exports,old""#),
            ),
            (
                "C:/Data/UTW/exports,old/",
                r#""C:\Data\UTW\exports,old""#,
                Some(r#""explorer" "C:\Data\UTW\exports,old""#),
            ),
            // In our own quotes, the root's `\` would escape the closing one, so the
            // standard quoting takes it, which doubles the `\`.
            ("C:/", r"C:\", Some(r#""explorer" "C:\\""#)),
        ];
        #[cfg(not(windows))]
        let cases = [(
            "C:/Data/UTW/formations",
            "C:/Data/UTW/formations",
            None::<&str>,
        )];
        for (folder, argument, as_run) in cases {
            let command = folder_command(Path::new(folder));
            assert_eq!(command.get_program(), program, "{folder}");
            assert_eq!(
                command.get_args().collect::<Vec<_>>(),
                [argument],
                "{folder}"
            );
            if let Some(as_run) = as_run {
                assert_eq!(format!("{command:?}"), as_run, "{folder}");
            }
        }
    }

    #[cfg(windows)]
    #[test]
    fn explorer_gets_a_whole_path_with_neither_a_slash_nor_a_parent_step() {
        let folder = std::env::current_dir().unwrap();
        let sibling = folder.parent().unwrap().join("exports");
        for (path, expected) in [
            ("C:/Data/UTW/../exports", r"C:\Data\exports"),
            ("../exports", sibling.to_str().unwrap()),
            ("//server/share/a", r"\\server\share\a"),
            ("C:/Data/UTW", r"C:\Data\UTW"),
        ] {
            // Compared as text: two `Path`s are equal whichever separator they hold.
            assert_eq!(
                explorer_path(Path::new(path)).as_os_str(),
                expected,
                "{path}"
            );
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn show_in_folder_runs_the_file_manager_on_the_file_s_folder_selecting_the_file() {
        let file = Path::new("C:/Data/UTW/exports/co Midcup Map.zip");
        let command = select_command(file);
        let args: Vec<_> = command.get_args().collect();
        #[cfg(windows)]
        {
            assert_eq!(command.get_program(), "explorer");
            assert_eq!(args, [r#"/select,"C:\Data\UTW\exports\co Midcup Map.zip""#]);
            // As Windows gets it: the text as it stands, not quoted and escaped again.
            assert_eq!(
                format!("{command:?}"),
                r#""explorer" /select,"C:\Data\UTW\exports\co Midcup Map.zip""#
            );
        }
        #[cfg(target_os = "macos")]
        {
            assert_eq!(command.get_program(), "open");
            assert_eq!(args, ["-R", "C:/Data/UTW/exports/co Midcup Map.zip"]);
        }
        #[cfg(not(any(windows, target_os = "macos")))]
        {
            assert_eq!(command.get_program(), "xdg-open");
            assert_eq!(args, ["C:/Data/UTW/exports"]);
        }
    }

    /// The rename's failure (`path` a directory, which a file never
    /// replaces): the error is returned and the written temporary removed.
    #[test]
    fn a_failed_rename_removes_the_temporary() {
        let dir = scratch("rename_fails");
        let target = dir.join("f.txt");
        fs::create_dir(&target).unwrap();
        replace_file(&target, |tmp| fs::write(tmp, "bytes"))
            .expect_err("a file is not renamed over a directory");
        assert!(!dir.join("f.txt.tmp").exists());
        assert!(target.is_dir());
    }
}
