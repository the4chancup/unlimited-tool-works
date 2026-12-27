//! The window's diagnostic sink: the copy's log in the data location (`utw.log` for the
//! first copy, `utw.n.log` for the nth — `instance.rs` names a copy's slot), the previous
//! run's renamed to the old log at start, every line flushed as it is written and the
//! user's home folder written as `~`, because the file is what a member posts with a bug
//! report (ST-RUN-07, ST-RUN-12). A panic is written to it with a
//! backtrace of module bases and offsets by the panic hook, and a panic that ends the
//! window raises a dialog naming the file before the process exits with the code an
//! unguarded panic would (ST-RUN-08). A session ends with a closing line, so an old log
//! ending without one means a session that crashed or was ended, told to the member at
//! the next start before the window opens (ST-RUN-09). The CLI and help modes keep
//! `env_logger`: a log file a member is asked to post is a GUI-mode need.

use std::any::Any;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::panic::{self, AssertUnwindSafe, PanicHookInfo};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Mutex, MutexGuard, PoisonError};

use directories::BaseDirs;
use log::{Level, LevelFilter, Metadata, Record};
use studio_core::{redact_home, version_label};

/// `utw.log`'s name in the data location, the first copy's (slot 1's).
pub(crate) const LOG_FILE_NAME: &str = "utw.log";
/// What the previous run's log is renamed to, so a crash followed by a relaunch keeps
/// the crash's log. Slot 1's; slot n's is `utw.n.old.log`.
const OLD_LOG_FILE_NAME: &str = "utw.old.log";

/// The session's last log line on a normal close and on a crash that was shown to the
/// member (ST-RUN-09): the next start's `utw.old.log` ending with neither means the
/// session crashed in a way the hook cannot see or was ended by Windows, and a dialog
/// says so before the window opens.
const CLOSING_LINE: &str = "the window closed normally";
/// The session's last log line on a panic whose dialog was shown (ST-RUN-09): reported
/// already, so the next start does not ask for the log again.
const CRASH_REPORTED_LINE: &str = "the crash above was shown to the member";

/// The exit code `guard_gui` gives a run the panic guard caught: the code an
/// unguarded panic exits with, so launchers see the same code as before
/// (ST-RUN-08). `main` reads the session's ending from it too.
pub(crate) const PANIC_EXIT: u8 = 101;

/// One log line as `FileLog::log` writes it (`"INFO  session: …\n"`), factored out so
/// the crash monitor in its own process appends a line in the same shape (ST-RUN-10).
pub(crate) fn log_line(level: Level, target: &str, text: &dyn std::fmt::Display) -> String {
    format!("{:<5} {}: {}\n", level, target, text)
}

/// How the previous run's log ended (ST-RUN-09, ST-RUN-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LastSession {
    /// No previous log, or it ended with a closing line: nothing to tell the member.
    Closed,
    /// It ended without one: a crash nothing caught, or a session Windows ended.
    Unclean,
    /// It ended with the monitor's line: a crash whose dump was written beside the log.
    Dumped,
}

/// How the session `log` holds ended (ST-RUN-09, ST-RUN-10). The lines read
/// `INFO  session: <line>` or `ERROR crash_dump: <line>`, so a marker is what a line
/// *ends* with. A closing line counts only last, and wins: a log that ends in it
/// belongs to a session that closed, whatever a monitor's line earlier said. Otherwise
/// the monitor's line counts anywhere, not only last: the crashed thread waits for the
/// monitor's reply while the window's other threads run on and may log after it. It is
/// matched by its ending, since slot n's line names `utw.n.dmp`. A log with no line at
/// all (a session that ended before its first) is unclean.
fn last_session(log: &str) -> LastSession {
    let last = log.lines().next_back();
    if last.is_some_and(|last| last.ends_with(CLOSING_LINE) || last.ends_with(CRASH_REPORTED_LINE))
    {
        return LastSession::Closed;
    }
    if log
        .lines()
        .any(|line| line.ends_with(crate::crash_dump::DUMP_WRITTEN_ENDING))
    {
        LastSession::Dumped
    } else {
        LastSession::Unclean
    }
}

/// What `open_log` opened: the slot's log's file, and how the previous run's log it
/// rotated away ended (ST-RUN-09, ST-RUN-10).
pub(crate) struct OpenedLog {
    file: File,
    pub(crate) last_session: LastSession,
}

/// Creates `data_dir`'s `slot` log (`utw.log` for slot 1, `utw.n.log` for slot n) with
/// `first_line` as its first line, the previous run's renamed to the slot's old log
/// first: `fs::rename` replaces the older file on Windows
/// and Linux alike, so a crash followed by a relaunch keeps the crash's log. The old
/// log is read before the rename: its lines are what tell an ended session from a clean
/// one (`last_session`; ST-RUN-09, ST-RUN-10). Only the slot's own files are touched, so
/// a second copy's start leaves the first copy's live log alone (ST-RUN-12).
pub(crate) fn open_log(data_dir: &Path, slot: u32, first_line: &str) -> io::Result<OpenedLog> {
    let path = data_dir.join(crate::instance::slot_file_name(LOG_FILE_NAME, slot));
    let last_session = if path.exists() {
        let old = fs::read(&path)?;
        fs::rename(
            &path,
            data_dir.join(crate::instance::slot_file_name(OLD_LOG_FILE_NAME, slot)),
        )?;
        last_session(&String::from_utf8_lossy(&old))
    } else {
        LastSession::Closed
    };
    // Append, never write-at-offset: the crash monitor appends its own line to this
    // file from another process, and a window thread still writing at the offset it
    // held would overwrite it (ST-RUN-10). The old log was renamed away, so the file
    // starts empty either way.
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{first_line}")?;
    Ok(OpenedLog { file, last_session })
}

/// The `log::Log` writing `utw.log`, at most `Info`, since a double-click passes no `-v`
/// or `RUST_LOG`. A struct, not a closure, so the tests can drive the
/// `log` method — a process holds one logger and `main`'s tests already install the
/// CLI's.
struct FileLog {
    file: Mutex<File>,
    home: Option<String>,
}

impl FileLog {
    /// The lock survives a panic mid-write: a panic's own line must not be lost to the
    /// poisoning it caused.
    fn locked(&self) -> MutexGuard<'_, File> {
        self.file.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl log::Log for FileLog {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record<'_>) {
        if !self.enabled(record.metadata()) {
            return;
        }
        let line = redact_home(
            &log_line(record.level(), record.target(), &record.args()),
            self.home.as_deref(),
        );
        let mut file = self.locked();
        // Each line is flushed at once, so a crash keeps everything before it. The log
        // is where failures would be reported, so its own failed write has nowhere to
        // report itself: it is dropped.
        #[expect(
            clippy::let_underscore_must_use,
            reason = "a failed write to the log has nowhere to be reported"
        )]
        let _ = file.write_all(line.as_bytes()).and_then(|()| file.flush());
    }

    /// Nothing to do: `log` flushes each line as it writes it.
    fn flush(&self) {}
}

/// What `install_gui_logger` reports back: the slot's log's path, the copy's slot, and
/// how the previous run's log ended, the signal for the unclean-shutdown dialog the
/// next start shows before the window opens (ST-RUN-09).
pub(crate) struct InstalledLog {
    /// The slot's log's path in the data location (`utw.log` for slot 1, `utw.n.log`
    /// for slot n).
    pub(crate) path: PathBuf,
    /// How the previous run of this slot's log ended (ST-RUN-09, ST-RUN-10).
    pub(crate) last_session: LastSession,
    /// The copy's slot: it names the old log and the dump this copy reads and writes.
    pub(crate) slot: u32,
}

impl InstalledLog {
    /// The slot's old log's path: the previous run's log as `open_log` renamed it.
    pub(crate) fn old_path(&self) -> PathBuf {
        self.path.with_file_name(crate::instance::slot_file_name(
            OLD_LOG_FILE_NAME,
            self.slot,
        ))
    }

    /// The slot's dump's path beside the log when the previous session's monitor said
    /// it wrote one and the file is still there (ST-RUN-10), else `None`.
    pub(crate) fn dump_path(&self) -> Option<PathBuf> {
        if self.last_session != LastSession::Dumped {
            return None;
        }
        let path = self.path.with_file_name(crate::instance::slot_file_name(
            crate::crash_dump::DUMP_FILE_NAME,
            self.slot,
        ));
        path.is_file().then_some(path)
    }
}

/// Installs the slot's log (`utw.log` for slot 1, `utw.n.log` for slot n) as the `log`
/// sink at level `Info` and returns what it opened.
/// `None` means no log this run: no data location yet (a first run, whose dialog has
/// not chosen one — a log written elsewhere would leave a folder behind that the
/// portable choice promised not to), or the file cannot be opened (a read-only location),
/// which nothing tells the member (ST-RUN-07).
pub(crate) fn install_gui_logger(data_dir: &Path, slot: u32) -> Option<InstalledLog> {
    let first_line = format!("{} {}", studio_core::app_name!(), version_label());
    let opened = open_log(data_dir, slot, &first_line).ok()?;
    let home = BaseDirs::new().map(|dirs| dirs.home_dir().display().to_string());
    log::set_boxed_logger(Box::new(FileLog {
        file: Mutex::new(opened.file),
        home,
    }))
    .ok()?;
    log::set_max_level(LevelFilter::Info);
    Some(InstalledLog {
        path: data_dir.join(crate::instance::slot_file_name(LOG_FILE_NAME, slot)),
        last_session: opened.last_session,
        slot,
    })
}

/// The hook that writes every panic to the log — the `PanicHookInfo`'s `Display` (its
/// message and location), then a backtrace — chained before the hook that was installed
/// when it was made, so a terminal still prints the panic as before.
fn panic_hook(logger: &'static dyn log::Log) -> Box<dyn Fn(&PanicHookInfo<'_>) + Send + Sync> {
    let previous = panic::take_hook();
    Box::new(move |info| {
        logger.log(
            &Record::builder()
                .level(Level::Error)
                .target("panic")
                .args(format_args!("{info}\n{}", backtrace_lines()))
                .build(),
        );
        logger.flush();
        previous(info);
    })
}

/// Held by every test that replaces the panic hook: the hook is one per process, and the
/// test harness runs tests on several threads, so two such tests at once would each
/// restore the other's hook.
#[cfg(test)]
pub(crate) static PANIC_HOOK_TESTS: Mutex<()> = Mutex::new(());

/// Installs the panic hook over the `log` sink installed by `install_gui_logger`; with
/// none (a first run) `log::logger()` is a nop and only the chained hook still prints.
pub(crate) fn install_panic_hook() {
    panic::set_hook(panic_hook(log::logger()));
}

/// One backtrace frame as `{index}: 0x<base>+0x<offset>` (the frame's module base and
/// the offset into it), not a name: a release exe names its frames only with its `.pdb`
/// beside it, which the bundle does not ship, so the names are resolved later by
/// `scripts/release/symbolize_log.py` against the release's kept symbols. Frame 0 is always
/// inside the exe (the `backtrace` crate is
/// linked into it), which is how the script tells the exe's module from the system's.
/// A frame no module claims has no base and reads `{index}: 0x<ip>`; it stays unnamed.
fn frame_line(index: usize, ip: usize, base: Option<usize>) -> String {
    match base {
        Some(base) => format!("{index:>3}: 0x{base:x}+0x{:x}", ip - base),
        None => format!("{index:>3}: 0x{ip:x}"),
    }
}

/// The running thread's frames, one `frame_line` per line. Nothing is resolved here:
/// resolving needs the `.pdb` the bundle does not ship, and it costs time while the
/// process is dying.
pub(crate) fn backtrace_lines() -> String {
    backtrace::Backtrace::new_unresolved()
        .frames()
        .iter()
        .enumerate()
        .map(|(index, frame)| {
            frame_line(
                index,
                frame.ip().addr(),
                frame.module_base_address().map(|base| base.addr()),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The crash dialog's text, written for a member: what happened, and the file — or the
/// message, when no log exists — to post where problems are reported. The panic's
/// message comes last, under its own heading: a member who meets its code words first
/// stops reading there and never sees the request for the log.
fn crash_text(message: &str, log: Option<&Path>) -> String {
    let what = format!(
        "{} stopped because of an error in its own code.",
        studio_core::app_name!()
    );
    let ask = match log {
        Some(path) => format!(
            "Please post this file on the /aesco/ server or the divegrass thread:\n{}\nIt holds what the program was doing, and it shows your home folder as ~, which keeps your user name out of it.",
            path.display()
        ),
        None => {
            "Please post this message on the /aesco/ server or the divegrass thread.".to_string()
        }
    };
    format!("{what}\n\n{ask}\n\nDetails for the developers: {message}")
}

/// What a panic's payload says: the `&str` or `String` `panic!` carried, or a fallback
/// for a payload of anything else.
fn panic_message(payload: &(dyn Any + Send)) -> String {
    if let Some(message) = payload.downcast_ref::<&str>() {
        return (*message).to_string();
    }
    if let Some(message) = payload.downcast_ref::<String>() {
        return message.clone();
    }
    "an error without a message".to_string()
}

/// The next start's dialog when the previous session left no closing line (ST-RUN-09):
/// the session may have crashed in a way the hook cannot see, or Windows may have ended
/// it, and the wording stays neutral between the two. `old_log` is the slot's old log's
/// path; `dump` is its dump's when a crashed session's monitor wrote one
/// (ST-RUN-10), asked for beside the log; the dump may still show the member's user
/// name (its module list holds the exe's full path), which the log writes as `~`.
pub(crate) fn unclean_text(old_log: &Path, dump: Option<&Path>) -> String {
    match dump {
        Some(dump) => {
            // The dump is named in the text: the member is asked to post it, and the
            // name is all the warning needs (the path was already given).
            let dump_name = match dump.file_name() {
                Some(name) => name.to_string_lossy().into_owned(),
                None => dump.display().to_string(),
            };
            format!(
                "The last session did not close normally. If it crashed, please post these two files on the /aesco/ server or the divegrass thread:\n{}\n{}\nThe log shows your home folder as ~, which keeps your user name out of it, but {} may still show your user name.",
                old_log.display(),
                dump.display(),
                dump_name
            )
        }
        None => format!(
            "The last session did not close normally. If it crashed, please post this file on the /aesco/ server or the divegrass thread:\n{}\nIt shows your home folder as ~, which keeps your user name out of it.",
            old_log.display()
        ),
    }
}

/// The notice the window's start shows before it opens (ST-RUN-09, ST-RUN-10):
/// `unclean_text` for `installed`'s previous session when it did not close, naming the
/// dump when the monitor wrote one; `None` when it closed.
pub(crate) fn unclean_notice(installed: &InstalledLog) -> Option<String> {
    if installed.last_session == LastSession::Closed {
        return None;
    }
    Some(unclean_text(
        &installed.old_path(),
        installed.dump_path().as_deref(),
    ))
}

/// One `session` line through `logger` at `level`.
fn session_line(logger: &dyn log::Log, level: Level, line: &str) {
    logger.log(
        &Record::builder()
            .level(level)
            .target("session")
            .args(format_args!("{line}"))
            .build(),
    );
}

/// Tells the member through `show` that the window could not be opened, and returns that
/// run's exit code. `error` goes in the log first, so that `guard_gui`'s closing line comes
/// after it.
pub(crate) fn window_refused(
    error: &anyhow::Error,
    show: impl FnOnce(&str),
    logger: &dyn log::Log,
) -> ExitCode {
    session_line(logger, Level::Error, &format!("{error:#}"));
    show(&format!("error: {error:#}"));
    ExitCode::from(3)
}

/// Runs the window inside a panic guard: a clean return is the window's own code, while
/// a panic is told to the member through `show` and exits 101 — the code an unguarded
/// panic exits with, so launchers see the same code as before (ST-RUN-08). A panic on
/// another thread is logged by the hook but raises no dialog here: the hook cannot tell
/// a panic that will be recovered from one that ends the process. `logger` gets the
/// session's closing line (ST-RUN-09): a clean return writes `CLOSING_LINE` (the
/// window's own error exit included, `window_refused` having told it) and a reported panic
/// writes `CRASH_REPORTED_LINE` once `show` has run. `close` is the session's teardown
/// — the session link's — run with the code the run ended with just before the closing
/// line: a line it logs (a monitor restarted over a broken pipe, a stalled sender's
/// warning) must land before the closing line, which the next start reads as the
/// session's last.
pub(crate) fn guard_gui(
    run: impl FnOnce() -> ExitCode,
    log: Option<&Path>,
    show: impl FnOnce(&str),
    close: impl FnOnce(ExitCode),
    logger: &dyn log::Log,
) -> ExitCode {
    let code = match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(code) => {
            close(code);
            session_line(logger, Level::Info, CLOSING_LINE);
            code
        }
        Err(payload) => {
            show(&crash_text(&panic_message(payload.as_ref()), log));
            let code = ExitCode::from(PANIC_EXIT);
            close(code);
            session_line(logger, Level::Info, CRASH_REPORTED_LINE);
            code
        }
    };
    logger.flush();
    code
}

/// The blocking dialog raised when a double-clicked window cannot print: `Error` for a
/// command line refused, a startup error, a window that could not open or the panic that
/// ended it; `Info` for the unclean-shutdown notice, whose session may have been ended by
/// Windows rather than crashed, so its wording stays neutral. Titled with the suite's
/// name, one OK button.
pub(crate) fn show_dialog(level: rfd::MessageLevel, text: &str) {
    rfd::MessageDialog::new()
        .set_level(level)
        .set_title(studio_core::app_name!())
        .set_description(text)
        .set_buttons(rfd::MessageButtons::Ok)
        .show();
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use log::Log;

    use super::*;
    use crate::crash_dump::{DUMP_FILE_NAME, dump_written_line};
    use crate::instance::{LOCK_FILE_NAME, claim, slot_file_name};
    use crate::test_dir::TestDir;

    // ST-RUN-07
    #[test]
    fn the_previous_runs_log_is_kept_as_the_old_log() {
        let dir = TestDir::new("rotate");
        fs::write(dir.path().join(LOG_FILE_NAME), "second run\n").unwrap();
        fs::write(dir.path().join(OLD_LOG_FILE_NAME), "first run\n").unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(OLD_LOG_FILE_NAME)).unwrap(),
            "first run\n"
        );
        open_log(dir.path(), 1, "Unlimited Tool Works v0.0.1 pre-alpha").unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(OLD_LOG_FILE_NAME)).unwrap(),
            "second run\n"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(LOG_FILE_NAME)).unwrap(),
            "Unlimited Tool Works v0.0.1 pre-alpha\n"
        );
    }

    // ST-RUN-07
    #[test]
    fn a_first_run_leaves_no_old_log() {
        let dir = TestDir::new("fresh");
        open_log(dir.path(), 1, "Unlimited Tool Works v0.0.1 pre-alpha").unwrap();
        assert!(!dir.path().join(OLD_LOG_FILE_NAME).exists());
    }

    // ST-RUN-07
    #[test]
    fn a_logged_line_writes_the_home_folder_as_a_tilde() {
        let dir = TestDir::new("redact");
        let path = dir.path().join(LOG_FILE_NAME);
        let logger = FileLog {
            file: Mutex::new(File::create(&path).unwrap()),
            home: Some("C:\\Users\\member".to_string()),
        };
        logger.log(
            &Record::builder()
                .level(Level::Info)
                .target("studio::gui_log")
                .args(format_args!(
                    "opened C:\\Users\\member\\Documents\\KONAMI\\a.bin and C:\\Users\\member\\b"
                ))
                .build(),
        );
        let written = fs::read_to_string(&path).unwrap();
        assert_eq!(
            written,
            "INFO  studio::gui_log: opened ~\\Documents\\KONAMI\\a.bin and ~\\b\n"
        );
        logger.log(
            &Record::builder()
                .level(Level::Debug)
                .target("studio::gui_log")
                .args(format_args!("hidden"))
                .build(),
        );
        assert!(!logger.enabled(&Metadata::builder().level(Level::Debug).build()));
        assert_eq!(fs::read_to_string(&path).unwrap(), written);
    }

    /// The parts of a `frame_line` (`N: 0x<base>+0x<offset>` or `N: 0x<ip>`), for the
    /// backtrace tests' format checks; `None` for any other line.
    fn frame_parts(line: &str) -> Option<(usize, &str, Option<&str>)> {
        let (index, address) = line.trim().split_once(": 0x")?;
        let index = index.parse().ok()?;
        match address.split_once("+0x") {
            Some((base, offset)) if is_hex(base) && is_hex(offset) => {
                Some((index, base, Some(offset)))
            }
            None if is_hex(address) => Some((index, address, None)),
            _ => None,
        }
    }

    /// A nonempty string of nothing but ASCII hex digits.
    fn is_hex(text: &str) -> bool {
        !text.is_empty() && text.bytes().all(|b| b.is_ascii_hexdigit())
    }

    /// The logger `panic_hook` is tested over: a `&'static` test double collecting each
    /// record's level, target and text plus whether `flush` ran.
    #[derive(Default)]
    struct CollectLog {
        records: Mutex<Vec<String>>,
        flushed: AtomicBool,
    }

    impl log::Log for CollectLog {
        fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &Record<'_>) {
            self.records.lock().unwrap().push(format!(
                "{:?}|{}|{}",
                record.level(),
                record.target(),
                record.args()
            ));
        }

        fn flush(&self) {
            self.flushed.store(true, Ordering::Relaxed);
        }
    }

    /// A `log::Log` pushing each record (`target|text`) and each `flush` into one list
    /// the test shares with its `show` closure, so the session lines' order against the
    /// dialog's is what is asserted (ST-RUN-09).
    struct OrderedLog(Arc<Mutex<Vec<String>>>);

    impl log::Log for OrderedLog {
        fn enabled(&self, _metadata: &Metadata<'_>) -> bool {
            true
        }

        fn log(&self, record: &Record<'_>) {
            self.0
                .lock()
                .unwrap()
                .push(format!("{}|{}", record.target(), record.args()));
        }

        fn flush(&self) {
            self.0.lock().unwrap().push("flush".to_string());
        }
    }

    #[test]
    fn the_panic_hook_writes_the_panic_and_its_backtrace_to_the_log() {
        // Before the swap: installed inside it, test_scratch's hook would be lost at the restore.
        test_scratch::install_panic_hook();
        let logger: &'static CollectLog = Box::leak(Box::default());
        // The harness's hook is parked aside and restored before any assertion, so a
        // failing assertion panics through it; meanwhile the hook under test chains the
        // default hook `take_hook` registered in its place.
        let hooks = PANIC_HOOK_TESTS.lock().unwrap();
        let saved = panic::take_hook();
        panic::set_hook(panic_hook(logger));
        let result = panic::catch_unwind(|| panic!("probe 7"));
        panic::set_hook(saved);
        drop(hooks);
        assert!(result.is_err());
        let records = logger.records.lock().unwrap();
        let record = records
            .iter()
            .find(|record| record.contains("probe 7"))
            .unwrap_or_else(|| panic!("no panic record; got {records:?}"));
        assert!(record.starts_with("Error|panic|"), "{record}");
        let frames: Vec<(usize, &str, Option<&str>)> =
            record.lines().filter_map(frame_parts).collect();
        assert!(!frames.is_empty(), "no frame lines in {record}");
        // On Windows every frame's module is known, so the exe's frames (frame 0 among
        // them) read `0x<base>+0x<offset>`; elsewhere a bare `0x<ip>` is enough to count.
        if cfg!(windows) {
            assert!(
                frames
                    .iter()
                    .any(|(index, _, offset)| *index == 0 && offset.is_some()),
                "no `0: 0x<base>+0x<offset>` frame in {record}"
            );
        }
        assert!(logger.flushed.load(Ordering::Relaxed));
    }

    #[test]
    fn frame_line_writes_the_offset_into_the_module_or_the_bare_address() {
        assert_eq!(
            frame_line(3, 0x7ff6_a123_59c4, Some(0x7ff6_a123_0000)),
            "  3: 0x7ff6a1230000+0x59c4"
        );
        assert_eq!(frame_line(3, 0x7ff6_a123_59c4, None), "  3: 0x7ff6a12359c4");
    }

    // A clean run (the window's own error exit included) closes the session
    // first, then leaves the closing line as the log's last, so the next start shows
    // no unclean-shutdown dialog.
    // ST-RUN-09
    #[test]
    fn a_clean_run_returns_its_own_code_and_shows_no_dialog() {
        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let dialog = events.clone();
        let closed = events.clone();
        let code = guard_gui(
            || ExitCode::from(2),
            None,
            move |text| dialog.lock().unwrap().push(format!("dialog|{text}")),
            move |code| closed.lock().unwrap().push(format!("close|{code:?}")),
            &OrderedLog(events.clone()),
        );
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(2)));
        assert_eq!(
            *events.lock().unwrap(),
            vec![
                format!("close|{:?}", ExitCode::from(2)),
                format!("session|{CLOSING_LINE}"),
                "flush".to_string()
            ]
        );
    }

    // The reported-crash line lands after the dialog and the session's
    // close — the close sees the panic's exit code — so a crash the member was told
    // about does not raise the next start's dialog.
    // ST-RUN-09
    #[test]
    fn a_panic_shows_the_dialog_text_and_exits_with_101() {
        let events = Arc::new(Mutex::new(Vec::<String>::new()));
        let dialog = events.clone();
        let closed = events.clone();
        let code = guard_gui(
            || panic!("probe 8"),
            Some(Path::new("C:\\data\\utw.log")),
            move |text| dialog.lock().unwrap().push(format!("dialog|{text}")),
            move |code| closed.lock().unwrap().push(format!("close|{code:?}")),
            &OrderedLog(events.clone()),
        );
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(101)));
        let events = events.lock().unwrap();
        assert_eq!(events.len(), 4, "{events:?}");
        assert!(events[0].starts_with("dialog|"), "{events:?}");
        assert!(events[0].contains("probe 8"), "{}", events[0]);
        assert!(events[0].contains("utw.log"), "{}", events[0]);
        assert_eq!(
            events[1],
            format!("close|{:?}", ExitCode::from(101)),
            "{events:?}"
        );
        assert_eq!(events[2], format!("session|{CRASH_REPORTED_LINE}"));
        assert_eq!(events[3], "flush");
    }

    #[test]
    fn a_window_that_could_not_open_is_in_the_log_before_its_dialog_and_the_closing_line() {
        let dir = TestDir::new("window_refused");
        let logger = FileLog {
            file: Mutex::new(open_log(dir.path(), 1, "v").unwrap().file),
            home: None,
        };
        let written = || fs::read_to_string(dir.path().join(LOG_FILE_NAME)).unwrap();
        let error = anyhow::anyhow!("cannot open the window (no graphics adapter)");
        let mut shown = Vec::new();
        let code = guard_gui(
            || {
                window_refused(
                    &error,
                    |text| shown.extend([text.to_owned(), written()]),
                    &logger,
                )
            },
            None,
            |text| panic!("a window that did not open is no crash: {text}"),
            |_| (),
            &logger,
        );
        assert_eq!(format!("{code:?}"), format!("{:?}", ExitCode::from(3)));
        let refused = "v\nERROR session: cannot open the window (no graphics adapter)\n";
        assert_eq!(
            written(),
            format!("{refused}INFO  session: {CLOSING_LINE}\n")
        );
        assert_eq!(
            shown,
            [
                "error: cannot open the window (no graphics adapter)",
                refused
            ],
            "the dialog's text, and the log as it stood when the dialog came"
        );
    }

    #[test]
    fn crash_text_asks_for_the_log_before_it_gives_the_error() {
        let text = crash_text("a field too wide", Some(Path::new(r"D:\UTW\data\utw.log")));
        assert_eq!(
            text,
            format!(
                "{} stopped because of an error in its own code.\n\n\
                 Please post this file on the /aesco/ server or the divegrass thread:\n\
                 D:\\UTW\\data\\utw.log\n\
                 It holds what the program was doing, and it shows your home folder as ~, \
                 which keeps your user name out of it.\n\n\
                 Details for the developers: a field too wide",
                studio_core::app_name!()
            )
        );
    }

    #[test]
    fn crash_text_without_a_log_path_asks_for_the_message() {
        let text = crash_text("the window froze", None);
        assert!(
            text.ends_with(
                "Please post this message on the /aesco/ server or the divegrass thread.\n\n\
                 Details for the developers: the window froze"
            ),
            "{text}"
        );
    }

    // ST-RUN-09, ST-RUN-10
    #[test]
    fn last_session_reads_the_logs_last_line() {
        let version = "Unlimited Tool Works v0.0.1 pre-alpha";
        for marker in [CLOSING_LINE, CRASH_REPORTED_LINE] {
            let clean = format!("{version}\nINFO  session: {marker}");
            assert_eq!(last_session(&clean), LastSession::Closed, "{clean}");
            assert_eq!(
                last_session(&format!("{clean}\n")),
                LastSession::Closed,
                "{clean}+newline"
            );
        }
        // A log the session left empty (it ended before its first line) is unclean too.
        assert_eq!(last_session(""), LastSession::Unclean);
        assert_eq!(last_session(&format!("{version}\n")), LastSession::Unclean);

        let dumped = format!(
            "{version}\n{}",
            log_line(Level::Error, "crash_dump", &dump_written_line(1))
        );
        assert_eq!(last_session(&dumped), LastSession::Dumped, "{dumped}");
        assert_eq!(
            last_session(dumped.trim_end()),
            LastSession::Dumped,
            "no trailing newline"
        );
        // A second slot's monitor names its own dump; the ending still reads as a dump.
        let dumped_slot2 = format!(
            "{version}\n{}",
            log_line(Level::Error, "crash_dump", &dump_written_line(2))
        );
        assert_eq!(
            last_session(&dumped_slot2),
            LastSession::Dumped,
            "{dumped_slot2}"
        );
        // A window thread still running while the crashed one waited for the monitor's
        // reply may log after the monitor's line.
        let logged_after = format!("{dumped}WARN  save_editor: a portrait did not load\n");
        assert_eq!(
            last_session(&logged_after),
            LastSession::Dumped,
            "{logged_after}"
        );
        // A clean close written after the monitor's line still wins: the session closed.
        let closed_after = format!("{dumped}INFO  session: {CLOSING_LINE}\n");
        assert_eq!(
            last_session(&closed_after),
            LastSession::Closed,
            "{closed_after}"
        );
        let failed = format!(
            "{version}\n{}",
            log_line(
                Level::Error,
                "crash_dump",
                &"the crash dump could not be written: disk full"
            )
        );
        assert_eq!(last_session(&failed), LastSession::Unclean, "{failed}");
    }

    // ST-RUN-09
    #[test]
    fn open_log_reports_an_old_log_without_a_closing_line_as_unclean() {
        let dir = TestDir::new("unclean_old_log");
        fs::write(
            dir.path().join(LOG_FILE_NAME),
            "v\nERROR panic: thread 'main' panicked: boom\n  0: 0x7ff6a1230000+0x59c4\n",
        )
        .unwrap();
        assert_eq!(
            open_log(dir.path(), 1, "v").unwrap().last_session,
            LastSession::Unclean
        );

        let dir = TestDir::new("clean_old_log");
        fs::write(
            dir.path().join(LOG_FILE_NAME),
            "v\nINFO  session: the window closed normally\n",
        )
        .unwrap();
        assert_eq!(
            open_log(dir.path(), 1, "v").unwrap().last_session,
            LastSession::Closed
        );

        let dir = TestDir::new("no_old_log");
        assert_eq!(
            open_log(dir.path(), 1, "v").unwrap().last_session,
            LastSession::Closed
        );
    }

    // The log is append-mode, so a line the monitor appends from its own
    // process between two of the window's writes is kept rather than overwritten.
    #[test]
    fn open_log_appends_so_a_monitors_line_lands_between_the_windows() {
        let dir = TestDir::new("append");
        let mut opened = open_log(dir.path(), 1, "v").unwrap();
        let mut monitor = OpenOptions::new()
            .append(true)
            .open(dir.path().join(LOG_FILE_NAME))
            .unwrap();
        monitor.write_all(b"monitor\n").unwrap();
        writeln!(opened.file, "window").unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(LOG_FILE_NAME)).unwrap(),
            "v\nmonitor\nwindow\n"
        );
    }

    // ST-RUN-09
    #[test]
    fn unclean_text_names_the_old_log() {
        assert_eq!(
            unclean_text(Path::new("C:\\data\\utw.old.log"), None),
            "The last session did not close normally. If it crashed, please post this file on \
             the /aesco/ server or the divegrass thread:\n\
             C:\\data\\utw.old.log\n\
             It shows your home folder as ~, which keeps your user name out of it."
        );
    }

    // ST-RUN-10
    #[test]
    fn unclean_text_with_a_dump_names_the_log_and_the_dump() {
        assert_eq!(
            unclean_text(
                Path::new("C:\\data\\utw.old.log"),
                Some(Path::new("C:\\data\\utw.dmp")),
            ),
            "The last session did not close normally. If it crashed, please post these two files \
             on the /aesco/ server or the divegrass thread:\n\
             C:\\data\\utw.old.log\n\
             C:\\data\\utw.dmp\n\
             The log shows your home folder as ~, which keeps your user name out of it, but \
             utw.dmp may still show your user name."
        );
    }

    // The dialog names the file `open_log` renamed the previous log to.
    // ST-RUN-09
    #[test]
    fn old_path_is_the_old_log_beside_the_log() {
        let installed = InstalledLog {
            path: Path::new("C:\\data").join(LOG_FILE_NAME),
            last_session: LastSession::Unclean,
            slot: 1,
        };
        assert_eq!(
            installed.old_path(),
            Path::new("C:\\data").join(OLD_LOG_FILE_NAME)
        );
    }

    // The dialog names the dump only when the monitor said it wrote one and
    // the file is still there.
    // ST-RUN-10
    #[test]
    fn dump_path_names_the_dump_beside_a_dumped_log_still_there() {
        let dir = TestDir::new("dump_path");
        fs::write(dir.path().join(DUMP_FILE_NAME), "dump").unwrap();
        let installed = InstalledLog {
            path: dir.path().join(LOG_FILE_NAME),
            last_session: LastSession::Dumped,
            slot: 1,
        };
        assert_eq!(installed.dump_path(), Some(dir.path().join(DUMP_FILE_NAME)));
        let installed = InstalledLog {
            last_session: LastSession::Unclean,
            ..installed
        };
        assert_eq!(installed.dump_path(), None);

        let dir = TestDir::new("dump_path_missing");
        let installed = InstalledLog {
            path: dir.path().join(LOG_FILE_NAME),
            last_session: LastSession::Dumped,
            slot: 1,
        };
        assert_eq!(installed.dump_path(), None);
    }

    // The window's start shows the notice only after a session
    // that did not close, naming the dump when the monitor wrote one.
    // ST-RUN-09, ST-RUN-10
    #[test]
    fn unclean_notice_is_shown_only_for_a_session_that_did_not_close() {
        let dir = TestDir::new("unclean_notice");
        fs::write(dir.path().join(DUMP_FILE_NAME), "dump").unwrap();
        let installed = InstalledLog {
            path: dir.path().join(LOG_FILE_NAME),
            last_session: LastSession::Closed,
            slot: 1,
        };
        assert_eq!(unclean_notice(&installed), None);

        let installed = InstalledLog {
            last_session: LastSession::Unclean,
            ..installed
        };
        assert_eq!(
            unclean_notice(&installed),
            Some(unclean_text(&dir.path().join(OLD_LOG_FILE_NAME), None))
        );

        let installed = InstalledLog {
            last_session: LastSession::Dumped,
            ..installed
        };
        assert_eq!(
            unclean_notice(&installed),
            Some(unclean_text(
                &dir.path().join(OLD_LOG_FILE_NAME),
                Some(&dir.path().join(DUMP_FILE_NAME))
            ))
        );
    }

    // A process sets one global logger ever, and `main`'s verbosity test installs the
    // CLI's env_logger, so whichever of the two tests ran second in this process would
    // lose. This one drives `install_gui_logger` in a fresh child of the test binary,
    // the env flag keeping the child from re-spawning itself.
    #[test]
    fn install_gui_logger_writes_the_version_line_and_then_what_is_logged() {
        const CHILD: &str = "STUDIO_TEST_GUI_LOG_INSTALL";
        if std::env::var_os(CHILD).is_none() {
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "gui_log::tests::install_gui_logger_writes_the_version_line_and_then_what_is_logged",
                ])
                .env(CHILD, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let dir = TestDir::new("install_log");
        let installed = install_gui_logger(dir.path(), 1).unwrap();
        assert_eq!(installed.path, dir.path().join("utw.log"));
        assert_eq!(installed.last_session, LastSession::Closed);
        log::info!("install probe");
        let written = fs::read_to_string(&installed.path).unwrap();
        let mut lines = written.lines();
        assert_eq!(
            lines.next().unwrap(),
            format!("{} {}", studio_core::app_name!(), version_label())
        );
        assert!(
            lines.any(|line| line.contains("install probe")),
            "{written}"
        );
    }

    // A second copy's start writes `utw.2.log` and leaves the first copy's
    // `utw.log` untouched.
    // ST-RUN-12
    #[test]
    fn a_second_copy_logs_to_its_own_slots_log() {
        let dir = TestDir::new("second_slot_log");
        let first_log = "v\nINFO  session: the first copy is still running\n";
        fs::write(dir.path().join(LOG_FILE_NAME), first_log).unwrap();
        let first = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.path().join(LOCK_FILE_NAME))
            .unwrap();
        first.try_lock().unwrap();
        let instance = claim(dir.path()).unwrap();
        assert_eq!(instance.slot(), 2);
        open_log(dir.path(), instance.slot(), "v2").unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(slot_file_name(LOG_FILE_NAME, 2))).unwrap(),
            "v2\n"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(LOG_FILE_NAME)).unwrap(),
            first_log
        );
        assert!(!dir.path().join(OLD_LOG_FILE_NAME).exists());
        drop(first);
    }

    // With no copy running, the claim takes slot 1 and `open_log` writes
    // `utw.log`, as before.
    // ST-RUN-12
    #[test]
    fn a_first_copy_logs_to_utw_log() {
        let dir = TestDir::new("first_slot_log");
        let instance = claim(dir.path()).unwrap();
        assert_eq!(instance.slot(), 1);
        open_log(dir.path(), instance.slot(), "v").unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(LOG_FILE_NAME)).unwrap(),
            "v\n"
        );
    }

    // A second copy's unclean-session report reads its own slot's previous
    // log and names `utw.2.old.log`; the first copy's live `utw.log`, holding no closing
    // line either, is not read.
    // ST-RUN-12
    #[test]
    fn a_second_copy_reports_its_own_slots_previous_session() {
        let dir = TestDir::new("second_slot_unclean");
        let first_log = "v\nERROR panic: the first copy is still running\n";
        fs::write(dir.path().join(LOG_FILE_NAME), first_log).unwrap();
        fs::write(
            dir.path().join(slot_file_name(LOG_FILE_NAME, 2)),
            "v\nERROR panic: boom\n",
        )
        .unwrap();
        let first = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.path().join(LOCK_FILE_NAME))
            .unwrap();
        first.try_lock().unwrap();
        let instance = claim(dir.path()).unwrap();
        let opened = open_log(dir.path(), instance.slot(), "v2").unwrap();
        assert_eq!(opened.last_session, LastSession::Unclean);
        let installed = InstalledLog {
            path: dir.path().join(slot_file_name(LOG_FILE_NAME, 2)),
            last_session: opened.last_session,
            slot: instance.slot(),
        };
        let notice = unclean_notice(&installed).unwrap();
        assert!(
            notice.contains(&dir.path().join("utw.2.old.log").display().to_string()),
            "{notice}"
        );
        // The first copy's live log was neither read nor rotated.
        assert_eq!(
            fs::read_to_string(dir.path().join(LOG_FILE_NAME)).unwrap(),
            first_log
        );
        assert!(!dir.path().join(OLD_LOG_FILE_NAME).exists());
        assert_eq!(
            fs::read_to_string(dir.path().join("utw.2.old.log")).unwrap(),
            "v\nERROR panic: boom\n"
        );
        drop(first);
    }
}
