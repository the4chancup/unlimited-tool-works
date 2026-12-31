//! `import-texports`: a folder of Texports imported into a save, each onto the team with the
//! same ID.

use std::fs;
use std::io::Write;
use std::path::MAIN_SEPARATOR_STR;

use pes_savefile::EditFile;
use pes_savefile::interchange::texport::Texport;
use pes_savefile::model::PlayerEntry;
use pes_savefile::model::tactics::TeamTactics;
use pes_savefile::pes17_texport;
use pes_savefile::schema::ingame_face::IngameFaceField;
use pes_version::PesVersion;

use crate::common::Run;
use crate::common::sent_texport::{
    LAST_TEAM, TEST_SALT, file_bytes, sent, texport, without_last_team,
};
use crate::{GAME_SAVE, Sandbox, WritingCommand, payload, payload_after};

/// Cup teams of every fixture save: `/3/`, `/a/` and `/co/`.
const THREE: u32 = 701;
const A: u32 = 702;
const CO: u32 = 714;

/// The real Texports of the library's fixtures, both of team 841, `/98hu/`.
const REAL_19: &[u8] =
    include_bytes!("../../../../libs/pes_savefile/tests/fixtures/pes19_texport.ted");
const REAL_21: &[u8] =
    include_bytes!("../../../../libs/pes_savefile/tests/fixtures/pes21_texport.ted");
const HU: u32 = 841;

impl Sandbox {
    /// Writes `bytes` at `relative` in the folder of Texports, making its subfolders.
    fn put(&self, relative: &str, bytes: &[u8]) {
        let path = self.path(&format!("sent/{relative}"));
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// `import-texports sent --base EDIT --out <out>`, with `flags` after.
    fn import_texports(&self, out: &str, flags: &[&str]) -> Run {
        self.import_texports_of("sent", out, flags)
    }

    /// `import_texports` of the folder at `folder`. `EDIT` is as it was after it.
    fn import_texports_of(&self, folder: &str, out: &str, flags: &[&str]) -> Run {
        let (folder, base, out) = (self.arg(folder), self.arg("EDIT"), self.arg(out));
        let mut args = vec!["import-texports", &folder, "--base", &base, "--out", &out];
        args.extend(flags);
        let read = || fs::read(self.path("EDIT")).unwrap();
        let before = read();
        let run = self.run(&args);
        assert!(read() == before, "EDIT is as it was");
        run
    }

    /// Asserts that `OUT` is `EDIT` with `change` made and nothing else.
    fn assert_out(&self, change: impl FnOnce(&mut EditFile)) {
        let expected = payload_after(&self.path("EDIT"), change);
        // Not `assert_eq!`, which would print both payloads.
        assert!(payload(&self.path("OUT")) == expected, "OUT's payload");
    }
}

/// `path`, written with `/`, as the system spells it.
fn shown(path: &str) -> String {
    path.replace('/', MAIN_SEPARATOR_STR)
}

/// The line of a team imported from `file`.
fn imported(team: u32, file: &str) -> String {
    format!("Info texport_imported (team={team}, file={})", shown(file))
}

/// Gives `file` the whole of team `id`, its players included, as `sent` has it.
fn take_team(file: &mut EditFile, sent: &EditFile, id: u32) {
    let team = sent.team(id).unwrap();
    for slot in team.roster.iter().filter(|slot| slot.player_id != 0) {
        *file.player_mut(slot.player_id).unwrap() = sent.player(slot.player_id).unwrap().clone();
    }
    *file.team_mut(id).unwrap() = team.clone();
}

/// Gives team `id` of `file` its tactics in `sent`, and nothing else.
fn take_tactics(file: &mut EditFile, sent: &EditFile, id: u32) {
    file.team_mut(id).unwrap().tactics = sent.team(id).unwrap().tactics.clone();
}

/// SE-TED-01's folder in a sandbox of `test`: `/co/`'s Texport beside a subfolder's subfolder
/// that holds `/a/`'s, so the order of the paths is not that of the team ids.
fn two_teams(version: PesVersion, test: &str) -> (Sandbox, [(u32, EditFile); 2]) {
    let sandbox = Sandbox::new(&format!("{test}_{version:?}"));
    sandbox.fixture(version, "EDIT");
    let teams = [
        (A, sent(version, A, "/a/ Reserves")),
        (CO, sent(version, CO, "/co/ Reserves")),
    ];
    sandbox.put("TEXPORT00000000", &file_bytes(&texport(&teams[1].1, CO)));
    sandbox.put(
        "tuesday/late/TEXPORT00000000",
        &file_bytes(&texport(&teams[0].1, A)),
    );
    (sandbox, teams)
}

/// The lines of `two_teams`' folder.
fn two_teams_lines() -> Vec<String> {
    vec![
        imported(A, "tuesday/late/TEXPORT00000000"),
        imported(CO, "TEXPORT00000000"),
    ]
}

// SE-TED-01
#[test]
fn each_file_of_the_folder_and_its_subfolders_goes_onto_its_own_team() {
    for version in [PesVersion::Pes17, PesVersion::Pes21] {
        let (sandbox, teams) = two_teams(version, "texports_whole");
        let run = sandbox.import_texports("OUT", &[]);
        assert_eq!(run.exit_code(), 0, "{version:?}");
        assert_eq!(run.messages(), two_teams_lines(), "{version:?}");
        sandbox.assert_out(|file| {
            for (id, sent) in &teams {
                take_team(file, sent, *id);
            }
        });
    }
}

// A Texport that the game itself wrote, on each of the two versions.
// SE-TED-01
#[test]
fn a_file_the_game_wrote_is_imported() {
    for (version, bytes) in [
        (PesVersion::Pes17, pes17_texport()),
        (PesVersion::Pes21, REAL_21.to_vec()),
    ] {
        let sandbox = Sandbox::new(&format!("texports_real_{version:?}"));
        sandbox.fixture(version, "EDIT");
        sandbox.put("TEXPORT00000000", &bytes);
        let real = Texport::from_bytes(&bytes, None).unwrap();
        let id = real.team().id;
        let before = EditFile::load(&sandbox.path("EDIT")).unwrap();
        let first = &real.players()[0];
        assert_ne!(
            before.player(first.id).unwrap().name,
            first.name,
            "premise: {version:?}'s save has another first player"
        );

        let run = sandbox.import_texports("OUT", &[]);
        assert_eq!(run.exit_code(), 0, "{version:?}");
        assert_eq!(run.messages(), [imported(id, "TEXPORT00000000")]);
        let after = EditFile::load(&sandbox.path("OUT")).unwrap();
        let team = after.team(id).unwrap();
        assert_eq!(team.name, real.team().name);
        for (written, sent) in team
            .tactics
            .presets
            .iter()
            .zip(&real.team().tactics.presets)
        {
            assert_eq!(written.formations, sent.formations, "{version:?}");
            assert_eq!(written.sliders, sent.sliders, "{version:?}");
            assert_eq!(written.style, sent.style, "{version:?}");
        }
        for player in real.players() {
            let written = after.player(player.id).unwrap();
            assert_eq!(written.name, player.name, "{version:?}");
            assert_eq!(written.stats, player.stats, "{version:?}");
        }
    }
}

// SE-TED-02
#[test]
fn with_gameplan_only_the_tactics_are_imported() {
    for version in [PesVersion::Pes17, PesVersion::Pes21] {
        let (sandbox, teams) = two_teams(version, "texports_gameplan");
        let run = sandbox.import_texports("OUT", &["--gameplan"]);
        assert_eq!(run.exit_code(), 0, "{version:?}");
        assert_eq!(run.messages(), two_teams_lines(), "{version:?}");
        sandbox.assert_out(|file| {
            for (id, sent) in &teams {
                take_tactics(file, sent, *id);
            }
        });
    }
}

// SE-TED-03
#[test]
fn files_are_told_by_what_they_hold_and_the_others_are_a_warning() {
    let version = PesVersion::Pes17;
    let sandbox = Sandbox::new("texports_other_files");
    let save = sandbox.fixture(version, "EDIT");
    let (co, a) = (sent(version, CO, "/co/ B"), sent(version, A, "/a/ B"));
    sandbox.put("notes", &file_bytes(&texport(&co, CO)));
    sandbox.put("TEXPORT00000000 maydave o", &file_bytes(&texport(&a, A)));
    sandbox.put("readme.txt", b"my tactics, thanks");
    // The file's own name counts, not its folder's.
    sandbox.put("texport 3/readme.txt", b"my tactics, thanks");
    sandbox.put("EDIT00000000", &fs::read(save).unwrap());

    let run = sandbox.import_texports("OUT", &[]);
    assert_eq!(run.exit_code(), 0);
    assert_eq!(
        run.messages(),
        [
            imported(A, "TEXPORT00000000 maydave o"),
            imported(CO, "notes"),
            "Warning texport_other_file (file=EDIT00000000)".to_owned(),
            "Warning texport_other_file (file=readme.txt)".to_owned(),
            format!(
                "Warning texport_other_file (file={})",
                shown("texport 3/readme.txt")
            ),
        ]
    );
    sandbox.assert_out(|file| {
        take_team(file, &co, CO);
        take_team(file, &a, A);
    });
}

/// A zip that holds `bytes` as `TEXPORT00000006`.
fn zipped(bytes: &[u8]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("TEXPORT00000006", zip::write::SimpleFileOptions::default())
        .unwrap();
    zip.write_all(bytes).unwrap();
    zip.finish().unwrap().into_inner()
}

// SE-TED-04
#[test]
fn a_bad_file_is_an_error_and_the_good_one_is_imported() {
    let version = PesVersion::Pes21;
    let co = sent(version, CO, "/co/ B");
    let good = file_bytes(&texport(&co, CO));
    let last = sent(version, LAST_TEAM, "/last/");
    let lacking = file_bytes(&texport(&last, LAST_TEAM));
    let zip = zipped(&good);
    let unread =
        |file| format!("Error texport_not_imported (file={file}, error=not a recognized texport)");
    for (test, beside_a_good_one, bad, bytes, line) in [
        (
            "lacking",
            true,
            "TEXPORT00000001",
            &lacking[..],
            format!("Error texport_team_not_in_save (team={LAST_TEAM}, file=TEXPORT00000001)"),
        ),
        (
            "cut",
            true,
            "co.ted",
            &good[..good.len() / 2],
            unread("co.ted"),
        ),
        (
            "zip",
            true,
            "TEXPORT00000006.zip",
            &zip,
            unread("TEXPORT00000006.zip"),
        ),
        (
            "zip_alone",
            false,
            "TEXPORT00000006.zip",
            &zip,
            unread("TEXPORT00000006.zip"),
        ),
    ] {
        let sandbox = Sandbox::new(&format!("texports_bad_{test}"));
        fs::write(sandbox.path("EDIT"), without_last_team(version)).unwrap();
        sandbox.put(bad, bytes);
        let mut lines = vec![line];
        if beside_a_good_one {
            sandbox.put("good", &good);
            lines.insert(0, imported(CO, "good"));
        }
        let run = sandbox.import_texports("OUT", &[]);
        assert_eq!(run.exit_code(), 1, "{test}");
        assert_eq!(run.messages(), lines, "{test}");
        sandbox.assert_out(|file| {
            if beside_a_good_one {
                take_team(file, &co, CO);
            }
        });
    }
}

// SE-TED-05
#[test]
fn of_two_files_of_one_team_neither_is_imported() {
    let version = PesVersion::Pes21;
    let sandbox = Sandbox::new("texports_twice");
    sandbox.fixture(version, "EDIT");
    for (folder, name) in [("monday", "/a/ B"), ("tuesday", "/a/ C")] {
        let a = sent(version, A, name);
        let file = format!("{folder}/TEXPORT00000000");
        sandbox.put(&file, &file_bytes(&texport(&a, A)));
    }
    let co = sent(version, CO, "/co/ B");
    sandbox.put("co.ted", &file_bytes(&texport(&co, CO)));

    let run = sandbox.import_texports("OUT", &[]);
    assert_eq!(run.exit_code(), 1);
    assert_eq!(
        run.messages(),
        [
            imported(CO, "co.ted"),
            format!(
                "Error texport_team_twice (team={A}, files={}, {})",
                shown("monday/TEXPORT00000000"),
                shown("tuesday/TEXPORT00000000")
            ),
        ]
    );
    sandbox.assert_out(|file| take_team(file, &co, CO));
}

// SE-TED-06
#[test]
fn a_manager_the_save_cannot_take_leaves_the_file_out_but_not_its_tactics() {
    let version = PesVersion::Pes21;
    let sandbox = Sandbox::new("texports_managers");
    let save = sandbox.fixture(version, "EDIT");
    let nobody = 9_999_999;
    let save = EditFile::load(&save).unwrap();
    let manager = |id| save.team(id).unwrap().manager_id;
    assert_eq!(manager(A), Some(A), "premise: 702 leads /a/");
    let teams = [
        (THREE, "three", "/3/ B", A),
        (A, "a", "/a/ B", nobody),
        (CO, "co", "/co/ B", manager(CO).unwrap()),
    ]
    .map(|(id, file, name, manager)| {
        let sent = sent(version, id, name);
        let mut texport = texport(&sent, id);
        texport.team_mut().manager_id = Some(manager);
        sandbox.put(file, &file_bytes(&texport));
        (id, file, sent)
    });

    let run = sandbox.import_texports("OUT", &[]);
    assert_eq!(run.exit_code(), 1);
    assert_eq!(
        run.messages(),
        [
            imported(CO, "co"),
            "Error texport_not_imported (file=a, error=702 /a/ B has Manager ID 9999999, which no \
             manager in the save has)"
                .to_owned(),
            "Error texport_not_imported (file=three, error=702 /a/ and 701 /3/ B have the same \
             Manager ID, 702: give each team its own)"
                .to_owned(),
        ]
    );
    sandbox.assert_out(|file| take_team(file, &teams[2].2, CO));

    let run = sandbox.import_texports("OUT", &["--gameplan"]);
    assert_eq!(run.exit_code(), 0);
    let lines = teams.each_ref().map(|(id, file, _)| imported(*id, file));
    assert_eq!(run.messages(), lines);
    sandbox.assert_out(|file| {
        for (id, _, sent) in &teams {
            take_tactics(file, sent, *id);
        }
    });
}

// SE-TED-07
#[test]
fn files_of_another_version_are_converted_with_notes_that_name_them() {
    let sandbox = Sandbox::new("texports_converted");
    let mut save = EditFile::load(&sandbox.fixture(PesVersion::Pes21, "EDIT")).unwrap();
    let set_facial_hair = |player: &mut PlayerEntry, value| {
        let face = &mut player.appearance.ingame_face;
        face.set(IngameFaceField::FacialHairType, value).unwrap();
    };
    // Another type than the 0 that the import writes.
    for id in [CO, HU] {
        let first = save.team(id).unwrap().roster[0].player_id;
        set_facial_hair(save.player_mut(first).unwrap(), 7);
    }
    fs::write(sandbox.path("EDIT"), save.to_bytes(&TEST_SALT).unwrap()).unwrap();
    // PES 2021's last goal celebration is 162, and its last facial hair type 19.
    let mut hu = Texport::from_bytes(REAL_19, None).unwrap();
    assert_eq!(hu.team().id, HU);
    hu.players_mut()[0].motion.goal_celebration_1 = 200;
    set_facial_hair(&mut hu.players_mut()[0], 25);
    let mut co = texport(&sent(PesVersion::Pes19, CO, "/co/ B"), CO);
    set_facial_hair(&mut co.players_mut()[0], 25);
    for (file, texport) in [("98hu.ted", &hu), ("late/co.ted", &co)] {
        save.check_team_manager(texport.team())
            .expect("premise: the save has the manager, and no other team has him");
        sandbox.put(file, &file_bytes(texport));
    }

    let run = sandbox.import_texports("OUT", &[]);
    assert_eq!(run.exit_code(), 0);
    let look = "path=players.01.appearance";
    assert_eq!(
        run.messages(),
        [
            imported(CO, "late/co.ted"),
            imported(HU, "98hu.ted"),
            format!(
                "Warning import_value_capped (file=98hu.ted, \
                 {look}.motion.goal_celebration_1, from=200, to=162)"
            ),
            format!(
                "Warning import_value_capped (file=98hu.ted, \
                 {look}.face.facial_hair_type, from=25, to=0)"
            ),
            format!(
                "Warning import_value_capped (file={}, \
                 {look}.face.facial_hair_type, from=25, to=0)",
                shown("late/co.ted")
            ),
        ]
    );
    let after = EditFile::load(&sandbox.path("OUT")).unwrap();
    for texport in [&hu, &co] {
        let (team, first) = (texport.team(), &texport.players()[0]);
        assert_ne!(save.player(first.id).unwrap().name, first.name, "premise");
        assert_eq!(after.player(first.id).unwrap().name, first.name);
        assert_eq!(after.team(team.id).unwrap().name, team.name);
    }
    let first = |texport: &Texport| after.player(texport.players()[0].id).unwrap().clone();
    assert_eq!(first(&hu).motion.goal_celebration_1, 162);
    for texport in [&hu, &co] {
        let face = first(texport).appearance.ingame_face;
        assert_eq!(face.get(IngameFaceField::FacialHairType).unwrap(), 0);
    }

    let run = sandbox.import_texports("OUT", &["--gameplan"]);
    assert_eq!(run.exit_code(), 0);
    assert_eq!(
        run.messages(),
        [imported(CO, "late/co.ted"), imported(HU, "98hu.ted")],
        "no note of a value that is not imported"
    );
}

// SE-TED-07
#[test]
fn a_tactic_that_the_saves_version_lacks_is_noted_with_gameplan_too() {
    // Hug the Touchline on both versions, and Wing Back on PES 2021, which PES 2017 lacks.
    let (hug_the_touchline, wing_back) = (1, 0x10);
    let set_first = |tactics: &mut TeamTactics, instruction| {
        let attack = &mut tactics.presets[0].attack_instructions;
        attack.as_mut().unwrap()[0].instruction = instruction;
    };
    let sandbox = Sandbox::new("texports_converted_tactics");
    let mut save = EditFile::load(&sandbox.fixture(PesVersion::Pes17, "EDIT")).unwrap();
    set_first(&mut save.team_mut(CO).unwrap().tactics, hug_the_touchline);
    fs::write(sandbox.path("EDIT"), save.to_bytes(&TEST_SALT).unwrap()).unwrap();
    let mut co = texport(&sent(PesVersion::Pes21, CO, "/co/ B"), CO);
    set_first(&mut co.team_mut().tactics, wing_back);
    sandbox.put("co.ted", &file_bytes(&co));

    let run = sandbox.import_texports("OUT", &["--gameplan"]);
    assert_eq!(run.exit_code(), 0);
    assert_eq!(
        run.messages(),
        [
            imported(CO, "co.ted"),
            "Warning import_key_not_in_version (file=co.ted, path=tactics.switch_preset_tactics)"
                .to_owned(),
            "Warning import_value_not_encodable (file=co.ted, \
             path=tactics.preset_1.instructions.attack, label=wing_back)"
                .to_owned(),
        ]
    );
    let after = EditFile::load(&sandbox.path("OUT")).unwrap();
    let preset = &after.team(CO).unwrap().tactics.presets[0];
    assert_eq!(preset.attack_instructions.unwrap()[0].instruction, 0, "Off");
}

// SE-TED-08
#[test]
fn a_folder_with_no_texport_is_refused_with_nothing_written() {
    let sandbox = Sandbox::new("texports_none");
    sandbox.fixture(PesVersion::Pes21, "EDIT");
    fs::create_dir(sandbox.path("empty")).unwrap();
    fs::create_dir(sandbox.path("readme")).unwrap();
    fs::write(sandbox.path("readme/readme.txt"), "no files yet").unwrap();
    fs::write(sandbox.path("co.ted"), REAL_21).unwrap();
    for (path, why) in [
        ("empty", "no Texport in this folder or its subfolders"),
        ("readme", "no Texport in this folder or its subfolders"),
        ("missing", "no such folder"),
        ("co.ted", "not a folder"),
    ] {
        let run = sandbox.import_texports_of(path, "OUT", &[]);
        run.assert_refused(2, &[]);
        let refusal = run.result.unwrap_err().to_string();
        assert_eq!(refusal, format!("{}: {why}", sandbox.arg(path)));
        assert!(!sandbox.path("OUT").exists(), "{path}: nothing is written");
    }
}

// SE-TED-09
#[test]
fn with_no_team_imported_the_save_is_written_only_to_another_file() {
    let version = PesVersion::Pes21;
    let sandbox = Sandbox::new("texports_nothing_imported");
    fs::write(sandbox.path("EDIT"), without_last_team(version)).unwrap();
    fs::write(sandbox.path("EDIT.bak"), b"the previous backup").unwrap();
    let last = sent(version, LAST_TEAM, "/last/");
    sandbox.put("last.ted", &file_bytes(&texport(&last, LAST_TEAM)));
    let read = |file| fs::read(sandbox.path(file)).unwrap();
    let before = (read("EDIT"), read("EDIT.bak"));
    let lines = [format!(
        "Error texport_team_not_in_save (team={LAST_TEAM}, file=last.ted)"
    )];

    // The same file, however its path is written.
    for out in ["EDIT", "sent/../EDIT"] {
        let run = sandbox.import_texports(out, &[]);
        assert_eq!((run.exit_code(), &run.messages()[..]), (1, &lines[..]));
        assert!((read("EDIT"), read("EDIT.bak")) == before, "{out}: kept");
    }

    let run = sandbox.import_texports("OUT", &[]);
    assert_eq!((run.exit_code(), &run.messages()[..]), (1, &lines[..]));
    sandbox.assert_out(|_| {});
}

/// `import-texports` writing `/co/`'s Texport into the game's own save, in place.
const IMPORT_TEXPORTS: WritingCommand = WritingCommand {
    name: "texports_running",
    setup: |sandbox| {
        sandbox.fixture(PesVersion::Pes21, GAME_SAVE);
        let co = sent(PesVersion::Pes21, CO, "/co/ B");
        sandbox.put("co.ted", &file_bytes(&texport(&co, CO)));
    },
    args: |sandbox| {
        let (folder, edit) = (sandbox.arg("sent"), sandbox.arg(GAME_SAVE));
        ["import-texports", &folder, "--base", &edit, "--out", &edit]
            .map(str::to_owned)
            .to_vec()
    },
    saves: &[GAME_SAVE],
    files: &[],
};

// SE-TED-10
#[test]
fn a_write_onto_the_running_games_save_waits_for_edit_mode_closed() {
    IMPORT_TEXPORTS.assert_refused_while_its_game_runs();
    IMPORT_TEXPORTS.assert_written_given_edit_mode_closed();
}
