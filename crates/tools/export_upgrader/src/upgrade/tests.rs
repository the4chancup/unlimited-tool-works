use std::sync::Arc;

use super::read::first_of_two_colors;
use super::*;
use crate::cancel::RunCancel;
use crate::messages::{UnmigratedReason, unmigrated};
use crate::players::path_scope;
use crate::test_exports::OldRequirement::{Kits, Logo};
use crate::test_support::{complete_old, file_count, progress_events, scratch, test_ctx};
use vtree::ScopePath;

/// The run's `unmigrated_content` findings as (scope path, context) pairs.
fn unmigrated_findings(
    events_rx: &crossbeam_channel::Receiver<PipelineEventEnvelope>,
) -> Vec<(String, Vec<(String, String)>)> {
    events_rx
        .try_iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message)
                if message.code.code.as_ref() == "unmigrated_content" =>
            {
                let path = match &message.scope {
                    Scope::File { path, .. } | Scope::Folder { path, .. } => {
                        path.as_str().to_owned()
                    }
                    Scope::Run | Scope::Export { .. } | Scope::RosterEntry { .. } => String::new(),
                };
                Some((path, message.context))
            }
            _ => None,
        })
        .collect()
}

/// Every path below `folder`, a folder as `None` and a file as a hash of
/// its bytes, sorted: what a read must leave untouched.
fn tree(folder: &Path) -> Vec<(PathBuf, Option<u64>)> {
    use std::hash::{Hash, Hasher};
    let mut entries = Vec::new();
    let mut dirs = vec![folder.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path.clone());
                entries.push((path, None));
            } else {
                let mut hash = std::collections::hash_map::DefaultHasher::new();
                fs::read(&path).unwrap().hash(&mut hash);
                entries.push((path, Some(hash.finish())));
            }
        }
    }
    entries.sort();
    entries
}

/// The export the read tests share: `co Spring` under `root`, its Note
/// holding a team colour that does not read and an `Other/` file the
/// steps leave, completed by `complete_old`, the PES 21 fixture save
/// written as `EDIT` beside it. Returns the root, the `check_export`
/// invocation and the args a run takes.
fn read_fixture(name: &str) -> (PathBuf, Invocation, UpgradeArgs) {
    let root = scratch(name);
    let export = root.join("co Spring");
    fs::create_dir_all(export.join("Other")).unwrap();
    fs::write(
        export.join("co Note.txt"),
        "Team: /co/\r\n\r\nTeam Colours:\r\n- 1st: 048 146 082\r\n- 2nd: blue\r\n- 3rd: 000 000 000\r\n",
    )
    .unwrap();
    fs::write(export.join("Other/readme.txt"), b"readme").unwrap();
    complete_old(&export);
    let save = root.join("EDIT");
    fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let args = UpgradeArgs {
        exports: vec![export.clone()],
        all: None,
        savefile: Some(save),
        loose: false,
        coverage: None,
        output: None,
    };
    let invocation = check_export(&export, &args).unwrap();
    (root, invocation, args)
}

#[cfg(windows)]
#[test]
fn a_publish_whose_rename_fails_reports_no_verdict_line() {
    // A file inside the staging folder held open without delete sharing
    // keeps the rename failing through its retries: the run aborts, and no
    // line says the export is written.
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let root = scratch("publish_held");
    fs::create_dir_all(root.join("staging")).unwrap();
    fs::write(root.join("staging/held.txt"), b"held").unwrap();
    let held = fs::File::options()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(root.join("staging/held.txt"))
        .unwrap();
    let (ctx, events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);

    let error = publish(&mut events, &root.join("staging"), &root.join("output"))
        .expect_err("the held file keeps the rename failing");
    drop(held);

    assert_eq!(error.exit_code, ABORTED, "{error}");
    let codes: Vec<String> = events_rx
        .try_iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message) => Some(message.code.code.to_string()),
            _ => None,
        })
        .collect();
    assert!(codes.is_empty(), "{codes:?}");
    assert!(root.join("staging/held.txt").exists());
    assert!(!root.join("output").exists());
}

/// Asserts `events_rx` holds exactly one `Message`, `export_extract_failed`
/// scoped to the output export: the failure an output listing that cannot be
/// read or parsed is reported with.
fn assert_output_extract_failed(events_rx: &crossbeam_channel::Receiver<PipelineEventEnvelope>) {
    let messages: Vec<Message> = events_rx
        .try_iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    let [message] = messages.as_slice() else {
        panic!("one message: {messages:?}")
    };
    assert_eq!(message.code.code.as_ref(), "export_extract_failed");
    assert_eq!(message.scope, Scope::Export { export_id: OUTPUT });
}

#[test]
fn an_input_ending_in_a_dot_or_dot_dot_resolves_to_its_folder() {
    let root = scratch("resolve_input");
    fs::create_dir_all(root.join("co Spring/Other")).unwrap();
    for input in [
        root.join("co Spring").join("."),
        root.join("co Spring").join("Other").join(".."),
    ] {
        let resolved = resolve_input(&input).unwrap();
        assert_eq!(source::source_name(&resolved), "co Spring", "{input:?}");
        // Compared by their real paths: a trailing `..` is resolved through the
        // file system on POSIX, and the path built for the scratch folder need not
        // be its real path.
        assert_eq!(
            resolved.parent().unwrap().canonicalize().unwrap(),
            root.canonicalize().unwrap(),
            "{input:?}"
        );
    }
}

// `.copying` ends the name of an export the window is still copying in.
#[test]
fn an_export_still_being_copied_in_is_not_listed() {
    let root = scratch("listing_passes_over_copying");
    for folder in ["b Spring", "co Spring.copying", "a Autumn.COPYING"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    fs::write(root.join("co Summer.7z.copying"), b"half").unwrap();
    assert_eq!(exports_in(&root).unwrap(), [root.join("b Spring")]);
}

// Windows lists a folder in an order of its own, which has `_` after the letters.
#[test]
fn exports_are_listed_by_name_in_any_letter_case() {
    let root = scratch("listing_order");
    let sorted = ["a Spring", "B Spring", "c_Spring", "co Spring"];
    for folder in sorted {
        fs::create_dir(root.join(folder)).unwrap();
    }
    assert_eq!(
        exports_in(&root).unwrap(),
        sorted.map(|name| root.join(name))
    );
}

#[test]
fn worst_tracks_the_worst_severity_reported() {
    let (ctx, _events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);
    assert_eq!(events.worst(), None);
    events.message(tool_message(
        Code::MigrationClean,
        Scope::Run,
        Disposition::Keep,
        vec![],
    ));
    assert_eq!(events.worst(), Some(Severity::Info));
    events.message(unmigrated(
        Scope::Run,
        Disposition::DropFile,
        UnmigratedReason::Unclaimed,
        None,
        vec![],
    ));
    assert_eq!(events.worst(), Some(Severity::Error));
    events.message(tool_message(
        Code::MigrationNotClean,
        Scope::Run,
        Disposition::Keep,
        vec![],
    ));
    assert_eq!(events.worst(), Some(Severity::Error));
}

#[test]
fn a_warning_finding_that_drops_something_is_not_clean() {
    // Below Error, a finding still refuses `migration_clean` when [`drops_content`] holds
    // for it, as it does for the output check's Warning on a player folder that the
    // roster does not list.
    let (ctx, _events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);
    assert!(!events.dropped());
    events.message(issue_message(&player_unlisted("warning_drop"), OUTPUT));
    assert_eq!(events.worst(), Some(Severity::Warning));
    assert!(events.dropped());
    assert_eq!(
        verdict(events.worst(), events.dropped()),
        (Code::MigrationNotClean, ERRORS)
    );
}

#[test]
fn the_verdict_is_clean_only_with_no_error_and_no_drop() {
    assert_eq!(verdict(None, false), (Code::MigrationClean, CLEAN));
    assert_eq!(
        verdict(Some(Severity::Warning), false),
        (Code::MigrationClean, CLEAN)
    );
    assert_eq!(
        verdict(Some(Severity::Warning), true),
        (Code::MigrationNotClean, ERRORS)
    );
    assert_eq!(
        verdict(Some(Severity::Error), false),
        (Code::MigrationNotClean, ERRORS)
    );
}

#[test]
fn a_team_color_entry_in_a_kit_spelling_keeps_its_first_color() {
    // Step 6: two parts that each read as one color; the first is kept.
    assert_eq!(
        first_of_two_colors("048 146 082 - 255 255 255"),
        Some("048 146 082")
    );
    assert_eq!(first_of_two_colors("#0070DD - #FFF468"), Some("#0070DD"));
}

#[test]
fn an_entry_that_is_not_two_colors_keeps_nothing() {
    // Three parts that each read as one color are no two-color entry,
    // leading bullet or not.
    assert_eq!(
        first_of_two_colors("048 146 082 - 255 255 255 - 000 000 000"),
        None
    );
    assert_eq!(
        first_of_two_colors("- 1st: 048 146 082 - 255 255 255 - 000 000 000"),
        None
    );
    // Nor is a part that reads as two colors (the second past the
    // capacity), one refused outright, or one that is blank.
    assert_eq!(
        first_of_two_colors("048 146 082\n255 255 255 - #FFFFFF"),
        None
    );
    assert_eq!(
        first_of_two_colors("048 146 082 255 255 255 - #FFFFFF"),
        None
    );
    assert_eq!(first_of_two_colors("048 146 082 -"), None);
    // A part that is no color at all.
    assert_eq!(first_of_two_colors("blue - 255 255 255"), None);
    // And one color alone is no entry in a kit entry's spelling.
    assert_eq!(first_of_two_colors("048 146 082"), None);
}

#[test]
fn a_model_file_in_any_letter_case_makes_a_loose_run_pre_fox() {
    let root = scratch("loose_model_case");
    fs::create_dir_all(root.join("co Spring/Boots/k0430 - Crocs")).unwrap();
    fs::write(root.join("co Spring/co Note.txt"), b"Team: /co/\r\n").unwrap();
    // A boots-named model: a valid name under pre-Fox, so the run is
    // clean and writes its output (an invalid one would leave none).
    fs::write(
        root.join("co Spring/Boots/k0430 - Crocs/boots.MODEL"),
        b"model",
    )
    .unwrap();
    complete_old(&root.join("co Spring"));
    let (ctx, _events_rx) = test_ctx();
    let args = UpgradeArgs {
        exports: vec![root.join("co Spring")],
        all: None,
        savefile: None,
        loose: true,
        coverage: None,
        output: None,
    };

    run(&args, &ctx, &Arc::default()).unwrap();
    // On the pre-Fox engine a worn boots folder stays shared; Fox
    // merges it into its one wearer's folder.
    assert!(
        root.join("co Full Spring/Boots/Crocs/boots.MODEL")
            .is_file(),
        "{:?}",
        root
    );
}

#[test]
fn a_refs_txt_that_is_not_utf8_is_unmigrated_and_no_players_txt_is_written() {
    let root = scratch("refs_not_utf8");
    // Notepad's ANSI: an accented name is no UTF-8 (step 9's
    // `Some((path, None))`).
    fs::create_dir_all(root.join("refs Spring/Players/arbiter")).unwrap();
    fs::write(root.join("refs Spring/refs.txt"), b"01 M\xfcller\r\n").unwrap();
    fs::write(
        root.join("refs Spring/Players/arbiter/boots.fmdl"),
        b"boots",
    )
    .unwrap();
    let (ctx, events_rx) = test_ctx();
    let args = UpgradeArgs {
        exports: vec![root.join("refs Spring")],
        all: None,
        savefile: None,
        loose: false,
        coverage: None,
        output: None,
    };

    let exit = run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);
    assert_eq!(exit, ERRORS);
    let messages: Vec<Message> = events_rx
        .iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message) => Some(message),
            _ => None,
        })
        .collect();
    let unmigrated = messages
        .iter()
        .filter(|m| m.code.code.as_ref() == "unmigrated_content")
        .collect::<Vec<_>>();
    assert_eq!(
        unmigrated.iter().map(|m| &m.scope).collect::<Vec<_>>(),
        [&Scope::File {
            export_id: INPUT,
            path: path_scope("refs.txt")
        }],
        "{:?}",
        messages
            .iter()
            .map(|m| m.code.code.as_ref().to_owned())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        unmigrated[0].context,
        [("reason".to_owned(), "roster_not_utf8".to_owned())]
    );
    // Not clean: nothing is written, the staging folder removed.
    assert!(!root.join("refs Spring upgraded").exists());
    assert!(!root.join("refs Spring upgraded.upgrading").exists());
}

#[test]
fn a_second_note_and_an_unclaimed_file_get_their_reasons() {
    let root = scratch("unclaimed_reasons");
    // `team note.txt` is a second Note-named file (`co Note.txt` keeps
    // the place); `Players/` holds no folder a team export's steps read.
    // `Faces/` makes it an old export: `Players/` alone is one already upgraded.
    fs::create_dir_all(root.join("co Spring/Players/05 - A")).unwrap();
    fs::create_dir(root.join("co Spring/Faces")).unwrap();
    fs::write(root.join("co Spring/co Note.txt"), b"Team: /co/\r\n").unwrap();
    fs::write(root.join("co Spring/team note.txt"), b"Team: /co/\r\n").unwrap();
    fs::write(root.join("co Spring/Players/05 - A/face.fmdl"), b"face").unwrap();
    // A `note`-named file below a folder is no second Note: the reason is
    // `unclaimed`, as for any file no step claimed.
    fs::write(root.join("co Spring/Players/05 - A/notes.txt"), b"notes").unwrap();
    let (ctx, events_rx) = test_ctx();
    let args = UpgradeArgs {
        exports: vec![root.join("co Spring")],
        all: None,
        savefile: None,
        loose: true,
        coverage: None,
        output: None,
    };

    let exit = run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);
    assert_eq!(exit, ERRORS);
    assert_eq!(
        unmigrated_findings(&events_rx),
        [
            (
                "Players/05 - A/face.fmdl".to_owned(),
                vec![("reason".to_owned(), "unclaimed".to_owned())]
            ),
            (
                "Players/05 - A/notes.txt".to_owned(),
                vec![("reason".to_owned(), "unclaimed".to_owned())]
            ),
            (
                "team note.txt".to_owned(),
                vec![
                    ("reason".to_owned(), "note_taken".to_owned()),
                    ("other".to_owned(), "co Note.txt".to_owned()),
                ]
            ),
        ]
    );
}

#[test]
fn two_carried_files_landing_on_one_output_name_report_the_later() {
    // `Common/u0XXXp1.dds` respells to `Common/kit1.dds`, which a file of
    // that name already takes: the later one's copy is dropped and it is
    // unmigrated content naming the file that kept the place.
    let root = scratch("carried_collision");
    fs::create_dir_all(root.join("co Spring/Common")).unwrap();
    fs::write(root.join("co Spring/Common/kit1.dds"), b"kept").unwrap();
    fs::write(root.join("co Spring/Common/u0XXXp1.dds"), b"second").unwrap();
    let (ctx, events_rx) = test_ctx();
    let args = UpgradeArgs {
        exports: vec![root.join("co Spring")],
        all: None,
        savefile: None,
        loose: true,
        coverage: None,
        output: None,
    };

    let exit = run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);
    assert_eq!(exit, ERRORS);
    assert_eq!(
        unmigrated_findings(&events_rx),
        [(
            "Common/u0XXXp1.dds".to_owned(),
            vec![
                ("reason".to_owned(), "path_taken".to_owned()),
                ("other".to_owned(), "Common/kit1.dds".to_owned()),
            ]
        )]
    );
    // Not clean: nothing is written, the staging folder removed.
    assert!(!root.join("co Full Spring").exists());
    assert!(!root.join("co Full Spring.upgrading").exists());
}

#[test]
fn a_disallowed_file_type_drops_its_folder_in_the_output_validation() {
    // The output's check runs with the strict file-type check on, as the
    // compiler's default has it: a disallowed file refuses the folder and
    // stops the run.
    let output = scratch("output_issues_strict");
    fs::create_dir_all(output.join("Players/03 - A")).unwrap();
    fs::write(output.join("Players/03 - A/readme.doc"), b"x").unwrap();
    let (ctx, _events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);
    let issues = output_issues(&output, "co Midcup", PesVersion::Pes21, &mut events);
    let issue = issues
        .iter()
        .find(|issue| issue.code == "file_type_disallowed")
        .expect("file_type_disallowed expected");
    assert_eq!(
        issue.disposition,
        aesthetics_export::Disposition::DropFolder
    );
    assert!(!issue.passed_through);
}

#[test]
fn a_missing_shared_link_target_drops_its_folder() {
    // And without pass-through: a link whose target is missing drops
    // what it names rather than keeping it.
    let output = scratch("output_issues_pass_through");
    fs::create_dir_all(output.join("Players/03 - A")).unwrap();
    fs::write(output.join("Players/03 - A/Crocs.boots"), b"").unwrap();
    let (ctx, _events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);
    let issues = output_issues(&output, "co Midcup", PesVersion::Pes21, &mut events);
    let issue = issues
        .iter()
        .find(|issue| issue.code == "link_target_missing")
        .expect("link_target_missing expected");
    assert_eq!(
        issue.disposition,
        aesthetics_export::Disposition::DropFolder
    );
    assert!(!issue.passed_through);
}

#[test]
fn an_output_that_cannot_be_listed_reports_export_extract_failed() {
    // `list_folder` failing on the staging dir (here a path that is no
    // folder) is reported on the output, not folded into an empty listing:
    // `output_issues` returns empty either way, so the message is all the
    // failure leaves.
    let output = scratch("output_issues_unlistable");
    let file = output.join("a file");
    fs::write(&file, b"x").unwrap();
    let (ctx, events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);

    let issues = output_issues(&file, "co Midcup", PesVersion::Pes21, &mut events);

    assert!(issues.is_empty());
    assert_output_extract_failed(&events_rx);
}

/// The output check's `player_unlisted` issue on an output made in the scratch folder
/// `name`, whose `players.txt` does not list its empty player folder `Players/12 - B`.
fn player_unlisted(name: &str) -> ValidationIssue {
    let output = scratch(name);
    fs::create_dir_all(output.join("Players/12 - B")).unwrap();
    fs::write(output.join("players.txt"), b"03 Snuffy\n").unwrap();
    let (ctx, _events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);
    output_issues(&output, "co Midcup", PesVersion::Pes21, &mut events)
        .into_iter()
        .find(|issue| issue.code == "player_unlisted")
        .expect("player_unlisted expected")
}

#[test]
fn an_empty_player_folder_the_roster_does_not_list_is_reported() {
    // A folder holding nothing reaches the validation only through the
    // listing's folder entries: `Players/12 - B` is a player folder the
    // roster does not name, so it is `player_unlisted`.
    let issue = player_unlisted("output_issues_empty_folder");
    assert_eq!(
        issue.scope,
        aesthetics_export::IssueScope::Folder(ScopePath::new("Players/12 - B").unwrap())
    );
    assert_eq!(
        issue.disposition,
        aesthetics_export::Disposition::DropFolder
    );
}

#[test]
fn an_output_listing_that_cannot_be_parsed_reports_export_extract_failed() {
    // Two file names folding to one canonical path: `é` written NFC and
    // `e` + U+0301, which NTFS, APFS and Linux file systems all hold side
    // by side and `fold_key` collapses. `parse_listing` refuses the
    // listing; the refusal is reported on the output.
    let output = scratch("output_issues_collision");
    fs::write(output.join("caf\u{e9}.dds"), b"x").unwrap();
    fs::write(output.join("cafe\u{301}.dds"), b"x").unwrap();
    let (ctx, events_rx) = test_ctx();
    let mut events = RunEvents::new(&ctx, FIRST_RUN);

    let issues = output_issues(&output, "co Midcup", PesVersion::Pes21, &mut events);

    assert!(issues.is_empty());
    assert_output_extract_failed(&events_rx);
}

#[test]
fn the_input_is_processed_once_its_named_output_is_validated() {
    // One upgrade is one export: the output is only named for its findings'
    // lines, and the input's `processed` comes after the output's
    // validation, so the console's counter reads `0/1` then `1/1`.
    let root = scratch("upgrade_processed");
    fs::create_dir_all(root.join("co Spring/Faces/XXX05 - Bob/alt")).unwrap();
    fs::write(root.join("co Spring/co Note.txt"), b"Team: /co/\r\n").unwrap();
    // Bob's portrait, so the output's check reports nothing else.
    fs::write(
        root.join("co Spring/Faces/XXX05 - Bob/portrait.dds"),
        b"portrait",
    )
    .unwrap();
    // `alt/face.xml` is copied as it is, and the output's check refuses it:
    // the finding is the output's, and `processed` must follow it.
    fs::write(
        root.join("co Spring/Faces/XXX05 - Bob/alt/face.xml"),
        b"<config/>",
    )
    .unwrap();
    complete_old(&root.join("co Spring"));
    let save = root.join("EDIT");
    fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let (ctx, events_rx) = test_ctx();
    let args = UpgradeArgs {
        exports: vec![root.join("co Spring")],
        all: None,
        savefile: Some(save),
        loose: false,
        coverage: None,
        output: None,
    };

    run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);

    let events: Vec<String> = events_rx
        .iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::ExportStarted { export_id, .. } => {
                Some(format!("started {}", export_id.0))
            }
            PipelineEvent::ExportNamed { export_id, .. } => Some(format!("named {}", export_id.0)),
            PipelineEvent::ExportProcessed { export_id } => {
                Some(format!("processed {}", export_id.0))
            }
            PipelineEvent::Message(message) if message.scope.export_id() == Some(OUTPUT) => {
                Some(format!("output {}", message.code.code))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        events,
        [
            format!("started {}", INPUT.0),
            format!("named {}", OUTPUT.0),
            "output file_type_disallowed".to_owned(),
            format!("processed {}", INPUT.0),
        ]
    );
}

#[test]
fn the_progress_starts_past_the_root_files_and_rises_by_one_to_the_output_s_file_count() {
    // A team export's Note gives `colors.txt` and `notes.txt`, a referee
    // export's roster `players.txt`: files written before the planned ones,
    // which the first `Progress` already counts as done.
    let root = scratch("upgrade_progress");
    fs::create_dir_all(root.join("co Spring/Faces/XXX05 - Bob")).unwrap();
    fs::write(
        root.join("co Spring/co Note.txt"),
        include_str!("../../tests/fixtures/co Spring/co Note.txt"),
    )
    .unwrap();
    fs::write(
        root.join("co Spring/Faces/XXX05 - Bob/portrait.dds"),
        b"portrait",
    )
    .unwrap();
    fs::create_dir_all(root.join("refs Spring/Players/arbiter")).unwrap();
    fs::write(root.join("refs Spring/refs.txt"), b"01 arbiter\r\n").unwrap();
    fs::write(
        root.join("refs Spring/Players/arbiter/boots.fmdl"),
        b"boots",
    )
    .unwrap();
    complete_old(&root.join("co Spring"));
    complete_old(&root.join("refs Spring"));
    // A referee export takes no `--loose`.
    for (export, loose, root_files) in [
        ("co Spring", true, ["colors.txt", "notes.txt"].as_slice()),
        ("refs Spring", false, ["players.txt"].as_slice()),
    ] {
        let (ctx, events_rx) = test_ctx();
        let args = UpgradeArgs {
            exports: vec![root.join(export)],
            all: None,
            savefile: None,
            loose,
            coverage: None,
            output: Some(root.join(format!("{export} out"))),
        };

        let exit = run(&args, &ctx, &Arc::default()).unwrap();
        drop(ctx);
        assert_eq!(exit, CLEAN, "{export}");
        // The output's own name carries the coverage tag the run guesses.
        let outputs = fs::read_dir(root.join(format!("{export} out")))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect::<Vec<_>>();
        let [out] = outputs.as_slice() else {
            panic!("{export}: one output folder: {outputs:?}")
        };
        for name in root_files {
            assert!(out.join(name).is_file(), "{export}: {name}");
        }
        let files = file_count(out);
        let progress = progress_events(&events_rx);
        assert!(
            progress.iter().all(|(_, total)| *total == files),
            "{export}: every Progress carries the output's file count: {progress:?}"
        );
        assert_eq!(
            progress.iter().map(|(done, _)| *done).collect::<Vec<_>>(),
            (root_files.len()..=files).collect::<Vec<_>>(),
            "{export}"
        );
    }
}

#[test]
fn an_unused_pairs_dds_is_dropped_and_the_other_copies_written() {
    // A `.dds`/`.ftex` pair no material names the stem of: the `.dds`
    // follows its `.ftex` as a leftover wherever the pair sat, and the
    // retain drops it alone — the player folder's and the kit's other
    // files reach the output.
    let root = scratch("upgrade_unused_pair");
    fs::create_dir_all(root.join("co Midcup Spring/Faces/XXX15 - A")).unwrap();
    fs::create_dir_all(root.join("co Midcup Spring/Kit Textures")).unwrap();
    fs::write(root.join("co Midcup Spring/co Note.txt"), b"Team: /co/\r\n").unwrap();
    for name in [
        "u0XXXp1.dds",
        "u0XXXp1.ftex",
        "portrait.dds",
        "ingame_face.txt",
    ] {
        fs::write(
            root.join("co Midcup Spring/Faces/XXX15 - A").join(name),
            name,
        )
        .unwrap();
    }
    fs::write(
        root.join("co Midcup Spring/Kit Textures/u0XXXp2.dds"),
        b"kit",
    )
    .unwrap();
    complete_old(&root.join("co Midcup Spring"));
    let (ctx, _events_rx) = test_ctx();
    let args = UpgradeArgs {
        exports: vec![root.join("co Midcup Spring")],
        all: None,
        savefile: None,
        loose: true,
        coverage: None,
        output: None,
    };

    let exit = run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);
    assert_eq!(exit, CLEAN);
    let out = root.join("co Midcup Spring upgraded");
    let player = out.join("Players/15 - A");
    assert!(player.join("portrait.dds").is_file(), "{player:?}");
    // The pair's respelled `kit1` files are both gone.
    assert!(!player.join("kit1.dds").exists(), "{player:?}");
    assert!(!player.join("kit1.ftex").exists(), "{player:?}");
    assert!(out.join("Kits/p2/kit.dds").is_file(), "{out:?}");
}

#[test]
fn reading_an_export_writes_nothing() {
    let (root, invocation, args) = read_fixture("read_writes_nothing");
    let save = EditFile::load(args.savefile.as_ref().unwrap()).unwrap();
    let before = tree(&root);

    let outcome = read_export(&invocation, &args, Some(&save)).unwrap();

    let read = match outcome {
        ReadOutcome::Read(read) => read,
        ReadOutcome::Stopped(finding) => panic!("the read stopped: {finding:?}"),
    };
    assert!(!read.planned.is_empty());
    assert_eq!(tree(&root), before);
}

#[test]
fn the_read_s_findings_are_the_upgrade_s_input_findings_in_order() {
    let (_root, invocation, args) = read_fixture("read_findings_order");
    let save = EditFile::load(args.savefile.as_ref().unwrap()).unwrap();

    let read = match read_export(&invocation, &args, Some(&save)).unwrap() {
        ReadOutcome::Read(read) => read,
        ReadOutcome::Stopped(finding) => panic!("the read stopped: {finding:?}"),
    };
    // Each group the order assertion leans on holds its finding.
    assert!(
        read.heading
            .iter()
            .any(|m| m.code.code.as_ref() == "coverage_tag_chosen"),
        "{:?}",
        read.heading
    );
    assert!(
        read.root.iter().any(|m| {
            m.code.code.as_ref() == "unmigrated_content"
                && matches!(&m.scope, Scope::File { path, .. } if path.as_str() == "co Note.txt")
                && m.context
                    .iter()
                    .any(|(key, value)| key == "reason" && value == "colors_unreadable")
        }),
        "{:?}",
        read.root
    );
    assert!(
        read.steps
            .iter()
            .any(|m| m.code.code.as_ref() == "config_without_kit_entry"),
        "{:?}",
        read.steps
    );
    assert!(
        read.fallback.iter().any(|m| {
            m.code.code.as_ref() == "leftover_dropped"
                && matches!(&m.scope, Scope::File { path, .. } if path.as_str() == "Other/readme.txt")
        }),
        "{:?}",
        read.fallback
    );

    let (ctx, events_rx) = test_ctx();
    run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);
    let sent: Vec<Message> = events_rx
        .iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message) if message.scope.export_id() == Some(INPUT) => {
                Some(message)
            }
            _ => None,
        })
        .collect();
    // The order `write_export` sends the four lists in.
    let expected: Vec<Message> = read
        .heading
        .iter()
        .chain(&read.root)
        .chain(&read.steps)
        .chain(&read.fallback)
        .cloned()
        .map(as_reported)
        .collect();
    assert_eq!(sent, expected);
}

/// The loose read of the export `co Spring` holding `files`, each a path and its bytes, written
/// in the scratch folder `test`.
fn read_loose(test: &str, files: &[(&str, &[u8])]) -> Box<ExportRead> {
    let root = scratch(test);
    let export = root.join("co Spring");
    for (path, bytes) in files {
        let file = export.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, bytes).unwrap();
    }
    let mut args = args_into(&export, None, &root.join("out"));
    args.loose = true;
    let invocation = check_export(&export, &args).unwrap();
    match read_export(&invocation, &args, None).unwrap() {
        ReadOutcome::Read(read) => read,
        ReadOutcome::Stopped(finding) => panic!("the read stopped: {finding:?}"),
    }
}

/// The codes of `findings`, in order.
fn codes(findings: &[Message]) -> Vec<&str> {
    findings.iter().map(|m| m.code.code.as_ref()).collect()
}

#[test]
fn a_far_model_is_reported_between_the_folders_findings_and_the_kits() {
    // No player has the slot 24, so his folder is refused, and the kit config
    // does not decode.
    let far = crate::far::tests::shifted_fmdl(6000.0);
    let read = read_loose(
        "read_far_order",
        &[
            ("Faces/XXX02 - GIANT/face_high.fmdl", &far),
            ("Faces/XXX24 - Ann/face_high.fmdl", b"face"),
            ("Kit Configs/XXX_DEF_1st_realUni.bin", b"bad"),
        ],
    );
    assert_eq!(
        codes(&read.steps),
        [
            "unmigrated_content",
            "model_far_dropped",
            "unmigrated_content"
        ]
    );
}

#[test]
fn a_file_no_step_takes_alone_makes_the_read_hold_unmigrated_content() {
    let read = read_loose(
        "read_second_note",
        &[
            ("Faces/XXX05 - Bob/face_high.fmdl", b"face"),
            ("co Note.txt", b"Team: /co/\r\n"),
            ("team note.txt", b"Team: /co/\r\n"),
        ],
    );
    assert_eq!(codes(&read.fallback), ["unmigrated_content"]);
    for findings in [&read.root, &read.steps] {
        let premise = !codes(findings).contains(&"unmigrated_content");
        assert!(premise, "premise: only the fallback's: {findings:?}");
    }
    assert!(read.any_unmigrated);
}

#[test]
fn the_first_four_team_colors_that_read_are_written_and_each_one_past_them_is_a_leftover() {
    // Per Note: its team colour entries, the colors written, then each entry reported.
    let leftover = |line: &str| {
        let context = vec![("line".to_owned(), line.to_owned())];
        ("leftover_dropped".to_owned(), context)
    };
    let unreadable = |line: &str| {
        let context = vec![
            ("reason".to_owned(), "colors_unreadable".to_owned()),
            ("line".to_owned(), line.to_owned()),
        ];
        ("unmigrated_content".to_owned(), context)
    };
    for (test, entries, written, reported) in [
        (
            "team_colors_six",
            &[
                "- 1st: 048 146 082",
                "- 2nd: blue",
                "- 3rd: 221 000 000",
                "- 4th: 000 000 000",
                "- 5th: #0070DD",
                "- 6th: #FFF468",
            ][..],
            "048 146 082\n221 000 000\n000 000 000\n#0070DD\n",
            vec![unreadable("- 2nd: blue"), leftover("- 6th: #FFF468")],
        ),
        (
            "team_colors_four",
            &[
                "- 1st: 048 146 082",
                "- 2nd: 221 000 000",
                "- 3rd: 000 000 000",
                "- 4th: #0070DD",
            ],
            "048 146 082\n221 000 000\n000 000 000\n#0070DD\n",
            vec![],
        ),
        (
            // The fourth holds two colors, and so does the fifth, reported once.
            "team_colors_pairs",
            &[
                "- 1st: 048 146 082",
                "- 2nd: 221 000 000",
                "- 3rd: 000 000 000",
                "- 4th: #0070DD - #FFF468",
                "- 5th: 255 255 255 - #FFF468",
                "- 6th: blue",
            ],
            "048 146 082\n221 000 000\n000 000 000\n#0070DD\n",
            vec![
                leftover("- 4th: #0070DD - #FFF468"),
                leftover("- 5th: 255 255 255 - #FFF468"),
                unreadable("- 6th: blue"),
            ],
        ),
    ] {
        let note = format!(
            "Team: /co/\r\nTeam Colours:\r\n{}\r\n",
            entries.join("\r\n")
        );
        let read = read_loose(test, &[("co Note.txt", note.as_bytes())]);
        let found: Vec<_> = read
            .root
            .iter()
            .map(|message| (message.code.code.to_string(), message.context.clone()))
            .collect();
        assert_eq!(found, reported, "{test}");
        let [(name, colors)] = read.root_files.as_slice() else {
            panic!("{test}: colors.txt alone")
        };
        assert_eq!(*name, "colors.txt", "{test}");
        assert_eq!(std::str::from_utf8(colors), Ok(written), "{test}");
        let compiled = aesthetics_export::read_colors_txt(colors, aesthetics_export::TEAM_COLORS);
        assert!(compiled.refused.is_empty(), "{test}: {compiled:?}");
    }
}

/// What the read of `export` says the run will report on its output, and what the run does
/// report, each as a member is shown it. Without a `save`, a team's export is read loose.
fn output_findings(export: &Path, save: Option<&Path>, output: &Path) -> [Vec<Message>; 2] {
    let mut args = args_into(export, save, output);
    args.loose = save.is_none() && !is_referee_export(&source::source_name(export));
    let invocation = check_export(export, &args).unwrap();
    let loaded = save.map(|save| EditFile::load(save).unwrap());
    let read = read_export(&invocation, &args, loaded.as_ref()).unwrap();
    let ReadOutcome::Read(read) = read else {
        panic!("the read of {} stopped", export.display())
    };
    let planned = planned_findings(&read)
        .into_iter()
        .map(as_reported)
        .collect();
    let (ctx, events_rx) = test_ctx();
    run(&args, &ctx, &Arc::default()).unwrap();
    drop(ctx);
    let reported = events_rx
        .iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message) if message.scope.export_id() == Some(OUTPUT) => {
                Some(message)
            }
            _ => None,
        })
        .collect();
    [planned, reported]
}

#[test]
fn a_read_says_what_the_run_will_report_on_its_output() {
    let root = scratch("read_output_findings");
    let save = root.join("EDIT");
    fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    // Each export's name, its files, what it lacks and a code the output has: a copied file the
    // check refuses; no logo; no kits; a player with no file, no name and no save, whose folder
    // is then empty; and a referee export whose list names a missing folder.
    let note: (&str, &[u8]) = ("co Note.txt", b"Team: /co/\r\n");
    let face: (&str, &[u8]) = ("Faces/XXX05 - Bob/face_high.fmdl", b"face");
    let refused: (&str, &[u8]) = ("Faces/XXX05 - Bob/alt/face.xml", b"<config/>");
    let list: (&str, &[u8]) = ("refs.txt", b"1 arbiter\n2 offside\n");
    let referee: (&str, &[u8]) = ("Players/arbiter/boots.fmdl", b"boots");
    let empty: (&str, &[u8]) = ("Faces/XXX05/", b"");
    for (name, files, without, code) in [
        ("co Autumn", [note, face], vec![Kits], "kits_folder_missing"),
        ("co Spring", [note, refused], vec![], "file_type_disallowed"),
        ("co Summer", [note, face], vec![Logo], "logo_missing"),
        ("co Winter", [note, empty], vec![], "portrait_missing"),
        (
            "refs Spring",
            [list, referee],
            vec![],
            "players_txt_target_missing",
        ),
    ] {
        let export = root.join("old").join(name);
        for (path, bytes) in files {
            let file = export.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            if path.ends_with('/') {
                fs::create_dir(file).unwrap();
            } else {
                fs::write(file, bytes).unwrap();
            }
        }
        crate::test_exports::complete_old(&export, &without);
        let save = (!["co Winter", "refs Spring"].contains(&name)).then_some(save.as_path());
        let [planned, reported] = output_findings(&export, save, &root.join("out"));
        assert_eq!(planned, reported, "{name}");
        let found = planned.iter().any(|message| message.code.code == code);
        assert!(found, "{name}: no {code} in {planned:?}");
    }
}

#[test]
fn a_rewritten_face_xml_replaces_its_copy_in_the_plan() {
    // A WESYS-wrapped member `face.xml` is written unwrapped: the rewrite
    // replaces its input's copy among the planned writes, never beside it.
    // A plain one is copied as it is.
    let root = scratch("read_face_xml_rewrite");
    let export = root.join("co Spring");
    fs::create_dir_all(export.join("Faces/XXX05 - A")).unwrap();
    fs::create_dir_all(export.join("Faces/XXX06 - B")).unwrap();
    fs::write(export.join("co Note.txt"), b"Team: /co/\r\n").unwrap();
    fs::write(
        export.join("Faces/XXX05 - A/face.xml"),
        wezlib::compress(b"<face/>"),
    )
    .unwrap();
    fs::write(export.join("Faces/XXX06 - B/face.xml"), b"<face/>").unwrap();
    complete_old(&export);
    let save = root.join("EDIT");
    fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let args = UpgradeArgs {
        exports: vec![export.clone()],
        all: None,
        savefile: Some(save),
        loose: false,
        coverage: None,
        output: None,
    };
    let invocation = check_export(&export, &args).unwrap();
    let loaded = load_save(&args).unwrap();

    let outcome = read_export(&invocation, &args, loaded.as_ref()).unwrap();
    let ReadOutcome::Read(read) = outcome else {
        panic!("the export reads through")
    };
    let planned_for = |output: &str| {
        read.planned
            .iter()
            .filter(|write| write.output() == output)
            .collect::<Vec<_>>()
    };
    let outputs = |writes: &[&crate::staging::PlannedWrite]| {
        writes
            .iter()
            .map(|write| write.output().to_owned())
            .collect::<Vec<_>>()
    };
    let wrapped = planned_for("Players/05 - A/face.xml");
    assert_eq!(
        wrapped.len(),
        1,
        "the rewrite replaces the copy, never beside it: {:?}",
        outputs(&wrapped)
    );
    assert!(
        matches!(wrapped[0], crate::staging::PlannedWrite::Bytes { .. }),
        "the wrapped face.xml is written unwrapped: {:?}",
        outputs(&wrapped)
    );
    let plain = planned_for("Players/06 - B/face.xml");
    assert_eq!(plain.len(), 1, "the plain face.xml is one write");
    assert!(
        matches!(plain[0], crate::staging::PlannedWrite::Copy { .. }),
        "the plain face.xml is copied as it is: {:?}",
        outputs(&plain)
    );
}

/// Writes a clean referee export at `export`, its one referee's boots and
/// gloves the two files its upgrade plans.
fn clean_refs(export: &Path) {
    let referee = export.join("Players/arbiter");
    fs::create_dir_all(&referee).unwrap();
    fs::write(export.join("refs.txt"), b"01 arbiter\n").unwrap();
    fs::write(referee.join("boots.fmdl"), b"boots").unwrap();
    fs::write(referee.join("gloves.fmdl"), b"gloves").unwrap();
}

/// Two `clean_refs` in one `old_exports` folder, `refs Autumn` then
/// `refs Spring` in the run's order.
fn refs_pair(test: &str) -> (PathBuf, PathBuf) {
    let root = scratch(test);
    let folder = root.join("old_exports");
    for name in ["refs Autumn", "refs Spring"] {
        clean_refs(&folder.join(name));
    }
    (root, folder)
}

/// `upgrade --all <folder> -o <out>`, stopped as `cancel` says: its exit code,
/// the cancel as the run left it, and the events it sent.
fn upgrade_all(
    folder: &Path,
    out: &Path,
    cancel: RunCancel,
) -> (u8, Arc<RunCancel>, Vec<PipelineEvent>) {
    let args = UpgradeArgs {
        exports: Vec::new(),
        all: Some(folder.to_path_buf()),
        savefile: None,
        loose: false,
        coverage: None,
        output: Some(out.to_path_buf()),
    };
    let (ctx, events_rx) = test_ctx();
    let cancel = Arc::new(cancel);
    let exit = run(&args, &ctx, &cancel).unwrap();
    drop(ctx);
    let events = events_rx.iter().map(|envelope| envelope.event).collect();
    (exit, cancel, events)
}

/// The names of what `folder` holds.
fn names_in(folder: &Path) -> Vec<std::ffi::OsString> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect()
}

/// The arguments of `upgrade <export> -o <output>`, with `--savefile` when
/// `save` is given.
fn args_into(export: &Path, save: Option<&Path>, output: &Path) -> UpgradeArgs {
    UpgradeArgs {
        exports: vec![export.to_path_buf()],
        all: None,
        savefile: save.map(Path::to_path_buf),
        loose: false,
        coverage: None,
        output: Some(output.to_path_buf()),
    }
}

#[test]
fn a_save_that_does_not_load_refuses_only_the_exports_naming_it() {
    let root = scratch("run_each_bad_save");
    let (team, refs, out) = (
        root.join("co Spring"),
        root.join("refs 2026"),
        root.join("out"),
    );
    complete_old(&team);
    complete_old(&refs);
    let not_a_save = root.join("EDIT");
    fs::write(&not_a_save, b"no save").unwrap();
    let team_args = args_into(&team, Some(&not_a_save), &out);
    let refs_args = args_into(&refs, None, &out);
    let save = load_save(&team_args);
    let error = save.as_ref().err().expect("premise: no save").to_string();

    let (ctx, events_rx) = test_ctx();
    let exports = [(team.as_path(), &team_args), (refs.as_path(), &refs_args)];
    let exit = run_each(&exports, &save, &ctx, &Arc::default());
    drop(ctx);

    assert_eq!(exit, INVALID, "the refusal's exit code");
    let (mut refused, mut printed) = (Vec::new(), Vec::new());
    for envelope in events_rx.iter() {
        match envelope.event {
            PipelineEvent::ExportRefused { name, reason } => refused.push((name, reason)),
            PipelineEvent::Output(line) => printed.push(line),
            _ => {}
        }
    }
    assert_eq!(refused, [("co Spring".to_owned(), error)]);
    assert_eq!(
        printed.last().map(String::as_str),
        Some("Upgraded: 1. Not upgraded: 1.")
    );
    assert!(out.join("refs 2026 upgraded/players.txt").is_file());
    assert_eq!(fs::read_dir(&out).unwrap().count(), 1, "one export written");
}

#[test]
fn a_referee_export_is_never_read_with_the_team_exports_save() {
    // Its `.model` makes it a pre-Fox export, whose edit-hair file refuses it.
    // Read with a PES 21 save it would be a Fox one, where the file is allowed.
    let root = scratch("run_each_referee_save");
    let (refs, out) = (root.join("refs 2026"), root.join("out"));
    let face = refs.join("Players/arbiter/face");
    fs::create_dir_all(&face).unwrap();
    fs::write(face.join("face.model"), b"face").unwrap();
    fs::write(face.join("face_edithair.xml"), b"<config/>").unwrap();
    fs::write(refs.join("refs.txt"), b"01 arbiter\n").unwrap();
    let save = EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let args = args_into(&refs, None, &out);

    let (ctx, events_rx) = test_ctx();
    let exports = [(refs.as_path(), &args)];
    let exit = run_each(&exports, &Ok(Some(save)), &ctx, &Arc::default());
    drop(ctx);

    assert_eq!(exit, ERRORS);
    let errors: Vec<String> = events_rx
        .iter()
        .filter_map(|envelope| match envelope.event {
            PipelineEvent::Message(message) if message.scope.export_id().is_some() => {
                (message.severity >= Severity::Error).then(|| message.code.code.to_string())
            }
            _ => None,
        })
        .collect();
    assert_eq!(errors, ["edithair_unsupported"]);
    assert!(!out.join("refs 2026 upgraded").exists());
}

#[test]
fn a_run_cancelled_between_exports_keeps_the_written_one_whole_and_starts_no_other() {
    let (root, folder) = refs_pair("run_cancel_between");
    let solo_folder = root.join("solo_exports");
    clean_refs(&solo_folder.join("refs Autumn"));
    let solo_out = root.join("solo");
    let (_, solo, _) = upgrade_all(&solo_folder, &solo_out, RunCancel::default());
    let checks = solo.checks();
    assert!(
        checks >= 2,
        "premise: a pre-check and at least one file: {checks}"
    );

    let out = root.join("out");
    let (exit, cancel, events) = upgrade_all(&folder, &out, RunCancel::at_check(checks + 1));
    assert_eq!(exit, CLEAN);
    assert!(cancel.stopped_run(), "the run stopped for the cancel");

    let written = out.join("refs Autumn upgraded");
    let solo_written = solo_out.join("refs Autumn upgraded");
    let relative = |folder: &Path| {
        tree(folder)
            .into_iter()
            .map(|(path, hash)| (path.strip_prefix(folder).unwrap().to_path_buf(), hash))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        relative(&written),
        relative(&solo_written),
        "the written export is whole, as its own upgrade writes it"
    );
    assert_eq!(
        names_in(&out),
        ["refs Autumn upgraded"],
        "nothing else was written, and no staging folder stays"
    );

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, PipelineEvent::ExportRefused { .. })),
        "no export was refused"
    );
    assert!(
        !events.iter().any(|event| match event {
            PipelineEvent::Output(text) => {
                text.starts_with("Upgraded:") || text.contains("refs Spring")
            }
            _ => false,
        }),
        "the run sent no tally and did not start refs Spring"
    );
}

#[test]
fn a_run_cancelled_while_it_writes_leaves_nothing_of_that_export() {
    let (root, folder) = refs_pair("run_cancel_write");
    let (_, never, _) = upgrade_all(&folder, &root.join("never"), RunCancel::default());
    // The two exports are alike: one check before each, then one per file.
    let per_export = never.checks() / 2;
    assert_eq!(per_export, 3, "premise: two files each");

    let out = root.join("out");
    // Before the second file of the second export.
    let (_, cancel, events) = upgrade_all(&folder, &out, RunCancel::at_check(per_export + 3));
    assert!(cancel.stopped_run(), "the run stopped for the cancel");
    assert_eq!(
        names_in(&out),
        ["refs Autumn upgraded"],
        "the cut export leaves nothing, its staging folder included"
    );

    assert!(
        !events
            .iter()
            .any(|event| matches!(event, PipelineEvent::ExportRefused { .. })),
        "the cut export was not refused"
    );
    let ends: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            PipelineEvent::ExportProcessed { .. } => Some("processed"),
            PipelineEvent::Message(message) => Some(message.code.code.as_ref()),
            _ => None,
        })
        .filter(|end| *end == "processed" || end.starts_with("migration_"))
        .collect();
    assert_eq!(
        ends,
        ["processed", "migration_clean"],
        "the window is told of the written export's end alone"
    );
}

#[test]
fn a_cancel_past_the_run_s_last_check_lets_it_end_as_usual() {
    let (root, folder) = refs_pair("run_cancel_late");
    let (_, never, _) = upgrade_all(&folder, &root.join("never"), RunCancel::default());

    let out = root.join("out");
    let (_, cancel, events) = upgrade_all(&folder, &out, RunCancel::after_check(never.checks()));
    assert!(cancel.is_cancelled(), "premise: Cancel was clicked");
    assert!(!cancel.stopped_run(), "the run did not stop for it");
    assert!(out.join("refs Autumn upgraded").is_dir());
    assert!(out.join("refs Spring upgraded").is_dir());
    assert!(
        events.iter().any(|event| matches!(
            event,
            PipelineEvent::Output(text) if text == "Upgraded: 2. Not upgraded: 0."
        )),
        "the run's tally is sent"
    );
}
