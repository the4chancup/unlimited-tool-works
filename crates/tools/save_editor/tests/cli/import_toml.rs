//! `import-toml`: a Team TOML file applied onto the team it names, and the save written with
//! the `.bak` rule.

use std::fs;

use pes_savefile::EditFile;
use pes_savefile::interchange::team_toml::TeamToml;
use pes_savefile::model::team::{Banner, RIVAL_OFF};
use pes_version::PesVersion;

use crate::{GAME_SAVE, Sandbox, WritingCommand, own_game_runs, payload, payload_after};

/// Team `/co/`, 714 in the PES 21 fixture, whose slot 3 is player 71403.
const CO: u32 = 714;
const CO_SLOT_3: u32 = 71403;

/// A team of the PES 19 fixture that has Switch Preset Tactics off.
const SWITCH_OFF: u32 = 711;

impl Sandbox {
    /// `export-toml --team <id>` of the save at `save` into `relative`, asserting it worked.
    fn export(&self, save: &str, id: u32, relative: &str) {
        let run = self.run(&[
            "export-toml",
            &self.arg(save),
            "--team",
            &id.to_string(),
            "--out",
            &self.arg(relative),
        ]);
        assert_eq!(run.exit_code(), 0, "{:?}", run.messages());
    }

    /// `import-toml <file> --base <base> --out <out>`.
    fn import(&self, file: &str, base: &str, out: &str) -> crate::common::Run {
        self.run(&[
            "import-toml",
            &self.arg(file),
            "--base",
            &self.arg(base),
            "--out",
            &self.arg(out),
        ])
    }

    /// Imports a document of `text` from `EDIT` into `OUT`, asserting that it raises no
    /// message and that `OUT` is `EDIT` with `change` made and nothing else.
    fn assert_minimal_import(&self, text: &str, change: impl FnOnce(&mut EditFile)) {
        fs::write(self.path("minimal.toml"), text).unwrap();
        let run = self.import("minimal.toml", "EDIT", "OUT");
        assert_eq!(run.exit_code(), 0);
        assert!(run.messages().is_empty(), "{:?}", run.messages());
        let expected = payload_after(&self.path("EDIT"), change);
        assert_eq!(payload(&self.path("OUT")), expected);
    }
}

// SE-CLI-01
#[test]
fn a_write_keeps_the_file_it_replaces_as_bak_also_when_out_is_base() {
    let sandbox = Sandbox::new("import_bak");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    sandbox.export("EDIT", CO, "co.toml");
    fs::write(sandbox.path("OUT"), b"an older file").unwrap();

    let run = sandbox.import("co.toml", "EDIT", "OUT");
    assert_eq!(run.exit_code(), 0, "{:?}", run.messages());
    assert_eq!(fs::read(sandbox.path("OUT.bak")).unwrap(), b"an older file");
    let written = fs::read(sandbox.path("OUT")).unwrap();
    assert_ne!(written, b"an older file");

    let run = sandbox.import("co.toml", "OUT", "OUT");
    assert_eq!(run.exit_code(), 0, "{:?}", run.messages());
    assert_eq!(
        fs::read(sandbox.path("OUT.bak")).unwrap(),
        written,
        "the .bak holds the file the second write replaced"
    );
    assert_ne!(
        fs::read(sandbox.path("OUT")).unwrap(),
        written,
        "a write re-encrypts under a fresh salt"
    );
}

// SE-CLI-04
#[test]
fn a_base_that_is_the_backup_the_write_would_replace_is_refused() {
    let sandbox = Sandbox::new("import_from_bak");
    let read = |file| fs::read(sandbox.path(file)).unwrap();
    sandbox.fixture(PesVersion::Pes21, "cup.save.bak");
    sandbox.export("cup.save.bak", CO, "co.toml");
    fs::write(sandbox.path("cup.save"), b"the first result").unwrap();
    let backup = read("cup.save.bak");

    fs::create_dir(sandbox.path("sub")).unwrap();
    for base in ["cup.save.bak", "sub/../cup.save.bak"] {
        let run = sandbox.import("co.toml", base, "cup.save");
        run.assert_refused(2, &["cup.save.bak"]);
        assert_eq!(read("cup.save"), b"the first result");
        assert!(read("cup.save.bak") == backup, "{base}");
    }

    // Another file than the backup, under another name or in another folder.
    let copies = ["copy.bak", "sub/cup.save.bak"];
    for copy in copies {
        fs::write(sandbox.path(copy), &backup).unwrap();
    }
    fs::remove_file(sandbox.path("cup.save")).unwrap();
    let run = sandbox.import("co.toml", "cup.save.bak", "cup.save");
    assert_eq!(run.exit_code(), 0, "no save there, so no backup is made");
    assert!(read("cup.save.bak") == backup);

    for copy in copies {
        let replaced = read("cup.save");
        assert!(replaced != backup, "premise: the next backup is another");
        let run = sandbox.import("co.toml", copy, "cup.save");
        assert_eq!(run.exit_code(), 0, "{copy} is a base like any save");
        assert!(read("cup.save.bak") == replaced, "{copy}");
        assert!(read("cup.save") != replaced, "{copy}: the save is written");
        assert!(read(copy) == backup, "{copy} is only read");
    }
}

// SE-TOML-01
#[test]
fn a_team_exported_and_imported_back_leaves_the_payload_equal() {
    let sandbox = Sandbox::new("import_round_trip");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    sandbox.export("EDIT", CO, "co.toml");
    let run = sandbox.import("co.toml", "EDIT", "OUT");
    assert_eq!(run.exit_code(), 0);
    assert!(run.messages().is_empty(), "{:?}", run.messages());
    assert_eq!(
        payload(&sandbox.path("OUT")),
        payload(&sandbox.path("EDIT"))
    );
}

// SE-TOML-04
#[test]
fn a_minimal_document_writes_its_keys_and_nothing_else() {
    let sandbox = Sandbox::new("import_minimal");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    let before = EditFile::load(&sandbox.path("EDIT")).unwrap();
    let player = before.player(CO_SLOT_3).unwrap();
    assert_eq!(before.team(CO).unwrap().roster[2].player_id, CO_SLOT_3);
    assert_ne!(player.name, "PATCH");
    // The rename sets the edited-player flag, so it must start clear.
    assert!(!player.edit_flags.player);
    // `neck_length = 2` in the file is stored as 2 + 7.
    assert_ne!(player.appearance.neck_length, 9);
    sandbox.assert_minimal_import(
        &format!(
            "[team]\nid = {CO}\n\n[players.03]\nname = \"PATCH\"\n\n[players.03.appearance.physique]\nneck_length = 2\n"
        ),
        |file| {
            let player = file.player_mut(CO_SLOT_3).unwrap();
            player.name = "PATCH".to_owned();
            player.edit_flags.player = true;
            player.appearance.neck_length = 9;
        },
    );

    // A key of the tactics record, on the first version that stores it.
    sandbox.fixture(PesVersion::Pes19, "EDIT");
    let switch = |save: &str| {
        let file = EditFile::load(&sandbox.path(save)).unwrap();
        file.team(SWITCH_OFF).unwrap().tactics.switch_presets
    };
    assert_eq!(switch("EDIT"), Some(false), "premise: the switch is off");
    sandbox.assert_minimal_import(
        &format!("[team]\nid = {SWITCH_OFF}\n\n[tactics]\nswitch_preset_tactics = true\n"),
        |file| {
            file.team_mut(SWITCH_OFF).unwrap().tactics.switch_presets = Some(true);
        },
    );
    assert_eq!(switch("OUT"), Some(true));

    // The rivals, the banners and the automatic lineup, onto a team with none.
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    let team = |save: &str| {
        let file = EditFile::load(&sandbox.path(save)).unwrap();
        file.team(CO).unwrap().clone()
    };
    let before = team("EDIT");
    assert_eq!(before.rivals, [RIVAL_OFF; 3], "premise: no rival");
    assert_eq!(before.banners, <[Banner; 4]>::default(), "premise");
    assert_eq!(before.tactics.auto_lineup, Some(false), "premise");
    let flags = (before.edit_flags.rivals, before.edit_flags.banners);
    assert_eq!(flags, (Some(false), Some(false)), "premise");
    sandbox.assert_minimal_import(
        &format!(
            "[team]\nid = {CO}\nrivals = [702, 0, 715]\nbanners = [\"\", \"PURE LOVE\", \"\", \"\"]\n\n\
             [tactics]\nauto_lineup_select = true\n"
        ),
        |file| {
            let team = file.team_mut(CO).unwrap();
            team.rivals = [702, RIVAL_OFF, 715];
            team.banners[1] = Banner {
                text: "PURE LOVE".to_owned(),
                number: 1,
            };
            (team.edit_flags.rivals, team.edit_flags.banners) = (Some(true), Some(true));
            team.tactics.auto_lineup = Some(true);
        },
    );
    let after = team("OUT");
    assert_eq!(after.rivals, [702, RIVAL_OFF, 715]);
    assert_eq!(after.banners[1].text, "PURE LOVE");
    assert_eq!(after.tactics.auto_lineup, Some(true));
}

// SE-TOML-05
#[test]
fn a_pes21_document_imports_into_pes18_converted_with_a_note_per_value() {
    let sandbox = Sandbox::new("import_cross_version");
    sandbox.fixture(PesVersion::Pes21, "EDIT21");
    sandbox.fixture(PesVersion::Pes18, "EDIT18");
    // `/a/` is team 702 in both fixtures.
    let team = 702;
    assert_eq!(
        EditFile::load(&sandbox.path("EDIT18"))
            .unwrap()
            .team(team)
            .unwrap()
            .name,
        "/a/"
    );
    sandbox.export("EDIT21", team, "a.toml");
    let mut document =
        TeamToml::parse(&fs::read_to_string(sandbox.path("a.toml")).unwrap()).unwrap();
    assert_eq!(document.team.name.as_deref(), Some("/a/"));
    // PES 18's face caps are unmeasured — the fields' bit maxima — so no
    // document value exceeds one; the capped note uses a motion, whose PES
    // 18 top (127) is measured.
    let player = document.players.get_mut(&1).unwrap();
    player.appearance.motion.goal_celebration_1 = Some(162);
    player.shirt_number = Some(420);
    fs::write(sandbox.path("a.toml"), document.to_toml().unwrap()).unwrap();

    let run = sandbox.import("a.toml", "EDIT18", "OUT18");
    assert_eq!(run.exit_code(), 0);
    let messages = run.messages();
    assert!(
        messages.contains(
            &"Warning import_value_capped (path=players.01.appearance.motion.goal_celebration_1, from=162, to=127)".to_owned()
        ),
        "{messages:?}"
    );
    assert!(
        messages.contains(
            &"Warning import_value_capped (path=players.01.shirt_number, from=420, to=255)"
                .to_owned()
        ),
        "{messages:?}"
    );
    assert!(
        messages.contains(
            &"Warning import_key_not_in_version (path=players.01.stats.tight_possession)"
                .to_owned()
        ),
        "{messages:?}"
    );
    assert!(
        messages.contains(
            &"Warning import_key_not_in_version (path=tactics.switch_preset_tactics)".to_owned()
        ),
        "{messages:?}"
    );
    let expected = payload_after(&sandbox.path("EDIT18"), |file| {
        let mut target = file.team(team).unwrap().clone();
        let notes = document
            .apply(PesVersion::Pes18, &mut target, file.players_mut())
            .unwrap();
        assert_eq!(notes.len(), messages.len(), "one line per note");
        *file.team_mut(team).unwrap() = target;
    });
    assert_eq!(payload(&sandbox.path("OUT18")), expected);
    let written = EditFile::load(&sandbox.path("OUT18")).unwrap();
    let slot_1 = written.team(team).unwrap().roster[0].player_id;
    assert_eq!(
        written.player(slot_1).unwrap().motion.goal_celebration_1,
        127,
        "the motion above the target's top is written at it"
    );

    // The payload compare's expected bytes come from the same conversion, so it cannot see
    // a wrong value that conversion writes: these are read against the PES 21 source.
    let source = EditFile::load(&sandbox.path("EDIT21")).unwrap();
    let written_team = written.team(team).unwrap();
    let source_team = source.team(team).unwrap();
    assert_eq!(written_team.name, source_team.name);
    assert_eq!(written_team.short_name, source_team.short_name);
    assert_eq!(written_team.roster[0].number, 255);
    for slot in &written_team.roster {
        if slot.player_id == 0 {
            continue;
        }
        let written_player = written.player(slot.player_id).unwrap();
        let source_player = source.player(slot.player_id).unwrap();
        assert_eq!(written_player.name, source_player.name);
        assert_eq!(written_player.stats.speed, source_player.stats.speed);
    }
}

// SE-TOML-06
#[test]
fn a_name_longer_than_the_field_crops_to_it_with_a_note() {
    let sandbox = Sandbox::new("import_name_too_long");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    fs::write(
        sandbox.path("long.toml"),
        // PES 21's name field holds 61 bytes.
        format!(
            "[team]\nid = {CO}\n\n[players.03]\nname = \"{}\"\n",
            "A".repeat(70)
        ),
    )
    .unwrap();
    let run = sandbox.import("long.toml", "EDIT", "OUT");
    assert_eq!(run.exit_code(), 0, "{:?}", run.messages());
    assert!(
        run.messages().contains(&format!(
            "Warning import_text_cropped (path=players.03.name, cropped={})",
            "A".repeat(61)
        )),
        "{:?}",
        run.messages()
    );
    let written = EditFile::load(&sandbox.path("OUT")).unwrap();
    assert_eq!(
        written.player(CO_SLOT_3).unwrap().name,
        "A".repeat(61),
        "the name is written at the field's whole length"
    );
}

// SE-TOML-08
#[test]
fn a_team_the_save_lacks_or_a_document_with_no_id_is_refused() {
    let sandbox = Sandbox::new("import_no_team");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    fs::write(
        sandbox.path("999.toml"),
        "[team]\nid = 999\nname = \"/zz/\"\n",
    )
    .unwrap();
    sandbox
        .import("999.toml", "EDIT", "OUT")
        .assert_refused(2, &["999"]);
    fs::write(sandbox.path("noid.toml"), "[players.03]\nname = \"X\"\n").unwrap();
    sandbox
        .import("noid.toml", "EDIT", "OUT")
        .assert_refused(2, &["[team] id"]);
    assert!(!sandbox.path("OUT").exists());
}

// A manager ID the save cannot hold is refused before anything is
// written: another team's, or one no manager of the save has. The output
// save already there and its backup stay as they were.
// SE-TOML-08
#[test]
fn a_manager_the_save_cannot_take_is_refused_with_nothing_written() {
    let sandbox = Sandbox::new("import_manager");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    let save = EditFile::load(&sandbox.path("EDIT")).unwrap();
    let taken = save.team(701).unwrap().manager_id.unwrap();
    assert_ne!(save.team(CO).unwrap().manager_id, Some(taken), "premise");
    let there = [("OUT", "a save"), ("OUT.bak", "its backup")];
    for (name, held) in there {
        fs::write(sandbox.path(name), held).unwrap();
    }
    for (manager, names) in [
        (taken, ["701 /3/", "714 /co/"]),
        (9_999_999, ["714 /co/", "9999999"]),
    ] {
        let text = format!("[team]\nid = {CO}\nmanager_id = {manager}\n");
        fs::write(sandbox.path("manager.toml"), text).unwrap();
        let run = sandbox.import("manager.toml", "EDIT", "OUT");
        run.assert_refused(2, &names);
        for (name, held) in there {
            let now = fs::read(sandbox.path(name)).unwrap();
            assert_eq!(now, held.as_bytes(), "{name} is untouched");
        }
    }
}

// A write that fails, `--out` naming a folder, exits 3 and prints none of
// the notes of the values it would have converted.
// SE-TOML-05
#[test]
fn a_failed_write_prints_none_of_the_imports_notes() {
    let sandbox = Sandbox::new("import_bad_out");
    sandbox.fixture(PesVersion::Pes21, "EDIT21");
    sandbox.fixture(PesVersion::Pes18, "EDIT18");
    sandbox.export("EDIT21", 702, "a.toml");
    let notes = sandbox.import("a.toml", "EDIT18", "OUT18");
    assert!(
        !notes.messages().is_empty(),
        "premise: the import has notes"
    );
    fs::create_dir(sandbox.path("OUT_DIR")).unwrap();
    sandbox
        .import("a.toml", "EDIT18", "OUT_DIR")
        .assert_refused(3, &["OUT_DIR"]);
}

/// `import-toml` writing in place a document that renames `/co/`'s slot 3.
const IMPORT_TOML: WritingCommand = WritingCommand {
    name: "import_running",
    setup: |sandbox| {
        sandbox.fixture(PesVersion::Pes21, GAME_SAVE);
        let text = format!("[team]\nid = {CO}\n\n[players.03]\nname = \"PATCH\"\n");
        fs::write(sandbox.path("co.toml"), text).unwrap();
    },
    args: |sandbox| {
        let edit = sandbox.arg(GAME_SAVE);
        let file = sandbox.arg("co.toml");
        vec![
            "import-toml".to_owned(),
            file,
            "--base".to_owned(),
            edit.clone(),
            "--out".to_owned(),
            edit,
        ]
    },
    saves: &[GAME_SAVE],
    files: &[],
};

// SE-CLI-03
#[test]
fn a_write_is_refused_while_the_saves_own_pes_runs() {
    IMPORT_TOML.assert_refused_while_its_game_runs();
}

// `--out` at any other path is no file the game writes back, even with
// `--base` the game's own save: with the save's own PES running and no
// flag the copy is written and the game's save stays as it was.
// SE-CLI-03
#[test]
fn a_write_to_a_plain_out_is_written_while_the_game_runs() {
    IMPORT_TOML.assert_plain_out_written_while_its_game_runs();
}

// SE-CLI-03
#[test]
fn a_write_from_a_plain_base_onto_the_games_save_is_refused_while_it_runs() {
    IMPORT_TOML.assert_refused_from_a_plain_base_while_its_game_runs();
}

// SE-CLI-03
#[test]
fn a_write_goes_ahead_while_its_pes_runs_given_edit_mode_closed() {
    IMPORT_TOML.assert_written_given_edit_mode_closed();
}

// SE-CLI-03
#[test]
fn a_write_goes_ahead_while_only_another_versions_pes_runs() {
    IMPORT_TOML.assert_written_while_another_version_runs();
}

/// Puts the process's current folder back when dropped, also when the test panics.
struct CurrentFolder(std::path::PathBuf);

impl Drop for CurrentFolder {
    fn drop(&mut self) {
        std::env::set_current_dir(&self.0).unwrap();
    }
}

// Run from the save's folder, a relative `--out` naming the game's save is
// that save: refused while its PES runs, the save unchanged. The current
// folder is the process's, so `check_aatf.rs`'s relative `--rules` lookups
// may run meanwhile; they find no file there either, as in the crate folder.
// SE-CLI-03
#[test]
fn a_relative_out_naming_the_games_save_is_refused_while_the_game_runs() {
    let sandbox = Sandbox::new("import_running_relative_out");
    (IMPORT_TOML.setup)(&sandbox);
    let game = sandbox.path(GAME_SAVE);
    let before = payload(&game);
    let run = {
        let _back = CurrentFolder(std::env::current_dir().unwrap());
        std::env::set_current_dir(game.parent().unwrap()).unwrap();
        sandbox.run_with_running(
            own_game_runs,
            &[
                "import-toml",
                &sandbox.arg("co.toml"),
                "--base",
                "EDIT00000000",
                "--out",
                "EDIT00000000",
            ],
        )
    };
    run.assert_refused(2, &["PES 2021", "--edit-mode-closed"]);
    assert_eq!(payload(&game), before, "the game's save is unchanged");
}
