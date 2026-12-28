//! `compile`'s face folder for each player on PES 2021: none for a player folder holding
//! `ingame_face.toml` or a `.copy` link, whose models the face would take go to the player's
//! boots instead; a blank one, the bundled face diff alone, for every other player folder with
//! no face model; and a face file in a folder with no face model, which nothing uses, reported
//! by both commands.

use std::collections::BTreeMap;
use std::fs;

use pes_savefile::interchange::aesthetics_patch::{AestheticsPatch, PatchPlayer};
use pes_version::PesVersion;

use crate::common::Sandbox;
use crate::compile::{
    cpk_entries, pass_through_settings, pes_settings, pes21_settings, tracer_player_file,
};
use crate::models::{
    body_skl, boots_mesh_count, compile_clean, package_names, template, tracer_boots_mesh_count,
};
use crate::patch::read_patch;
use crate::prefox_faces::{
    card_materials, card_model, expected_face_xml, face_cpk, face_folder, nested_entries, small_dds,
};
use crate::{
    TEAM_COLORS_MISSING, assert_row_says, clean_model, clean_model_naming_in, findings_of,
    patch_written,
};

const BOOTS_05: &str = "Asset/model/character/boots/k0625/#Win/boots.fpk";
const FACE_05: &str = "Asset/model/character/face/real/71405/#Win/face.fpk";
const FACE_07: &str = "Asset/model/character/face/real/71407/#Win/face.fpk";

/// The CPK paths of `entries`.
fn paths(entries: &BTreeMap<String, Vec<u8>>) -> Vec<&str> {
    entries.keys().map(String::as_str).collect()
}

/// Asserts the face package at `path` in `entries` is the blank one: the bundled
/// `face_diff.bin` alone, with its `.fpkd` beside it.
pub(crate) fn assert_blank_face(entries: &BTreeMap<String, Vec<u8>>, path: &str) {
    assert_eq!(package_names(&entries[path]), ["face_diff.bin"], "{path}");
    let package = fpk::FpkFile::read(&entries[path]).unwrap();
    assert_eq!(
        package.get("face_diff.bin").unwrap(),
        template("face_diff.bin"),
        "{path}"
    );
    let fpkd = path.replace(".fpk", ".fpkd");
    assert!(entries.contains_key(&fpkd), "{fpkd}");
}

// TC-STR-20
#[test]
fn the_marker_s_old_spellings_are_an_error_and_the_folder_compiles_as_without_it() {
    let sandbox = Sandbox::new("face_marker_renamed");
    let export = "exports/co Midcup Renamed";
    for (slot, marker) in [
        ("05 - A", "ingame_face.toml"),
        ("06 - B", "ingame_face"),
        ("07 - C", "ingame_face.txt"),
    ] {
        sandbox.write(&format!("{export}/Players/{slot}/{marker}"), b"");
    }

    // `check` and `compile` report alike: each old spelling on its file alone, no disallowed
    // file, nothing on slot 05's `ingame_face.toml`.
    for args in [&["check"][..], &["compile", "--no-deploy"][..]] {
        let run = sandbox.run(&pes21_settings(&sandbox), args);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 1, "{args:?}: {lines:#?}");
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Renamed: Error ingame_face_marker_renamed [DropFile] at \
                    Players/06 - B/ingame_face ()"),
            "{args:?}: {lines:#?}"
        );
        assert!(
            lines.iter().any(|line| line
                == "co Midcup Renamed: Error ingame_face_marker_renamed [DropFile] at \
                    Players/07 - C/ingame_face.txt ()"),
            "{args:?}: {lines:#?}"
        );
        for line in &lines {
            assert!(
                !line.contains("file_type_disallowed") && !line.contains("05 - A"),
                "{args:?}: {lines:#?}"
            );
        }
    }
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let paths: Vec<&str> = entries.keys().map(String::as_str).collect();
    assert!(
        paths.iter().all(|path| !path.contains("/face/real/71405/")),
        "{paths:#?}"
    );
    assert_blank_face(
        &entries,
        "Asset/model/character/face/real/71406/#Win/face.fpk",
    );
    assert_blank_face(
        &entries,
        "Asset/model/character/face/real/71407/#Win/face.fpk",
    );
}

// TC-STR-22
#[test]
fn a_name_holding_the_legacy_kit_token_is_refused_once_on_its_outermost_name() {
    let sandbox = Sandbox::new("str_kit_token_old");
    let export = "exports/co Midcup Tokens";
    // Slot 05 holds a texture named with a legacy token; `Common/` a folder so named with
    // two textures and a model that does not parse in it; slot 06 two names that are no
    // token: capitals, and a `g` with no digit after it.
    let files = [
        "Players/05 - A/kit1_u0714p1.dds",
        "Common/u0XXXp0/a.dds",
        "Common/u0XXXp0/b.dds",
        "Players/06 - B/U0714P1.dds",
        "Players/06 - B/u0XXXg_back.dds",
    ];
    for file in files {
        sandbox.write(&format!("{export}/{file}"), &small_dds());
    }
    sandbox.write(
        &format!("{export}/Common/u0XXXp0/broken.model"),
        b"not a model",
    );
    for slot in ["05 - A", "06 - B"] {
        sandbox.write(
            &format!("{export}/Players/{slot}/face_high.fmdl"),
            &clean_model(),
        );
    }
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["check"]);

    // The whole list: the `Common/` folder is dropped alone, so no player falls with it and
    // no file below it is checked again (no `file_not_used`); slot 06 gets nothing.
    let lines = run.messages();
    assert_eq!(
        findings_of(&lines, "co Midcup Tokens"),
        [
            "Error kit_token_old [DropFolder] at Players/05 - A \
             (path=Players/05 - A/kit1_u0714p1.dds)",
            "Error kit_token_old [DropFolder] at Common/u0XXXp0 (path=Common/u0XXXp0)",
            "Info export_identified [Keep] (team=/co/, id=714)",
        ],
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 1, "{lines:#?}");

    // On PES 17 every `Common/` file is read, the folder's broken `.model` too: its own
    // finding is suppressed with the folder's drop, the only one at or below its path.
    let run = sandbox.run(&pes_settings(&sandbox, 17), &["check"]);
    let lines = run.messages();
    let below: Vec<&str> = findings_of(&lines, "co Midcup Tokens")
        .into_iter()
        .filter(|line| line.contains("Common/u0XXXp0"))
        .collect();
    assert_eq!(
        below,
        ["Error kit_token_old [DropFolder] at Common/u0XXXp0 (path=Common/u0XXXp0)"],
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
    // The finding's text says what the token looks like and names the upgrader that
    // respells it.
    assert_row_says(
        "kit_token_old",
        &[
            "`u0`, three letters or digits, then `p` or `g` and a digit",
            "export-upgrader upgrade",
        ],
    );
}

// TC-MOD-16
#[test]
fn under_ingame_face_no_face_is_built_and_a_model_the_face_would_take_is_the_boots() {
    let sandbox = Sandbox::new("face_ingame_reroute");
    let player = "exports/co Midcup Ingame/Players/05 - A";
    sandbox.write(&format!("{player}/ingame_face.toml"), b"");
    sandbox.write(
        &format!("{player}/torso.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    // A real skeleton that differs from the bundled PES 21 one.
    let custom = body_skl("pes19");
    assert_ne!(custom, body_skl("pes21"));
    sandbox.write(&format!("{player}/torso.skl"), &custom);
    sandbox.write(
        &format!("{player}/glove_l.fmdl"),
        &tracer_player_file("glove_l.fmdl"),
    );
    let glove_fpk = "Asset/model/character/glove/g0625/#Win/glove.fpk";

    // No `fmdl_fcl_hair_fallback` for `torso.fmdl`, and no `file_not_used` for `torso.skl`.
    let entries = compile_clean(
        &sandbox,
        "co Midcup Ingame",
        &[
            "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=glove_l.fmdl, count=2)",
            "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=torso.fmdl, count=1662)",
            "Info export_identified [Keep] (team=/co/, id=714)",
            TEAM_COLORS_MISSING,
        ],
    );

    assert_eq!(
        paths(&entries),
        [
            BOOTS_05,
            "Asset/model/character/boots/k0625/#Win/boots.fpkd",
            glove_fpk,
            "Asset/model/character/glove/g0625/#Win/glove.fpkd",
            "common/character0/model/character/uniform/team/UniColor.bin",
            "common/etc/TeamColor.bin",
            "common/render/symbol/player/71405.dds",
        ],
        "no face/real/71405/ path"
    );
    assert_eq!(
        package_names(&entries[BOOTS_05]),
        ["boots.fmdl", "boots.skl"]
    );
    let boots = fpk::FpkFile::read(&entries[BOOTS_05]).unwrap();
    assert_eq!(boots.get("boots.skl").unwrap(), custom);
    assert_eq!(package_names(&entries[glove_fpk]), ["glove_l.fmdl"]);
}

// TC-MOD-17
#[test]
fn under_ingame_face_a_boots_link_beside_a_boots_model_combines_and_a_plain_one_loads_the_shared_folder()
 {
    let sandbox = Sandbox::new("face_ingame_link");
    let export = "exports/co Midcup Linked";
    sandbox.write(&format!("{export}/Players/05 - A/ingame_face.toml"), b"");
    sandbox.write(
        &format!("{export}/Players/05 - A/kit_boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    sandbox.write(&format!("{export}/Players/05 - A/Crocs.boots"), b"");
    sandbox.write(&format!("{export}/Players/07 - B/Crocs.boots"), b"");
    sandbox.write(
        &format!("{export}/Boots/Crocs/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    let k0627 = "Asset/model/character/boots/k0627/#Win/boots.fpk";

    let entries = compile_clean(
        &sandbox,
        "co Midcup Linked",
        &[
            "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=kit_boots.fmdl, count=1662)",
            "Info fmdl_weights_not_normalized [Keep] at Boots/Crocs (file=boots.fmdl, count=1662)",
            "Info export_identified [Keep] (team=/co/, id=714)",
            TEAM_COLORS_MISSING,
            "Info link_combined [Keep] at Players/05 - A (link=Crocs.boots)",
            "Info fmdl_merged [Keep] at Players/05 - A (model=boots.fmdl)",
        ],
    );

    // Slot 07 has no marker: it gets the blank face; slot 05 none. Crocs keeps its own
    // output for slot 07, who alone links it plainly, under his own k0627: no shared id,
    // so no record.
    assert_eq!(
        paths(&entries),
        [
            BOOTS_05,
            "Asset/model/character/boots/k0625/#Win/boots.fpkd",
            k0627,
            "Asset/model/character/boots/k0627/#Win/boots.fpkd",
            "Asset/model/character/face/real/71407/#Win/face.fpk",
            "Asset/model/character/face/real/71407/#Win/face.fpkd",
            "common/character0/model/character/uniform/team/UniColor.bin",
            "common/etc/TeamColor.bin",
            "common/render/symbol/player/71405.dds",
            "common/render/symbol/player/71407.dds",
        ],
        "no face/real/71405/ path"
    );
    assert_eq!(
        boots_mesh_count(&entries, BOOTS_05),
        2 * tracer_boots_mesh_count(),
        "Crocs's meshes plus the local model's"
    );
    assert_eq!(boots_mesh_count(&entries, k0627), tracer_boots_mesh_count());
    assert_blank_face(&entries, FACE_07);
}

// TC-MOD-18
#[test]
fn under_ingame_face_an_empty_face_subfolder_is_ignored() {
    let sandbox = Sandbox::new("face_ingame_empty_face");
    let player = "exports/co Midcup Empty/Players/05 - A";
    sandbox.write(&format!("{player}/ingame_face.toml"), b"");
    sandbox.write(
        &format!("{player}/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    // Slot 07 of TC-MOD-19's export, an empty `face/` alone, shows such a folder is seen.
    fs::create_dir_all(sandbox.root.join(format!("{player}/face"))).unwrap();
    sandbox.complete("exports/co Midcup Empty");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(
        findings_of(&lines, "co Midcup Empty"),
        [
            "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)",
            "Info export_identified [Keep] (team=/co/, id=714)",
            TEAM_COLORS_MISSING,
        ]
    );
    // The last lines name the patch's and the CPK's paths, which hold the sandbox's own name.
    let (patch, findings) = lines.split_last().unwrap();
    assert_eq!(*patch, patch_written(&sandbox, "714"));
    let (last, findings) = findings.split_last().unwrap();
    assert!(last.starts_with("Info deploy_skipped_by_flag"), "{last}");
    assert!(
        findings.iter().all(|line| !line.contains("face/")),
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(
        paths(&entries),
        [
            BOOTS_05,
            "Asset/model/character/boots/k0625/#Win/boots.fpkd",
            "common/character0/model/character/uniform/team/UniColor.bin",
            "common/etc/TeamColor.bin",
            "common/render/symbol/player/71405.dds",
        ],
        "no face/real/71405/ path"
    );
    assert_eq!(
        package_names(&entries[BOOTS_05]),
        ["boots.fmdl", "boots.skl"]
    );
}

// TC-MOD-19
#[test]
fn a_player_folder_with_no_face_model_gets_the_blank_face() {
    let sandbox = Sandbox::new("face_blank");
    let export = "exports/co Midcup Blank";
    sandbox.write(
        &format!("{export}/Players/05 - A/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    // Slot 07 is an empty `face/` alone: without that folder the export holds nothing for
    // slot 07, so its face shows the empty folder is seen.
    fs::create_dir_all(sandbox.root.join(format!("{export}/Players/07 - B/face"))).unwrap();

    // Not `compile_clean`, whose portrait would give slot 07 a file.
    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    assert_eq!(
        findings_of(&run.messages(), "co Midcup Blank"),
        [
            "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)",
            "Info export_identified [Keep] (team=/co/, id=714)",
            TEAM_COLORS_MISSING,
        ]
    );
    assert_eq!(run.exit_code(), 0);
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert_eq!(
        paths(&entries),
        [
            BOOTS_05,
            "Asset/model/character/boots/k0625/#Win/boots.fpkd",
            FACE_05,
            "Asset/model/character/face/real/71405/#Win/face.fpkd",
            FACE_07,
            "Asset/model/character/face/real/71407/#Win/face.fpkd",
            "common/character0/model/character/uniform/team/UniColor.bin",
            "common/etc/TeamColor.bin",
        ]
    );
    assert_blank_face(&entries, FACE_05);
    assert_blank_face(&entries, FACE_07);
    assert_eq!(
        package_names(&entries[BOOTS_05]),
        ["boots.fmdl", "boots.skl"]
    );
}

// TC-MOD-32
#[test]
fn a_face_file_in_a_folder_with_no_face_model_is_not_used_and_reported() {
    let sandbox = Sandbox::new("face_file_not_used");
    let export = "exports/co Midcup Unused";
    // The tracer's `face_diff.bin`: a face diff the game reads, other than the bundled one.
    let own = tracer_player_file("face_diff.bin");
    assert_ne!(own, template("face_diff.bin"));
    for player in ["Players/05 - A", "Players/07 - B"] {
        sandbox.write(
            &format!("{export}/{player}/boots.fmdl"),
            &tracer_player_file("boots.fmdl"),
        );
        sandbox.write(&format!("{export}/{player}/face_diff.bin"), &own);
    }
    sandbox.write(&format!("{export}/Players/07 - B/ingame_face.toml"), b"");
    sandbox.complete(export);
    let validated = [
        "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)",
        "Info fmdl_weights_not_normalized [Keep] at Players/07 - B (file=boots.fmdl, count=1662)",
        "Info export_identified [Keep] (team=/co/, id=714)",
        "Info face_file_not_used [Keep] at Players/05 - A (file=face_diff.bin)",
        "Info face_file_not_used [Keep] at Players/07 - B (file=face_diff.bin)",
    ];

    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    assert_eq!(
        findings_of(&check.messages(), "co Midcup Unused"),
        validated
    );
    assert_eq!(check.exit_code(), 0);
    let entries = compile_clean(
        &sandbox,
        "co Midcup Unused",
        &[&validated[..], &[TEAM_COLORS_MISSING]].concat(),
    );

    assert_eq!(
        paths(&entries),
        [
            BOOTS_05,
            "Asset/model/character/boots/k0625/#Win/boots.fpkd",
            "Asset/model/character/boots/k0627/#Win/boots.fpk",
            "Asset/model/character/boots/k0627/#Win/boots.fpkd",
            FACE_05,
            "Asset/model/character/face/real/71405/#Win/face.fpkd",
            "common/character0/model/character/uniform/team/UniColor.bin",
            "common/etc/TeamColor.bin",
            "common/render/symbol/player/71405.dds",
            "common/render/symbol/player/71407.dds",
        ],
        "no face/real/71407/ path"
    );
    assert_blank_face(&entries, FACE_05);
}

// TC-MOD-32, TC-MOD-39
#[test]
fn a_link_to_a_face_folder_holding_textures_alone_gives_no_face() {
    let sandbox = Sandbox::new("face_link_textures_only");
    let export = "exports/co Midcup Unused";
    let player = format!("{export}/Players/05 - A");
    let own = tracer_player_file("face_diff.bin");
    assert_ne!(own, template("face_diff.bin"));
    sandbox.write(
        &format!("{player}/boots.fmdl"),
        &tracer_player_file("boots.fmdl"),
    );
    sandbox.write(&format!("{player}/face_diff.bin"), &own);
    sandbox.write(&format!("{player}/Round.face"), b"");
    // A texture source, not a face: the player's own diff has no face model to go with.
    sandbox.write(&format!("{export}/Faces/Round/skin.dds"), &small_dds());
    sandbox.complete(export);
    let validated = [
        "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)",
        "Info export_identified [Keep] (team=/co/, id=714)",
        "Info face_file_not_used [Keep] at Players/05 - A (file=face_diff.bin)",
    ];

    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    assert_eq!(
        findings_of(&check.messages(), "co Midcup Unused"),
        validated
    );
    assert_eq!(check.exit_code(), 0);
    // The link is still reported as combining: the folder's textures are a source of his.
    let link_combined = "Info link_combined [Keep] at Players/05 - A (link=Round.face)";
    let entries = compile_clean(
        &sandbox,
        "co Midcup Unused",
        &[&validated[..], &[TEAM_COLORS_MISSING, link_combined]].concat(),
    );
    assert_blank_face(&entries, FACE_05);

    // On PES 17 his boots model would be a part of his face, so he holds the diff and the
    // link alone there.
    fs::remove_file(sandbox.root.join(format!("{player}/boots.fmdl"))).unwrap();
    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);
    let lines = run.messages();
    assert_eq!(
        findings_of(&lines, "co Midcup Unused"),
        [
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info face_file_not_used [Keep] at Players/05 - A (file=face_diff.bin)",
            TEAM_COLORS_MISSING,
            link_combined,
        ],
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    assert_eq!(names, ["dummy.mtl", "face.xml", "oral_dummy_win32.model"]);
    assert_eq!(
        face[&format!("{folder}face.xml")],
        expected_face_xml(
            &[("face_neck", "./oral_dummy_*.model", "./dummy.mtl", None)],
            &template("face_diff.bin")
        )
    );
}

/// What a compile gives of the export `co Midcup Alike`.
struct Compiled {
    exit_code: u8,
    /// The export's findings.
    findings: Vec<String>,
    /// The CPK's entries by path.
    entries: BTreeMap<String, Vec<u8>>,
    patch: AestheticsPatch,
}

/// Compiles for PES `version`, in the sandbox `<name>_<version>_<asked>`, an export holding
/// `files` by path, with the empty file `asked` (none for `""`) in each of its player folders.
fn compiled(name: &str, version: u8, files: &[(&str, Vec<u8>)], asked: &str) -> Compiled {
    let sandbox = Sandbox::new(&format!("{name}_{version}_{asked}"));
    let export = "exports/co Midcup Alike";
    for (path, bytes) in files {
        sandbox.write(&format!("{export}/{path}"), bytes);
        if path.starts_with("Players/") && !asked.is_empty() {
            let folder: Vec<&str> = path.split('/').take(2).collect();
            sandbox.write(&format!("{export}/{}/{asked}", folder.join("/")), b"");
        }
    }
    let pes = PesVersion::from_number(version.into()).unwrap();
    sandbox.complete_for(export, pes, &[]);
    let run = sandbox.run(
        &pes_settings(&sandbox, version),
        &["compile", "--no-deploy"],
    );
    let lines = run.messages();
    Compiled {
        exit_code: run.exit_code(),
        findings: findings_of(&lines, "co Midcup Alike")
            .into_iter()
            .map(str::to_owned)
            .collect(),
        entries: cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk")),
        patch: read_patch(&sandbox),
    }
}

/// Asserts a compile for PES `version` of `files` gives the same findings and the same CPK
/// entries, no face among them, whether each player folder holds an `ingame_face.toml` or a
/// `.copy` link. With neither, slot 05 has a face. Returns the compile with the link.
fn assert_compiled_alike(name: &str, version: u8, files: &[(&str, Vec<u8>)]) -> Compiled {
    let own = compiled(name, version, files, "");
    let marked = compiled(name, version, files, "ingame_face.toml");
    let linked = compiled(name, version, files, "101334.copy");
    // On PES 17 a face is a CPK of its own (`71405.cpk`), on PES 21 a folder.
    let holds = |compiled: &Compiled, face: &str| {
        let paths = paths(&compiled.entries);
        paths.iter().any(|path| path.contains(face))
    };
    assert!(
        holds(&own, "/face/real/71405"),
        "the premise, PES {version}"
    );
    assert!(!holds(&linked, "/face/real/"), "PES {version}");
    assert_eq!(linked.exit_code, 0, "{:#?}", linked.findings);
    assert_eq!(linked.findings, marked.findings, "PES {version}");
    assert_eq!(
        paths(&linked.entries),
        paths(&marked.entries),
        "PES {version}"
    );
    for (path, bytes) in &linked.entries {
        assert!(*bytes == marked.entries[path], "PES {version}: {path}");
    }
    linked
}

/// The files of a player folder holding a model of no part's name (`torso`), a boots model and
/// a glove, and no face, in the format PES `version` reads natively.
fn torso_boots_and_glove(version: u8) -> Vec<(&'static str, Vec<u8>)> {
    if version == 21 {
        return vec![
            (
                "Players/05 - A/torso.fmdl",
                tracer_player_file("boots.fmdl"),
            ),
            (
                "Players/05 - A/boots.fmdl",
                tracer_player_file("boots.fmdl"),
            ),
            (
                "Players/05 - A/glove_l.fmdl",
                tracer_player_file("glove_l.fmdl"),
            ),
        ];
    }
    vec![
        ("Players/05 - A/torso.model", card_model()),
        ("Players/05 - A/torso.mtl", card_materials()),
        ("Players/05 - A/boots.model", card_model()),
        ("Players/05 - A/boots.mtl", card_materials()),
        ("Players/05 - A/glove_l.model", card_model()),
        ("Players/05 - A/glove_l.mtl", card_materials()),
        ("Players/05 - A/skin.dds", small_dds()),
    ]
}

// TC-MOD-112
#[test]
fn a_copy_link_builds_no_face_folder_and_sends_the_models_to_the_boots() {
    for version in [21, 17] {
        let files = torso_boots_and_glove(version);

        let linked = assert_compiled_alike("face_copy", version, &files);

        // Both models are in the one package of his boots.
        let merged = if version == 21 {
            "Info fmdl_merged [Keep] at Players/05 - A (model=boots.fmdl)"
        } else {
            "Info model_merged [Keep] at Players/05 - A (model=boots.model)"
        };
        assert!(
            linked.findings.iter().any(|line| line == merged),
            "PES {version}: {:?}",
            linked.findings
        );
        let entry = &linked.patch.teams[0].players[&5];
        assert_eq!(entry.base_copy_id, Some(101334), "PES {version}");
        assert_eq!(entry.boots_id, Some(625), "PES {version}");
        assert_eq!(entry.gloves_id, Some(625), "PES {version}");
        assert!(entry.appearance.is_some(), "PES {version}");

        // His `settings.toml` refused: the copy and the IDs his models get are kept.
        let mut refused = files;
        refused.push(("Players/05 - A/settings.toml", b"name = 5\n".to_vec()));
        let refused = compiled("face_copy_refused", version, &refused, "101334.copy");
        let expected = PatchPlayer {
            appearance: None,
            ..entry.clone()
        };
        assert_eq!(
            refused.patch.teams[0].players[&5], expected,
            "PES {version}"
        );
    }
}

// The cases beyond the scenario's own folder in which a player with no face folder is packed,
// read or reported otherwise than one with his own, a folder each.
// TC-MOD-112
#[test]
fn a_copy_link_sends_every_file_where_ingame_face_toml_does() {
    let two_parts_naming_one_missing_texture =
        clean_model_naming_in("dummy_nrm.dds", "missing.dds", "./");
    let fox = [
        torso_boots_and_glove(21),
        vec![
            // Textures alone: no package reads them.
            ("Players/06 - B/skin.dds", tracer_player_file("shirt.dds")),
            // Two parts of one package, so the texture is reported once.
            (
                "Players/07 - C/torso.fmdl",
                two_parts_naming_one_missing_texture.clone(),
            ),
            (
                "Players/07 - C/boots.fmdl",
                two_parts_naming_one_missing_texture,
            ),
            // A model that is a boots part combines with the boots folder he links.
            (
                "Players/08 - D/torso.fmdl",
                tracer_player_file("boots.fmdl"),
            ),
            ("Players/08 - D/Crocs.boots", Vec::new()),
            ("Boots/Crocs/boots.fmdl", tracer_player_file("boots.fmdl")),
        ],
    ]
    .concat();
    let linked = assert_compiled_alike("face_copy_sites", 21, &fox);
    for finding in [
        "Warning file_not_used [Keep] at Players/06 - B (file=skin.dds)",
        "Warning fmdl_texture_not_found [Keep] at Players/07 - C (model=boots.fmdl, texture=./missing.dds)",
        "Info link_combined [Keep] at Players/08 - D (link=Crocs.boots)",
    ] {
        assert!(
            linked.findings.iter().any(|line| line == finding),
            "{finding}: {:#?}",
            linked.findings
        );
    }

    let pre_fox = [
        torso_boots_and_glove(17),
        vec![
            ("Players/06 - B/skin.dds", small_dds()),
            // His only model is a `Common/` one: a part of his boots, for which his texture is
            // packed.
            ("Players/07 - C/legs.model.common", Vec::new()),
            ("Players/07 - C/skin.dds", small_dds()),
            ("Common/legs.model", card_model()),
            ("Common/legs.mtl", card_materials()),
            ("Common/skin.dds", small_dds()),
            // A model per kit, of which only the first is a boots part: the second is not read.
            ("Players/08 - D/pants_kit1.model", card_model()),
            ("Players/08 - D/pants_kit1.mtl", card_materials()),
            ("Players/08 - D/pants_kit2.model", b"not a model".to_vec()),
            ("Players/08 - D/skin.dds", small_dds()),
            // A boots model combines with the boots folder he links, and with no face to name its
            // models a `face.xml` is not read.
            ("Players/09 - E/boots.model", card_model()),
            ("Players/09 - E/boots.mtl", card_materials()),
            ("Players/09 - E/skin.dds", small_dds()),
            ("Players/09 - E/face.xml", b"not an xml".to_vec()),
            ("Players/09 - E/Crocs.boots", Vec::new()),
            ("Boots/Crocs/boots.model", card_model()),
            ("Boots/Crocs/boots.mtl", card_materials()),
            ("Boots/Crocs/skin.dds", small_dds()),
        ],
    ]
    .concat();
    let linked = assert_compiled_alike("face_copy_sites", 17, &pre_fox);
    for finding in [
        "Warning file_not_used [Keep] at Players/06 - B (file=skin.dds)",
        "Warning kit_variant_model_left_out [Keep] at Players/08 - D (model=pants_kitN.model, used=pants_kit1.model)",
        "Info face_file_not_used [Keep] at Players/09 - E (file=face.xml)",
        "Info link_combined [Keep] at Players/09 - E (link=Crocs.boots)",
    ] {
        assert!(
            linked.findings.iter().any(|line| line == finding),
            "{finding}: {:#?}",
            linked.findings
        );
    }
    let entries = paths(&linked.entries);
    for path in [
        "common/character0/model/character/boots/k0627/boots.model",
        "common/character1/model/character/uniform/common/714/07 - C/skin.dds",
    ] {
        assert!(entries.contains(&path), "{path}: {entries:#?}");
    }
}

// The check resolves the export's team, so it knows slot 05's own id. A link kept out of its
// place is reported as that alone, not as a file nothing reads too.
// TC-STR-21
#[test]
fn check_reports_a_copy_link_to_the_player_s_own_id_and_one_in_a_subfolder() {
    let sandbox = Sandbox::new("face_copy_check");
    let export = "exports/co Midcup Links";
    for path in [
        "05 - A/71405.copy",
        "06 - B/71402.copy",
        "07 - C/parts/7511.copy",
    ] {
        sandbox.write(&format!("{export}/Players/{path}"), b"");
    }
    sandbox.complete(export);

    let run = sandbox.run(&pass_through_settings(&sandbox), &["check"]);

    let lines = run.messages();
    assert_eq!(
        findings_of(&lines, "co Midcup Links"),
        [
            "Error copy_link_id_invalid [DropFolder] at Players/05 - A (link=71405.copy)",
            "Error file_type_disallowed [PassedThrough] at Players/07 - C (file=parts/7511.copy, case=place)",
            "Info export_identified [Keep] (team=/co/, id=714)",
        ],
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
}
