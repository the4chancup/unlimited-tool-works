//! The savefile update (`spec/team_compiler/pipeline.md` "6. Post-processing"): a deployed or
//! sideloaded run applies the `aesthetics_patch.toml` it just wrote to the local
//! savefile (`pes_savefile`'s `apply`), skipped while the target's PES runs and the file is its
//! own save (`pes_savefile::discovery::is_game_save`) unless the run was given
//! `--edit-mode-closed`, and never when the game loads nothing of the run.

use std::fs;
use std::path::{Path, PathBuf};

use pes_savefile::interchange::aesthetics_patch::PatchTeam;
use pes_savefile::model::player::STRIPPED_APPEARANCE_ID;
use pes_savefile::model::team::RosterSlot;
use pes_savefile::schema::ingame_face::IngameFaceField;
use pes_savefile::settings_toml::{AppearanceSettings, IngameFaceSettings, PlayerSettings};
use pes_savefile::{EditFile, fixture_save};
use pes_version::PesVersion;
use studio_core::RunningPes;

use crate::common::Sandbox;
use crate::compile::{
    cpk_entries, pes_settings, pes21_settings, stages, strip_events, tracer_player_file,
};
use crate::deploy::install_pes;
use crate::models::{conflicting_boots, conflicting_parts};
use crate::patch::{pes17_crocs_export, read_patch, write_names_export};
use crate::textures::write_split_hands_conflict;
use crate::{clean_model, patch_written};

/// The salt the tests' own writes use; a save's bytes depend on it, its payload does not.
pub(crate) const TEST_SALT: [u8; 320] = [7; 320];

/// `version`'s fixture save written at `path`, its folder made: the bytes
/// `install_save` and `install_game_save` both lay down.
fn write_fixture_save(path: &Path, version: PesVersion) {
    let file = EditFile::from_bytes(&fixture_save(version)).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, file.to_bytes(&TEST_SALT).unwrap()).unwrap();
}

/// Writes `version`'s fixture save as it is at the sandbox's
/// `savefile_path` (`save/EDIT00000000`, which `sandboxed` names), and returns its path.
pub(crate) fn install_save(sandbox: &Sandbox, version: PesVersion) -> PathBuf {
    let path = sandbox.root.join("save").join("EDIT00000000");
    write_fixture_save(&path, version);
    path
}

/// `version`'s fixture save at the path discovery finds the game's own save at under the
/// sandbox root — the only savefile path the running-game check asks about.
pub(crate) fn install_game_save(sandbox: &Sandbox, version: PesVersion) -> PathBuf {
    let layout = pes_savefile::discovery::save_layout(version);
    let mut relative = format!("KONAMI/{}", layout.game_folder);
    if layout.account_folders {
        relative.push_str("/444444444444444444");
    }
    relative.push_str(&format!("/save/{}", layout.file_name));
    let path = sandbox.root.join(&relative);
    write_fixture_save(&path, version);
    path
}

/// PES 2021 running, the running-PES probe the savefile tests set.
pub(crate) fn pes21_running() -> Vec<RunningPes> {
    vec![RunningPes {
        version: PesVersion::Pes21,
        exe: None,
    }]
}

/// A `settings.toml` holding one motion key, for `/xx/ Full Name`'s slot 05, the export
/// completed.
fn motion_export(sandbox: &Sandbox, export: &str) {
    sandbox.write(
        &format!("exports/{export}/Players/05 - A/settings.toml"),
        b"[appearance.motion]\nhunching_dribbling = 2\n",
    );
    sandbox.complete(&format!("exports/{export}"));
}

// TC-SAV-18
#[test]
fn a_deployed_run_applies_its_patch_to_the_savefile_and_keeps_a_bak() {
    let sandbox = Sandbox::new("savefile_applied");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    sandbox.write("PES/download/4cc_99_test.cpk", b"the old CPK");
    // Team 714's roster with 71405 in slot 06 and 71406 in slot 05: the patch's players
    // find the save's by id, whatever the roster order.
    let mut file = EditFile::load(&save).unwrap();
    let place = |roster: &mut [RosterSlot], id: u32, at: usize| {
        let from = roster
            .iter()
            .position(|slot| slot.player_id == id)
            .unwrap_or_else(|| panic!("{id} is in team 714's roster"));
        roster.swap(from, at);
    };
    {
        let roster = &mut file.team_mut(714).unwrap().roster;
        place(roster, 71406, 4);
        place(roster, 71405, 5);
        assert_eq!(roster[4].player_id, 71406);
        assert_eq!(roster[5].player_id, 71405);
    }
    // The scenario's record: appearance id -1 and base copy 7511.
    file.player_mut(71405).unwrap().appearance_id = Some(STRIPPED_APPEARANCE_ID);
    file.player_mut(71405).unwrap().appearance.base_copy_id = 7511;
    assert_ne!(
        file.player(71405).unwrap().motion.hunching_dribbling,
        1,
        "the premise: the save does not already hold the export's value (2, stored 1)"
    );
    assert_ne!(
        file.player(71405).unwrap().name,
        "Not His Name",
        "the premise: the export's name is not his"
    );
    let before_bytes = file.to_bytes(&TEST_SALT).unwrap();
    fs::write(&save, &before_bytes).unwrap();
    // The scenario's export, `players.txt` mapping every folder: slot 05's holds a face
    // model and a settings.toml (`skin_color = "olive"`, one motion key, and a name, which no
    // `write_names` marker puts anywhere), slot 06's an `ingame_face.toml`
    // (`iris_color = "blue"`, hair length 5), and one settings-free folder of a face model
    // stands for 07 and 08.
    let export = "exports/co Full Looks";
    sandbox.write(
        &format!("{export}/players.txt"),
        b"05 A\n06 B\n07 Sharer\n08 Sharer\n",
    );
    sandbox.write(
        &format!("{export}/Players/A/face_high.fmdl"),
        &clean_model(),
    );
    let toml05 = "name = \"Not His Name\"\n[appearance]\nskin_color = \"olive\"\n[appearance.motion]\nhunching_dribbling = 2\n";
    sandbox.write(
        &format!("{export}/Players/A/settings.toml"),
        toml05.as_bytes(),
    );
    let face06 = "iris_color = \"blue\"\n[hair]\nlength = 5\n";
    sandbox.write(
        &format!("{export}/Players/B/ingame_face.toml"),
        face06.as_bytes(),
    );
    sandbox.write(
        &format!("{export}/Players/Sharer/face_high.fmdl"),
        &clean_model(),
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    // The CPK carries no player table and none is reported missing: the patch holds
    // the players' looks.
    assert!(
        lines
            .iter()
            .all(|line| !line.contains("player_table_missing")),
        "{lines:#?}"
    );
    for expected in [
        patch_written(&sandbox, "714"),
        format!(
            "Info savefile_written [Keep] (path={}, teams=714)",
            save.display()
        ),
    ] {
        assert!(lines.contains(&expected), "{expected}: {lines:#?}");
    }
    let entries = cpk_entries(&sandbox.root.join("PES/download/4cc_99_test.cpk"));
    for table in ["PlayerAppearance.bin", "BootsList.bin", "GloveList.bin"] {
        assert!(
            entries.keys().all(|path| !path.ends_with(table)),
            "no {table} in the CPK: {:#?}",
            entries.keys()
        );
    }
    // The patch names the CPK; entries 05 to 08 each hold his look resolved for
    // PES 21 — 06's from its `ingame_face.toml`, 07's and 08's the template
    // default — `boots_id` 0 and `gloves_id` 0, and 05's no name.
    let patch = read_patch(&sandbox);
    assert_eq!(patch.cpks, ["4cc_99_test.cpk"], "the patch names the CPK");
    let [team] = patch.teams.as_slice() else {
        panic!("one [[teams]] entry: {:?}", patch.teams)
    };
    assert_eq!(team.id, 714);
    assert_eq!(
        team.players.keys().copied().collect::<Vec<_>>(),
        [5, 6, 7, 8],
        "an entry for each player of the export and no other"
    );
    let resolved05 = PlayerSettings::parse(toml05)
        .unwrap()
        .appearance
        .resolved(PesVersion::Pes21);
    let mut settings06 = PlayerSettings::default();
    settings06.set_ingame_face(IngameFaceSettings::parse(face06).unwrap());
    let resolved06 = settings06.appearance.resolved(PesVersion::Pes21);
    let template = AppearanceSettings::default().resolved(PesVersion::Pes21);
    for (slot, appearance) in [
        (5u8, resolved05),
        (6, resolved06),
        (7, template.clone()),
        (8, template),
    ] {
        let entry = &team.players[&slot];
        assert_eq!(
            entry.appearance.as_ref(),
            Some(&appearance),
            "slot {slot:02}'s [appearance]"
        );
        assert_eq!(entry.boots_id, Some(0), "slot {slot:02}'s boots_id");
        assert_eq!(entry.gloves_id, Some(0), "slot {slot:02}'s gloves_id");
    }
    assert_eq!(team.players[&5].name, None, "no marker, no name");
    assert_eq!(team.players[&5].shirt_name, None);
    // The save is the pre-run one with the run's own patch applied through the lib:
    // each of the four records' appearance block and motions are his entry's, the
    // record made his, and every other byte unchanged.
    let mut expected = EditFile::from_bytes(&before_bytes).unwrap();
    patch.apply(&mut expected).unwrap();
    let after = EditFile::load(&save).unwrap();
    assert_eq!(
        after.to_bytes(&TEST_SALT).unwrap(),
        expected.to_bytes(&TEST_SALT).unwrap()
    );
    for id in [71405u32, 71406, 71407, 71408] {
        let player = after.player(id).unwrap();
        assert_eq!(player.appearance_id, Some(id), "{id}: the record made his");
        assert_eq!(
            player.appearance.base_copy_id, id,
            "{id}: the record made his"
        );
    }
    let player = after.player(71405).unwrap();
    // A motion is stored one below its settings.toml value (1 to 5 stored 0 to 4).
    assert_eq!(
        player.motion.hunching_dribbling, 1,
        "the settings.toml's 2, stored"
    );
    assert_eq!(
        player
            .appearance
            .ingame_face
            .get(IngameFaceField::SkinColor)
            .unwrap(),
        4,
        "the settings.toml's skin colour"
    );
    assert_eq!(
        player.name,
        file.player(71405).unwrap().name,
        "no marker, his name as it was"
    );
    let player06 = after.player(71406).unwrap();
    assert_eq!(
        player06
            .appearance
            .ingame_face
            .get(IngameFaceField::IrisColor)
            .unwrap(),
        7,
        "the ingame_face.toml's iris"
    );
    assert_eq!(
        player06
            .appearance
            .ingame_face
            .get(IngameFaceField::HairLength)
            .unwrap(),
        5,
        "the ingame_face.toml's hair length"
    );
    assert_eq!(
        fs::read(sandbox.root.join("save").join("EDIT00000000.bak")).unwrap(),
        before_bytes,
        "the previous file is the .bak"
    );
    // The committed deployment: the new CPK in `download/`, the old one not kept aside.
    assert_ne!(
        fs::read(sandbox.root.join("PES/download/4cc_99_test.cpk")).unwrap(),
        b"the old CPK",
        "the run's CPK installed"
    );
    assert_eq!(
        leftover_files(&sandbox, "PES/download"),
        Vec::<String>::new(),
        "no .old left"
    );
}

// The savefile half of the write_names run (the patch half is `patch.rs`'s).
// TC-SAV-02
#[test]
fn a_write_names_export_s_names_reach_the_savefile() {
    let sandbox = Sandbox::new("savefile_write_names");
    install_pes(&sandbox);
    install_save(&sandbox, PesVersion::Pes21);
    write_names_export(
        &sandbox,
        "exports/co Full Auto",
        "name = true\nshirt_name = \"SNUFFY\"\n",
        "name = \"Shared\"\n",
    );
    sandbox.complete("exports/co Full Auto");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    let save = EditFile::load(&sandbox.root.join("save").join("EDIT00000000")).unwrap();
    let snuffy = save.player(71405).unwrap();
    assert_eq!(snuffy.name, "Snuffy", "name = true's");
    assert_eq!(snuffy.shirt_name, "SNUFFY");
    for id in [71406, 71408] {
        assert_eq!(save.player(id).unwrap().name, "Shared", "{id}");
    }
}

// The savefile half (the patch half is `patch.rs`'s): the step ran (`savefile_written`),
// but the name the field refused was never applied.
// TC-SAV-03, ST-CLI-03
#[test]
fn a_name_the_field_refuses_keeps_the_save_s_name() {
    let sandbox = Sandbox::new("savefile_name_invalid");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let before = EditFile::load(&save).unwrap();
    let export = "exports/co Full Auto";
    sandbox.write(&format!("{export}/write_names"), b"");
    // Longer than the PES 21 name field (61 bytes).
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        format!("name = \"{}\"\n", "a".repeat(70)).as_bytes(),
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    // The step ran and applied what it could (his motions): the name alone was refused.
    let written = format!(
        "Info savefile_written [Keep] (path={}, teams=714)",
        save.display()
    );
    assert!(lines.contains(&written), "{lines:#?}");
    // The run strip names the step while it runs.
    assert_eq!(
        stages(&run),
        [
            "stage Processing",
            "stage Packing the CPKs",
            "stage Updating the save"
        ]
    );
    let events = strip_events(&run);
    let at = |wanted: &str| events.iter().position(|event| event == wanted).unwrap();
    assert!(
        at("stage Updating the save") < at("message savefile_written"),
        "{events:#?}"
    );
    let after = EditFile::load(&save).unwrap();
    assert_eq!(
        after.player(71405).unwrap().name,
        before.player(71405).unwrap().name,
        "the savefile keeps his name"
    );
}

// TC-SAV-04
#[test]
fn a_savefile_path_naming_a_missing_file_is_a_warning_and_the_patch_is_written() {
    let sandbox = Sandbox::new("savefile_missing");
    install_pes(&sandbox);
    motion_export(&sandbox, "co Full Motions");
    let missing = sandbox.root.join("save/MISSING");
    let settings = format!(
        "{}[compiler]\nsavefile_path = '{}'\n",
        pes21_settings(&sandbox),
        missing.display()
    );

    let run = sandbox.run(&settings, &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    for expected in [
        format!(
            "Info patch_written [Keep] (path={}, teams=714)",
            sandbox.display("output/aesthetics_patch.toml")
        ),
        format!(
            "Warning savefile_missing [Keep] (patch={}, path={}, command={} save-editor apply-patch)",
            sandbox.display("output/aesthetics_patch.toml"),
            missing.display(),
            studio_core::EXE_NAME
        ),
    ] {
        assert!(lines.contains(&expected), "{expected}: {lines:#?}");
    }
}

// The second half of the scenario: a team the save lacks is an error, the rest is applied.
// TC-SAV-05
#[test]
fn a_team_the_save_lacks_is_an_error_and_the_rest_is_written() {
    let sandbox = Sandbox::new("savefile_team_missing");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    // The save holds 792 and not 714: team 714's entry renumbered to an id the save lacks.
    let mut file = EditFile::load(&save).unwrap();
    let free = (1..)
        .find(|id| file.team(*id).is_none())
        .expect("an id no team holds");
    file.team_mut(714).unwrap().id = free;
    let before_bytes = file.to_bytes(&TEST_SALT).unwrap();
    fs::write(&save, &before_bytes).unwrap();
    for export in ["co Full Co", "egg Full Egg"] {
        motion_export(&sandbox, export);
    }

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
    let missing = "Error savefile_team_missing [Keep] (team=714)".to_owned();
    assert!(lines.contains(&missing), "{lines:#?}");
    // The save is the pre-run one with the patch applied through the lib: 792's entries
    // applied, 714's skipped, nothing else changed.
    let mut expected = EditFile::from_bytes(&before_bytes).unwrap();
    read_patch(&sandbox).apply(&mut expected).unwrap();
    assert_ne!(
        expected.to_bytes(&TEST_SALT).unwrap(),
        before_bytes,
        "792's entries applied"
    );
    let after = EditFile::load(&save).unwrap();
    assert_eq!(
        after.to_bytes(&TEST_SALT).unwrap(),
        expected.to_bytes(&TEST_SALT).unwrap()
    );
}

/// The files of `relative` (a folder of the sandbox) whose name ends in `.old` or
/// `.partial`: what a run's deployment transaction would leave behind.
fn leftover_files(sandbox: &Sandbox, relative: &str) -> Vec<String> {
    fs::read_dir(sandbox.root.join(relative))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".old") || name.ends_with(".partial"))
        .collect()
}

// The first half of the scenario: a wrong-version save stops the run before any export is read.
// TC-SAV-05
#[test]
fn a_save_of_another_version_is_savefile_invalid_and_left_alone() {
    let sandbox = Sandbox::new("savefile_invalid_version");
    install_pes(&sandbox);
    // At the game's own path, the only one where a running game holds the write back.
    let save = install_game_save(&sandbox, PesVersion::Pes21);
    write_fixture_save(&save, PesVersion::Pes19);
    let settings = format!(
        "{}[compiler]\nsavefile_path = '{}'\n",
        pes21_settings(&sandbox),
        save.display()
    );
    let before = fs::read(&save).unwrap();
    sandbox.write("PES/download/4cc_99_test.cpk", b"the old CPK");
    motion_export(&sandbox, "co Full Motions");
    let expected = format!(
        "Fatal savefile_invalid [AbortRun] (path={}, version=PES 2019)",
        save.display()
    );

    // The game running changes nothing here: it only holds back the write.
    let no_game: fn() -> Vec<RunningPes> = Vec::new;
    for running in [no_game, pes21_running] {
        let run = sandbox.run_with_running(&settings, &["compile"], running);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 3, "{lines:#?}");
        assert!(lines.contains(&expected), "{lines:#?}");
        assert!(
            !lines.iter().any(|line| line.contains("export_identified")),
            "no export read: {lines:#?}"
        );
    }
    assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
    assert_eq!(
        fs::read(sandbox.root.join("PES/download/4cc_99_test.cpk")).unwrap(),
        b"the old CPK",
        "nothing installed"
    );
    assert!(
        !sandbox.root.join("output/4cc_99_test.cpk").exists(),
        "nothing compiled"
    );
}

// TC-SAV-08
#[test]
fn a_savefile_that_cannot_be_replaced_rolls_the_deployment_back() {
    let sandbox = Sandbox::new("savefile_write_failed");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let before = fs::read(&save).unwrap();
    // `EditFile::save` copies the previous file to `<save>.bak` first: a folder of that
    // name makes the save impossible to replace.
    fs::create_dir_all(sandbox.root.join("save/EDIT00000000.bak")).unwrap();
    sandbox.write("PES/download/4cc_99_test.cpk", b"the old CPK");
    motion_export(&sandbox, "co Full Motions");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 3, "{lines:#?}");
    let prefix = format!(
        "Fatal savefile_write_failed [AbortRun] (path={}, error=",
        save.display()
    );
    let suffix = format!(", output={})", sandbox.display("output"));
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with(&prefix) && line.ends_with(&suffix)),
        "{lines:#?}"
    );
    assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
    assert_eq!(
        fs::read(sandbox.root.join("PES/download/4cc_99_test.cpk")).unwrap(),
        b"the old CPK",
        "the deployment rolled back"
    );
    assert_eq!(
        leftover_files(&sandbox, "PES/download"),
        Vec::<String>::new(),
        "no .old or .partial left"
    );
    assert!(sandbox.root.join("output/4cc_99_test.cpk").is_file());
    assert!(sandbox.root.join("output/aesthetics_patch.toml").is_file());
}

// TC-SAV-09
#[test]
fn a_patch_that_cannot_be_written_rolls_the_deployment_back() {
    let sandbox = Sandbox::new("patch_write_rolled_back");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let before = fs::read(&save).unwrap();
    // The patch's own path taken by a folder: the write cannot happen.
    fs::create_dir_all(sandbox.root.join("output/aesthetics_patch.toml")).unwrap();
    sandbox.write("PES/download/4cc_99_test.cpk", b"the old CPK");
    motion_export(&sandbox, "co Full Motions");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 3, "{lines:#?}");
    let prefix = format!(
        "Fatal patch_write_failed [AbortRun] (path={}, error=",
        sandbox.display("output/aesthetics_patch.toml")
    );
    assert!(
        lines.iter().any(|line| line.starts_with(&prefix)),
        "{lines:#?}"
    );
    assert_eq!(
        fs::read(sandbox.root.join("PES/download/4cc_99_test.cpk")).unwrap(),
        b"the old CPK",
        "the deployment rolled back"
    );
    assert_eq!(
        leftover_files(&sandbox, "PES/download"),
        Vec::<String>::new(),
        "no .old left"
    );
    assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
    assert_eq!(
        run.complete().files_written,
        0,
        "the rolled-back deployment put nothing in place"
    );
}

#[cfg(windows)]
// TC-SAV-11
#[test]
fn a_degraded_run_leaves_the_savefile_alone() {
    // Windows only: Linux renames over a file another process holds open (TC-DEP-02's setup).
    use std::os::windows::fs::OpenOptionsExt;
    /// `FILE_SHARE_READ` alone, as PES holds its CPKs: read, not deleted or replaced.
    const FILE_SHARE_READ: u32 = 1;

    let sandbox = Sandbox::new("savefile_degraded");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    let before = fs::read(&save).unwrap();
    sandbox.write("PES/download/4cc_99_test.cpk", b"the old CPK");
    motion_export(&sandbox, "co Full Motions");
    let held_open = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ)
        .open(sandbox.root.join("PES/download/4cc_99_test.cpk"))
        .unwrap();

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    drop(held_open);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
    // A leading space: the code field's position, which a sandbox path never matches.
    assert!(
        lines.iter().all(|line| !line.contains(" savefile_")),
        "{lines:#?}"
    );
    assert!(sandbox.root.join("output/4cc_99_test.cpk").is_file());
    assert!(sandbox.root.join("output/aesthetics_patch.toml").is_file());
    assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
}

// The savefile half (the patch half is `patch.rs`'s): a deployed PES 17 compile applies
// the patch it just wrote — his look, motions and the linked folder's boots ID, the
// record made his — and the `write_names` name with it.
// TC-SAV-19
#[test]
fn a_pre_fox_compile_writes_the_patch_and_applies_it_to_the_savefile() {
    let sandbox = Sandbox::new("savefile_prefox");
    install_pes(&sandbox);
    sandbox.write("PES/PES2017.exe", b"the game");
    let save = install_save(&sandbox, PesVersion::Pes17);
    let (export, toml) = pes17_crocs_export(&sandbox);
    // The premise: the save's team 714 holds 71405, whose boots are not the export's.
    let before = EditFile::load(&save).unwrap();
    assert!(before.team(714).is_some(), "the fixture holds team 714");
    let player05 = before.player(71405).expect("the fixture holds 71405");
    assert_ne!(player05.appearance.boots_id, 625);

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let written = format!(
        "Info savefile_written [Keep] (path={}, teams=714)",
        save.display()
    );
    assert!(lines.contains(&written), "{lines:#?}");
    // The save is the pre-run one with the run's own patch applied through the lib.
    let mut expected = EditFile::from_bytes(&before.to_bytes(&TEST_SALT).unwrap()).unwrap();
    read_patch(&sandbox).apply(&mut expected).unwrap();
    let after = EditFile::load(&save).unwrap();
    assert_eq!(
        after.to_bytes(&TEST_SALT).unwrap(),
        expected.to_bytes(&TEST_SALT).unwrap()
    );
    let player = after.player(71405).unwrap();
    assert_eq!(player.appearance.boots_id, 625, "the linked folder's ID");
    // A motion is stored one below its settings.toml value (1 to 5 stored 0 to 4).
    assert_eq!(
        player.motion.hunching_dribbling, 1,
        "the settings.toml's 2, stored"
    );
    // The record is made his: appearance id and base copy his own id,
    // the base-copy flag clear.
    assert_eq!(player.appearance_id, Some(71405));
    assert_eq!(player.appearance.base_copy_id, 71405);
    assert_eq!(player.edit_flags.base_copy, Some(false));
    assert_eq!(
        player.name, player05.name,
        "no marker, the save's name kept"
    );

    // The `write_names` half: the marker and `name = "Snuffy"` put his name in the
    // entry and the save alike.
    sandbox.write(&format!("{export}/write_names"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        format!("name = \"Snuffy\"\n{toml}").as_bytes(),
    );

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile"]);

    assert_eq!(run.exit_code(), 0, "{:#?}", run.messages());
    assert_eq!(
        read_patch(&sandbox).teams[0].players[&5].name.as_deref(),
        Some("Snuffy")
    );
    assert_eq!(
        EditFile::load(&save).unwrap().player(71405).unwrap().name,
        "Snuffy"
    );
}

// TC-SAV-20
#[test]
fn a_copy_link_is_written_as_the_player_s_base_copy_and_cleared_once_it_is_gone() {
    for (number, flag) in [(18, Some(true)), (21, None)] {
        let version = PesVersion::from_number(number.into()).unwrap();
        let sandbox = Sandbox::new(&format!("savefile_base_copy_{number}"));
        install_pes(&sandbox);
        sandbox.write(&format!("PES/PES20{number}.exe"), b"the game");
        let save = install_save(&sandbox, version);
        // The scenario's record: a copy of 7511, which PES 18 marks with a flag as well.
        let mut file = EditFile::load(&save).unwrap();
        let player = file.player_mut(71405).unwrap();
        player.appearance.base_copy_id = 7511;
        assert_eq!(player.edit_flags.base_copy.is_some(), flag.is_some());
        player.edit_flags.base_copy = flag;
        fs::write(&save, file.to_bytes(&TEST_SALT).unwrap()).unwrap();
        let base_copy = || {
            let file = EditFile::load(&save).unwrap();
            let player = file.player(71405).unwrap();
            (player.appearance.base_copy_id, player.edit_flags.base_copy)
        };
        let boots_and_skin = || {
            let appearance = EditFile::load(&save)
                .unwrap()
                .player(71405)
                .unwrap()
                .appearance
                .clone();
            let skin = appearance.ingame_face.get(IngameFaceField::SkinColor);
            (appearance.boots_id, skin.unwrap())
        };
        assert_eq!(base_copy(), (7511, flag), "the premise, PES {number}");
        let (boots, skin) = boots_and_skin();
        assert!(boots != 12 && skin != 4, "the premise, PES {number}");
        let export = "exports/co Midcup Copy";
        let folder = format!("{export}/Players/05 - A");
        sandbox.write(
            &format!("{folder}/settings.toml"),
            b"boots_id = 12\n[appearance]\nskin_color = \"olive\"\n",
        );
        sandbox.write(&format!("{folder}/101334.copy"), b"");
        sandbox.complete_for(export, version, &[]);

        let run = sandbox.run(&pes_settings(&sandbox, number), &["compile"]);

        assert_eq!(run.exit_code(), 0, "PES {number}: {:#?}", run.messages());
        let entry = &read_patch(&sandbox).teams[0].players[&5];
        assert_eq!(entry.base_copy_id, Some(101334), "PES {number}");
        assert_eq!(entry.boots_id, Some(12), "PES {number}");
        assert_eq!(base_copy(), (101334, flag), "PES {number}");
        assert_eq!(boots_and_skin(), (12, 4), "his settings.toml, PES {number}");

        // Without the link the player is no copy: his own id, the flag cleared.
        fs::remove_file(sandbox.root.join(format!("{folder}/101334.copy"))).unwrap();

        let run = sandbox.run(&pes_settings(&sandbox, number), &["compile"]);

        assert_eq!(run.exit_code(), 0, "PES {number}: {:#?}", run.messages());
        assert_eq!(
            base_copy(),
            (71405, flag.map(|_| false)),
            "PES {number}, the link gone"
        );
    }
}

// TC-SAV-17's no-game case: nothing running, the sideloaded run writes the save.
// TC-SAV-17
#[test]
fn a_sideload_run_writes_the_savefile_and_a_patch_naming_no_cpk() {
    let sandbox = Sandbox::new("savefile_sideload");
    sandbox.write("PES/PES2021.exe", b"the game");
    install_save(&sandbox, PesVersion::Pes21);
    motion_export(&sandbox, "co Full Motions");

    let run = sandbox.run(
        &pes21_settings(&sandbox),
        &["compile", "--mode", "sideload"],
    );

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let written = format!(
        "Info savefile_written [Keep] (path={}, teams=714)",
        sandbox.display("save/EDIT00000000")
    );
    assert!(lines.contains(&written), "{lines:#?}");
    assert_eq!(read_patch(&sandbox).cpks, Vec::<String>::new());
}

// The scenario's running-game cases, three runs in sequence on one sandbox: skipped while
// the target's PES runs, written with the flag, written when only another version runs.
// TC-SAV-17
#[test]
fn a_sideload_run_with_its_game_running_writes_the_savefile_only_given_edit_mode_closed() {
    fn pes19_running() -> Vec<RunningPes> {
        vec![RunningPes {
            version: PesVersion::Pes19,
            exe: None,
        }]
    }

    let sandbox = Sandbox::new("savefile_sideload_running");
    sandbox.write("PES/PES2021.exe", b"the game");
    // The configured savefile is the game's own save: the path the check asks about.
    let save = install_game_save(&sandbox, PesVersion::Pes21);
    let settings = format!(
        "{}[compiler]\nsavefile_path = '{}'\n",
        pes21_settings(&sandbox),
        save.display()
    );
    let before = fs::read(&save).unwrap();
    motion_export(&sandbox, "co Full Motions");
    let sideload = ["compile", "--mode", "sideload"];
    let written = format!(
        "Info savefile_written [Keep] (path={}, teams=714)",
        save.display()
    );

    // Its own game running, no flag: the save is skipped, the patch written naming no CPK.
    let run = sandbox.run_with_running(&settings, &sideload, pes21_running);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let skipped = format!(
        "Warning savefile_skipped_pes_running [Keep] (path={}, version=PES 2021, flag=--edit-mode-closed)",
        save.display()
    );
    assert!(lines.contains(&skipped), "{lines:#?}");
    assert!(
        lines.iter().all(|line| !line.contains("savefile_written")),
        "{lines:#?}"
    );
    assert_eq!(read_patch(&sandbox).cpks, Vec::<String>::new());
    assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");

    // The flag is the member's word that Edit mode is closed: the save is written.
    let mut flagged = sideload.to_vec();
    flagged.push("--edit-mode-closed");
    let run = sandbox.run_with_running(&settings, &flagged, pes21_running);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(lines.contains(&written), "{lines:#?}");
    assert_ne!(fs::read(&save).unwrap(), before, "the save is written");

    // Another version's game never writes this save back: written without the flag.
    let run = sandbox.run_with_running(&settings, &sideload, pes19_running);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(lines.contains(&written), "{lines:#?}");
}

// A configured savefile at any other path is no file the game writes back:
// with the target's PES running and no flag it is written.
// TC-SAV-17
#[test]
fn a_sideload_run_writes_a_savefile_at_a_plain_path_while_its_game_runs() {
    let sandbox = Sandbox::new("savefile_sideload_running_plain");
    sandbox.write("PES/PES2021.exe", b"the game");
    let save = install_save(&sandbox, PesVersion::Pes21);
    let before = fs::read(&save).unwrap();
    motion_export(&sandbox, "co Full Motions");
    let sideload = ["compile", "--mode", "sideload"];

    let run = sandbox.run_with_running(&pes21_settings(&sandbox), &sideload, pes21_running);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().any(|line| line.contains("savefile_written")),
        "{lines:#?}"
    );
    assert!(
        lines
            .iter()
            .all(|line| !line.contains("savefile_skipped_pes_running")),
        "{lines:#?}"
    );
    assert_ne!(fs::read(&save).unwrap(), before, "the save is written");
}

// The other modes the game loads nothing of (`spec/team_compiler/pipeline.md` "6.
// Post-processing"): --no-deploy and test mode.
// TC-SAV-16
#[test]
fn a_no_deploy_and_a_test_mode_run_leave_the_savefile_alone() {
    let sandbox = Sandbox::new("savefile_not_installed");
    install_pes(&sandbox);
    // A save the step would refuse: the check before the compile does not run either.
    let save = install_save(&sandbox, PesVersion::Pes19);
    let before = fs::read(&save).unwrap();
    motion_export(&sandbox, "co Full Motions");

    for args in [
        vec!["compile", "--no-deploy"],
        vec!["compile", "--mode", "test"],
    ] {
        let run = sandbox.run(&pes21_settings(&sandbox), &args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().all(|line| !line.contains(" savefile_")),
            "{args:?}: {lines:#?}"
        );
        assert_eq!(fs::read(&save).unwrap(), before, "{args:?}");
    }
}

// A killed run's stale `.old` is replaced when the old CPK moves aside, and the commit
// removes it: nothing is left.
// TC-DEP-01
#[test]
fn a_stale_old_cpk_from_a_killed_run_leaves_none_after_a_deployed_run() {
    let sandbox = Sandbox::new("savefile_stale_old");
    install_pes(&sandbox);
    install_save(&sandbox, PesVersion::Pes21);
    sandbox.write("PES/download/4cc_99_test.cpk", b"the old CPK");
    sandbox.write("PES/download/4cc_99_test.cpk.old", b"a killed run's");
    motion_export(&sandbox, "co Full Motions");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        sandbox.root.join("PES/download/4cc_99_test.cpk").is_file(),
        "deployed"
    );
    assert_eq!(
        leftover_files(&sandbox, "PES/download"),
        Vec::<String>::new(),
        "no .old left"
    );
}

// The game's DPFL lists a CPK that is not in `download/` (`dpfilelist_cpk_missing`): the
// deployment commits, but the game rejects the whole folder and runs vanilla, so the
// savefile step does not run, silently, the warning having said why.
// TC-DEP-14
#[test]
fn a_deployed_run_the_game_runs_vanilla_leaves_the_savefile_alone() {
    let sandbox = Sandbox::new("savefile_vanilla");
    install_pes(&sandbox);
    // A save the step would refuse: the check before the compile does not run either.
    let save = install_save(&sandbox, PesVersion::Pes19);
    let before = fs::read(&save).unwrap();
    fs::remove_file(sandbox.root.join("PES/download/4cc_62_midcup.cpk")).unwrap();
    motion_export(&sandbox, "co Full Motions");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let expected = format!(
        "Warning dpfilelist_cpk_missing [Keep] (path={}, files=4cc_62_midcup.cpk, command={} compiler upgrade-dpfl)",
        sandbox.display("PES/download"),
        studio_core::EXE_NAME
    );
    assert!(lines.contains(&expected), "{lines:#?}");
    // A leading space: the code field's position, which a sandbox path never matches.
    assert!(
        lines.iter().all(|line| !line.contains(" savefile_")),
        "{lines:#?}"
    );
    assert!(
        sandbox.root.join("PES/download/4cc_99_test.cpk").is_file(),
        "deployed"
    );
    assert_eq!(fs::read(&save).unwrap(), before, "byte-identical");
}

/// Compiles `motion_export`'s export for PES 21 in sideload mode over the save at `save`, which
/// the run cannot update, and returns the run's lines: no deployment to roll back, so the
/// failure is an Error, the save is as it was and the new `livecpk/` tree stays in place.
fn sideload_failing_the_save_alone(sandbox: &Sandbox, save: &Path) -> Vec<String> {
    sandbox.write("PES/PES2021.exe", b"the game");
    let before = fs::read(save).unwrap();
    motion_export(sandbox, "co Full Motions");

    let run = sandbox.run(&pes21_settings(sandbox), &["compile", "--mode", "sideload"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
    assert_eq!(fs::read(save).unwrap(), before, "byte-identical");
    let livecpk = sandbox.root.join("PES/livecpk");
    assert!(livecpk.is_dir(), "the sideload tree in place");
    assert!(
        fs::read_dir(&livecpk).unwrap().next().is_some(),
        "not empty"
    );
    lines
}

// The scenario's sideload form.
// TC-SAV-05
#[test]
fn a_sideload_run_with_a_save_of_another_version_is_an_error_only() {
    let sandbox = Sandbox::new("savefile_sideload_invalid");
    let save = install_save(&sandbox, PesVersion::Pes19);

    let lines = sideload_failing_the_save_alone(&sandbox, &save);

    let expected = format!(
        "Error savefile_invalid [Keep] (path={}, version=PES 2019)",
        save.display()
    );
    assert!(lines.contains(&expected), "{lines:#?}");
}

// The scenario's save, in a sideload run.
// TC-SAV-08
#[test]
fn a_sideload_run_whose_savefile_cannot_be_replaced_is_an_error_only() {
    let sandbox = Sandbox::new("savefile_sideload_write_failed");
    let save = install_save(&sandbox, PesVersion::Pes21);
    fs::create_dir_all(sandbox.root.join("save/EDIT00000000.bak")).unwrap();

    let lines = sideload_failing_the_save_alone(&sandbox, &save);

    let prefix = format!(
        "Error savefile_write_failed [Keep] (path={}, error=",
        save.display()
    );
    assert!(
        lines.iter().any(|line| line.starts_with(&prefix)),
        "{lines:#?}"
    );
}

/// Gives each player folder of `players` (slot, folder, whether his look is to be written) a
/// `settings.toml` setting one motion, completes `export` and compiles it for PES 21 with an
/// Error. Asserts that the patch and the save hold the looks to be written and that every
/// other player is in the save as he was. Returns the run's lines and the patch's team.
fn compile_looks(
    sandbox: &Sandbox,
    export: &str,
    players: &[(u8, &str, bool)],
) -> (Vec<String>, PatchTeam) {
    install_pes(sandbox);
    let save = install_save(sandbox, PesVersion::Pes21);
    let before = EditFile::load(&save).unwrap();
    for (slot, folder, _) in players {
        sandbox.write(
            &format!("{export}/Players/{folder}/settings.toml"),
            b"[appearance.motion]\nhunching_dribbling = 2\n",
        );
        let stored = &before.player(71400 + u32::from(*slot)).unwrap().motion;
        assert_ne!(
            stored.hunching_dribbling, 1,
            "{slot}: the premise, the save holds another value"
        );
    }
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(sandbox), &["compile"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
    let team = read_patch(sandbox).teams.remove(0);
    let patched: Vec<u8> = team.players.keys().copied().collect();
    let written: Vec<u8> = players
        .iter()
        .filter(|(_, _, written)| *written)
        .map(|(slot, ..)| *slot)
        .collect();
    assert_eq!(patched, written);
    let after = EditFile::load(&save).unwrap();
    for (slot, _, written) in players {
        let id = 71400 + u32::from(*slot);
        if *written {
            let stored = after.player(id).unwrap().motion.hunching_dribbling;
            assert_eq!(stored, 1, "{id}: the settings.toml's 2, stored");
        } else {
            assert_eq!(after.player(id), before.player(id), "{id}: as he was");
        }
    }
    (lines, team)
}

// Slot 05 has a face model. Nothing of slot 06's body is written, because his textures conflict.
// Slot 07 has his settings alone.
// TC-TEX-18
#[test]
fn a_player_of_whom_nothing_was_written_keeps_his_look_in_the_save() {
    let sandbox = Sandbox::new("savefile_player_not_written");
    let export = "exports/co Full Bodies";
    sandbox.write(
        &format!("{export}/Players/05 - A/face_high.fmdl"),
        &clean_model(),
    );
    write_split_hands_conflict(&sandbox, export, "06 - B");

    let players = [
        (5, "05 - A", true),
        (6, "06 - B", false),
        (7, "07 - C", true),
    ];
    let (lines, _) = compile_looks(&sandbox, export, &players);

    assert!(
        lines.iter().any(|line| line.contains(
            "Error shared_texture_conflict [DropFolder] at Players/06 - B (texture=skin"
        )),
        "the premise, slot 06's textures failed: {lines:#?}"
    );
}

// Three folders alike but for their FPC marker: the boots models cannot be merged, and the
// blank face is written.
// TC-BIN-50
#[test]
fn a_player_with_fpc_on_whose_body_fails_keeps_his_look_in_the_save() {
    let sandbox = Sandbox::new("savefile_fpc_body_failed");
    let export = "exports/co Full Bodies";
    let players = [
        (5, "05 - A", true),
        (6, "06 - B", false),
        (7, "07 - C", true),
    ];
    for (_, folder, _) in players {
        let folder = format!("{export}/Players/{folder}");
        conflicting_boots(&sandbox, &folder);
        sandbox.write(
            &format!("{folder}/shirt.dds"),
            &tracer_player_file("shirt.dds"),
        );
    }
    sandbox.write(&format!("{export}/Players/06 - B/fpc_on"), b"");
    sandbox.write(&format!("{export}/Players/07 - C/fpc_off"), b"");

    let (lines, team) = compile_looks(&sandbox, export, &players);

    for (_, folder, _) in players {
        let failed = format!("Error skl_merge_conflict [DropPart] at Players/{folder}");
        assert!(
            lines.iter().any(|line| line.contains(&failed)),
            "the premise, {failed}: {lines:#?}"
        );
    }
    let boots: Vec<Option<u16>> = team
        .players
        .values()
        .map(|player| player.boots_id)
        .collect();
    assert_eq!(boots, [None, None], "the save keeps their boots");
}

// Two folders alike but for the marker: the face's two models cannot be merged, and the boots
// are written.
// TC-BIN-50
#[test]
fn a_player_with_fpc_on_whose_face_fails_keeps_his_look_in_the_save() {
    let sandbox = Sandbox::new("savefile_fpc_face_failed");
    let export = "exports/co Full Bodies";
    let players = [(5, "05 - A", false), (6, "06 - B", true)];
    for (_, folder, _) in players {
        let folder = format!("{export}/Players/{folder}");
        conflicting_parts(&sandbox, &folder, ["body", "torso"]);
        for name in ["boots.fmdl", "shirt.dds"] {
            sandbox.write(&format!("{folder}/{name}"), &tracer_player_file(name));
        }
    }
    sandbox.write(&format!("{export}/Players/05 - A/fpc_on"), b"");

    let (lines, team) = compile_looks(&sandbox, export, &players);

    for (_, folder, _) in players {
        let failed = format!(
            "Error skl_merge_conflict [DropPart] at Players/{folder} (skeleton=differs, \
             parts=body.fmdl, torso.fmdl, part=face)"
        );
        assert!(
            lines.iter().any(|line| line.contains(&failed)),
            "the premise, {failed}: {lines:#?}"
        );
    }
    let entries = cpk_entries(&sandbox.root.join("PES/download/4cc_99_test.cpk"));
    for id in [625, 626] {
        let boots = format!("Asset/model/character/boots/k0{id}/#Win/boots.fpk");
        assert!(entries.contains_key(&boots), "the premise, {boots}");
    }
    assert_eq!(team.players[&6].boots_id, Some(626));
}

// The whole GIVEN beside a written CPK (`bins.rs`'s three tests of the scenario stop
// before anything commits): the refusals are reported by `check` and the deployed
// `compile` alike, the CPK holds 05's boots, the patch's only entry is his
// task-given boots ID alone, and the savefile keeps every look but his boots.
// TC-SAV-21
#[test]
fn a_refused_settings_file_holds_back_the_look_and_keeps_the_task_s_boots_id() {
    let sandbox = Sandbox::new("savefile_refused_look");
    install_pes(&sandbox);
    let save = install_save(&sandbox, PesVersion::Pes21);
    // The scenario's records: 71405 to 71408 each holding an appearance block no
    // template default matches, and boots 7.
    let mut file = EditFile::load(&save).unwrap();
    for (offset, id) in (0u8..).zip([71405u32, 71406, 71407, 71408]) {
        let player = file.player_mut(id).unwrap();
        player.appearance.boots_id = 7;
        player.appearance.chest = 10 + offset;
        player.appearance.waist = 5 + offset;
        player.appearance.untucked = true;
        player.motion.hunching_dribbling = 1 + offset;
    }
    fs::write(&save, file.to_bytes(&TEST_SALT).unwrap()).unwrap();
    let before = EditFile::load(&save).unwrap();
    for (offset, id) in (0u8..).zip([71405u32, 71406, 71407, 71408]) {
        let player = before.player(id).unwrap();
        assert_eq!(player.appearance.boots_id, 7, "{id}: the premise");
        assert_eq!(player.appearance.chest, 10 + offset, "{id}");
        assert_eq!(player.appearance.waist, 5 + offset, "{id}");
        assert!(player.appearance.untucked, "{id}");
        assert_eq!(player.motion.hunching_dribbling, 1 + offset, "{id}");
    }
    let export = "exports/co Full Refused";
    // Slot 05: his boots compile; his settings.toml holds a key of the wrong type.
    let player05 = format!("{export}/Players/05 - A");
    sandbox.write(
        &format!("{player05}/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    sandbox.write(&format!("{player05}/settings.toml"), b"name = 5\n");
    // Slot 06: an ingame_face.toml that does not parse beside a valid settings.toml.
    let player06 = format!("{export}/Players/06 - B");
    sandbox.write(
        &format!("{player06}/settings.toml"),
        b"[appearance]\nskin_color = \"olive\"\n",
    );
    let face06 = "this is not toml";
    sandbox.write(&format!("{player06}/ingame_face.toml"), face06.as_bytes());
    // Slot 07: `[appearance.hair]` is an unknown key in settings.toml (hair lives in
    // ingame_face.toml now), beside a valid ingame_face.toml.
    let player07 = format!("{export}/Players/07 - C");
    sandbox.write(
        &format!("{player07}/settings.toml"),
        b"[appearance]\nskin_color = \"olive\"\n[appearance.hair]\nlength = 5\n",
    );
    sandbox.write(
        &format!("{player07}/ingame_face.toml"),
        b"iris_color = \"blue\"\n",
    );
    // Slot 08: an ingame_face.toml holding an unknown key.
    let player08 = format!("{export}/Players/08 - D");
    let face08 = "nonsense = 1\n";
    sandbox.write(&format!("{player08}/ingame_face.toml"), face08.as_bytes());

    // `check` and the deployed `compile` report the refused files alike, each file's
    // error on its own line.
    for args in [&["check"][..], &["compile"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 1, "{args:?}: {lines:#?}");
        for expected in [
            "co Full Refused: Error settings_toml_invalid [DropFile] at Players/05 - A/settings.toml (file=settings.toml, error=name: expected true or a string)".to_owned(),
            "co Full Refused: Error settings_toml_invalid [DropFile] at Players/07 - C/settings.toml (file=settings.toml, error=appearance.hair: unknown key)".to_owned(),
            format!(
                "co Full Refused: Error ingame_face_toml_invalid [Keep] at Players/06 - B/ingame_face.toml (file=ingame_face.toml, error={})",
                IngameFaceSettings::parse(face06).unwrap_err()
            ),
            format!(
                "co Full Refused: Error ingame_face_toml_invalid [Keep] at Players/08 - D/ingame_face.toml (file=ingame_face.toml, error={})",
                IngameFaceSettings::parse(face08).unwrap_err()
            ),
        ] {
            assert!(lines.contains(&expected), "{args:?} {expected}: {lines:#?}");
        }
    }

    // The CPK, deployed into `download/`: 05's boots committed it.
    let cpk = sandbox.root.join("PES/download/4cc_99_test.cpk");
    assert!(cpk.is_file(), "the CPK is written");
    assert!(
        cpk_entries(&cpk).contains_key("Asset/model/character/boots/k0625/#Win/boots.fpk"),
        "05's boots committed"
    );

    // The patch: 05's entry holds the task-given boots ID alone, no `[appearance]`;
    // a player whose whole look is refused and who has nothing else gets none.
    assert!(
        sandbox.root.join("output/aesthetics_patch.toml").is_file(),
        "the patch is written"
    );
    let patch = read_patch(&sandbox);
    let entry = patch
        .teams
        .iter()
        .find(|team| team.id == 714)
        .and_then(|team| team.players.get(&5))
        .expect("05's entry");
    assert_eq!(entry.boots_id, Some(625), "the task's ID still lands");
    assert_eq!(
        entry.appearance, None,
        "the refused file holds his look back"
    );
    assert_eq!(entry.gloves_id, None);
    assert_eq!(entry.name, None);
    assert_eq!(entry.shirt_name, None);
    assert_eq!(entry.base_copy_id, None);
    for slot in [6u8, 7, 8] {
        assert!(
            patch
                .teams
                .iter()
                .all(|team| !team.players.contains_key(&slot)),
            "no entry for {slot}"
        );
    }

    // The savefile: 71405's boots alone changed; the other three records are as
    // they were.
    let after = EditFile::load(&save).unwrap();
    let mut expected = before.player(71405).unwrap().clone();
    expected.appearance.boots_id = 625;
    assert_eq!(after.player(71405).unwrap(), &expected, "his boots alone");
    for id in [71406u32, 71407, 71408] {
        assert_eq!(after.player(id), before.player(id), "{id}: as he was");
    }
}
