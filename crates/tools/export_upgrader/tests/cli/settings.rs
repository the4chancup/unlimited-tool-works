//! The `settings.toml` generation (the `spec/export_upgrader.md` "Player settings"
//! scenarios): the save record's values as keys, the folder-claimed and
//! coverage ID rules, the name rule, the missing custom model and the value
//! no key can hold, and the link to the player whose face the record copies.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;

use aesthetics_export::{
    CanonicalListing, ListedEntry, ListedKind, SmallMetadata, ValidationContext, is_small_metadata,
    parse_listing,
};
use pes_savefile::EditFile;
use pes_savefile::schema::ingame_face::IngameFaceField;
use pes_savefile::settings_toml::{IngameFaceSettings, NameSetting, PlayerSettings};
use pes_version::PesVersion;
use teams_list::TeamId;

use crate::carried::mtl;
use crate::common::Sandbox;
use crate::players::{boots, face, gloves, wears};

/// `upgrade <input> --savefile <save>`.
fn upgrade(sandbox: &Sandbox, input: &str, save: &str) -> crate::common::Run {
    let input = sandbox.arg(input);
    let save = sandbox.arg(save);
    sandbox.run(&["upgrade", &input, "--savefile", &save])
}

/// The `settings.toml` at `path` (an output-relative path ending in
/// `settings.toml`), parsed.
fn settings(sandbox: &Sandbox, path: &str) -> PlayerSettings {
    let text = fs::read_to_string(sandbox.path(path)).unwrap();
    PlayerSettings::parse(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

// EU-SET-10
#[test]
fn a_face_folder_gets_a_settings_toml_of_his_record_but_the_face_keys() {
    let sandbox = Sandbox::new("set_record");
    // The /co/ fixture's slot 05 is named "PLACEHOLDER".
    face(&sandbox, "co Spring/Faces/XXX05 - PLACEHOLDER");
    sandbox.save("EDIT");
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let path = "co Full Spring/Players/05 - PLACEHOLDER/settings.toml";
    let parsed = settings(&sandbox, path);
    let save = EditFile::load(&sandbox.path("EDIT")).unwrap();
    let record = save.player(71405).unwrap();
    let mut expected = PlayerSettings::from_player(record).expect("from_player");
    expected.set_ingame_face(IngameFaceSettings::default());
    assert_eq!(
        parsed.appearance, expected.appearance,
        "every appearance key his record's value but the face, hair and iris"
    );
    assert_eq!(parsed.shirt_name, Some(record.shirt_name.clone()));
    // He keeps his own face: no `ingame_face.toml`.
    assert!(
        !sandbox
            .path("co Full Spring/Players/05 - PLACEHOLDER/ingame_face.toml")
            .exists()
    );
    let text = fs::read_to_string(sandbox.path(path)).unwrap();
    for line in text.lines() {
        let line = line.trim_start_matches('#').trim_start();
        assert!(!line.starts_with("height ="), "{line}");
        assert!(!line.starts_with("weight ="), "{line}");
    }
}

// EU-SET-10
#[test]
fn an_upgraded_export_keeps_a_seven_star_teams_seven() {
    let sandbox = Sandbox::new("set_star");
    for slot in ["05", "06", "07"] {
        face(&sandbox, &format!("co Spring/Faces/XXX{slot} - A"));
    }
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        for player in file.players_mut() {
            player.stats.star = Some(7);
        }
    });
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let written: Vec<String> = sandbox
        .listing("co Full Spring/Players")
        .into_iter()
        .filter(|path| path.ends_with("settings.toml"))
        .collect();
    assert_eq!(written.len(), 3, "a settings.toml per folder: {written:?}");
    for path in written {
        let path = format!("co Full Spring/Players/{path}");
        assert_eq!(
            settings(&sandbox, &path).appearance.presentation.star,
            Some(7),
            "{path}: the save's star"
        );
    }
}

// EU-SET-02
#[test]
fn the_id_rules_stock_kept_zero_written_midcup_and_folder_claimed() {
    let sandbox = Sandbox::new("set_ids");
    for input in ["co Spring", "co Midcup Spring"] {
        face(&sandbox, &format!("{input}/Faces/XXX05 - A"));
        face(&sandbox, &format!("{input}/Faces/XXX06 - B"));
        boots(&sandbox, &format!("{input}/Boots/k0430 - Crocs"));
        sandbox.complete_old(input);
    }
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        wears(file, 71405, 12, 0);
        wears(file, 71406, 430, 0);
    });

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let first = settings(&sandbox, "co Full Spring/Players/05 - A/settings.toml");
    assert_eq!(first.boots_id, Some(12));
    assert_eq!(first.gloves_id, None);
    let second = settings(&sandbox, "co Full Spring/Players/06 - B/settings.toml");
    assert_eq!(second.boots_id, None, "the migrated folder decides");
    assert_eq!(second.gloves_id, None);

    // "co Midcup Spring" already carries the tag: the output is "…upgraded".
    let run = upgrade(&sandbox, "co Midcup Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let mut boots_ids = Vec::new();
    for folder in ["05 - A", "06 - B"] {
        let parsed = settings(
            &sandbox,
            &format!("co Midcup Spring upgraded/Players/{folder}/settings.toml"),
        );
        assert_eq!(
            parsed.gloves_id,
            Some(0),
            "{folder}: a Midcup unset key keeps the installed ID"
        );
        boots_ids.push(parsed.boots_id);
    }
    assert_eq!(
        boots_ids,
        [Some(12), None],
        "the stock ID kept, the migrated folder deciding the custom one, in Midcup too"
    );
}

// EU-SET-14
#[test]
fn an_unclaimed_custom_model_becomes_the_hide_id_with_a_folder() {
    let sandbox = Sandbox::new("set_hidden");
    face(&sandbox, "co Spring/Faces/XXX05 - A");
    // "co Summer" gives slot 05 no folder: the same worn IDs are missing there.
    face(&sandbox, "co Summer/Faces/XXX03 - A");
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        wears(file, 71405, 433, 434)
    });
    sandbox.complete_old("co Summer");
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    for line in [
        "- co Spring: Warning custom_model_hidden (slot=05, name=PLACEHOLDER, key=boots_id, id=433, written=55)",
        "- co Spring: Warning custom_model_hidden (slot=05, name=PLACEHOLDER, key=gloves_id, id=434, written=11)",
    ] {
        assert!(run.stdout().contains(line), "{line}\n{}", run.stdout());
    }
    assert!(run.stdout().contains("migration_clean"), "{}", run.stdout());
    let parsed = settings(&sandbox, "co Full Spring/Players/05 - A/settings.toml");
    assert_eq!(parsed.boots_id, Some(55));
    assert_eq!(parsed.gloves_id, Some(11));

    // The same worn IDs without his face folder are missing content.
    let run = upgrade(&sandbox, "co Summer", "EDIT");
    assert_eq!(run.exit_code(), 1);
    for line in [
        "- co Summer: Error custom_model_missing (slot=05, name=PLACEHOLDER, key=boots_id, id=433)",
        "- co Summer: Error custom_model_missing (slot=05, name=PLACEHOLDER, key=gloves_id, id=434)",
    ] {
        assert!(run.stdout().contains(line), "{line}\n{}", run.stdout());
    }
    sandbox.assert_nothing_written("co Full Summer", &run.stdout());
}

// EU-SET-04
#[test]
fn the_name_is_true_explicit_or_the_coded_save_name() {
    let sandbox = Sandbox::new("set_names");
    face(&sandbox, "co Spring/Faces/XXX05 - PLACEHOLDER");
    face(&sandbox, "co Spring/Faces/XXX06 - Other");
    face(&sandbox, "co Spring/Faces/XXX09");
    face(&sandbox, "co Spring/Faces/XXX10");
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        // The colour-coded name of fixture player 78205, as EU-PLY-03 uses.
        file.player_mut(71409).unwrap().name = "\u{11}c789922ff>skin".to_owned();
        // A coded name whose display form equals the folder's label:
        // `name = true` would write "skin", stripping the codes.
        file.player_mut(71410).unwrap().name = "\u{11}c789922ffskin".to_owned();
    });
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert_eq!(
        settings(
            &sandbox,
            "co Full Spring/Players/05 - PLACEHOLDER/settings.toml"
        )
        .name,
        Some(NameSetting::FromFolder)
    );
    assert_eq!(
        settings(&sandbox, "co Full Spring/Players/06 - Other/settings.toml").name,
        Some(NameSetting::Explicit("PLACEHOLDER".to_owned()))
    );
    assert_eq!(
        settings(&sandbox, "co Full Spring/Players/09 - skin/settings.toml").name,
        Some(NameSetting::Explicit("\u{11}c789922ff>skin".to_owned())),
        "the coded save name byte for byte, in a folder named without it"
    );
    assert_eq!(
        settings(&sandbox, "co Full Spring/Players/10 - skin/settings.toml").name,
        Some(NameSetting::Explicit("\u{11}c789922ffskin".to_owned())),
        "the raw name decides, not the display name the folder derived"
    );
}

// EU-SET-11
#[test]
fn a_value_past_the_assumed_cap_is_written_as_stored() {
    let sandbox = Sandbox::new("set_past_top");
    // The PES 18 fixture save's /an/ is team 704, as the save itself numbers
    // it; its slot-04 player wears k0430 and holds a `cheek_type` past the
    // assumed cap (his 5, inside the field's bits the unmeasured cap is).
    // No face folder and custom boots: his folder marks the
    // in-game face, so the key lands in `ingame_face.toml`.
    boots(&sandbox, "an Spring/Boots/k0430 - Crocs");
    sandbox.save_edited("EDIT18", PesVersion::Pes18, |file| {
        // The rest of the roster's worn custom IDs, or
        // `custom_model_missing` is all the run reports.
        for id in 70401..=70423 {
            wears(file, id, 0, 0);
        }
        wears(file, 70404, 430, 0);
        let mut settings = PlayerSettings::default();
        settings.appearance.face.cheek_type = Some(5);
        settings
            .apply(file.player_mut(70404).unwrap(), PesVersion::Pes18)
            .unwrap();
    });
    sandbox.complete_old("an Spring");

    let run = upgrade(&sandbox, "an Spring", "EDIT18");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let face = IngameFaceSettings::parse(
        &fs::read_to_string(sandbox.path("an Full Spring/Players/04 - Crocs/ingame_face.toml"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(face.face.cheek_type, Some(5));
    let named = run
        .stdout()
        .lines()
        .filter(|line| line.contains("settings_") && line.contains("Paul Levesque"))
        .count();
    assert_eq!(named, 0, "nothing is reported about him: {}", run.stdout());
    // The compile keeps what the upgrade wrote: PES 18's unmeasured cap is
    // the field's bits, so the narrowing does not reset his 5.
    let mut compiled = PlayerSettings::default();
    compiled.set_ingame_face(face);
    assert_eq!(compiled.narrow_to(PesVersion::Pes18), []);
    assert_eq!(compiled.appearance.face.cheek_type, Some(5));
}

// EU-SET-07
#[test]
fn an_fpc_strip_writes_no_marker_and_the_raw_values() {
    let sandbox = Sandbox::new("set_fpc");
    face(&sandbox, "co Spring/Faces/XXX05 - A");
    boots(&sandbox, "co Spring/Boots/k0126 - Blank");
    gloves(&sandbox, "co Spring/Gloves/g0127 - Blank");
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        // The enable preset's strip (`fpc`'s `Preset::Hide`: long sleeves,
        // tucked, short socks), with his own blank-model IDs.
        let player = file.player_mut(71405).unwrap();
        player.appearance.sleeves = 2;
        player.appearance.untucked = false;
        player.appearance.socks = 2;
        wears(file, 71405, 126, 127);
    });
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let folder = "co Full Spring/Players/05 - A";
    assert!(!sandbox.path(&format!("{folder}/fpc_on")).exists());
    let parsed = settings(&sandbox, &format!("{folder}/settings.toml"));
    let save = EditFile::load(&sandbox.path("EDIT")).unwrap();
    let expected = PlayerSettings::from_player(save.player(71405).unwrap())
        .expect("from_player")
        .appearance
        .strip;
    assert_eq!(parsed.appearance.strip, expected, "the record's strip");
    assert_eq!(parsed.boots_id, None, "the boots folder decides");
    assert_eq!(parsed.gloves_id, None, "the gloves folder decides");
    // His own boots and gloves folders merged into his player folder.
    for name in ["boots.fmdl", "boots.skl", "glove_l.fmdl", "glove_r.fmdl"] {
        assert!(sandbox.path(&format!("{folder}/{name}")).exists(), "{name}");
    }
}

// EU-SET-08
#[test]
fn a_folderless_stock_wearer_gets_no_folder() {
    let sandbox = Sandbox::new("set_no_folder");
    face(&sandbox, "co Spring/Faces/XXX03 - A");
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| wears(file, 71410, 12, 3));
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let entries = sandbox.listing("co Full Spring/Players");
    assert!(
        entries.iter().all(|path| !path.starts_with("10")),
        "no player folder for slot 10: {entries:?}"
    );
}

// EU-SET-09
#[test]
fn an_unwritable_value_is_left_out_and_reported() {
    let sandbox = Sandbox::new("set_refused");
    // /jp/ player 73105, the PES 16 fixture save's slot-5 "SHITEYANYO" — the
    // same player `from_player_skipping`'s unit test finds by walking the
    // fixture for a stored 183 in `goal_celebration_2`; pinned 2026-10-18.
    // A pre-Fox face folder (a test of names, not formats).
    for (name, bytes) in [
        ("oral_face_neck_win32.model", b"model".as_slice()),
        ("face_neck.mtl", mtl(&[]).as_slice()),
        ("portrait.dds", b"portrait".as_slice()),
    ] {
        sandbox.write(&format!("jp Spring/Faces/XXX05 - SHITEYANYO/{name}"), bytes);
    }
    sandbox.save_edited("EDIT16", PesVersion::Pes16, |_| {});
    sandbox.complete_old("jp Spring");

    let run = upgrade(&sandbox, "jp Spring", "EDIT16");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert!(
        run.stdout().contains(
            "- jp Spring: Warning settings_value_refused (slot=05, name=SHITEYANYO, key=appearance.motion.goal_celebration_2, value=183)"
        ),
        "{}",
        run.stdout()
    );
    let parsed = settings(
        &sandbox,
        "jp Full Spring/Players/05 - SHITEYANYO/settings.toml",
    );
    assert_eq!(parsed.appearance.motion.goal_celebration_2, None);
    assert!(parsed.appearance.motion.goal_celebration_1.is_some());
}

// EU-SET-09
#[test]
fn a_refused_face_value_is_reported_only_for_a_folder_marking_the_face() {
    let sandbox = Sandbox::new("set_refused_face");
    // Slot 05 keeps his own face (no marker); slot 06 wears custom boots and
    // has no face folder, so his folder marks the in-game face. Both hold a
    // lip size of 15: inside the field's 4 bits, past -7 to 7. Slot 06 also
    // holds the PES 16 cup player's `goal_celebration_2` 183, a
    // `settings.toml` key's value, reported whatever the marker.
    face(&sandbox, "co Spring/Faces/XXX05 - PLACEHOLDER");
    boots(&sandbox, "co Spring/Boots/k0430 - Crocs");
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        wears(file, 71406, 430, 0);
        for id in [71405, 71406] {
            file.player_mut(id)
                .unwrap()
                .appearance
                .ingame_face
                .set(IngameFaceField::LipSize, 15)
                .unwrap();
        }
        file.player_mut(71406).unwrap().motion.goal_celebration_2 = 183;
    });
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let stdout = run.stdout();
    let mut refused: Vec<(&str, &str)> = stdout
        .lines()
        .filter(|line| line.contains("settings_value_refused"))
        .map(|line| {
            let slot = &line[line.find("slot=").unwrap()..][..7];
            let key = line[line.find("key=").unwrap()..]
                .split(',')
                .next()
                .unwrap();
            (slot, key)
        })
        .collect();
    refused.sort();
    assert_eq!(
        refused,
        [
            ("slot=06", "key=appearance.motion.goal_celebration_2"),
            ("slot=06", "key=face.lip_size"),
        ],
        "{stdout}"
    );
    // The lip size is reported in the file's units: stored 15 is 8.
    assert!(
        stdout
            .lines()
            .any(|line| line.contains("slot=06,") && line.ends_with("key=face.lip_size, value=8)")),
        "{stdout}"
    );
    // The unmarked folder still gets his `settings.toml`, the record's.
    let unmarked = settings(
        &sandbox,
        "co Full Spring/Players/05 - PLACEHOLDER/settings.toml",
    );
    assert!(unmarked.appearance.motion.goal_celebration_1.is_some());
    // The marked folder gets both files, each the record's but for the
    // refused value: an empty marker or a skipped file fails here.
    let save = EditFile::load(&sandbox.path("EDIT")).unwrap();
    let (record, _) = PlayerSettings::from_player_skipping(save.player(71406).unwrap()).unwrap();
    let face = IngameFaceSettings::parse(
        &fs::read_to_string(sandbox.path("co Full Spring/Players/06 - Crocs/ingame_face.toml"))
            .unwrap(),
    )
    .unwrap();
    assert_eq!(face.face.lip_size, None, "the refused value left out");
    assert_eq!(face, record.ingame_face(), "his record's in-game face");
    let marked = settings(&sandbox, "co Full Spring/Players/06 - Crocs/settings.toml");
    assert_eq!(marked.appearance.motion.goal_celebration_2, None);
    assert!(marked.appearance.motion.goal_celebration_1.is_some());
}

/// Sets whose face `id`'s record copies: `copied`'s, or no one's when it is his own ID.
fn copies(file: &mut EditFile, id: u32, copied: u32) {
    file.player_mut(id).unwrap().appearance.base_copy_id = copied;
}

/// EU-SET-12's "co Spring" and its save "EDIT".
fn copying_export(sandbox: &Sandbox) {
    boots(sandbox, "co Spring/Boots/k0430 - Crocs");
    for folder in ["XXX06 - B", "XXX07 - C"] {
        face(sandbox, &format!("co Spring/Faces/{folder}"));
    }
    sandbox.write("co Spring/Faces/XXX07 - C/ingame_face", b"");
    // No face in it: read as a copy, his own ID would give him a link.
    sandbox.write("co Spring/Faces/XXX08 - D/portrait.dds", b"portrait");
    sandbox.save_edited("EDIT", PesVersion::Pes21, |file| {
        wears(file, 71405, 430, 0);
        for (id, copied) in [
            (71405, 101334),
            (71406, 7511),
            (71407, 101334),
            (71408, 71408),
        ] {
            copies(file, id, copied);
        }
        // A lip size no key can hold (EU-SET-09): a value of the `ingame_face.toml`
        // that slot 05's link replaces.
        let face = &mut file.player_mut(71405).unwrap().appearance.ingame_face;
        face.set(IngameFaceField::LipSize, 15).unwrap();
    });
    sandbox.complete_old("co Spring");
}

/// The `.copy` links and `ingame_face.toml` files of the players in the export `output`.
fn face_files(sandbox: &Sandbox, output: &str) -> Vec<String> {
    let mut listing = sandbox.listing(&format!("{output}/Players"));
    listing.retain(|path| path.ends_with(".copy") || path.ends_with("ingame_face.toml"));
    listing
}

/// The report lines of `run` holding `code`.
fn lines_of(run: &crate::common::Run, code: &str) -> Vec<String> {
    run.stdout()
        .lines()
        .filter(|line| line.contains(code))
        .map(str::to_owned)
        .collect()
}

/// The codes the Compiler's validation reports on the export folder `output` of a PES 21
/// `/co/`, team 714.
fn compiler_findings(sandbox: &Sandbox, output: &str) -> Vec<&'static str> {
    let root = sandbox.path(output);
    let mut entries = Vec::new();
    let mut metadata = BTreeMap::new();
    for path in sandbox.listing(output) {
        let full = root.join(&path);
        let kind = if full.is_dir() {
            ListedKind::Folder
        } else {
            let bytes = fs::read(&full).unwrap();
            let size = bytes.len() as u64;
            if is_small_metadata(&path) {
                metadata.insert(path.clone(), Ok(bytes));
            }
            ListedKind::File { size }
        };
        entries.push(ListedEntry { path, kind });
    }
    let listing = CanonicalListing {
        display_name: output.to_owned(),
        entries,
    };
    let context = ValidationContext {
        version: PesVersion::Pes21,
        strict_file_type_check: true,
        pass_through: false,
        installed_common_textures: BTreeSet::new(),
        installed_portrait_slots: None,
        team_id: Some(TeamId::new(714).unwrap()),
    };
    let parsed = parse_listing(listing, SmallMetadata { files: metadata }).unwrap();
    let report = parsed.validate(&context);
    report.issues.iter().map(|issue| issue.code).collect()
}

// EU-SET-12
#[test]
fn a_player_copying_another_gets_his_link_unless_he_has_a_face_of_his_own() {
    let sandbox = Sandbox::new("set_copies");
    copying_export(&sandbox);

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert_eq!(
        face_files(&sandbox, "co Full Spring"),
        ["05 - Crocs/101334.copy", "07 - C/101334.copy"]
    );
    for path in ["05 - Crocs/boots.fmdl", "06 - B/fcl_hair.fmdl"] {
        assert!(
            sandbox
                .path(&format!("co Full Spring/Players/{path}"))
                .is_file(),
            "{path}"
        );
    }
    let link = sandbox.path("co Full Spring/Players/05 - Crocs/101334.copy");
    assert_eq!(fs::read(link).unwrap(), b"", "the link is an empty file");
    assert_eq!(
        lines_of(&run, "base_copy_"),
        ["- co Spring: Warning base_copy_beside_face at Faces/XXX06 - B (id=7511)"]
    );
    assert_eq!(lines_of(&run, "settings_value_refused"), [""; 0]);
    assert_eq!(lines_of(&run, "copy_link_"), [""; 0]);
    assert_eq!(lines_of(&run, "migration_"), ["- Info migration_clean"]);
}

// EU-SET-12
#[test]
fn the_compiler_accepts_the_links_with_the_team_known() {
    let sandbox = Sandbox::new("set_copies_compiled");
    copying_export(&sandbox);

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert!(
        sandbox
            .path("co Full Spring/Players/05 - Crocs/101334.copy")
            .is_file(),
        "premise: the export holds a link"
    );
    let mut findings = compiler_findings(&sandbox, "co Full Spring");
    findings.retain(|code| code.starts_with("copy_link_"));
    assert_eq!(findings, [""; 0]);
}

// EU-SET-13
#[test]
fn an_upgrade_without_the_save_writes_no_copy_link() {
    let sandbox = Sandbox::new("set_copies_loose");
    copying_export(&sandbox);
    let sixth = "co Full Spring/Players/06 - B";

    let run = upgrade(&sandbox, "co Spring", "EDIT");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let mut with_save = sandbox.listing(sixth);
    // The one file of his that comes from the save.
    with_save.retain(|path| path != "settings.toml");
    assert_eq!(
        lines_of(&run, "base_copy_beside_face").len(),
        1,
        "premise: the save says that he copies another player"
    );

    let input = sandbox.arg("co Spring");
    let output = sandbox.arg("loose");
    let run = sandbox.run(&["upgrade", &input, "--loose", "-o", &output]);
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    let mut without = sandbox.listing(&format!("loose/{sixth}"));
    without.retain(|path| path != "settings.toml");
    assert!(without.contains(&"fcl_hair.fmdl".to_owned()), "{without:?}");
    assert_eq!(without, with_save);
    let links: Vec<String> = sandbox
        .listing("loose/co Full Spring")
        .into_iter()
        .filter(|path| path.ends_with(".copy"))
        .collect();
    assert_eq!(links, [""; 0]);
    assert_eq!(lines_of(&run, "base_copy_"), [""; 0]);
}

// EU-SET-18
#[test]
fn a_link_to_a_player_of_the_saves_own_teams_is_reported() {
    let sandbox = Sandbox::new("set_copies_teammate");
    sandbox.write("co Spring/Boots/k0430 - Crocs/boots.model", b"model");
    sandbox.write("co Spring/Boots/k0430 - Crocs/boots.mtl", &mtl(&[]));
    sandbox.write(
        "co Spring/Faces/XXX10 - B/face.xml",
        b"<config><model level=\"0\" type=\"parts\" path=\"model/character/uniform/common/XXX/cap.model\" material=\"model/character/uniform/common/XXX/cap.mtl\"/></config>",
    );
    sandbox.write("co Spring/Common/cap.model", b"cap");
    sandbox.write("co Spring/Common/cap.mtl", &mtl(&[]));
    sandbox.save_edited("EDIT17", PesVersion::Pes17, |file| {
        for id in 71401..=71423 {
            wears(file, id, 0, 0);
        }
        wears(file, 71409, 430, 0);
        copies(file, 71409, 71402);
        copies(file, 71410, 7511);
        file.player_mut(71402).unwrap().name = "snuffy".to_owned();
        file.player_mut(71409).unwrap().name = "moonman".to_owned();
    });
    sandbox.complete_old("co Spring");

    let run = upgrade(&sandbox, "co Spring", "EDIT17");
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert_eq!(
        face_files(&sandbox, "co Full Spring"),
        ["09 - Crocs/71402.copy"]
    );
    assert!(
        sandbox
            .path("co Full Spring/Players/10 - B/face.xml")
            .is_file()
    );
    let mut lines = lines_of(&run, "base_copy_");
    lines.sort();
    assert_eq!(
        lines,
        [
            "- co Spring: Info base_copy_of_save_player (slot=09, name=moonman, id=71402, copied=snuffy, team=/co/)",
            "- co Spring: Warning base_copy_beside_face at Faces/XXX10 - B (id=7511)",
        ]
    );
    assert_eq!(lines_of(&run, "migration_"), ["- Info migration_clean"]);
}
