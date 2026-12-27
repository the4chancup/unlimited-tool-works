//! The Unlimited Tool Works binary: registers the tools, then launches the GUI or dispatches the
//! CLI. With no arguments it opens the shell on the registered tools; `--gui <tool> <command>`
//! opens it on that tool, which runs the command in its window, unless the launch is refused
//! (exit code 2, no window). Two hidden arguments are not commands a member types:
//! `--crash-monitor` runs the crash-dump monitor a window spawns, and `--crash-test` one
//! of its test triggers (`stack`, `session`, `monitor`). On Windows the exe is a GUI-subsystem
//! application on every build, so a double-click opens no console window beside it.
// Not on the unit tests' harness, built from this file too: a GUI-subsystem test binary's
// output never reaches the test runner, so a failing assertion would print nothing. The
// exe the integration tests run keeps the attribute.
#![cfg_attr(not(test), windows_subsystem = "windows")]

mod console;
mod crash_dump;
mod gui_log;
mod instance;
mod played_version;
mod session_link;
#[cfg(test)]
mod test_dir;

use std::ffi::OsString;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::{Arc, Mutex};

use anyhow::Context;
use clap::ArgMatches;
use crossbeam_channel::{Receiver, unbounded};
use log::LevelFilter;
use rfd::MessageLevel;
use studio_core::icons;
use studio_core::repro::{Recorder, SessionEnd, SessionHeader, session_folder_name};
use studio_core::updater::{self, CheckReply, Fetch};
use studio_core::{
    AppPaths, CommonSettings, EXE_NAME, LaunchMode, PlannedTool, SETTINGS_FILE_NAME, Settings,
    StudioApp, StudioTool, ToolContext, parse_launch, resolve_data_dir, run_cli, run_gui, run_help,
    settings_file_writable, user_config_dir,
};

use crate::console::{RunLog, log_panics, spawn_notice_printer, spawn_printer};
use crate::crash_dump::{
    CrashTest, HiddenLaunch, hidden_launch, monitor_restart, monitor_test, no_restart,
    overflow_the_stack, run_monitor, session_test, watch_crashes,
};
use crate::gui_log::{
    PANIC_EXIT, guard_gui, install_gui_logger, install_panic_hook, show_dialog, unclean_notice,
    window_refused,
};
use crate::played_version::first_run_version;

/// The suite's whole registry as data, in sidebar order. The shell lists after the
/// registered tools every entry whose id no
/// registered tool has, grayed as the roadmap. A registered tool's entry repeats what its
/// `icon()` returns.
const PLANNED: [PlannedTool; 14] = [
    PlannedTool {
        id: "compiler",
        label: "The Compiler",
        icon: icons::TEAM_COMPILER,
    },
    PlannedTool {
        id: "save-editor",
        label: "Save editor",
        icon: icons::SAVE_EDITOR,
    },
    PlannedTool {
        id: "stadium-compiler",
        label: "Stadium compiler",
        icon: icons::STADIUM_COMPILER,
    },
    PlannedTool {
        id: "export-upgrader",
        label: "Export upgrader",
        icon: icons::EXPORT_UPGRADER,
    },
    PlannedTool {
        id: "music-player",
        label: "Music player",
        icon: icons::MUSIC_PLAYER,
    },
    PlannedTool {
        id: "music-export-editor",
        label: "Music export editor",
        icon: icons::MUSIC_EXPORT_EDITOR,
    },
    PlannedTool {
        id: "match-tracker",
        label: "Match tracker",
        icon: icons::MATCH_TRACKER,
    },
    PlannedTool {
        id: "kit-config-editor",
        label: "Kit config editor",
        icon: icons::KIT_CONFIG_EDITOR,
    },
    PlannedTool {
        id: "refs-arranger",
        label: "Refs arranger",
        icon: icons::REFS_ARRANGER,
    },
    PlannedTool {
        id: "balls-compiler",
        label: "Balls compiler",
        icon: icons::BALLS_COMPILER,
    },
    PlannedTool {
        id: "player-aesthetics-editor",
        label: "Player aesthetics editor",
        icon: icons::PLAYER_AESTHETICS_EDITOR,
    },
    PlannedTool {
        id: "team-creator",
        label: "Team creator",
        icon: icons::TEAM_CREATOR,
    },
    PlannedTool {
        id: "ruleset-editor",
        label: "Ruleset editor (WIP)",
        icon: icons::RULESET_EDITOR,
    },
    PlannedTool {
        id: "db-generator",
        label: "DB generator",
        icon: icons::DB_GENERATOR,
    },
];

/// The registered tools whose windows are not ready for members, by id. `StudioApp::new`
/// says what becomes of a tool marked CLI-only.
const CLI_ONLY: [&str; 2] = ["compiler", "export-upgrader"];

/// The tools a build of `version` marks CLI-only: none in a build of our own, whose version
/// ends in `-dev`, so that work on the two windows goes on, and `CLI_ONLY` in any other. The
/// version decides, not a setting or a flag, so a member cannot open the windows. The
/// two windows open in every build once this function, its list and each `cli_only`
/// parameter are gone.
fn cli_only(version: &str) -> &'static [&'static str] {
    if version.ends_with("-dev") {
        &[]
    } else {
        &CLI_ONLY
    }
}

/// The text a fresh settings file is written from, comments included. A release ships no
/// settings file: the first-run dialog's choice writes it.
const SETTINGS_TEMPLATE: &str = include_str!("../../../resources/settings.toml");

/// The registered tools, in sidebar order.
fn tools() -> Vec<Box<dyn StudioTool>> {
    vec![
        Box::new(team_compiler::Tool::new()),
        Box::new(save_editor::Tool::new()),
        Box::new(ruleset_editor::Tool::new()),
        Box::new(export_upgrader::Tool::new()),
    ]
}

/// The CLI modes' diagnostic sink: `-v` sets the level,
/// `RUST_LOG` overrides it. The GUI mode gets its own sink, `utw.log`
/// (`gui_log::install_gui_logger`), installed once the data location resolves.
fn install_cli_logger(verbosity: u8) {
    env_logger::Builder::new()
        .filter_level(log_level(verbosity))
        .parse_default_env()
        .init();
}

/// The level `-v` repeated `verbosity` times asks for: warnings only, then info, debug, trace.
fn log_level(verbosity: u8) -> LevelFilter {
    match verbosity {
        0 => LevelFilter::Warn,
        1 => LevelFilter::Info,
        2 => LevelFilter::Debug,
        _ => LevelFilter::Trace,
    }
}

/// The folder holding the executable, which the data location and path settings resolve against.
fn exe_dir() -> anyhow::Result<PathBuf> {
    let exe = std::env::current_exe().context("cannot locate the executable")?;
    Ok(exe
        .parent()
        .context("the executable's path has no folder")?
        .to_path_buf())
}

/// Resolves the data location (presence-based, never asked and never written from the CLI) and
/// loads the settings from it, with every tool's defaults merged in memory. With no settings file
/// yet, the defaults alone and no data directory.
fn load_settings(
    tools: &[Box<dyn StudioTool>],
    exe_dir: PathBuf,
) -> anyhow::Result<(Settings, AppPaths)> {
    let data_dir = resolve_data_dir(&exe_dir, user_config_dir().as_deref());
    let mut settings = match &data_dir {
        Some(dir) => {
            let path = dir.join(SETTINGS_FILE_NAME);
            Settings::load(&path).with_context(|| path.display().to_string())?
        }
        None => Settings::default(),
    }
    .with_template(SETTINGS_TEMPLATE);
    for tool in tools {
        settings.merge_defaults(tool.id(), &tool.default_settings());
    }
    Ok((settings, AppPaths { exe_dir, data_dir }))
}

/// What both modes start from: the settings and the base folders. A failure returns the
/// exit code and its text, which each mode reports its own way (the CLI prints it, the
/// window shows it in a dialog): 3 when the executable's folder cannot be found (an
/// environment failure), 2 when the settings file cannot be loaded (a configuration
/// error: nothing ran). These are the binary's own codes, not a tool's.
fn startup(tools: &[Box<dyn StudioTool>]) -> Result<(Settings, AppPaths), (u8, String)> {
    match exe_dir() {
        Ok(exe_dir) => startup_in(tools, exe_dir),
        Err(error) => Err((3, format!("error: {error:#}"))),
    }
}

/// `startup` once the executable's folder is found; the split lets a test point the
/// settings load at a folder of its own.
fn startup_in(
    tools: &[Box<dyn StudioTool>],
    exe_dir: PathBuf,
) -> Result<(Settings, AppPaths), (u8, String)> {
    load_settings(tools, exe_dir).map_err(|error| (2, format!("error: {error:#}")))
}

/// Runs one tool subcommand headless and returns the process exit code: the tool's own, the
/// startup failure's, 2 when the run's log file cannot be opened, or 3 when the console
/// printer or a write to the log failed. With `log_file` the run appends everything it
/// prints to that file, between a first line `$ UTW <the arguments>` and a last line
/// `exit <code>`.
#[expect(clippy::print_stderr, reason = "CLI result output is the binary's job")]
fn run_cli_mode(
    tools: &[Box<dyn StudioTool>],
    tool: &str,
    matches: &ArgMatches,
    log_file: Option<&Path>,
) -> ExitCode {
    let log = match log_file {
        None => None,
        Some(path) => match RunLog::open(path) {
            Ok(log) => Some(Arc::new(log)),
            Err(error) => {
                eprintln!(
                    "error: cannot open the log file {}: {error}",
                    path.display()
                );
                return ExitCode::from(2);
            }
        },
    };
    if let Some(log) = &log {
        log_panics(log.clone());
    }
    let result = log_line(log.as_deref(), &command_line(std::env::args_os().skip(1)))
        .and_then(|()| run_command(tools, tool, matches, log.clone()))
        .and_then(|code| log_line(log.as_deref(), &format!("exit {code}")).map(|()| code));
    match result {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            // A log that silently stops is worse than none, so the run reports a failure
            // even when the tool's own verdict was a success.
            eprintln!("error: the log file could not be written: {error}");
            ExitCode::from(3)
        }
    }
}

/// The log's first line: `$ UTW`, then `args` one space apart, an argument holding a space
/// inside double quotes.
fn command_line(args: impl IntoIterator<Item = OsString>) -> String {
    let args: Vec<String> = args
        .into_iter()
        .map(|arg| {
            let arg = arg.to_string_lossy().into_owned();
            if arg.contains(' ') {
                format!("\"{arg}\"")
            } else {
                arg
            }
        })
        .collect();
    format!("$ {EXE_NAME} {}", args.join(" "))
}

/// Writes `text` to the run's log, when there is one.
fn log_line(log: Option<&RunLog>, text: &str) -> io::Result<()> {
    match log {
        Some(log) => log.line(text),
        None => Ok(()),
    }
}

/// Prints `text` on stderr, and writes it to the run's log when there is one.
#[expect(clippy::print_stderr, reason = "CLI result output is the binary's job")]
fn report(log: Option<&RunLog>, text: &str) -> io::Result<()> {
    eprintln!("{text}");
    log_line(log, text)
}

/// The tool subcommand's run, past the log's opening: its exit code is the tool's own, the
/// startup failure's, or 3 when the console printer failed. Each line it prints on stderr
/// also goes to the log; an `Err` is a write to the log that failed. With
/// `check_for_updates` on, a check for a newer release runs beside the tool, and its
/// notice, when it has one in time, is the run's last line.
fn run_command(
    tools: &[Box<dyn StudioTool>],
    tool: &str,
    matches: &ArgMatches,
    log: Option<Arc<RunLog>>,
) -> io::Result<u8> {
    let (settings, paths) = match startup(tools) {
        Ok(loaded) => loaded,
        Err((code, text)) => {
            report(log.as_deref(), &text)?;
            return Ok(code);
        }
    };
    run_command_after_startup(
        tools,
        tool,
        matches,
        log,
        (settings, paths),
        Arc::new(updater::fetch_releases),
    )
}

/// `run_command` past the settings load: starts the update check `fetch` feeds when
/// `check_for_updates` is on, then `run_loaded` with the receiver its reply arrives on
/// (`None` with checks off). `run_command` passes the real fetch; a test passes its own, so
/// the wiring runs without the network.
fn run_command_after_startup(
    tools: &[Box<dyn StudioTool>],
    tool: &str,
    matches: &ArgMatches,
    log: Option<Arc<RunLog>>,
    (settings, paths): (Settings, AppPaths),
    fetch: Arc<Fetch>,
) -> io::Result<u8> {
    let update = start_update_check(&settings.common, fetch);
    let mut stderr = io::stderr();
    run_loaded(
        tools,
        tool,
        matches,
        log,
        &mut stderr,
        (settings, paths),
        update,
    )
}

/// `run_command` past the startup: the tool's run with `settings` and `paths` loaded, and
/// `update` the receiver of the check started beside it, `None` with checks off. The
/// update's notice prints on `stderr`, the process's own in a run. The split lets a test
/// hand it a reply that has arrived, which a run of the binary cannot: it never waits for
/// one.
fn run_loaded(
    tools: &[Box<dyn StudioTool>],
    tool: &str,
    matches: &ArgMatches,
    log: Option<Arc<RunLog>>,
    stderr: &mut impl Write,
    (settings, paths): (Settings, AppPaths),
    update: Option<Receiver<CheckReply>>,
) -> io::Result<u8> {
    let skipped = settings.common.skipped_version.clone();
    // The CLI never writes settings, so the read-only data directory is probed rather than
    // learned from a failed save, and the line says what the probe found: the window's
    // "Settings could not be saved" would name a save that never ran. It prints once, as
    // stderr's first line (ST-CLI-01).
    if let Some(dir) = &paths.data_dir
        && let Err(error) = settings_file_writable(dir)
    {
        report(
            log.as_deref(),
            &format!("The settings file cannot be written: {error}"),
        )?;
    }
    let (events_tx, events_rx) = unbounded();
    let (requests_tx, requests_rx) = unbounded();
    let printer = spawn_printer(events_rx, log.clone());
    let notices = spawn_notice_printer(requests_rx, log.clone());
    let ctx = ToolContext::new(
        Arc::new(Mutex::new(settings)),
        paths,
        events_tx,
        requests_tx,
    );
    let result = run_cli(tools, tool, matches, &ctx);
    // The printers end when every sender is gone, and the context holds them.
    drop(ctx);
    // A printer's `Err` is a failed write: it loses lines like a panic does.
    if !matches!(printer.join(), Ok(Ok(()))) || !matches!(notices.join(), Ok(Ok(()))) {
        // Findings were lost, so the tool's verdict cannot be reported as it stands: 3 is the
        // code of a run that did not finish as reported.
        report(
            log.as_deref(),
            "error: the output to the console stopped unexpectedly",
        )?;
        return Ok(3);
    }
    let code = match result {
        Ok(code) => code,
        Err(error) => {
            report(log.as_deref(), &format!("error: {error}"))?;
            error.exit_code
        }
    };
    // Last, so the notice follows every other line of the run.
    report_update(update.as_ref(), skipped.as_deref(), stderr, log.as_deref())?;
    Ok(code)
}

/// Starts the update check a tool command makes when `check_for_updates` is on, and returns
/// the receiver its reply arrives on; `None` with checks off. The command never waits for
/// it: `report_update` takes whatever has arrived once the run is over.
fn start_update_check(common: &CommonSettings, fetch: Arc<Fetch>) -> Option<Receiver<CheckReply>> {
    common
        .check_for_updates
        .then(|| updater::start_check(fetch, None))
}

/// Prints the update notice when the check's reply has arrived and offers a release, on
/// `stderr` and in the run's log. No reply yet, a failed check and no release to offer print
/// nothing; a failed check writes a debug line. An `Err` is a write to the log that failed:
/// one to `stderr` is not the run's failure (a command started without a parent console has none).
fn report_update(
    reply: Option<&Receiver<CheckReply>>,
    skipped: Option<&str>,
    stderr: &mut impl Write,
    log: Option<&RunLog>,
) -> io::Result<()> {
    // `try_recv`, never `recv`: a reply still on its way is dropped with the process, so the
    // check costs the run no time.
    let Some(Ok(outcome)) = reply.map(Receiver::try_recv) else {
        return Ok(());
    };
    match outcome {
        Ok(newest) => match updater::command_line_notice(newest.as_ref(), skipped) {
            Some(line) => {
                if let Err(error) = writeln!(stderr, "{line}") {
                    log::debug!("the update notice did not reach stderr: {error}");
                }
                log_line(log, &line)
            }
            None => Ok(()),
        },
        Err(error) => {
            log::debug!("the update check failed: {error}");
            Ok(())
        }
    }
}

/// `UTW help`: prints or exports the help's Markdown, no settings load (the help reads
/// none). A refusal prints as `error: …` with its exit code, as a tool's does.
#[expect(clippy::print_stderr, reason = "CLI result output is the binary's job")]
fn run_help_mode(
    tools: &[Box<dyn StudioTool>],
    cli_only: &[&str],
    chapter: Option<String>,
    topic: Option<String>,
    export: Option<PathBuf>,
) -> ExitCode {
    match run_help(
        tools,
        cli_only,
        chapter.as_deref(),
        topic.as_deref(),
        export.as_deref(),
        &mut std::io::stdout().lock(),
    ) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(error.exit_code)
        }
    }
}

/// Tells the member `text` in a dialog through `show` (`show_dialog` outside the tests).
/// When `crash_test` is set it logs the text instead, because a crash test runs unattended
/// and a dialog would wait for a click nobody makes. A failed startup comes before the log
/// opens, so there a crash test's text goes nowhere and its exit code alone tells the test.
fn tell(crash_test: bool, level: MessageLevel, text: &str, show: impl FnOnce(MessageLevel, &str)) {
    if crash_test {
        match level {
            MessageLevel::Error => log::error!("{text}"),
            MessageLevel::Warning => log::warn!("{text}"),
            MessageLevel::Info => log::info!("{text}"),
        }
    } else {
        show(level, text);
    }
}

/// Tells the member why a launch was refused: `print`s `text` where it can be read
/// (`error_can_be_read`), else shows it in a dialog through `show`. A file dropped on the exe,
/// or a shortcut with a wrong argument, would otherwise end without a word.
fn tell_refused_launch(
    readable: bool,
    text: &str,
    print: impl FnOnce(&str),
    show: impl FnOnce(MessageLevel, &str),
) {
    if readable {
        print(text);
    } else {
        show(MessageLevel::Error, text);
    }
}

/// Opens the shell on the registered tools and returns when the window closes: 0, the startup
/// failure's code, 3 when the window could not be opened or the crash test's trigger
/// returned, or 101 when a panic ended it. `autorun` is a `--gui` launch's tool and command,
/// handed to the tool by `start_autorun`: refused, the launch says why (`tell_refused_launch`)
/// and returns 2, no window opened. After the update dialog's Restart now, the new
/// program is started as this one ends. A failure shows its text in a dialog: a window
/// started by a double-click has no console to print it to. A crash-test launch shows
/// no dialog (see `tell`). `test` is the hidden
/// `--crash-test` launch, when this is one: `stack` overflows the stack past the
/// monitor's start (ST-RUN-10), `session` records two steps through the session
/// link and ends with no closing message (ST-REP-11), `monitor` ends its monitor
/// mid-session and lets the link replace it (ST-REP-10).
#[expect(clippy::print_stderr, reason = "CLI result output is the binary's job")]
fn run_gui_mode(
    mut tools: Vec<Box<dyn StudioTool>>,
    cli_only: &'static [&'static str],
    test: Option<CrashTest>,
    autorun: Option<(&str, &ArgMatches)>,
) -> ExitCode {
    let (settings, paths) = match startup(&tools) {
        Ok(loaded) => loaded,
        Err((code, text)) => {
            tell(test.is_some(), MessageLevel::Error, &text, show_dialog);
            return ExitCode::from(code);
        }
    };
    // The receiver is dropped at once (the `_` pattern): a tool's run has its own sink
    // (`ToolContext::with_events`), and the notices the tools publish reach the status bar
    // through the requests channel — the shell consumes no run events of its own.
    let (events_tx, _) = unbounded();
    let (requests_tx, requests_rx) = unbounded();
    let settings = Arc::new(Mutex::new(settings));
    let ctx = ToolContext::new(Arc::clone(&settings), paths, events_tx, requests_tx);
    // A first run has no settings file yet: its dialog's PES version starts on the
    // version the member played last, or the newest one in its default folder. Nothing is
    // written until the dialog's location choice saves the settings.
    if ctx.paths().data_dir.is_none() {
        let documents = directories::UserDirs::new()
            .and_then(|dirs| dirs.document_dir().map(Path::to_path_buf));
        if let Some(version) = first_run_version(documents.as_deref(), &ctx) {
            settings.lock().unwrap().common.pes_version = version;
        }
    }
    // A refused launch comes before the log, the monitor and the session start, so it
    // leaves none of them behind in the data folder.
    if let Some((tool, matches)) = autorun
        && let Err(text) = start_autorun(&mut tools, cli_only, tool, matches, &ctx)
    {
        tell_refused_launch(
            error_can_be_read(),
            &text,
            |text| eprintln!("{text}"),
            show_dialog,
        );
        return ExitCode::from(2);
    }
    // The copy's slot is claimed before the log opens, so a second window logs to its
    // own `utw.n.log` and never touches the first's (ST-RUN-12): the claim's lock lives
    // in `instance` until the process ends. A copy past the slots' cap gets none, and
    // runs with no log as when the location cannot be opened.
    let instance = ctx.paths().data_dir.as_deref().and_then(instance::claim);
    // The log and the hook go in before the window: the log needs the data location the
    // startup resolved, and the hook needs the log so a panic's line lands in it.
    let installed_log = match (&ctx.paths().data_dir, &instance) {
        (Some(data_dir), Some(instance)) => install_gui_logger(data_dir, instance.slot()),
        _ => None,
    };
    install_panic_hook();
    // The monitor starts with the log, once the data location exists: a first run has neither.
    // Its standard input is the session's pipe, the session link's `target`; `restart`
    // is the one new monitor the link gets when that pipe breaks, its handler owned
    // by the link's thread until the session is out — `main` holds `monitor` only so
    // the crash test can end it.
    let (session_target, session_restart, monitor) = match (&installed_log, &ctx.paths().data_dir) {
        (Some(installed), Some(data_dir)) => {
            match watch_crashes(
                std::env::current_exe(),
                data_dir,
                installed.slot,
                log::logger(),
            ) {
                Some(watch) => (
                    Some(Box::new(watch.pipe) as Box<dyn Write + Send>),
                    monitor_restart(data_dir, installed.slot, watch.handler),
                    Some(watch.child),
                ),
                None => (None, no_restart(), None),
            }
        }
        _ => (None, no_restart(), None),
    };
    // ST-RUN-10's trigger, past the monitor's start and before any window, so the test
    // needs no display.
    if let Some(CrashTest::Stack) = test {
        let depth = overflow_the_stack(0);
        log::error!("the crash test's stack overflow returned {depth} instead of crashing");
        return ExitCode::from(3);
    }
    // A previous session's log without a closing line means a crash the hook could not
    // see, or a session Windows ended (ST-RUN-09): say so before the window opens,
    // naming the old log, and the dump beside it when the monitor wrote one (ST-RUN-10).
    if let Some(text) = installed_log.as_ref().and_then(unclean_notice) {
        tell(test.is_some(), MessageLevel::Info, &text, show_dialog);
    }
    // The session link starts once the recorder exists and before the window
    // opens: the recorder queues each step and kept file it takes, and the
    // link's thread writes them to the monitor's pipe — or, with no monitor,
    // to the window's own session folder under the data location. A first
    // run has no data location until its dialog's choice, so there the app
    // starts the link. `close_session` takes it out of the cell either way.
    let session_cell: Arc<Mutex<Option<session_link::SessionLink>>> = Arc::new(Mutex::new(None));
    let (session_folder, session_start) = match ctx.paths().data_dir.as_deref() {
        Some(data_dir) => {
            let (link, folder) =
                start_session(ctx.recorder(), session_target, session_restart, data_dir);
            *session_cell.lock().unwrap() = Some(link);
            (Some(folder), None)
        }
        // No monitor: it starts with the log, which a first run has not.
        None => {
            let cell = Arc::clone(&session_cell);
            let recorder = ctx.recorder().clone();
            let start: Box<dyn FnOnce(&Path) -> String> = Box::new(move |data_dir: &Path| {
                let (link, folder) = start_session(&recorder, None, no_restart(), data_dir);
                *cell.lock().unwrap() = Some(link);
                folder
            });
            (None, Some(start))
        }
    };
    // ST-REP-11's trigger, past the link's start and before any window: it
    // ends the process and never returns.
    if let Some(CrashTest::Session) = test {
        session_test(ctx.recorder(), ctx.paths().data_dir.as_deref());
    }
    // ST-REP-10's trigger the same: it takes the link and the monitor to end.
    if let Some(CrashTest::Monitor) = test {
        monitor_test(
            ctx.recorder(),
            ctx.paths().data_dir.as_deref(),
            session_cell.lock().unwrap().take(),
            monitor,
        );
    }
    let mut restart = None;
    let code = guard_gui(
        || match run_gui(
            StudioApp::new(
                tools,
                &PLANNED,
                cli_only,
                ctx,
                requests_rx,
                user_config_dir(),
            )
            .with_log_file(
                installed_log
                    .as_ref()
                    .map(|installed| installed.path.clone()),
            )
            .with_session_folder(session_folder)
            .with_session_start(session_start)
            .with_active_tool(autorun.map(|(tool, _)| tool)),
        ) {
            Ok(program) => {
                restart = program;
                ExitCode::SUCCESS
            }
            Err(error) => window_refused(
                &error,
                |text| show_dialog(MessageLevel::Error, text),
                log::logger(),
            ),
        },
        installed_log
            .as_ref()
            .map(|installed| installed.path.as_path()),
        |text| show_dialog(MessageLevel::Error, text),
        // The link's close runs inside the guard, before the session's closing
        // line is written: `close` ends the recorder's sink and the link's
        // thread sends the closing message before its pipe ends — `crashed`
        // when the run's own panic guard caught one — and anything the close
        // logs (a monitor restarted over a pipe that broke while the window
        // sat idle, a stalled sender's warning) lands ahead of the closing
        // line, which must stay the log's last.
        |code| close_session(session_cell.lock().unwrap().take(), code),
        log::logger(),
    );
    // Restart now's program starts last: the window's session is closed in the log, and
    // this copy lets go of its slot first. Started any earlier, the new program would
    // find the slot's lock held and open as a second copy, with the second copy's log.
    drop(instance);
    if let Some(program) = restart {
        // The child is not waited for: it outlives the process that starts
        // it. A failed start is said in a dialog, not the log: a line here
        // would land after the log's closing line, and the next start would
        // read the session as a crash.
        if let Err(error) = std::process::Command::new(&program).spawn() {
            show_dialog(
                MessageLevel::Error,
                &format!(
                    "The new version is installed but could not be started ({error}). \
                     Start the program again to use it."
                ),
            );
        }
    }
    code
}

/// Hands a `--gui <tool> <command>` launch's command to `tool` (`StudioTool::gui_run`).
/// `Err` holds the line to print when the launch is refused: for a tool `cli_only` names,
/// that `--gui` comes in a later version, the command not handed over; for a tool whose
/// `gui_run` refuses, `error: ` and the refusal's text.
fn start_autorun(
    tools: &mut [Box<dyn StudioTool>],
    cli_only: &[&str],
    tool: &str,
    matches: &ArgMatches,
    ctx: &ToolContext,
) -> Result<(), String> {
    if cli_only.contains(&tool) {
        return Err(format!(
            "`--gui` comes in a later version. Run the command without it, or run `{EXE_NAME}` alone to open the window."
        ));
    }
    tools
        .iter_mut()
        .find(|registered| registered.id() == tool)
        .expect("the launch's parser accepts only a registered tool's subcommand")
        .gui_run(matches, ctx)
        .map_err(|error| format!("error: {error:#}"))
}

/// Starts the window's session link (`session_link::start`, which says what
/// `target` and `restart` are) and returns it with the window's own session
/// folder name, which Report a problem's earlier-sessions list leaves out.
fn start_session(
    recorder: &Recorder,
    target: Option<Box<dyn Write + Send>>,
    restart: Box<dyn FnMut() -> Option<Box<dyn Write + Send>> + Send>,
    data_dir: &Path,
) -> (session_link::SessionLink, String) {
    let header = SessionHeader::for_this_window();
    let folder = session_folder_name(&header);
    let link = session_link::start(recorder, target, restart, data_dir, header);
    (link, folder)
}

/// The session's end for the link's closing message: `Crashed` on the panic
/// guard's own exit code (`PANIC_EXIT`), `Closed` on every other end, a clean
/// close and a window that never opened alike. `Ended` is the monitor's
/// verdict on a session that sent nothing, never the window's own message.
fn session_end(code: ExitCode) -> SessionEnd {
    if code == ExitCode::from(PANIC_EXIT) {
        SessionEnd::Crashed
    } else {
        SessionEnd::Closed
    }
}

/// Ends the window's session `link`, when the run opened one, with the ending the run's
/// exit `code` maps to (`session_end`).
fn close_session(link: Option<session_link::SessionLink>, code: ExitCode) {
    if let Some(link) = link {
        link.close(session_end(code));
    }
}

/// Binds this process to the console of the terminal that started it, so a command's
/// output prints where it was run: a GUI-subsystem exe owns no console of its own.
/// `false` when that failed, as it does when the parent has no console (a launch from
/// Explorer with arguments): output then goes where the inherited handles point, which is
/// all a GUI-subsystem exe can do.
#[cfg(windows)]
fn attach_parent_console() -> bool {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
    // SAFETY: `AttachConsole` takes a process id and no pointer of ours and binds no
    // memory; it only attaches this process to its parent's console.
    unsafe { AttachConsole(ATTACH_PARENT_PROCESS) }.is_ok()
}

/// No subsystem split off Windows: the terminal's console is this process's already.
#[cfg(not(windows))]
fn attach_parent_console() -> bool {
    true
}

/// Attaches the console, and returns whether an error printed on stderr can then be read:
/// on that console, or through a standard error the launcher handed down (a pipe, a file or
/// `NUL`), whose reader a dialog would only keep waiting.
#[cfg(windows)]
fn error_can_be_read() -> bool {
    use std::os::windows::io::AsRawHandle;
    // Read first, since attaching a console gives the process a standard error.
    let handed_down = !io::stderr().as_raw_handle().is_null();
    attach_parent_console() || handed_down
}

/// Off Windows stderr is always the launcher's.
#[cfg(not(windows))]
fn error_can_be_read() -> bool {
    true
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().collect();
    let cli_only = cli_only(env!("CARGO_PKG_VERSION"));
    // The monitor and the crash test are read before the command line is parsed:
    // neither is a command a member types, so neither is in `--help`.
    match hidden_launch(&args) {
        Some(HiddenLaunch::Monitor {
            data_dir,
            socket,
            slot,
        }) => {
            return run_monitor(&data_dir, &socket, slot, &mut std::io::stdin());
        }
        Some(HiddenLaunch::CrashTest(test)) => {
            return run_gui_mode(tools(), cli_only, Some(test), None);
        }
        None => {}
    }
    // Only a launch that prints attaches to a console: a CLI run, help, a clap error, or a
    // refused `--gui` launch (`run_gui_mode`). A window left attached keeps its launcher's
    // console open while it runs (a batch file's `start` would leave it), and
    // closing that console ends the window mid-compile, past its close prompt.
    let tools = tools();
    let launch = match parse_launch(&tools, args) {
        Ok(launch) => launch,
        Err(error) => {
            let readable = error_can_be_read();
            // `--help` and `--version` come here too, and are no errors.
            if error.use_stderr() {
                // clap prints the text itself, in a terminal's colours.
                let print = |_: &str| error.exit();
                tell_refused_launch(readable, &error.to_string(), print, show_dialog);
                std::process::exit(error.exit_code());
            }
            error.exit()
        }
    };
    // The window, `--gui` included, installs its own sink (`gui_log`) after the startup
    // resolves the data location; the console's `env_logger` is the CLI and help modes'.
    if !matches!(launch.mode, LaunchMode::Gui | LaunchMode::GuiAutorun { .. }) {
        attach_parent_console();
        install_cli_logger(launch.verbosity);
    }
    match launch.mode {
        LaunchMode::Gui => run_gui_mode(tools, cli_only, None, None),
        LaunchMode::GuiAutorun { tool, matches } => {
            run_gui_mode(tools, cli_only, None, Some((&tool, &matches)))
        }
        LaunchMode::Cli { tool, matches } => {
            run_cli_mode(&tools, &tool, &matches, launch.log_file.as_deref())
        }
        LaunchMode::Help {
            chapter,
            topic,
            export,
        } => run_help_mode(&tools, cli_only, chapter, topic, export),
    }
}

#[cfg(test)]
mod tests;
