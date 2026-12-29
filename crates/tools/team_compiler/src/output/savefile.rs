//! The savefile update (`spec/team_compiler/pipeline.md` "6. Post-processing"): a run whose
//! output the game now loads applies the `aesthetics_patch.toml` it
//! just wrote to the local savefile through `AestheticsPatch::apply`: the compiler has no
//! second savefile write path, so the local result and the savefile builder's later
//! `apply-patch` hold the same values by construction. The save is skipped while the compile
//! target's PES runs and the file written is that version's own save
//! (`pes_savefile::discovery::is_game_save`, the shape discovery finds under
//! Documents\KONAMI), unless the member said to write it ([`EditMode`]): the game can write
//! the save it holds over the file when the member leaves Edit mode, so a write made with it
//! closed stands. Every outcome is a finding. Each save written is taken into the output
//! folder's `compile_record.toml` (`output/compile_record.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use pes_savefile::EditFile;
use pes_savefile::discovery::SavefileCandidate;
use pes_savefile::interchange::aesthetics_patch::{AestheticsPatch, PatchSkip, PatchSummary};
use pes_savefile::model::names::display_name;
use pes_version::PesVersion;
use studio_core::{Disposition, RunningPes, Scope};

use crate::events::RunEvents;
use crate::messages::{Code, tool_message};
use crate::output::{compile_record, patch};
use crate::save_question::SaveQuestion;
use crate::settings::SavefilePath;

/// The save editor's command that applies a patch to a save, which `savefile_missing` names
/// for the user who applies it by hand.
pub(crate) const APPLY_COMMAND: &str =
    concat!(studio_core::exe_name!(), " save-editor apply-patch");

/// The `compile` flag by which the member says the game's Edit mode is closed. On the command
/// line `savefile_skipped_pes_running` names it, for the member to compile again with.
pub(crate) const EDIT_MODE_CLOSED_FLAG: &str = "--edit-mode-closed";

/// What the member says of the game's Edit mode, which decides the step while the save's own
/// game runs.
pub(crate) enum EditMode {
    /// It is closed (`--edit-mode-closed`): the save is written.
    Closed,
    /// Nothing, on the command line: the save is skipped, the finding naming the flag.
    Unsaid,
    /// The window asks when the step is reached, and the answer decides.
    Ask(Arc<SaveQuestion>),
}

/// Where the step reads and writes the save.
#[derive(Debug, PartialEq)]
pub(crate) enum Located {
    /// The configured path, which names something or could not be checked: a file, or what
    /// the load then refuses (a folder, a file the user cannot read) as `savefile_invalid`.
    Configured(PathBuf),
    /// `auto`'s newest candidate, and how many candidates there were.
    Detected { path: PathBuf, candidates: usize },
    /// Nothing there: the configured path, `None` for `auto`.
    Missing(Option<PathBuf>),
}

/// The save `setting` resolves to: `discover` (the Documents\KONAMI walk, whose list is
/// newest first) is called for `Auto` alone, a configured path only checked to exist: a
/// folder named by mistake is a save that cannot be read, an error, not a missing save. A
/// path the check itself fails on (a folder the user cannot read) counts as existing too,
/// so the load reports the error as `savefile_invalid` rather than the save reading as
/// missing.
pub(crate) fn locate(
    setting: &SavefilePath,
    discover: impl FnOnce() -> Vec<SavefileCandidate>,
) -> Located {
    match setting {
        SavefilePath::Path(path) => match path.try_exists() {
            Ok(true) | Err(_) => Located::Configured(path.clone()),
            Ok(false) => Located::Missing(Some(path.clone())),
        },
        SavefilePath::Auto => {
            let candidates = discover();
            match candidates.first() {
                Some(first) => Located::Detected {
                    path: first.path.clone(),
                    candidates: candidates.len(),
                },
                None => Located::Missing(None),
            }
        }
    }
}

/// Only the target version's game running counts, and only when `path`, the
/// file written, is that version's own save (`is_game_save`, the shape
/// discovery finds under Documents\KONAMI): another version's game never
/// writes this save back, and no game writes another file
/// (`spec/save_editor/README.md` "Writing a save").
fn target_running(running: &[RunningPes], version: PesVersion, path: &Path) -> bool {
    running.iter().any(|game| game.version == version)
        && pes_savefile::discovery::is_game_save(path, version)
}

/// The savefile failure that stops the run before any export is read (`check`) or ends the
/// deployment transaction: `update` reports every other outcome itself and returns this one for
/// the caller to emit, `AbortRun` after a deployment it rolls back, an Error in sideload mode.
#[derive(Debug)]
pub(crate) struct SavefileFailure {
    /// The finding to emit: `SavefileInvalid` or `SavefileWriteFailed`.
    pub(crate) code: Code,
    /// Its context entries (`path`, then `error` or `version`).
    pub(crate) context: Vec<(&'static str, String)>,
}

/// The save at `path`, or `savefile_invalid`: it cannot be read, or its version is not
/// `version`.
pub(crate) fn open(path: &Path, version: PesVersion) -> Result<EditFile, SavefileFailure> {
    let invalid = |(key, value)| SavefileFailure {
        code: Code::SavefileInvalid,
        context: vec![("path", path.display().to_string()), (key, value)],
    };
    let file = EditFile::load(path).map_err(|error| invalid(("error", format!("{error:#}"))))?;
    if file.version() != version {
        return Err(invalid(("version", file.version().to_string())));
    }
    Ok(file)
}

/// Whether `update` could open the save `located` names, asked before any export is read: a
/// save it would refuse is refused before the compile rather than after it. `update` opens the
/// save again, since it can change in between. A save that is missing is `update`'s to report.
/// A refused save that `auto` chose is reported as `update` would have (`report_detected`), since
/// the run ends before it.
pub(crate) fn check(
    events: &mut RunEvents,
    located: &Located,
    version: PesVersion,
) -> Result<(), SavefileFailure> {
    match located {
        Located::Configured(path) | Located::Detected { path, .. } => open(path, version)
            .map(|_| ())
            .inspect_err(|_| report_detected(events, located)),
        Located::Missing(_) => Ok(()),
    }
}

/// Reports `savefile_autodetected` for a save that `auto` chose.
fn report_detected(events: &mut RunEvents, located: &Located) {
    if let Located::Detected { path, candidates } = located {
        events.message(tool_message(
            Code::SavefileAutodetected,
            Scope::Run,
            Disposition::Keep,
            vec![
                ("path", path.display().to_string()),
                ("candidates", candidates.to_string()),
            ],
        ));
    }
}

/// The ids of the teams a player was written for, as `savefile_written` lists them. A team the
/// save holds whose every patch player it lacks is not one (cup player ids are team id x 100 +
/// slot).
fn written_teams(summary: &PatchSummary) -> String {
    summary
        .applied_teams
        .iter()
        .filter(|team| {
            summary
                .applied_players
                .iter()
                .any(|player| player / 100 == **team)
        })
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(", ")
}

/// How many players `savefile_edits_overwritten` names before it counts the rest: putting
/// another save at the same path makes every player look edited.
const NAMED_PLAYERS: usize = 10;

/// `players`, by id with the names a save has for them, as `savefile_edits_overwritten` lists
/// them: `Snuffy (71405), 71406 and 2 more`. Colour codes are left out of the names, and a player
/// whose name is empty without them is his id alone.
fn players_text(players: &BTreeMap<u32, String>) -> String {
    let named: Vec<String> = players
        .iter()
        .take(NAMED_PLAYERS)
        .map(|(id, name)| {
            let name = display_name(name);
            if name.is_empty() {
                id.to_string()
            } else {
                format!("{name} ({id})")
            }
        })
        .collect();
    let mut text = named.join(", ");
    if players.len() > NAMED_PLAYERS {
        text.push_str(&format!(" and {} more", players.len() - NAMED_PLAYERS));
    }
    text
}

/// Applies `patch` (the `aesthetics_patch.toml` the run just wrote to `output_folder`) to the
/// save `located` names, reporting every outcome as a `Keep` finding but the two the caller
/// emits:
///
/// - no save is the warning `savefile_missing`;
/// - a save skipped is `savefile_skipped_pes_running`: the target's game runs, the save is that
///   game's own and `edit_mode` does not say to write it;
/// - a patch team or player the save lacks is a per-item error, with the rest applied (a save
///   holding none of the patch's players is not rewritten);
/// - the save written, its previous file kept as `.bak`, is the info `savefile_written`. It is
///   then taken into the compile record ([`compile_record::update`]), and the players who lost
///   an edit there, if any, are the warning `savefile_edits_overwritten`.
///
/// An unreadable or wrong-version save is `Err`(`savefile_invalid`) and a failed `apply` or
/// write `Err`(`savefile_write_failed`), neither emitted here.
pub(crate) fn update(
    events: &mut RunEvents,
    located: Located,
    running: &[RunningPes],
    edit_mode: &EditMode,
    output_folder: &Path,
    patch: &AestheticsPatch,
) -> Result<(), SavefileFailure> {
    let report = |events: &mut RunEvents, code: Code, context: Vec<(&'static str, String)>| {
        events.message(tool_message(code, Scope::Run, Disposition::Keep, context));
    };
    let path = match &located {
        Located::Missing(configured) => {
            let mut context = vec![(
                "patch",
                output_folder.join(patch::FILE_NAME).display().to_string(),
            )];
            if let Some(path) = configured {
                context.push(("path", path.display().to_string()));
            }
            context.push(("command", APPLY_COMMAND.to_owned()));
            report(events, Code::SavefileMissing, context);
            return Ok(());
        }
        Located::Configured(path) | Located::Detected { path, .. } => path.clone(),
    };
    report_detected(events, &located);
    if target_running(running, patch.pes_version, &path) {
        let mut context = vec![
            ("path", path.display().to_string()),
            ("version", patch.pes_version.to_string()),
        ];
        let write = match edit_mode {
            EditMode::Closed => true,
            EditMode::Unsaid => {
                context.push(("flag", EDIT_MODE_CLOSED_FLAG.to_owned()));
                false
            }
            EditMode::Ask(question) => question.ask(patch.pes_version),
        };
        if !write {
            report(events, Code::SavefileSkippedPesRunning, context);
            return Ok(());
        }
    }
    let write_failed = |error: String| SavefileFailure {
        code: Code::SavefileWriteFailed,
        context: vec![("path", path.display().to_string()), ("error", error)],
    };
    let mut file = open(&path, patch.pes_version)?;
    let before = file.clone();
    let summary = patch
        .apply(&mut file)
        .map_err(|error| write_failed(format!("{error:#}")))?;
    for skip in &summary.skipped {
        match skip {
            PatchSkip::TeamNotInSave { team } => report(
                events,
                Code::SavefileTeamMissing,
                vec![("team", team.to_string())],
            ),
            PatchSkip::PlayerNotInSave { player } => report(
                events,
                Code::SavefilePlayerMissing,
                vec![("player", player.to_string())],
            ),
        }
    }
    // A save holding none of the patch's players is left as it was: writing it would change
    // nothing but turn its `.bak` over, losing the user's previous backup.
    if summary.applied_players.is_empty() {
        return Ok(());
    }
    file.save(&path)
        .map_err(|error| write_failed(format!("{error:#}")))?;
    report(
        events,
        Code::SavefileWritten,
        vec![
            ("path", path.display().to_string()),
            ("teams", written_teams(&summary)),
        ],
    );
    let written = &summary.applied_players;
    let lost = compile_record::update(output_folder, &path, patch, written, &before, &file);
    if !lost.is_empty() {
        let context = vec![
            ("players", players_text(&lost)),
            ("backup", format!("{}.bak", path.display())),
        ];
        report(events, Code::SavefileEditsOverwritten, context);
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeMap;
    use std::fs;
    use std::time::SystemTime;

    use crossbeam_channel::Receiver;
    use pes_savefile::interchange::aesthetics_patch::{
        ALLOCATION_SCHEME_VERSION, PatchPlayer, PatchTeam, utc_datetime,
    };
    use pes_savefile::settings_toml::AppearanceSettings;
    use studio_core::{PipelineEvent, PipelineEventEnvelope};

    use super::*;
    use crate::testing::{run_events, scratch, tool_context};

    /// A discovery candidate at `path`.
    fn candidate(path: PathBuf) -> SavefileCandidate {
        SavefileCandidate {
            path,
            modified: SystemTime::UNIX_EPOCH,
        }
    }

    /// A PES 2021 patch holding no teams: enough for a call that must not reach the save's
    /// contents, and what the tests' other patches are made from.
    pub(crate) fn empty_patch() -> AestheticsPatch {
        AestheticsPatch {
            pes_version: PesVersion::Pes21,
            tool_version: "test".to_owned(),
            allocation_scheme_version: ALLOCATION_SCHEME_VERSION,
            cpks: Vec::new(),
            compiled: utc_datetime(0),
            teams: Vec::new(),
        }
    }

    /// The code and context pairs `rx` collected.
    pub(crate) fn messages(
        rx: &Receiver<PipelineEventEnvelope>,
    ) -> Vec<(String, Vec<(String, String)>)> {
        rx.try_iter()
            .filter_map(|envelope| match envelope.event {
                PipelineEvent::Message(message) => {
                    Some((message.code.code.to_string(), message.context))
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_configured_path_is_configured_or_missing_and_never_discovers() {
        let temp = scratch("savefile_locate_configured");
        let save = temp.path().join("EDIT00000000");
        fs::write(&save, b"a save").unwrap();
        let never = || panic!("a configured path runs no discovery");
        assert_eq!(
            locate(&SavefilePath::Path(save.clone()), never),
            Located::Configured(save.clone())
        );
        let missing = temp.path().join("MISSING");
        assert_eq!(
            locate(&SavefilePath::Path(missing.clone()), never),
            Located::Missing(Some(missing))
        );
        // A folder named by mistake is there: its load fails as `savefile_invalid`.
        assert_eq!(
            locate(&SavefilePath::Path(temp.path().to_owned()), never),
            Located::Configured(temp.path().to_owned())
        );
    }

    #[test]
    fn auto_takes_the_first_candidate_and_reports_the_count() {
        let first = PathBuf::from("newest");
        let candidates = move || {
            vec![
                candidate(PathBuf::from("newest")),
                candidate(PathBuf::from("older")),
            ]
        };
        assert_eq!(
            locate(&SavefilePath::Auto, candidates),
            Located::Detected {
                path: first,
                candidates: 2
            }
        );
        assert_eq!(
            locate(&SavefilePath::Auto, Vec::new),
            Located::Missing(None)
        );
    }

    #[test]
    fn check_refuses_a_found_save_of_another_version_and_a_file_that_is_no_save() {
        let temp = scratch("savefile_check");
        let older = temp.path().join("older");
        fs::write(&older, pes_savefile::fixture_save(PesVersion::Pes19)).unwrap();
        let no_save = temp.path().join("no_save");
        fs::write(&no_save, b"no save").unwrap();
        // Its start says PES 2021, and its end is missing.
        let cut_short = temp.path().join("cut_short");
        let whole = pes_savefile::fixture_save(PesVersion::Pes21);
        fs::write(&cut_short, &whole[..whole.len() / 2]).unwrap();
        let (mut events, rx) = run_events(false);
        let path = older.display().to_string();
        for (located, cause, reported) in [
            (
                Located::Detected {
                    path: older,
                    candidates: 2,
                },
                "version",
                vec![(
                    "savefile_autodetected".to_owned(),
                    vec![
                        ("path".to_owned(), path),
                        ("candidates".to_owned(), "2".to_owned()),
                    ],
                )],
            ),
            (Located::Configured(no_save), "error", Vec::new()),
            (Located::Configured(cut_short), "error", Vec::new()),
        ] {
            let failure = check(&mut events, &located, PesVersion::Pes21).unwrap_err();
            assert_eq!(failure.code, Code::SavefileInvalid);
            assert_eq!(failure.context[1].0, cause);
            assert_eq!(messages(&rx), reported);
        }
    }

    #[test]
    fn check_leaves_a_good_save_and_a_missing_one_for_update_to_report() {
        let temp = scratch("savefile_check_good");
        let good = temp.path().join("good");
        fs::write(&good, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        let (mut events, rx) = run_events(false);
        for located in [
            Located::Detected {
                path: good,
                candidates: 2,
            },
            Located::Missing(None),
        ] {
            check(&mut events, &located, PesVersion::Pes21).unwrap();
            assert_eq!(messages(&rx), Vec::new(), "{located:?}");
        }
    }

    #[test]
    fn target_running_counts_only_a_write_to_the_running_games_own_save() {
        let running = |version| vec![RunningPes { version, exe: None }];
        let own = Path::new(
            "KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000",
        );
        let plain = Path::new("save/EDIT00000000");
        assert!(target_running(
            &running(PesVersion::Pes21),
            PesVersion::Pes21,
            own
        ));
        assert!(!target_running(
            &running(PesVersion::Pes19),
            PesVersion::Pes21,
            own
        ));
        assert!(!target_running(
            &running(PesVersion::Pes21),
            PesVersion::Pes21,
            plain
        ));
        assert!(!target_running(&[], PesVersion::Pes21, own));
    }

    /// PES 2021's fixture save at the path discovery finds the game's own save at under
    /// `test`'s scratch (`KONAMI/<game folder>/<digits>/save/<file>`), PES 2021 running and
    /// the save's bytes before any write: the running-game tests' shared setup. Answers the
    /// scratch root (for a `patch_path`), the save, its bytes and the running list.
    fn running_own_save(test: &str) -> (PathBuf, PathBuf, Vec<u8>, [RunningPes; 1]) {
        let temp = scratch(test);
        let save = temp
            .path()
            .join("KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000");
        fs::create_dir_all(save.parent().unwrap()).unwrap();
        fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        let before = fs::read(&save).unwrap();
        let running = [RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }];
        (temp.path().to_path_buf(), save, before, running)
    }

    /// A patch that gives player 71405 of the PES 21 fixture save the default look.
    fn look_patch() -> AestheticsPatch {
        let mut patch = empty_patch();
        patch.teams.push(PatchTeam {
            id: 714,
            name: "/co/".to_owned(),
            players: BTreeMap::from([(
                5,
                PatchPlayer {
                    name: None,
                    shirt_name: None,
                    boots_id: None,
                    gloves_id: None,
                    base_copy_id: None,
                    appearance: Some(AppearanceSettings::default().resolved(PesVersion::Pes21)),
                },
            )]),
        });
        patch
    }

    #[test]
    fn update_follows_the_windows_answer_while_the_target_runs() {
        for (yes, test) in [(true, "savefile_asked_yes"), (false, "savefile_asked_no")] {
            let (root, save, before, running) = running_own_save(test);
            let question = Arc::new(SaveQuestion::new(tool_context(&root, "")));
            question.answer(yes);
            let (mut events, rx) = run_events(false);

            update(
                &mut events,
                Located::Configured(save.clone()),
                &running,
                &EditMode::Ask(question),
                &root,
                &look_patch(),
            )
            .unwrap();

            // Skipped, the finding names no flag: the window has none.
            let path = ("path".to_owned(), save.display().to_string());
            let expected = if yes {
                let teams = ("teams".to_owned(), "714".to_owned());
                ("savefile_written".to_owned(), vec![path, teams])
            } else {
                let version = ("version".to_owned(), "PES 2021".to_owned());
                (
                    "savefile_skipped_pes_running".to_owned(),
                    vec![path, version],
                )
            };
            assert_eq!(messages(&rx), [expected]);
            assert_eq!(fs::read(&save).unwrap() != before, yes, "{test}");
        }
    }

    // The answer that waits is a no: a question asked all the same would take it and skip the save.
    #[test]
    fn update_asks_nothing_while_the_save_s_game_does_not_run() {
        let (root, save, before, _) = running_own_save("savefile_not_asked");
        let question = Arc::new(SaveQuestion::new(tool_context(&root, "")));
        question.answer(false);
        let (mut events, _rx) = run_events(false);

        update(
            &mut events,
            Located::Configured(save.clone()),
            &[],
            &EditMode::Ask(question),
            &root,
            &look_patch(),
        )
        .unwrap();

        assert_ne!(fs::read(&save).unwrap(), before, "written");
    }

    #[test]
    fn update_skips_the_save_while_the_target_runs() {
        let (root, save, before, running) = running_own_save("savefile_pes_running");
        let (mut events, rx) = run_events(false);

        update(
            &mut events,
            Located::Configured(save.clone()),
            &running,
            &EditMode::Unsaid,
            &root,
            &empty_patch(),
        )
        .unwrap();

        let messages = messages(&rx);
        let [(code, context)] = messages.as_slice() else {
            panic!("one message: {messages:?}")
        };
        assert_eq!(code, "savefile_skipped_pes_running");
        assert_eq!(
            context.as_slice(),
            [
                ("path".to_owned(), save.display().to_string()),
                ("version".to_owned(), "PES 2021".to_owned()),
                ("flag".to_owned(), "--edit-mode-closed".to_owned())
            ]
        );
        assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
    }

    // `auto`'s detected save is the game's own save as often as a configured path is: the
    // running check asks of the file written, whichever way `located` found it.
    #[test]
    fn update_skips_an_autodetected_save_while_the_target_runs() {
        let (root, save, before, running) = running_own_save("savefile_detected_pes_running");
        let (mut events, rx) = run_events(false);

        update(
            &mut events,
            Located::Detected {
                path: save.clone(),
                candidates: 1,
            },
            &running,
            &EditMode::Unsaid,
            &root,
            &empty_patch(),
        )
        .unwrap();

        let messages = messages(&rx);
        let codes: Vec<&str> = messages.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(
            codes,
            ["savefile_autodetected", "savefile_skipped_pes_running"]
        );
        assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
    }

    #[test]
    fn update_writes_the_save_while_the_target_runs_given_edit_mode_closed() {
        let (root, save, before, running) = running_own_save("savefile_edit_mode_closed");
        let patch = look_patch();
        // The written player is compared with the fixture's patched below, which an
        // unapplied patch would pass too: assert the patch changes player 71405 first.
        let unpatched =
            EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        let mut patched = unpatched.clone();
        patch.apply(&mut patched).unwrap();
        assert_ne!(
            unpatched.player(71405),
            patched.player(71405),
            "the patch leaves player 71405 as the fixture has him"
        );
        let (mut events, rx) = run_events(false);

        update(
            &mut events,
            Located::Configured(save.clone()),
            &running,
            &EditMode::Closed,
            &root,
            &patch,
        )
        .unwrap();

        let messages = messages(&rx);
        let codes: Vec<&str> = messages.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, ["savefile_written"]);
        assert_ne!(fs::read(&save).unwrap(), before, "the save is written");
        // The written save holds the patch's player, not only different bytes: the same
        // patch applied to the fixture's own player, through the same round trip, is the
        // expected entry.
        let written = EditFile::load(&save).unwrap();
        let mut expected =
            EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        patch.apply(&mut expected).unwrap();
        let expected_path = root.join("expected");
        expected.save(&expected_path).unwrap();
        let expected = EditFile::load(&expected_path).unwrap();
        assert_eq!(written.player(71405), expected.player(71405));
    }

    #[test]
    fn update_writes_nothing_when_the_save_lacks_every_team_of_the_patch() {
        let temp = scratch("savefile_no_team_applied");
        let save = temp.path().join("EDIT00000000");
        let mut file =
            EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        let free = (1..).find(|id| file.team(*id).is_none()).unwrap();
        file.team_mut(714).unwrap().id = free;
        fs::write(&save, file.to_bytes(&[7; 320]).unwrap()).unwrap();
        let before = fs::read(&save).unwrap();
        let mut patch = empty_patch();
        patch.teams.push(PatchTeam {
            id: 714,
            name: "/co/".to_owned(),
            players: BTreeMap::new(),
        });
        let (mut events, rx) = run_events(false);

        update(
            &mut events,
            Located::Configured(save.clone()),
            &[],
            &EditMode::Unsaid,
            temp.path(),
            &patch,
        )
        .unwrap();

        let codes: Vec<String> = messages(&rx).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, ["savefile_team_missing"]);
        assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
        assert!(
            !temp.path().join("EDIT00000000.bak").exists(),
            "no .bak turned over"
        );
    }

    #[test]
    fn savefile_written_names_only_the_teams_a_player_was_written_for() {
        let temp = scratch("savefile_written_teams");
        let save = temp.path().join("EDIT00000000");
        let mut file =
            EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        // 71405's record renumbered to an id the save lacks: team 714 stays, he goes.
        let free = (1..).find(|id| file.player(*id).is_none()).unwrap();
        file.player_mut(71405).unwrap().id = free;
        fs::write(&save, file.to_bytes(&[7; 320]).unwrap()).unwrap();
        let slot_05 = || {
            BTreeMap::from([(
                5,
                PatchPlayer {
                    name: None,
                    shirt_name: None,
                    boots_id: None,
                    gloves_id: None,
                    base_copy_id: None,
                    appearance: Some(AppearanceSettings::default().resolved(PesVersion::Pes21)),
                },
            )])
        };
        let mut patch = empty_patch();
        for (id, name) in [(714, "/co/"), (792, "/egg/")] {
            patch.teams.push(PatchTeam {
                id,
                name: name.to_owned(),
                players: slot_05(),
            });
        }
        let (mut events, rx) = run_events(false);

        update(
            &mut events,
            Located::Configured(save.clone()),
            &[],
            &EditMode::Unsaid,
            temp.path(),
            &patch,
        )
        .unwrap();

        let messages = messages(&rx);
        let codes: Vec<&str> = messages.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, ["savefile_player_missing", "savefile_written"]);
        assert_eq!(messages[0].1, [("player".to_owned(), "71405".to_owned())]);
        assert_eq!(
            messages[1].1,
            [
                ("path".to_owned(), save.display().to_string()),
                ("teams".to_owned(), "792".to_owned())
            ],
            "714's only patch player was skipped"
        );
    }

    #[test]
    fn update_writes_nothing_when_the_save_holds_the_team_but_none_of_its_players() {
        let temp = scratch("savefile_no_player_applied");
        let save = temp.path().join("EDIT00000000");
        let mut file =
            EditFile::from_bytes(&pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        // 71405's record renumbered to an id the save lacks: team 714 stays, he goes.
        let free = (1..).find(|id| file.player(*id).is_none()).unwrap();
        file.player_mut(71405).unwrap().id = free;
        fs::write(&save, file.to_bytes(&[7; 320]).unwrap()).unwrap();
        let before = fs::read(&save).unwrap();
        let mut patch = empty_patch();
        patch.teams.push(PatchTeam {
            id: 714,
            name: "/co/".to_owned(),
            players: BTreeMap::from([(
                5,
                PatchPlayer {
                    name: None,
                    shirt_name: None,
                    boots_id: None,
                    gloves_id: None,
                    base_copy_id: None,
                    appearance: Some(AppearanceSettings::default().resolved(PesVersion::Pes21)),
                },
            )]),
        });
        let (mut events, rx) = run_events(false);

        update(
            &mut events,
            Located::Configured(save.clone()),
            &[],
            &EditMode::Unsaid,
            temp.path(),
            &patch,
        )
        .unwrap();

        let codes: Vec<String> = messages(&rx).into_iter().map(|(code, _)| code).collect();
        assert_eq!(codes, ["savefile_player_missing"]);
        assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
        assert!(
            !temp.path().join("EDIT00000000.bak").exists(),
            "no .bak turned over"
        );
    }
}
