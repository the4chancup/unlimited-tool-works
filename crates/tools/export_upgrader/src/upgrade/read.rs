//! One export read as the upgrade reads it up to the write (`upgrade`'s
//! read half): opened, resolved and planned, with nothing written and no
//! event sent. What the read found comes back as an [`ExportRead`], or the
//! [`Message`] that stopped it, for the write to report and perform; the
//! window reads an export the same way, to show what a run would do before
//! one runs.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;
use std::path::PathBuf;

use aesthetics_export::{TEAM_COLORS, read_colors_txt};
use pes_savefile::EditFile;
use pes_savefile::model::names::display_name;
use pes_version::PesVersion;
use studio_core::{CliError, Disposition, Message, Scope};
use teams_list::TeamName;

use super::{Identity, Invocation, invalid};
use crate::carried::{CarriedFiles, carried_files, under};
use crate::cli::UpgradeArgs;
use crate::face_xml::{face_xml_rewrites, kept_common_files};
use crate::far::far_drops;
use crate::kit_magic::{drop_collisions, respell_outputs};
use crate::kits::{KitFolders, kit_folders};
use crate::materials::{MaterialRewrites, material_references};
use crate::messages::{
    Code, INPUT, UnmigratedReason, extract_failed, read_failed, team_name_unknown, tool_message,
    unmigrated,
};
use crate::model_names::rename_models;
use crate::naming::output_name;
use crate::note;
use crate::players::{PlayerFolders, WornFolder, path_scope, player_folders};
use crate::referees::{
    find_refs_txt, is_root_layout, players_txt, referee_folders, slot_folders, unlisted_files,
};
use crate::roster::Roster;
use crate::settings::{SettingsFiles, loose_settings_files, settings_files};
use crate::source::{self, OldExport};
use crate::staging::PlannedWrite;
use crate::texture_pairs;
use crate::undrawn_gloves::undrawn_gloves;

/// What reading one export ends in, before anything is written.
pub(crate) enum ReadOutcome {
    /// The export cannot be upgraded: the finding that stopped the read.
    Stopped(Message),
    /// The export read through: what its write does.
    Read(Box<ExportRead>),
}

/// What the read of one export found, for its write to report and perform.
pub(crate) struct ExportRead {
    /// The opened export, read through for the planned writes' copies.
    pub(crate) export: OldExport,
    /// The output folder's name.
    pub(crate) output_name: String,
    /// The output folder's path.
    pub(crate) output: PathBuf,
    /// The PES version the output validates as.
    pub(crate) version: PesVersion,
    /// The coverage tag's and the repeated team names' findings.
    pub(crate) heading: Vec<Message>,
    /// The root files' findings: the Note's colour entries', then the
    /// referee roster's.
    pub(crate) root: Vec<Message>,
    /// The planning steps' findings, in the order the steps report them.
    pub(crate) steps: Vec<Message>,
    /// Step 10's findings on every input file no step consumed.
    pub(crate) fallback: Vec<Message>,
    /// Whether any finding drops unmigrated content, the fallback's
    /// included.
    pub(crate) any_unmigrated: bool,
    /// The files written at the output's root: name and contents, in the
    /// order they are written (`colors.txt`, `notes.txt`, `players.txt`).
    pub(crate) root_files: Vec<(&'static str, Vec<u8>)>,
    /// The files the write puts into the staging folder after the root ones,
    /// in write order.
    pub(crate) planned: Vec<PlannedWrite>,
    /// Each file the kit step writes from one input file — a decoded
    /// config's `config.toml`, a converted `.ftex`'s `.dds` — input path →
    /// output path; a kit cell's From lists them before its copies' inputs.
    pub(crate) kit_converted: Vec<(String, String)>,
    /// Each input whose copy the kit step's hoist took out of its own kit
    /// folder, for the one in `Kits/all/`, paired with the output that copy
    /// had there; a kit cell's From lists them after its copies' inputs,
    /// each kit's own.
    pub(crate) kit_hoisted: Vec<(String, String)>,
    /// Each slot's kept face folder, its input path — the window's Face
    /// cells land a finding on the slot whose folder holds it.
    pub(crate) faces: BTreeMap<u8, String>,
    /// Each worn boots or gloves folder — the window's Boots and Gloves
    /// lines draw its ID under each wearer.
    pub(crate) worn: Vec<WornFolder>,
    /// Each slot's player folder path (`Players/05 - A`), created even when
    /// no file lands in it.
    pub(crate) folders: BTreeMap<u8, String>,
    /// Each referee slot the list names, with its folder ([`slot_folders`]);
    /// empty for a team export.
    pub(crate) referees: BTreeMap<u8, Option<String>>,
    /// Whether this is a team export read without a save (`--loose`): each
    /// worn folder's ID then gives its wearer.
    pub(crate) loose: bool,
}

/// The refusal of a team export whose team the save does not hold. It is the
/// error inside the [`CliError`] `read_export` returns, where the window finds
/// it by its type.
#[derive(Debug, thiserror::Error)]
#[error("--savefile {} does not hold the export's team {team}", .save.display())]
pub(crate) struct TeamNotInSave {
    /// The save, as `--savefile` names it.
    save: PathBuf,
    /// The export's team.
    pub(crate) team: TeamName,
}

/// Reads the export `invocation` approved, with the run's save: opened and
/// resolved, planned, its findings collected for the write to send. Writes
/// nothing and sends no event; a refusal before the write's claim is the
/// `Err`, an export that cannot be upgraded the `Stopped` finding.
pub(crate) fn read_export(
    invocation: &Invocation,
    args: &UpgradeArgs,
    save: Option<&EditFile>,
) -> Result<ReadOutcome, CliError> {
    let OpenedExport {
        mut export,
        note_path,
        note_text,
        identity,
        roster,
        refs_txt,
        output_name,
        output,
        heading,
    } = match open_export(invocation, args, save)? {
        ControlFlow::Continue(opened) => opened,
        ControlFlow::Break(finding) => return Ok(ReadOutcome::Stopped(finding)),
    };
    let note = note_path.as_deref().zip(note_text.as_deref());
    let root = root_files(note, refs_txt, &export.files);
    let version = output_version(save, &export.files, &identity, &root.unlisted);
    let plan = plan_steps(
        &mut export,
        &root.unlisted,
        &identity,
        &output_name,
        note,
        save.zip(roster.as_ref()),
        version,
    );
    let fallback = unclaimed_files(
        &export.files,
        &identity,
        note_path.as_deref(),
        &root.unlisted,
        &plan,
    );
    let any_unmigrated = root
        .findings
        .iter()
        .chain(&plan.findings)
        .chain(&fallback)
        .any(|message| message.code.code.as_ref() == Code::UnmigratedContent.as_str());

    let StepsPlan {
        findings: steps,
        players,
        kits,
        carried,
        materials,
        face_xml,
        settings,
    } = plan;
    let copies = players
        .copies
        .into_iter()
        .chain(players.untouched)
        .chain(kits.copies)
        .chain(carried.copies);
    let planned = planned_writes(
        copies,
        kits.written,
        materials,
        face_xml,
        players.markers,
        settings,
    );
    let folders: BTreeMap<u8, String> = players
        .folders
        .into_iter()
        .map(|(slot, folder)| (slot, folder.path))
        .collect();

    Ok(ReadOutcome::Read(Box::new(ExportRead {
        export,
        output_name,
        output,
        version,
        heading,
        root: root.findings,
        steps,
        fallback,
        any_unmigrated,
        root_files: root.files,
        planned,
        kit_converted: kits.converted,
        kit_hoisted: kits.hoisted,
        faces: players.faces,
        worn: players.worn,
        folders,
        referees: root.referees,
        loose: args.loose,
    })))
}

/// An old export opened and identified, with where its upgrade goes.
struct OpenedExport {
    /// The export, its files listed.
    export: OldExport,
    /// The path of the export's Note, when it holds one.
    note_path: Option<String>,
    /// The Note's text; `None` for a referee export, whose Note is a
    /// leftover.
    note_text: Option<String>,
    /// The team, or the referees.
    identity: Identity,
    /// The save's players of the team; `None` without a save or for a referee
    /// export.
    roster: Option<Roster>,
    /// A referee export's list, `refs.txt` or `Refs list.txt`: its path, and
    /// the `players.txt` text it gives (`None` when it is not UTF-8). `None`
    /// for a team export.
    refs_txt: Option<(String, Option<String>)>,
    /// The output folder's name.
    output_name: String,
    /// The output folder's path.
    output: PathBuf,
    /// The coverage tag's and the repeated team names' findings.
    heading: Vec<Message>,
}

/// Opens the export `invocation` approved and reads what decides its upgrade:
/// the team or the referee list, the save's roster, the output's name and
/// place. `Break` holds the finding of an export that cannot be upgraded; the
/// `Err` is a refusal.
fn open_export(
    invocation: &Invocation,
    args: &UpgradeArgs,
    save: Option<&EditFile>,
) -> Result<ControlFlow<Message, OpenedExport>, CliError> {
    // Step 1: the export itself.
    let mut export = match OldExport::open(&invocation.path) {
        Ok(export) => export,
        Err(failure) => {
            return Ok(ControlFlow::Break(extract_failed(INPUT, failure)));
        }
    };

    // "CLI": an export already in the UTW format. Its players' files would
    // each be an Error, hundreds of lines that never say what is wrong.
    if source::is_already_upgraded(&export.files, &export.folders, invocation.referees) {
        return Ok(ControlFlow::Break(tool_message(
            Code::AlreadyUpgraded,
            Scope::Export { export_id: INPUT },
            Disposition::DropExport,
            vec![],
        )));
    }

    // Step 1: nothing an old export holds at the root is no old export.
    if !source::holds_old_export(&export.files, &export.folders) {
        return Ok(ControlFlow::Break(tool_message(
            Code::NoOldExport,
            Scope::Export { export_id: INPUT },
            Disposition::DropExport,
            vec![],
        )));
    }

    // Step 6: the identity — a referee export, else the Note's `Team:` line,
    // else the name's first word, each checked against no list (a team the
    // current list no longer holds still upgrades). A team export's Note is
    // consumed here and by `root_files`; a referee export's is a leftover
    // (step 9).
    let note_path = note::find(&export.files).map(str::to_owned);
    let note_text = match (&note_path, invocation.referees) {
        (Some(note_path), false) => match export.read(note_path) {
            Ok(bytes) => Some(note::text(&bytes)),
            Err(failure) => {
                // The Note decides the team: its failure stops the run with
                // nothing written.
                return Ok(ControlFlow::Break(read_failed(
                    INPUT,
                    failure,
                    Disposition::DropExport,
                )));
            }
        },
        _ => None,
    };
    let team_value = note_text.as_deref().and_then(note::team_line);
    let identity = match resolve(
        &export.name,
        invocation.referees,
        team_value,
        note_path.as_deref(),
    ) {
        Ok(identity) => identity,
        Err((scope, name)) => {
            return Ok(ControlFlow::Break(team_name_unknown(scope, name)));
        }
    };

    // "CLI": the savefile must hold the resolved team — the first in the
    // save's record order folding to its name, whatever ID the save gives
    // it; each later one of the name is reported once the output's place
    // is claimed (a refused run reports no finding) and not read (step 6).
    let (save_team, repeated_teams) = match (save, &identity) {
        (Some(save), Identity::Team { name }) => match team_in_save(save, name) {
            Some((kept, repeated)) => (Some(kept), repeated),
            None => {
                let save = args.savefile.clone();
                return Err(invalid(anyhow::Error::new(TeamNotInSave {
                    save: save.expect("the save came from --savefile"),
                    team: name.clone(),
                })));
            }
        },
        (None, _) | (Some(_), Identity::Referees) => (None, Vec::new()),
    };

    // Step 2: the team's roster, when a save is given — its players by slot,
    // read by the save team's ID (loose mode and referee exports have none).
    let roster = match (save, save_team) {
        (Some(save), Some(id)) => Some(Roster::read(save, id)),
        _ => None,
    };

    // Step 9: a referee export's roster is its root `refs.txt` or `Refs
    // list.txt`, read before anything is written: without one there is
    // nothing to migrate, and a
    // read failure stops the run as the Note's does (the file decides the
    // roster). The path is kept with the `players.txt` text its bytes give
    // (`None` when they are not UTF-8).
    let refs_txt = match &identity {
        Identity::Referees => {
            let Some(path) = find_refs_txt(&export.files).map(str::to_owned) else {
                return Ok(ControlFlow::Break(tool_message(
                    Code::RefsTxtMissing,
                    Scope::Export { export_id: INPUT },
                    Disposition::DropExport,
                    vec![],
                )));
            };
            match export.read(&path) {
                Ok(bytes) => Some((path, players_txt(&bytes))),
                Err(failure) => {
                    return Ok(ControlFlow::Break(read_failed(
                        INPUT,
                        failure,
                        Disposition::DropExport,
                    )));
                }
            }
        }
        Identity::Team { .. } => None,
    };

    // "CLI": the output folder's name and place, which the write claims.
    // Its name carries the coverage tag, and the tag's choice is reported on
    // every team export's upgrade, so the name's guess is never silent
    // (spec's "CLI": a mid-cup export under `Full` compiles placeholder kits
    // over the team's installed ones).
    let named = output_name(&export.name, &identity, args.coverage)?;
    let base = args.output.clone().unwrap_or_else(|| {
        invocation
            .path
            .parent()
            .expect("the input is absolute and not a filesystem root (resolve_input)")
            .to_path_buf()
    });
    let output = base.join(&named.name);
    let mut heading = Vec::new();
    if let Some(choice) = named.tag {
        heading.push(tool_message(
            Code::CoverageTagChosen,
            Scope::Export { export_id: INPUT },
            Disposition::Keep,
            vec![
                ("tag", choice.tag.to_owned()),
                ("source", choice.source.as_str().to_owned()),
            ],
        ));
    }
    if let Some(kept) = save_team {
        for team in &repeated_teams {
            heading.push(tool_message(
                Code::SaveTeamNameRepeated,
                Scope::Export { export_id: INPUT },
                Disposition::Keep,
                vec![("team", team.to_string()), ("kept", kept.to_string())],
            ));
        }
    }

    Ok(ControlFlow::Continue(OpenedExport {
        export,
        note_path,
        note_text,
        identity,
        roster,
        refs_txt,
        output_name: named.name,
        output,
        heading,
    }))
}

/// What the Note and the referee list give the output's root.
struct RootFiles {
    /// The files written there: name and contents, in write order.
    files: Vec<(&'static str, Vec<u8>)>,
    /// The Note's colour entries' findings, then the referee list's.
    findings: Vec<Message>,
    /// Each referee slot the list names, with its folder ([`slot_folders`]);
    /// empty for a team export.
    referees: BTreeMap<u8, Option<String>>,
    /// Each file of a referee folder the list does not name, with that folder
    /// ([`unlisted_files`]); empty for a team export.
    unlisted: BTreeMap<String, String>,
}

/// The output's root files. The Note's team colors become the root
/// `colors.txt`, its "Other Notes" section the root `notes.txt` (step 6; a
/// referee export's Note gives neither). An entry whose colors do not read is
/// unmigrated content naming the Note with its line — save one holding two
/// colors, which keeps its first and reports the second a leftover. The first
/// [`TEAM_COLORS`] entries that read are written as the Note spells them, one
/// per line, and each one past them is a leftover. The Note itself is never
/// written.
///
/// `note` is the Note's path and text, `refs_txt` the referee list's path and
/// the `players.txt` text it gives.
fn root_files(
    note: Option<(&str, &str)>,
    refs_txt: Option<(String, Option<String>)>,
    export_files: &[String],
) -> RootFiles {
    let mut findings = Vec::new();
    // These files count as parts already done when the first `Progress` goes.
    let mut files: Vec<(&'static str, Vec<u8>)> = Vec::new();
    if let Some((note_path, note_text)) = note {
        let note_scope = || Scope::File {
            export_id: INPUT,
            path: path_scope(note_path),
        };
        let mut colors = String::new();
        let mut written = 0;
        for entry in note::color_entries(note_text).team {
            let read = read_colors_txt(entry.colors.as_bytes(), 1);
            let one_color = read.colors.len() == 1 && read.refused.is_empty();
            // A team-color entry in a kit entry's spelling kept its first
            // color under the old compile: it is written, the second a
            // leftover (step 6). Any other entry that does not read is
            // unmigrated content.
            let color = if one_color {
                Some(entry.colors.as_str())
            } else {
                first_of_two_colors(&entry.colors)
            };
            let Some(color) = color else {
                findings.push(unmigrated(
                    note_scope(),
                    Disposition::DropFile,
                    UnmigratedReason::ColorsUnreadable,
                    None,
                    vec![("line", entry.line)],
                ));
                continue;
            };
            let fits = written < TEAM_COLORS;
            if fits {
                colors.push_str(color);
                colors.push('\n');
                written += 1;
            }
            if !fits || !one_color {
                findings.push(tool_message(
                    Code::LeftoverDropped,
                    note_scope(),
                    Disposition::DropFile,
                    vec![("line", entry.line)],
                ));
            }
        }
        if !colors.is_empty() {
            files.push(("colors.txt", colors.into_bytes()));
        }
        if let Some(notes) = note::other_notes(note_text) {
            files.push(("notes.txt", format!("{notes}\n").into_bytes()));
        }
    }
    // Step 9: the referee roster becomes the root `players.txt`; a
    // `refs.txt` that is not UTF-8 is unmigrated content and none is
    // written, the output validation then reporting the missing roster.
    let mut referees = BTreeMap::new();
    let mut unlisted = BTreeMap::new();
    match refs_txt {
        Some((_, Some(text))) => {
            referees = slot_folders(&text, export_files);
            unlisted = unlisted_files(&text, export_files);
            files.push(("players.txt", text.into_bytes()));
        }
        Some((path, None)) => {
            findings.push(unmigrated(
                Scope::File {
                    export_id: INPUT,
                    path: path_scope(&path),
                },
                Disposition::DropFile,
                UnmigratedReason::RosterNotUtf8,
                None,
                vec![],
            ));
        }
        None => {}
    }

    RootFiles {
        files,
        findings,
        referees,
        unlisted,
    }
}

/// Step 9's other layout: whether this is a referee export without `Players/`,
/// whose referee folders stand at the root ([`is_root_layout`]). Files under a
/// top folder no AET name covers are then inside the format's layout, not
/// leftovers.
fn referees_at_root(identity: &Identity, export_files: &[String]) -> bool {
    match identity {
        Identity::Referees => is_root_layout(export_files),
        Identity::Team { .. } => false,
    }
}

/// The migration's target version: the save's or, without one, the version the
/// export's models give. It decides the engine (steps 3-4 merge only on Fox),
/// and "Verification" validates the output with it. A `.model` counts only
/// where the old format's layout puts it: a leftover's decides nothing (the
/// real KFG VGL26 export, a Fox one, keeps `.model` copies of its boots in a
/// side folder `FMDL Boots/`). Nor does one in a referee folder the list does
/// not name (`unlisted`).
fn output_version(
    save: Option<&EditFile>,
    files: &[String],
    identity: &Identity,
    unlisted: &BTreeMap<String, String>,
) -> PesVersion {
    match save {
        Some(save) => save.version(),
        None => {
            let referees = matches!(identity, Identity::Referees);
            let at_root = referees_at_root(identity, files);
            if files.iter().any(|file| {
                file.to_ascii_lowercase().ends_with(".model")
                    && !is_leftover(file, referees, at_root)
                    && !unlisted.contains_key(file)
            }) {
                PesVersion::Pes16
            } else {
                PesVersion::Pes21
            }
        }
    }
}

/// What the planning steps make of an export's files.
struct StepsPlan {
    /// Every step's findings, in the order the run reports them. They are
    /// moved here, so the `findings` of each step's own result below is empty.
    findings: Vec<Message>,
    /// The face and item folders of a team, or the referee folders.
    players: PlayerFolders,
    /// The kits; empty for a referee export.
    kits: KitFolders,
    /// The portraits, collars, `Common/` and logo.
    carried: CarriedFiles,
    /// The model and material files rewritten, and the `.common` links.
    materials: MaterialRewrites,
    /// The `face.xml` files rewritten: output path and contents.
    face_xml: Vec<(String, Vec<u8>)>,
    /// The `settings.toml` files; empty for a referee export.
    settings: SettingsFiles,
}

/// Plans the output's files below its root. A team export: steps 2-4's plan
/// for the face and item folders, step 5's kits and step 8's `settings.toml`
/// files. A referee export: step 9's referee folders (`referees.rs`), and no
/// kits or settings, which its format has no place for (the fallback reports
/// any kit file). Then, for both, step 7's carried folders, the kit magic, the
/// model renames, the material rewrites and the `face.xml` respells.
///
/// `unlisted` holds the files of the referee folders the list does not name,
/// `note` the Note's path and text, `roster` the save and the team's players
/// in it.
fn plan_steps(
    export: &mut OldExport,
    unlisted: &BTreeMap<String, String>,
    identity: &Identity,
    output_name: &str,
    note: Option<(&str, &str)>,
    roster: Option<(&EditFile, &Roster)>,
    version: PesVersion,
) -> StepsPlan {
    // No step sees a referee folder the list does not name.
    let files: Vec<String> = export
        .files
        .iter()
        .filter(|file| !unlisted.contains_key(*file))
        .cloned()
        .collect();
    let folders = export.folders.clone();
    // A model every vertex of which sits past the far checks' 5000 units
    // is dropped before the folders are planned: the compiler refuses
    // that geometry, so the export's player would lose his folder at
    // compile time. The steps then see the folders without it — a gloves
    // or boots folder it leaves modelless hides the hands or feet as any
    // modelless one does (`far.rs`).
    let at_root = referees_at_root(identity, &export.files);
    let far = far_drops(&files, at_root, |path| export.read(path));
    let files: Vec<String> = files
        .into_iter()
        .filter(|file| !far.dropped.contains(file))
        .collect();
    let (mut plan, mut kits, mut settings) = match identity {
        Identity::Referees => (
            referee_folders(&files, |path| export.read(path)),
            KitFolders::default(),
            SettingsFiles::default(),
        ),
        Identity::Team { .. } => {
            // The coverage tag decides step 5's `all/` kits and step 8's
            // worn-0 and missing-custom rules alike.
            let full = matches!(
                aesthetics_export::coverage(output_name),
                Some(aesthetics_export::ExportCoverage::Full)
            );
            // A model that its gloves folder's `glove.xml` types as neither a
            // glove nor a hand never showed in the game, and the output has no
            // place for it, so the folder migrates without it.
            let undrawn = undrawn_gloves(&files, |path| export.read(path));
            let folder_files: Vec<String> = files
                .iter()
                .filter(|file| !undrawn.contains(*file))
                .cloned()
                .collect();
            let mut plan = player_folders(
                &folder_files,
                &folders,
                roster.map(|(_, roster)| roster),
                version.engine(),
                |a, b| match (export.read(a), export.read(b)) {
                    (Ok(a), Ok(b)) => a == b,
                    _ => false,
                },
            );
            plan.leftovers.extend(undrawn);
            // Step 8: a `settings.toml` per player folder, from the save's
            // records; loose mode's holds `name = true` alone (step 11).
            let settings = match roster {
                Some((save, roster)) => {
                    settings_files(save, roster, &plan.folders, full, &plan.not_worn)
                }
                // Loose mode: no record to read, only the folder's name.
                None => loose_settings_files(&plan.folders),
            };
            let kits = kit_folders(&files, version, note, full, |path| export.read(path));
            (plan, kits, settings)
        }
    };
    // The dropped models' files are accounted for, so the unmigrated
    // fallback skips them.
    plan.consumed.extend(far.dropped.iter().cloned());
    let mut carried = carried_files(&files, &plan.portraits, |path| export.read(path));
    // The kit magic respells the output names of the player folders' and the
    // carried files' copies, then the model renames apply. `kept` holds the
    // `Common/` names a member `face.xml` or an xml folder's link spells,
    // computed from the respelled player-folder copies. Both lists are
    // renamed in one call, so a link sees its `Common/` target's rename. A
    // path another already takes is the later input's and is reported, the
    // finding joining its own list's findings.
    let plan_copies = respell_outputs(std::mem::take(&mut plan.copies));
    let kept = kept_common_files(&plan_copies, |path| export.read(path));
    let plan_len = plan_copies.len();
    let mut renamed = rename_models(
        plan_copies
            .into_iter()
            .chain(respell_outputs(std::mem::take(&mut carried.copies)))
            .collect(),
        &kept,
    );
    let carried_copies = renamed.split_off(plan_len);
    let (copies, dropped) = drop_collisions(renamed);
    plan.copies = copies;
    plan.findings.extend(dropped);
    let (copies, dropped) = drop_collisions(carried_copies);
    carried.copies = copies;
    carried.findings.extend(dropped);
    // A `.dds` beside a `.ftex` of one stem in one output folder is a
    // `texture_stem_conflict` the validation would refuse: the `.ftex`
    // drops now so the links below are spelled after the kept `.dds`
    // alone; whether the `.dds` follows is decided once step 7 says which
    // stems the models wear. The files stay consumed — the pair's findings
    // account for them.
    let pairs = texture_pairs::stem_pairs(
        plan.copies
            .iter()
            .chain(&carried.copies)
            .chain(&kits.copies),
    );
    let ftex_dropped: BTreeSet<&str> = pairs.iter().map(|pair| pair.ftex.0.as_str()).collect();
    plan.copies
        .retain(|(input, _)| !ftex_dropped.contains(input.as_str()));
    carried
        .copies
        .retain(|(input, _)| !ftex_dropped.contains(input.as_str()));
    kits.copies
        .retain(|(input, _)| !ftex_dropped.contains(input.as_str()));
    // `Common/` for the materials: the carried files' respelled output
    // paths, which the links are spelled after.
    let common: Vec<String> = carried
        .copies
        .iter()
        .filter(|(_, output)| under(output, "common").is_some())
        .map(|(_, output)| output.clone())
        .collect();
    let all_copies: Vec<(String, String)> =
        plan.copies.iter().chain(&carried.copies).cloned().collect();
    let mut materials =
        material_references(&all_copies, &common, identity, |path| export.read(path));
    // Now that `materials.used` says which stems the models wear: a used
    // pair keeps its `.dds` and names the dropped `.ftex`; an unused one
    // drops both as leftovers.
    let (pair_findings, dds_dropped) = texture_pairs::resolve(&pairs, &materials.used);
    if !dds_dropped.is_empty() {
        plan.copies
            .retain(|(input, _)| !dds_dropped.contains(input));
        carried
            .copies
            .retain(|(input, _)| !dds_dropped.contains(input));
        kits.copies
            .retain(|(input, _)| !dds_dropped.contains(input));
    }
    materials.findings.extend(pair_findings);
    let face_xml = face_xml_rewrites(&plan.copies, identity, |path| export.read(path));
    let findings = std::mem::take(&mut plan.findings)
        .into_iter()
        .chain(far.findings)
        .chain(std::mem::take(&mut kits.findings))
        .chain(std::mem::take(&mut carried.findings))
        .chain(std::mem::take(&mut materials.findings))
        .chain(std::mem::take(&mut settings.findings))
        .collect();
    StepsPlan {
        findings,
        players: plan,
        kits,
        carried,
        materials,
        face_xml,
        settings,
    }
}

/// The files the write puts into the staging folder after the root ones, in
/// write order: the copies a rewrite does not replace, then the files the
/// steps made. Each is a part the progress line counts once planning is over. A
/// rewritten `.mtl` or `face.xml` replaces its input's copy, and a written
/// `ingame_face.toml` the empty marker at its path (step 8), so each decision
/// is made once, here.
fn planned_writes(
    copies: impl Iterator<Item = (String, String)>,
    kits_written: Vec<(String, Vec<u8>)>,
    materials: MaterialRewrites,
    face_xml: Vec<(String, Vec<u8>)>,
    markers: Vec<String>,
    settings: SettingsFiles,
) -> Vec<PlannedWrite> {
    let mut planned = Vec::new();
    for (from, to) in copies {
        if materials.written.iter().any(|(output, _)| output == &to)
            || face_xml.iter().any(|(output, _)| output == &to)
        {
            // A rewritten `.mtl` or `face.xml` replaces its input's copy.
            continue;
        }
        planned.push(PlannedWrite::Copy {
            input: from,
            output: to,
        });
    }
    for (path, bytes) in kits_written
        .into_iter()
        .chain(materials.written)
        .chain(face_xml)
    {
        planned.push(PlannedWrite::Bytes {
            output: path,
            bytes,
        });
    }
    for link in materials.links {
        planned.push(PlannedWrite::Bytes {
            output: link,
            bytes: Vec::new(),
        });
    }
    for marker in markers {
        // Step 8's filled `ingame_face.toml` supersedes the empty marker file
        // at the same path, whatever the write order.
        if settings.written.iter().any(|(path, _)| path == &marker) {
            continue;
        }
        planned.push(PlannedWrite::Bytes {
            output: marker,
            bytes: Vec::new(),
        });
    }
    for (path, bytes) in settings.written {
        planned.push(PlannedWrite::Bytes {
            output: path,
            bytes,
        });
    }
    planned
}

/// Step 10's findings: every input file no step consumed is unmigrated content
/// — or a leftover, content outside the old format's layout ([`is_leftover`])
/// or what a step recognized as never having reached the game (the steps'
/// `leftovers` sets), dropped with a Warning that keeps the run clean.
fn unclaimed_files(
    export_files: &[String],
    identity: &Identity,
    note_path: Option<&str>,
    unlisted: &BTreeMap<String, String>,
    steps: &StepsPlan,
) -> Vec<Message> {
    let referees = matches!(identity, Identity::Referees);
    let at_root = referees_at_root(identity, export_files);
    let mut fallback = Vec::new();
    let mut unlisted_reported = BTreeSet::new();
    for file in export_files {
        // One finding for the whole folder: its files are not what is wrong
        // with it.
        if let Some(folder) = unlisted.get(file) {
            if unlisted_reported.insert(folder) {
                fallback.push(tool_message(
                    Code::LeftoverDropped,
                    Scope::Folder {
                        export_id: INPUT,
                        path: path_scope(folder),
                    },
                    Disposition::DropFolder,
                    vec![],
                ));
            }
            continue;
        }
        // A team export's Note is consumed (`root_files`); a referee
        // export's is a leftover (step 9), as `is_leftover` reads it.
        if !referees && note_path == Some(file.as_str()) {
            continue;
        }
        if steps.players.consumed.contains(file)
            || steps.kits.consumed.contains(file)
            || steps.carried.consumed.contains(file)
        {
            continue;
        }
        let scope = Scope::File {
            export_id: INPUT,
            path: path_scope(file),
        };
        if is_leftover(file, referees, at_root)
            || steps.players.leftovers.contains(file)
            || steps.kits.leftovers.contains(file)
            || steps.carried.leftovers.contains(file)
        {
            fallback.push(tool_message(
                Code::LeftoverDropped,
                scope,
                Disposition::DropFile,
                vec![],
            ));
            continue;
        }
        // A second Note-named file at the root is a candidate for the one
        // Note the export's colors come from; `other` the kept Note's path.
        // Anything else no step claimed (step 10) — a `note`-named file
        // below a folder is no second Note (`note::find` reads the root
        // alone).
        let (reason, other) = if !referees && !file.contains('/') && note::is_note_name(file) {
            (UnmigratedReason::NoteTaken, note_path.map(str::to_owned))
        } else {
            (UnmigratedReason::Unclaimed, None)
        };
        fallback.push(unmigrated(
            scope,
            Disposition::DropFile,
            reason,
            other,
            vec![],
        ));
    }
    fallback
}

/// The first color of a team-color entry spelled as a kit entry's (step 6):
/// `colors` split at its one `-` into two parts that each read as exactly
/// one color, the trimmed first part. `None` for any other shape, which the
/// caller reports as unmigrated content.
pub(crate) fn first_of_two_colors(colors: &str) -> Option<&str> {
    let parts: Vec<&str> = colors.split('-').map(str::trim).collect();
    let two_colors = parts.len() == 2
        && parts.iter().all(|part| {
            let read = read_colors_txt(part.as_bytes(), 1);
            read.colors.len() == 1 && read.refused.is_empty()
        });
    two_colors.then_some(parts[0])
}

/// The export's identity (step 6): `Referees` for a referee export, else the
/// Note's `Team:` value folded, else the name's first word folded — each
/// checked against no list, so a team no list holds still resolves.
/// `Err((scope, name))` is `team_name_unknown` reporting the `Team:` line's
/// file or the export, with the value as written.
fn resolve(
    export_name: &str,
    referees: bool,
    team_value: Option<String>,
    note_path: Option<&str>,
) -> Result<Identity, (Scope, String)> {
    if referees {
        return Ok(Identity::Referees);
    }
    if let Some(value) = team_value {
        let scope = Scope::File {
            export_id: INPUT,
            path: path_scope(note_path.expect("a `Team:` value came from a Note")),
        };
        return match TeamName::new(&value) {
            Ok(name) => Ok(Identity::Team { name }),
            Err(_) => Err((scope, value)),
        };
    }
    match aesthetics_export::team_name(export_name) {
        Some(name) => Ok(Identity::Team { name }),
        None => Err((Scope::Export { export_id: INPUT }, export_name.to_owned())),
    }
}

/// The save's team of the export's name (step 6): the ID of the first of
/// `save.teams()` in record order whose name, colour codes stripped
/// (`display_name`), trims and folds to `name` — whatever ID the save
/// gives it, the save the export was made against numbering the team
/// otherwise than today. Each later one folding to the same name is not
/// read, and is reported (`save_team_name_repeated`, W, on the export;
/// `team` the later team's ID, `kept` the first's). `None` when the save
/// holds none; else the kept ID and the repeated ones.
fn team_in_save(save: &EditFile, name: &TeamName) -> Option<(u32, Vec<u32>)> {
    let mut first = None;
    let mut repeated = Vec::new();
    for team in save.teams() {
        let display = display_name(&team.name);
        let Ok(found) = TeamName::new(display.trim()) else {
            continue;
        };
        if found != *name {
            continue;
        }
        match first {
            None => first = Some(team.id),
            Some(_) => repeated.push(team.id),
        }
    }
    first.map(|kept| (kept, repeated))
}

/// Whether the input `path` is a leftover (step 10's two kinds of entry):
/// content outside the old format's layout that nothing compiled, dropped
/// with a Warning rather than as `unmigrated_content` — a leftover the
/// Studio export does not need never blocks a migration; the author is
/// told. A file at the root is one: a referee export's unconsumed root file
/// always (the referee plan consumes its own root files — `refs.txt`/`refs
/// list.txt`, `ref_marker.dds` — before this fallback asks, and nothing
/// compiled reads a referee's Note either, step 9); a team export's unless
/// it is a Note. And so is a file directly in `Faces/`, `Boots/` or
/// `Gloves/` (the old walks list subfolders only: archives made to share
/// model folders, removed before a compile), a file under `Other/` (the
/// folder the AET keeps for the author alone) or under a top-level folder
/// `OLD_FOLDERS` does not name — save that `referees_at_root` stands a
/// referee export's referee folders there (`referees.rs`), so theirs are
/// inside the format.
fn is_leftover(path: &str, referees: bool, referees_at_root: bool) -> bool {
    let Some((top, rest)) = path.split_once('/') else {
        return referees || !note::is_note_name(path);
    };
    if !rest.contains('/')
        && ["faces", "boots", "gloves"]
            .iter()
            .any(|folder| top.eq_ignore_ascii_case(folder))
    {
        return true;
    }
    if source::OLD_FOLDERS
        .iter()
        .any(|folder| top.eq_ignore_ascii_case(folder))
    {
        return top.eq_ignore_ascii_case("other");
    }
    !referees_at_root
}
