use std::fs;

use studio_core::{
    CliError, HelpSection, Notice, NoticeKind, PipelineEvent, PipelineEventEnvelope, RunId,
};

use super::*;
use crate::test_dir::TestDir;

// A normal start shows its text in a dialog, at its level: the startup failure
// as an error, the unclean-session notice as information.
#[test]
fn a_normal_start_shows_its_text_in_a_dialog() {
    let mut shown = Vec::new();
    for (level, text) in [
        (MessageLevel::Error, "the failure"),
        (MessageLevel::Info, "the notice"),
    ] {
        tell(false, level, text, |level, text| {
            shown.push(format!("{level:?}: {text}"));
        });
    }
    assert_eq!(shown, ["Error: the failure", "Info: the notice"]);
}

// A crash test shows no dialog: it would wait for a click nobody makes.
#[test]
fn a_crash_test_shows_no_dialog() {
    for level in [
        MessageLevel::Info,
        MessageLevel::Warning,
        MessageLevel::Error,
    ] {
        tell(true, level, "the text", |_, text| {
            panic!("a crash test showed a dialog: {text}")
        });
    }
}

// A file dropped on the exe is refused by the parser, with nowhere to print it.
#[test]
fn a_refused_launch_is_printed_where_it_can_be_read_and_shown_in_a_dialog_elsewhere() {
    let dropped = ["UTW.exe", r"C:\exports\co Midcup Map.zip"];
    let Err(error) = parse_launch(&tools(), dropped.map(OsString::from)) else {
        panic!("the premise: a file is no command")
    };
    let text = error.to_string();
    assert!(text.starts_with("error: "), "{text}");
    for readable in [true, false] {
        let (mut printed, mut shown) = (None, None);
        tell_refused_launch(
            readable,
            &text,
            |text| printed = Some(text.to_owned()),
            |level, text| shown = Some(format!("{level:?}: {text}")),
        );
        assert_eq!(printed, readable.then(|| text.clone()), "{readable}");
        assert_eq!(
            shown,
            (!readable).then(|| format!("Error: {text}")),
            "{readable}"
        );
    }
}

// The test's own standard error is one handed down, and its process, which has a console,
// can attach to no other.
#[cfg(windows)]
#[test]
fn an_error_can_be_read_through_a_standard_error_handed_down() {
    assert!(
        !attach_parent_console(),
        "the premise: nothing to attach to"
    );
    assert!(error_can_be_read());
}

// The registry repeats the tools' own labels and icons: a registered tool's rail glyph is
// its `icon()`, never a second spelling that could drift.
#[test]
fn every_registered_tool_has_a_matching_planned_entry() {
    for tool in tools() {
        let entry = PLANNED
            .iter()
            .find(|entry| entry.id == tool.id())
            .unwrap_or_else(|| panic!("{} is missing from the registry", tool.id()));
        assert_eq!(entry.label, tool.label());
        assert_eq!(entry.icon, tool.icon());
    }
}

// ST-SIDE-13
#[test]
fn the_compiler_and_the_export_upgrader_are_cli_only_but_in_a_dev_build() {
    let dir = TestDir::new("cli_only_autorun");
    let later = format!(
        "`--gui` comes in a later version. Run the command without it, or run `{EXE_NAME}` \
         alone to open the window."
    );
    let no_command = |tool| Err(format!("error: {tool} has no GUI-runnable commands"));
    // `0.0.3-dev.1` does not end in `-dev`.
    for (version, windows_shown) in [
        ("0.0.3", false),
        ("0.0.3-test.1", false),
        ("0.0.3-dev", true),
        ("0.0.3-dev.1", false),
        ("0.1.0-test.17-dev", true),
    ] {
        let marked = cli_only(version);
        let expected: &[&str] = if windows_shown {
            &[]
        } else {
            &["compiler", "export-upgrader"]
        };
        assert_eq!(marked, expected, "{version}");

        // What each tool's own `gui_run` answers, where it is asked: the Compiler takes its
        // `compile`, the other two run no command in their windows.
        for (command, own_answer) in [
            (&["compiler", "compile"][..], Ok(())),
            (
                &["export-upgrader", "upgrade", "old"],
                no_command("export-upgrader"),
            ),
            (
                &["save-editor", "diff", "a.bin", "b.bin"],
                no_command("save-editor"),
            ),
        ] {
            let args = ["utw", "--gui"].iter().chain(command).map(OsString::from);
            let mut tools = tools();
            let launch = parse_launch(&tools, args).unwrap();
            let LaunchMode::GuiAutorun { tool, matches } = launch.mode else {
                panic!("the premise: a `--gui` launch")
            };
            let (events_tx, _) = unbounded();
            let (requests_tx, _) = unbounded();
            let ctx = ToolContext::new(
                Arc::new(Mutex::new(Settings::default())),
                AppPaths {
                    exe_dir: dir.path().to_path_buf(),
                    data_dir: None,
                },
                events_tx,
                requests_tx,
            );
            let answer = start_autorun(&mut tools, marked, &tool, &matches, &ctx);
            let expected = if expected.contains(&command[0]) {
                Err(later.clone())
            } else {
                own_answer
            };
            assert_eq!(answer, expected, "{version}: {command:?}");
        }
    }
}

// A `-dev` build's sidebar, which draws each registered tool as a clickable entry, in the
// order `tools` gives.
#[test]
fn the_sidebar_s_four_clickable_entries_are_in_this_order() {
    let labels: Vec<&str> = tools().iter().map(|tool| tool.label()).collect();
    assert_eq!(
        labels,
        [
            "The Compiler",
            "Save editor",
            "Ruleset editor (WIP)",
            "Export upgrader"
        ]
    );
}

// The settings menu draws a section for the tools with a settings form alone: the
// Ruleset editor's table holds only what it writes for itself, and the Export
// upgrader's nothing.
#[test]
fn the_compiler_and_the_save_editor_alone_have_a_settings_form() {
    let mut with_form: Vec<&str> = tools()
        .iter()
        .filter(|tool| tool.has_settings_view())
        .map(|tool| tool.id())
        .collect();
    with_form.sort_unstable();
    assert_eq!(with_form, ["compiler", "save-editor"]);
}

#[test]
fn each_verbosity_maps_to_its_level() {
    assert_eq!(log_level(0), LevelFilter::Warn);
    assert_eq!(log_level(1), LevelFilter::Info);
    assert_eq!(log_level(2), LevelFilter::Debug);
    assert_eq!(log_level(3), LevelFilter::Trace);
}

// The session's closing message is `crashed` on the panic guard's own exit
// code alone: a clean close and a window that could not open (3) are
// `closed`, and `ended` is the monitor's verdict, never the window's own.
#[test]
fn the_session_end_is_crashed_only_on_the_panic_exit_code() {
    assert!(matches!(
        session_end(ExitCode::from(PANIC_EXIT)),
        SessionEnd::Crashed
    ));
    assert!(matches!(session_end(ExitCode::SUCCESS), SessionEnd::Closed));
    assert!(matches!(session_end(ExitCode::from(3)), SessionEnd::Closed));
}

// A process can install one logger only, so this is the one test that installs it.
#[test]
fn installing_the_logger_sets_the_verbosity_level() {
    install_cli_logger(1);
    // `RUST_LOG` in the environment overrides `-v` by design, so with it set the test can
    // only check that a logger is installed.
    if std::env::var_os("RUST_LOG").is_some() {
        assert_ne!(log::max_level(), LevelFilter::Off);
    } else {
        assert_eq!(log::max_level(), LevelFilter::Info);
    }
}

// Every `when`/`effect` cell of every registered tool's catalog reads for a member:
// none of the code's own vocabulary reaches the Messages topic (`CONTRIBUTING.md`
// "Code style").
#[test]
fn every_catalog_row_is_written_for_a_member() {
    const WORDS: &[&str] = &[
        "PassedThrough",
        "DropFile",
        "DropPart",
        "DropSlot",
        "DropFolder",
        "DropExport",
        "AbortRun",
        "Red",
        "Blue",
        "Fox",
        "context",
    ];
    const SUBSTRINGS: &[&str] = &[".md", "spec/", "plans/", "—"];
    let mut hits = Vec::new();
    for tool in tools() {
        for row in &tool.help().messages {
            for (cell_name, cell) in [("when", row.when), ("effect", row.effect)] {
                for word in cell.split(|c: char| !c.is_ascii_alphanumeric()) {
                    if WORDS.contains(&word) {
                        hits.push(format!("{} {} {cell_name}: {word}", tool.id(), row.code));
                    }
                }
                for needle in SUBSTRINGS {
                    if cell.contains(needle) {
                        hits.push(format!("{} {} {cell_name}: {needle}", tool.id(), row.code));
                    }
                }
            }
        }
    }
    assert!(hits.is_empty(), "{}", hits.join("\n"));
}

// The longest topic title a tool carries is the fixture of studio_core's
// tree-width test (`terminal_section` in `shell::help_window`'s tests): a
// tool whose title outgrows it moves that fixture, so the 220-point tree is
// held to the real longest name.
#[test]
fn no_topic_title_is_longer_than_the_tree_width_tests() {
    const LONGEST: &str = "The team view and the Team menu";
    let mut longer = Vec::new();
    for tool in tools() {
        for topic in &tool.help().topics {
            if topic.title.chars().count() > LONGEST.chars().count() {
                longer.push(format!("{} {}: {:?}", tool.id(), topic.slug, topic.title));
            }
        }
    }
    assert!(
        longer.is_empty(),
        "a topic title is longer than {LONGEST:?}; put it in studio_core's \
         tree-width test as the longest: {}",
        longer.join("\n")
    );
}

/// The template's `pes_folder_path` line.
const TEMPLATE_PES_FOLDER_LINE: &str =
    "pes_folder_path = 'C:\\Program Files (x86)\\Pro Evolution Soccer 20**'";
/// The `pes_folder_path` line a fresh write produces: the template's on Windows, the
/// empty default elsewhere (no default install path exists off Windows).
#[cfg(windows)]
const FRESH_PES_FOLDER_LINE: &str = TEMPLATE_PES_FOLDER_LINE;
#[cfg(not(windows))]
const FRESH_PES_FOLDER_LINE: &str = "pes_folder_path = \"\"";

// A settings file written fresh is the template, comments included: each value the
// template shows is the code's default, but for the PES folder off Windows.
// `load_settings` is the real call; a `data/` with the settings file makes its location
// the test folder's, so the real config folder is never read.
#[test]
fn a_fresh_settings_file_is_the_template_with_the_code_s_defaults() {
    let dir = TestDir::new("template_settings");
    fs::create_dir_all(dir.path().join("data")).unwrap();
    fs::write(dir.path().join("data").join(SETTINGS_FILE_NAME), "").unwrap();
    let (mut settings, _) = load_settings(&tools(), dir.path().to_path_buf()).unwrap();

    let fresh = TestDir::new("template_settings_fresh");
    let path = fresh.path().join(SETTINGS_FILE_NAME);
    settings.save(&path).unwrap();

    let expected = SETTINGS_TEMPLATE.replace(TEMPLATE_PES_FOLDER_LINE, FRESH_PES_FOLDER_LINE);
    let written = fs::read_to_string(&path).unwrap();
    for (line, (written, wanted)) in written.lines().zip(expected.lines()).enumerate() {
        assert_eq!(written, wanted, "line {}", line + 1);
    }
    assert_eq!(
        written.lines().count(),
        expected.lines().count(),
        "the line counts differ"
    );
}

/// A releases list whose one release is newer than any version of the program.
fn newer_release() -> String {
    format!(
        r#"[{{"tag_name": "{TAG_PREFIX}999.0.0", "body": null, "html_url": "u", "assets": []}}]"#,
        TAG_PREFIX = updater::TAG_PREFIX
    )
}

/// A hang bound on another thread's report, never a speed bound: a
/// passing wait returns as soon as the report comes.
const GUARD: std::time::Duration = std::time::Duration::from_secs(120);

/// The check's reply for `body`, as the check's thread parses it.
fn reply_of(body: &str) -> CheckReply {
    updater::newest_release(body)
}

/// A receiver holding `reply` already, its sender gone.
fn arrived(reply: CheckReply) -> Receiver<CheckReply> {
    let (tx, rx) = crossbeam_channel::bounded(1);
    tx.send(reply).unwrap();
    rx
}

/// What `report_update` writes to a fresh run's log for `reply`, with `skipped` as the
/// settings' `skipped_version`, once asserted that it wrote the same to stderr. The
/// log's folder is `update_report_<case>`.
fn reported(case: &str, reply: Option<&Receiver<CheckReply>>, skipped: Option<&str>) -> String {
    let dir = TestDir::new(&format!("update_report_{case}"));
    let path = dir.path().join("run_log.txt");
    let log = RunLog::open(&path).unwrap();
    let mut stderr = Vec::new();
    report_update(reply, skipped, &mut stderr, Some(&log)).unwrap();
    let written = fs::read_to_string(&path).unwrap();
    assert_eq!(
        String::from_utf8(stderr).unwrap(),
        written,
        "stderr and the log alike"
    );
    written
}

/// A tool whose one command emits a line, publishes a notice and succeeds, for the run
/// tests of the notices.
/// With `fetch_called`, the receiving end of a fake fetch's channel, the command then
/// waits for the fetch and returns 0 when it was called during the run, 1 when it was
/// dropped uncalled (the channel's one sender gone) and 2 when `GUARD` passed first.
#[derive(Default)]
struct NoticeTool {
    fetch_called: Option<Receiver<()>>,
}

impl StudioTool for NoticeTool {
    fn id(&self) -> &'static str {
        "notice-tool"
    }
    fn label(&self) -> &'static str {
        "Notice tool"
    }
    fn icon(&self) -> &'static str {
        "i"
    }
    fn view(&mut self, _ui: &mut egui::Ui, _ctx: &ToolContext) {}
    fn default_settings(&self) -> toml::Table {
        toml::Table::new()
    }
    fn help(&self) -> HelpSection {
        HelpSection {
            title: "Notice tool",
            topics: Vec::new(),
            messages: Vec::new(),
        }
    }
    fn cli_command(&self) -> clap::Command {
        clap::Command::new("notice-tool")
    }
    fn cli_run(&self, _matches: &clap::ArgMatches, ctx: &ToolContext) -> Result<u8, CliError> {
        ctx.emit(PipelineEventEnvelope {
            run_id: RunId(1),
            export_id: None,
            export_revision: None,
            made_at: None,
            event: PipelineEvent::Output("the notice tool's line".to_owned()),
        });
        ctx.notify(Notice {
            text: "the notice tool's notice".to_owned(),
            kind: NoticeKind::Info,
            action: None,
        });
        Ok(
            match self.fetch_called.as_ref().map(|rx| rx.recv_timeout(GUARD)) {
                None | Some(Ok(())) => 0,
                Some(Err(crossbeam_channel::RecvTimeoutError::Disconnected)) => 1,
                Some(Err(crossbeam_channel::RecvTimeoutError::Timeout)) => 2,
            },
        )
    }
}

// ST-CLI-05
#[test]
fn a_tool_command_starts_the_check_only_with_checks_on() {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let fetch: Arc<Fetch> = Arc::new(move || {
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(newer_release())
    });
    let mut common = CommonSettings {
        check_for_updates: true,
        ..CommonSettings::default()
    };
    let reply = start_update_check(&common, Arc::clone(&fetch))
        .expect("checks on: a check starts")
        .recv_timeout(GUARD)
        .expect("the check replies");
    let newest = reply.expect("the list parses").expect("a release");
    assert_eq!(newest.version.to_string(), "999.0.0");
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    common.check_for_updates = false;
    assert!(start_update_check(&common, fetch).is_none(), "checks off");
    assert_eq!(calls.load(Ordering::SeqCst), 1, "checks off: no fetch");
}

// ST-CLI-05
#[test]
fn the_notice_is_written_when_the_reply_has_arrived_and_offers_a_release() {
    let offer = reply_of(&newer_release());
    let line = updater::command_line_notice(offer.as_ref().unwrap().as_ref(), None)
        .expect("the premise: the release is offered");
    assert!(line.contains("v999.0.0"), "{line}");
    assert_eq!(
        reported("offered", Some(&arrived(offer)), None),
        format!("{line}\n")
    );

    let skipped = arrived(reply_of(&newer_release()));
    assert_eq!(
        reported("skipped", Some(&skipped), Some("999.0.0")),
        "",
        "skipped"
    );
    let failed = arrived(reply_of("not json"));
    assert_eq!(reported("failed", Some(&failed), None), "", "failed");
    assert_eq!(reported("checks_off", None, None), "", "checks off");
}

// ST-CLI-05
#[test]
fn a_reply_that_has_not_arrived_writes_nothing_and_is_not_waited_for() {
    let (tx, rx) = crossbeam_channel::bounded(1);
    let (go_tx, go_rx) = crossbeam_channel::bounded::<()>(1);
    // The reply comes only if the report has not returned within the wait: a report
    // that waited for it would then write the line and fail the test, not hang it.
    let check = std::thread::spawn(move || {
        if go_rx.recv_timeout(GUARD).is_err() {
            tx.send(reply_of(&newer_release())).unwrap();
        }
    });
    let written = reported("not_arrived", Some(&rx), None);
    assert_eq!(written, "");
    assert!(
        matches!(rx.try_recv(), Err(crossbeam_channel::TryRecvError::Empty)),
        "the premise: the check's sender is still alive"
    );
    go_tx.send(()).unwrap();
    check.join().unwrap();
}

// ST-CLI-05
#[test]
fn the_notice_is_the_last_line_of_a_tool_commands_run() {
    let dir = TestDir::new("update_last_line");
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    // The settings file is what makes `data/` the data location: without it the
    // machine's own settings would be read.
    fs::write(data.join(SETTINGS_FILE_NAME), "").unwrap();
    let tools = tools();
    let (settings, paths) =
        startup_in(&tools, dir.path().to_path_buf()).unwrap_or_else(|(_, text)| panic!("{text}"));
    assert_eq!(
        paths.data_dir.as_deref(),
        Some(data.as_path()),
        "the premise"
    );
    // A refused command: the run has a line of its own, and reads no game folder.
    let args = [
        "utw",
        "compiler",
        "compile",
        "--no-deploy",
        "--mode",
        "test",
    ];
    let launch = parse_launch(&tools, args.map(OsString::from)).unwrap();
    let LaunchMode::Cli { tool, matches } = launch.mode else {
        panic!("the premise: a tool's command")
    };
    let offer = reply_of(&newer_release());
    let notice = updater::command_line_notice(offer.as_ref().unwrap().as_ref(), None)
        .expect("the premise: the release is offered");
    let path = dir.path().join("run_log.txt");
    let log = Arc::new(RunLog::open(&path).unwrap());
    let update = Some(arrived(offer));
    let mut stderr = Vec::new();
    let code = run_loaded(
        &tools,
        &tool,
        &matches,
        Some(log),
        &mut stderr,
        (settings, paths),
        update,
    );
    assert_eq!(code.unwrap(), 2);
    let written = fs::read_to_string(&path).unwrap();
    let [error, last] = written.lines().collect::<Vec<_>>()[..] else {
        panic!("the refusal's line, then the notice: {written}")
    };
    assert!(error.starts_with("error: "), "{written}");
    assert_eq!(last, notice);
    assert_eq!(
        String::from_utf8(stderr).unwrap(),
        format!("{notice}\n"),
        "the notice on stderr too"
    );

    // The same run with the newer release skipped: only the refusal's
    // line, no notice.
    let (mut settings, paths) =
        startup_in(&tools, dir.path().to_path_buf()).unwrap_or_else(|(_, text)| panic!("{text}"));
    settings.common.skipped_version = Some("999.0.0".to_owned());
    let skipped_path = dir.path().join("skipped_log.txt");
    let skipped_log = Arc::new(RunLog::open(&skipped_path).unwrap());
    let mut stderr = Vec::new();
    let code = run_loaded(
        &tools,
        &tool,
        &matches,
        Some(skipped_log),
        &mut stderr,
        (settings, paths),
        Some(arrived(reply_of(&newer_release()))),
    );
    assert_eq!(code.unwrap(), 2);
    let written = fs::read_to_string(&skipped_path).unwrap();
    let [error] = written.lines().collect::<Vec<_>>()[..] else {
        panic!("the refusal's line alone, no notice: {written}")
    };
    assert!(error.starts_with("error: "), "{written}");
    assert!(
        stderr.is_empty(),
        "the skipped release prints nothing on stderr"
    );
}

// A command that succeeds, the usual case, gets the update's notice after its own output
// too, a notice the command publishes included.
// ST-CLI-01, ST-CLI-05
#[test]
fn the_notice_follows_the_output_of_a_command_that_succeeds() {
    let dir = TestDir::new("update_after_success");
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join(SETTINGS_FILE_NAME), "").unwrap();
    let tools: Vec<Box<dyn StudioTool>> = vec![Box::new(NoticeTool::default())];
    let (settings, paths) =
        startup_in(&tools, dir.path().to_path_buf()).unwrap_or_else(|(_, text)| panic!("{text}"));
    let args = ["utw", "notice-tool"];
    let launch = parse_launch(&tools, args.map(OsString::from)).unwrap();
    let LaunchMode::Cli { tool, matches } = launch.mode else {
        panic!("the premise: a tool's command")
    };
    let offer = reply_of(&newer_release());
    let notice = updater::command_line_notice(offer.as_ref().unwrap().as_ref(), None)
        .expect("the premise: the release is offered");
    let path = dir.path().join("run_log.txt");
    let log = Arc::new(RunLog::open(&path).unwrap());
    let mut stderr = Vec::new();
    let code = run_loaded(
        &tools,
        &tool,
        &matches,
        Some(log),
        &mut stderr,
        (settings, paths),
        Some(arrived(offer)),
    );
    assert_eq!(code.unwrap(), 0);
    let written = fs::read_to_string(&path).unwrap();
    let mut lines: Vec<&str> = written.lines().collect();
    assert_eq!(lines.pop(), Some(notice.as_str()), "the notice as the last");
    // The line and the tool's own notice are printed by a thread each, in either order.
    lines.sort_unstable();
    assert_eq!(
        lines,
        ["the notice tool's line", "the notice tool's notice"]
    );
    assert_eq!(
        String::from_utf8(stderr).unwrap(),
        format!("{notice}\n"),
        "the notice on stderr too"
    );
}

/// Runs the notice tool's command through `run_command_after_startup` with
/// `check_for_updates` as given and a fake fetch whose channel the tool waits on, and
/// returns the tool's code: 0 when the fetch was called during the run, 1 when it was
/// dropped uncalled (`NoticeTool`).
fn run_with_fake_fetch(case: &str, check_for_updates: bool) -> u8 {
    let dir = TestDir::new(&format!("update_check_fetch_{case}"));
    let data = dir.path().join("data");
    fs::create_dir_all(&data).unwrap();
    fs::write(data.join(SETTINGS_FILE_NAME), "").unwrap();
    // The fake fetch holds the channel's one sender, so the tool's wait ends either way.
    let (called_tx, called_rx) = crossbeam_channel::unbounded();
    let fetch: Arc<Fetch> = Arc::new(move || {
        called_tx.send(()).unwrap();
        Ok(newer_release())
    });
    let tools: Vec<Box<dyn StudioTool>> = vec![Box::new(NoticeTool {
        fetch_called: Some(called_rx),
    })];
    let (mut settings, paths) =
        startup_in(&tools, dir.path().to_path_buf()).unwrap_or_else(|(_, text)| panic!("{text}"));
    settings.common.check_for_updates = check_for_updates;
    let args = ["utw", "notice-tool"];
    let launch = parse_launch(&tools, args.map(OsString::from)).unwrap();
    let LaunchMode::Cli { tool, matches } = launch.mode else {
        panic!("the premise: a tool's command")
    };
    let path = dir.path().join("run_log.txt");
    let log = Arc::new(RunLog::open(&path).unwrap());
    run_command_after_startup(&tools, &tool, &matches, Some(log), (settings, paths), fetch).unwrap()
}

// The check starts before the tool's run, so even a quick command can show its notice,
// and only with checks on.
// ST-CLI-05
#[test]
fn a_tool_commands_run_starts_the_update_check_with_its_fetch() {
    assert_eq!(
        run_with_fake_fetch("on", true),
        0,
        "checks on: the fetch is called while the tool runs"
    );
    assert_eq!(
        run_with_fake_fetch("off", false),
        1,
        "checks off: the fetch is dropped uncalled"
    );
}

// A settings file that does not parse fails startup with code 2 (nothing ran) and
// the `error: ` text the mode reports; the test's `data/` makes the location
// portable, so the real config folder is never read.
#[test]
fn a_settings_file_that_does_not_parse_fails_startup_with_code_2() {
    let dir = TestDir::new("bad_settings");
    fs::create_dir_all(dir.path().join("data")).unwrap();
    fs::write(
        dir.path().join("data").join(SETTINGS_FILE_NAME),
        "not = [toml",
    )
    .unwrap();
    let Err((code, text)) = startup_in(&tools(), dir.path().to_path_buf()) else {
        panic!("a settings file that does not parse is a startup failure")
    };
    assert_eq!(code, 2);
    assert!(text.starts_with("error: "), "{text}");
}

// UTW_WRITE_DRAFT_HELP is the recipe's write mode: `just draft-help` reruns the test with it set.
// Windows only: the drafts show the Windows build, whose help names the program `UTW`,
// where every other platform's build writes `utw` (`exe_name!`), so the file can match
// one platform's help alone.
#[cfg(windows)]
#[test]
fn the_draft_help_file_is_the_builds_help() {
    let expected = studio_core::help::draft_script(&tools());
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/prototypes/help.js");
    if std::env::var_os("UTW_WRITE_DRAFT_HELP").is_some() {
        let tmp = file.with_extension("js.tmp");
        fs::write(&tmp, &expected).unwrap();
        fs::rename(&tmp, &file).unwrap();
        return;
    }
    let actual = fs::read_to_string(&file).unwrap_or_else(|error| {
        panic!(
            "{} cannot be read ({error}); `just draft-help` writes it",
            file.display()
        )
    });
    let actual_lines: Vec<&str> = actual.lines().collect();
    let expected_lines: Vec<&str> = expected.lines().collect();
    for index in 0..actual_lines.len().max(expected_lines.len()) {
        let in_file = actual_lines.get(index).copied().unwrap_or("<absent>");
        let in_build = expected_lines.get(index).copied().unwrap_or("<absent>");
        if in_file != in_build {
            panic!(
                "{} differs from the build's help at line {}; `just draft-help` writes \
                 it again\n  the file: {in_file}\n  the build: {in_build}",
                file.display(),
                index + 1
            );
        }
    }
    // The lines match, so only their ends can differ: `lines()` reads CRLF as LF.
    assert!(
        actual == expected,
        "{} differs from the build's help in its line ends; `just draft-help` writes it again",
        file.display()
    );
}
