//! The `aesthetics_patch.toml` `compile` writes to the output folder on every engine
//! (`spec/pes_savefile/operations.md` "Aesthetics patch"): the players' resolved looks and boots
//! and gloves IDs, a `write_names` export's names, the `.bak` an earlier patch is moved to when
//! the run holds none, and `patch_write_failed` aborting the run.

use std::collections::BTreeMap;
use std::fs;

use pes_savefile::interchange::aesthetics_patch::AestheticsPatch;
use pes_savefile::settings_toml::PlayerSettings;
use pes_version::PesVersion;

use crate::common::Sandbox;
use crate::compile::{pes_settings, pes21_settings, tracer_kit};
use crate::fox_user_xml::{card_binding, set_defining, set_on_shader};
use crate::models::conflicting_boots;
use crate::prefox_faces::{card_model, materials_naming, materials_with_texture, small_dds};
use crate::prefox_user_xml::face_xml;
use crate::{clean_model, clean_model_naming_in};

/// The patch in `sandbox`'s output folder, parsed back.
pub(crate) fn read_patch(sandbox: &Sandbox) -> AestheticsPatch {
    let text = fs::read_to_string(sandbox.root.join("output/aesthetics_patch.toml")).unwrap();
    AestheticsPatch::parse(&text).unwrap()
}

// TC-SAV-06
#[test]
fn a_run_holding_no_patch_moves_an_earlier_one_aside_to_bak() {
    let sandbox = Sandbox::new("patch_bak");
    let earlier = b"# an earlier run's patch\npes_version = 21\n";
    sandbox.write("output/aesthetics_patch.toml", earlier);
    // An older backup, which the move aside replaces.
    sandbox.write("output/aesthetics_patch.toml.bak", b"# an older backup\n");
    let export = "exports/co Full KitsOnly";
    sandbox.write(&format!("{export}/Kits/p1/kit.dds"), &tracer_kit());
    sandbox.write(
        &format!("{export}/Kits/p1/colors.txt"),
        b"#0a1b2c\n#d4e5f6\n",
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        !lines.iter().any(|line| line.contains("patch_written")),
        "{lines:#?}"
    );
    let patch = sandbox.root.join("output/aesthetics_patch.toml");
    let bak = sandbox.root.join("output/aesthetics_patch.toml.bak");
    assert!(!patch.exists(), "no patch is written");
    assert_eq!(
        fs::read(&bak).unwrap().as_slice(),
        earlier,
        "the earlier one is now the .bak"
    );
}

/// Compiles a `Midcup` export whose only player folder, mapped to two slots, has the
/// `settings.toml` `settings` and a boots task that fails, and returns the run's lines: a run
/// that emits no entry writes nothing
/// (`spec/team_compiler/pipeline.md` "Output"), and a patch that settles to nothing emits none
/// either, so the previous CPK and the previous patch stay, no `.bak` turning over.
fn compile_a_player_whose_only_task_fails(name: &str, settings: &[u8]) -> Vec<String> {
    let sandbox = Sandbox::new(name);
    let previous_cpk = b"the previous CPK";
    let previous_patch = b"the previous patch";
    sandbox.write("output/4cc_99_test.cpk", previous_cpk);
    sandbox.write("output/aesthetics_patch.toml", previous_patch);
    let folder = "exports/co Midcup Settle/Players/A";
    sandbox.write("exports/co Midcup Settle/players.txt", b"05 A\n07 A\n");
    // His `ingame_face.toml` keeps the blank face out, so the failed task is the
    // folder's whole work — two boots parts, one paired with a skeleton posing a
    // bone differently and one without, are `skl_merge_conflict`.
    sandbox.write(&format!("{folder}/settings.toml"), settings);
    sandbox.write(
        &format!("{folder}/ingame_face.toml"),
        b"iris_color = \"blue\"\n",
    );
    conflicting_boots(&sandbox, folder);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 1, "{lines:#?}");
    let failed = "co Midcup Settle: Error skl_merge_conflict [DropPart] at \
            Players/A (skeleton=differs, parts=boots.fmdl, kit_boots.fmdl, part=boots)";
    assert!(
        lines.iter().any(|line| line == failed),
        "{failed}: {lines:#?}"
    );
    assert!(
        lines.iter().all(|line| !line.contains("patch_written")),
        "{lines:#?}"
    );
    assert_eq!(
        run.complete().skipped_folders,
        1,
        "nothing of his is compiled"
    );
    let output = sandbox.root.join("output");
    assert_eq!(
        fs::read(output.join("4cc_99_test.cpk")).unwrap().as_slice(),
        previous_cpk,
        "the previous CPK byte-identical"
    );
    assert_eq!(
        fs::read(output.join("aesthetics_patch.toml"))
            .unwrap()
            .as_slice(),
        previous_patch,
        "the previous patch byte-identical"
    );
    assert!(
        !output.join("aesthetics_patch.toml.bak").exists(),
        "no .bak"
    );
    assert!(
        !output.join(".staging").exists(),
        "the staging went with the run"
    );
    lines
}

// All the patch has for either slot is the boots task's ID: a wrong-type key refuses the
// `settings.toml`, holding the whole look back.
// TC-SAV-22, ST-CLI-03
#[test]
fn a_patch_that_settles_to_nothing_leaves_the_previous_cpk_and_patch_alone() {
    let lines = compile_a_player_whose_only_task_fails("patch_settles_nothing", b"name = 5\n");
    let expected = "co Midcup Settle: Error settings_toml_invalid [DropFile] at \
        Players/A/settings.toml (file=settings.toml, error=name: expected true or a string)";
    assert!(
        lines.iter().any(|line| line == expected),
        "{expected}: {lines:#?}"
    );
}

// The scenario's player with a `settings.toml` that is read.
// TC-SAV-22
#[test]
fn a_run_whose_only_player_failed_writes_no_cpk_for_his_look() {
    let settings = b"[appearance.motion]\nhunching_dribbling = 2\n";
    let lines = compile_a_player_whose_only_task_fails("patch_only_player_failed", settings);
    assert!(
        lines
            .iter()
            .all(|line| !line.contains("settings_toml_invalid")),
        "the premise, his settings are read: {lines:#?}"
    );
}

/// TC-SAV-19's PES 17 export, `co Full Old` (both halves', the patch's and the savefile's),
/// completed for PES 17: slot 05's `settings.toml` (`boots_id = 12`, `skin_color = "olive"`,
/// a motion key), and his link to `Boots/Crocs/`, a `.model` with its `.mtl` and texture.
/// Returns the export's folder and the `settings.toml` text.
pub(crate) fn pes17_crocs_export(sandbox: &Sandbox) -> (&'static str, &'static str) {
    let export = "exports/co Full Old";
    let toml = "boots_id = 12\n[appearance]\nskin_color = \"olive\"\n[appearance.motion]\nhunching_dribbling = 2\n";
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        toml.as_bytes(),
    );
    sandbox.write(&format!("{export}/Players/05 - A/Crocs.boots"), b"");
    let crocs = format!("{export}/Boots/Crocs");
    sandbox.write(&format!("{crocs}/boots.model"), &card_model());
    sandbox.write(&format!("{crocs}/boots.mtl"), &materials_naming("crocs"));
    sandbox.write(&format!("{crocs}/crocs.dds"), &small_dds());
    sandbox.complete_for(export, PesVersion::Pes17, &[]);
    (export, toml)
}

/// A `write_names` export: `players.txt` mapping `Snuffy` to slot 05 and `Sharer` to 06 and
/// 08, `Snuffy` taking his name from the folder and `Sharer` setting its own.
pub(crate) fn write_names_export(sandbox: &Sandbox, export: &str, snuffy: &str, sharer: &str) {
    sandbox.write(&format!("{export}/write_names"), b"");
    sandbox.write(
        &format!("{export}/players.txt"),
        b"05 Snuffy\n06 Sharer\n08 Sharer\n",
    );
    sandbox.write(
        &format!("{export}/Players/Snuffy/settings.toml"),
        snuffy.as_bytes(),
    );
    sandbox.write(
        &format!("{export}/Players/Sharer/settings.toml"),
        sharer.as_bytes(),
    );
}

// The patch half of the write_names run (the savefile half is `savefile.rs`'s).
// TC-SAV-02
#[test]
fn a_write_names_export_s_names_reach_the_patch_shared_ones_warned() {
    let sandbox = Sandbox::new("patch_write_names");
    write_names_export(
        &sandbox,
        "exports/co Full Auto",
        "name = true\nshirt_name = \"SNUFFY\"\n",
        "name = \"Shared\"\n",
    );
    sandbox.complete("exports/co Full Auto");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().any(|line| line
            == "co Full Auto: Warning settings_toml_name_shared [Keep] at Players/Sharer ()"),
        "{lines:#?}"
    );
    let patch = read_patch(&sandbox);
    let [team] = patch.teams.as_slice() else {
        panic!("one [[teams]] entry: {:?}", patch.teams)
    };
    assert_eq!(team.id, 714);
    let snuffy = &team.players[&5];
    assert_eq!(snuffy.name.as_deref(), Some("Snuffy"), "name = true's");
    assert_eq!(snuffy.shirt_name.as_deref(), Some("SNUFFY"));
    for slot in [6u8, 8] {
        assert_eq!(
            team.players[&slot].name.as_deref(),
            Some("Shared"),
            "slot {slot} carries the shared folder's name"
        );
    }
}

// The patch half (the savefile half is `savefile.rs`'s).
// TC-SAV-03
#[test]
fn a_name_the_field_refuses_is_dropped_and_warned() {
    let sandbox = Sandbox::new("patch_name_invalid");
    let export = "exports/co Full Auto";
    sandbox.write(&format!("{export}/write_names"), b"");
    // Longer than the PES 21 name field (61 bytes).
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        format!("name = \"{}\"\n", "a".repeat(70)).as_bytes(),
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().any(|line| line
            == "co Full Auto: Warning settings_name_invalid [Keep] at \
                Players/05 - A (key=name)"),
        "{lines:#?}"
    );
    let patch = read_patch(&sandbox);
    let player = &patch.teams[0].players[&5];
    assert_eq!(player.name, None, "the refused name is not written");
}

// `check` reports the two name findings `compile` does: the names rule is the one planning
// builds the patch with.
// TC-SAV-13
#[test]
fn check_reports_the_name_findings_compile_does() {
    let sandbox = Sandbox::new("patch_names_check");
    write_names_export(
        &sandbox,
        "exports/co Full Auto",
        &format!("name = \"{}\"\n", "a".repeat(70)),
        "name = \"Shared\"\n",
    );
    let name_findings = |lines: &[String]| -> Vec<String> {
        lines
            .iter()
            .filter(|line| {
                line.contains("settings_toml_name_shared") || line.contains("settings_name_invalid")
            })
            .cloned()
            .collect()
    };

    let check = sandbox.run(&pes21_settings(&sandbox), &["check"]);
    let compile = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let findings = name_findings(&check.messages());
    assert_eq!(findings, name_findings(&compile.messages()));
    for expected in [
        "co Full Auto: Warning settings_toml_name_shared [Keep] at Players/Sharer ()",
        "co Full Auto: Warning settings_name_invalid [Keep] at Players/Snuffy (key=name)",
    ] {
        assert!(
            findings.iter().any(|line| line == expected),
            "{findings:#?}"
        );
    }
}

// The patch half (the savefile half is `savefile.rs`'s): the patch is written on PES 17
// too — its `pes_version` the target's, 71405's entry holding his resolved look and the
// ID the linked boots folder takes under his slot's own, the authored stock ID losing
// to it.
// TC-SAV-19
#[test]
fn a_pre_fox_compile_writes_the_patch_his_look_and_the_linked_boots_id() {
    let sandbox = Sandbox::new("patch_prefox");
    let (_, toml) = pes17_crocs_export(&sandbox);

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().any(|line| line
            == "co Full Old: Warning settings_model_id_conflict [Keep] at \
                Players/05 - A (key=boots_id)"),
        "{lines:#?}"
    );
    let written = format!(
        "Info patch_written [Keep] (path={}, teams=714)",
        sandbox.display("output/aesthetics_patch.toml")
    );
    assert!(lines.contains(&written), "{lines:#?}");
    let patch = read_patch(&sandbox);
    assert_eq!(patch.pes_version, PesVersion::Pes17);
    let [team] = patch.teams.as_slice() else {
        panic!("one [[teams]] entry: {:?}", patch.teams)
    };
    let player = &team.players[&5];
    assert_eq!(
        player.boots_id,
        Some(625),
        "the linked folder's ID under his slot's own, not the authored 12"
    );
    assert_eq!(
        player.gloves_id,
        Some(0),
        "the Full export's markerless default"
    );
    assert_eq!(player.name, None, "no marker, no name");
    let expected = PlayerSettings::parse(toml)
        .unwrap()
        .appearance
        .resolved(PesVersion::Pes17);
    assert_eq!(
        player.appearance.as_ref(),
        Some(&expected),
        "every key of PES 17's schema, the settings.toml's or the template's"
    );
}

// The patch half with no `write_names` marker (the savefile half is `savefile.rs`'s): no
// name is written, the whole look is (his settings.toml's resolved, every other key the
// template's), the header names the CPK and the version.
// TC-SAV-18
#[test]
fn a_plain_export_s_patch_holds_his_look_and_no_name() {
    let sandbox = Sandbox::new("patch_plain");
    let export = "exports/co Full Plain";
    // A name longer than PES 21's field: unused without the marker, so not checked either. No
    // finding reports the names of an export without it.
    let toml = format!(
        "name = \"{}\"\nshirt_name = \"SOME\"\n[appearance.motion]\nhunching_dribbling = 2\n",
        "a".repeat(70)
    );
    sandbox.write(
        &format!("{export}/Players/05 - A/settings.toml"),
        toml.as_bytes(),
    );
    sandbox.complete(export);

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines
            .iter()
            .all(|line| !line.contains(" settings_name_invalid")
                && !line.contains(" settings_toml_name_shared")),
        "no name finding without the marker: {lines:#?}"
    );
    let written = format!(
        "Info patch_written [Keep] (path={}, teams=714)",
        sandbox.display("output/aesthetics_patch.toml")
    );
    assert!(lines.contains(&written), "{lines:#?}");
    let patch = read_patch(&sandbox);
    assert_eq!(patch.pes_version, PesVersion::Pes21);
    assert_eq!(patch.cpks, ["4cc_99_test.cpk"], "the run's CPK");
    let [team] = patch.teams.as_slice() else {
        panic!("one [[teams]] entry: {:?}", patch.teams)
    };
    assert_eq!(team.id, 714);
    assert_eq!(team.name, "/co/");
    let player = &team.players[&5];
    assert_eq!(player.name, None, "no marker, no name");
    assert_eq!(player.shirt_name, None);
    let expected = PlayerSettings::parse(&toml)
        .unwrap()
        .appearance
        .resolved(PesVersion::Pes21);
    assert_eq!(
        player.appearance.as_ref(),
        Some(&expected),
        "every key of the version's schema, the settings.toml's or the template's"
    );
}

/// Writes the player folder `player`'s `settings.toml` with the star rating `rating`, and his
/// FPC marker `fpc` (`fpc_on`, `fpc_off`) when given.
fn write_rated_player(sandbox: &Sandbox, player: &str, rating: &str, fpc: Option<&str>) {
    sandbox.write(
        &format!("{player}/settings.toml"),
        format!("[appearance.presentation]\nstar_rating = {rating}\n").as_bytes(),
    );
    if let Some(marker) = fpc {
        sandbox.write(&format!("{player}/{marker}"), b"");
    }
}

/// Writes into `folder` the textures the star rating tests' models name: `skin.dds`, and
/// `shirt.dds` for one kit.
fn write_star_textures(sandbox: &Sandbox, folder: &str) {
    for texture in ["skin.dds", "kit1/shirt.dds"] {
        sandbox.write(&format!("{folder}/{texture}"), &small_dds());
    }
}

/// Completes `export`, compiles it for PES 21 with no Error, and gives the star rating the
/// patch holds for each slot.
fn patched_stars(sandbox: &Sandbox, export: &str) -> BTreeMap<u8, Option<u8>> {
    sandbox.complete(export);
    let run = sandbox.run(&pes21_settings(sandbox), &["compile", "--no-deploy"]);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    assert!(
        lines.iter().all(|line| !line.contains("Error ")),
        "{lines:#?}"
    );
    let patch = read_patch(sandbox);
    let [team] = patch.teams.as_slice() else {
        panic!("one [[teams]] entry: {:?}", patch.teams)
    };
    assert_eq!(team.id, 714);
    team.players
        .iter()
        .map(|(slot, player)| {
            let look = player.appearance.as_ref().expect("his look");
            (*slot, look.presentation.star)
        })
        .collect()
}

// TC-SAV-23
#[test]
fn an_fpc_player_whose_models_show_no_kit_gets_star_0() {
    let sandbox = Sandbox::new("patch_star");
    let export = "exports/co Midcup Star";
    let mut expected = BTreeMap::new();
    for (slot, name, directory, fpc, rating, star) in [
        (5, "skin.dds", "./", Some("fpc_on"), "7", 0),
        (6, "shirt.dds", "./kitN/", Some("fpc_on"), "7", 7),
        (7, "team_kit.dds", "./", Some("fpc_on"), "7", 7),
        (8, "skin.dds", "./", Some("fpc_on"), "7", 7),
        (9, "skin.dds", "./", Some("fpc_on"), "-7", 7),
        (10, "skin.dds", "./", None, "7", 7),
        (11, "skin.dds", "./", Some("fpc_off"), "7", 7),
        (12, "skin.dds", "./", Some("fpc_on"), "7", 0),
    ] {
        let player = format!("{export}/Players/{slot:02} - A");
        write_rated_player(&sandbox, &player, rating, fpc);
        write_star_textures(&sandbox, &player);
        sandbox.write(
            &format!("{player}/face_high.fmdl"),
            &clean_model_naming_in("team_kit.dds", name, directory),
        );
        expected.insert(slot, Some(star));
    }
    // What slot 08's own model lacks, his linked boots have, and slot 12's have not.
    for (slot, boots, directory, held) in [
        (8, "Socks", "./kitN/", "kit1/sock.dds"),
        (12, "Plain", "./", "sock.dds"),
    ] {
        sandbox.write(
            &format!("{export}/Players/{slot:02} - A/{boots}.boots"),
            b"",
        );
        let folder = format!("{export}/Boots/{boots}");
        sandbox.write(
            &format!("{folder}/boots.fmdl"),
            &clean_model_naming_in("team_kit.dds", "sock.dds", directory),
        );
        sandbox.write(&format!("{folder}/{held}"), &small_dds());
    }

    assert_eq!(patched_stars(&sandbox, export), expected);
}

// Beside slot 05, whose model uses `kitN/shirt.dds`, slot 06's twin of it uses `skin.dds`.
// TC-SAV-23
#[test]
fn a_model_with_an_mtl_and_a_linked_common_model_show_the_kit_too() {
    for (name, common, extension) in [
        ("patch_star_mtl", false, "model"),
        ("patch_star_common_fmdl", true, "fmdl"),
        ("patch_star_common_mtl", true, "model"),
    ] {
        let sandbox = Sandbox::new(name);
        let export = "exports/co Midcup Star";
        for (slot, stem, texture, directory) in [
            (5, "cap", "shirt.dds", "./kitN/"),
            (6, "mask", "skin.dds", "./"),
        ] {
            let player = format!("{export}/Players/{slot:02} - A");
            write_rated_player(&sandbox, &player, "7", Some("fpc_on"));
            let home = if common {
                sandbox.write(&format!("{player}/{stem}.{extension}.common"), b"");
                format!("{export}/Common")
            } else {
                player
            };
            write_star_textures(&sandbox, &home);
            let model = if extension == "model" {
                sandbox.write(
                    &format!("{home}/{stem}.mtl"),
                    &materials_with_texture(&format!("{directory}{texture}")),
                );
                card_model()
            } else {
                clean_model_naming_in("team_kit.dds", texture, directory)
            };
            sandbox.write(&format!("{home}/{stem}.{extension}"), &model);
        }

        assert_eq!(
            patched_stars(&sandbox, export),
            BTreeMap::from([(5, Some(7)), (6, Some(0))]),
            "{name}"
        );
    }
}

// TC-SAV-23
#[test]
fn a_missing_material_that_the_game_shows_as_the_kit_shows_the_kit() {
    let sandbox = Sandbox::new("patch_star_missing_material");
    let export = "exports/co Midcup Star";
    for (slot, xml_type, material) in [
        (5, "shirt", "other"),
        (6, "parts", "other"),
        (7, "shirt", "card"),
    ] {
        let player = format!("{export}/Players/{slot:02} - A");
        write_rated_player(&sandbox, &player, "7", Some("fpc_on"));
        write_star_textures(&sandbox, &player);
        sandbox.write(&format!("{player}/cap.model"), &card_model());
        sandbox.write(
            &format!("{player}/cap.mtl"),
            &set_defining(material, "skin"),
        );
        let entry = format!(r#"type="{xml_type}" path="./cap.model" material="./cap.mtl""#);
        sandbox.write(
            &format!("{player}/face.xml"),
            face_xml(&[&entry]).as_bytes(),
        );
    }
    // Models of `Common/` on a missing material: slot 08's entry types his `shirt`, and slot
    // 09's has a kit's type by its name alone, behind his own link.
    let common = format!("{export}/Common");
    write_star_textures(&sandbox, &common);
    for stem in ["legs", "body_uniform"] {
        sandbox.write(&format!("{common}/{stem}.model"), &card_model());
        sandbox.write(
            &format!("{common}/{stem}.mtl"),
            &set_defining("other", "skin"),
        );
    }
    for slot in [8, 9] {
        let player = format!("{export}/Players/{slot:02} - A");
        write_rated_player(&sandbox, &player, "7", Some("fpc_on"));
        write_star_textures(&sandbox, &player);
        sandbox.write(&format!("{player}/cap.model"), &card_model());
        sandbox.write(&format!("{player}/cap.mtl"), &set_defining("card", "skin"));
    }
    sandbox.write(
        &format!("{export}/Players/08 - A/face.xml"),
        face_xml(&[
            r#"type="parts" path="./cap.model" material="./cap.mtl""#,
            r#"type="shirt" path="team_common_folder/legs.model" material="team_common_folder/legs.mtl""#,
        ])
        .as_bytes(),
    );
    sandbox.write(
        &format!("{export}/Players/09 - A/body_uniform.model.common"),
        b"",
    );

    assert_eq!(
        patched_stars(&sandbox, export),
        BTreeMap::from([
            (5, Some(7)),
            (6, Some(0)),
            (7, Some(0)),
            (8, Some(7)),
            (9, Some(7))
        ])
    );
}

// TC-SAV-23
#[test]
fn a_kit_s_shader_shows_the_kit_on_a_model_of_clothes_alone() {
    let sandbox = Sandbox::new("patch_star_kit_material");
    let export = "exports/co Midcup Star";
    let write_player = |slot: u8, set: &[u8], entries: &[&str]| {
        let player = format!("{export}/Players/{slot:02} - A");
        write_rated_player(&sandbox, &player, "7", Some("fpc_on"));
        write_star_textures(&sandbox, &player);
        sandbox.write(&format!("{player}/cap.model"), &card_model());
        sandbox.write(&format!("{player}/cap.mtl"), set);
        sandbox.write(&format!("{player}/face.xml"), face_xml(entries).as_bytes());
        player
    };
    for (slot, xml_type, coloured) in [(5, "shirt", false), (6, "shirt", true), (7, "parts", false)]
    {
        let entry = format!(r#"type="{xml_type}" path="./cap.model" material="./cap.mtl""#);
        write_player(slot, &set_on_shader("Shirt_NB", coloured), &[&entry]);
    }
    // The model that wears the kit's shader is typed `parts`; the one typed `shirt` uses the
    // other material of the `.mtl`.
    let player = write_player(
        8,
        br#"<materialset>
  <material name="card" shader="Shirt_NB">
    <sampler name="DiffuseMap" path="./skin.dds" srgb="1" />
  </material>
  <material name="plain" shader="Basic_C">
    <sampler name="DiffuseMap" path="./skin.dds" srgb="1" />
  </material>
</materialset>
"#,
        &[
            r#"type="shirt" path="./body.model" material="./cap.mtl""#,
            r#"type="parts" path="./cap.model" material="./cap.mtl""#,
        ],
    );
    sandbox.write(&format!("{player}/body.model"), &card_binding("plain"));

    assert_eq!(
        patched_stars(&sandbox, export),
        BTreeMap::from([(5, Some(7)), (6, Some(7)), (7, Some(0)), (8, Some(0))])
    );
}

// A referee export compiled beside a team export adds no `[[teams]]` entry to the patch.
// TC-SAV-14
#[test]
fn a_referee_export_gets_no_patch_entry() {
    let sandbox = Sandbox::new("patch_refs");
    sandbox.write(
        "exports/co Full Team/Players/05 - A/face_high.fmdl",
        &clean_model(),
    );
    sandbox.write("exports/refs Cup/players.txt", b"01 Keeper\n");
    sandbox.write(
        "exports/refs Cup/Players/Keeper/face_high.fmdl",
        &clean_model(),
    );
    sandbox.complete("exports/co Full Team");
    sandbox.complete("exports/refs Cup");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let patch = read_patch(&sandbox);
    assert_eq!(patch.teams.len(), 1, "{:?}", patch.teams);
    assert_eq!(patch.teams[0].id, 714, "only the team export's");
}

// `patch_write_failed` aborts the run when the patch's path is taken (exit 3), and nothing
// more is published: the export's note writes no `teamnotes.txt`.
// TC-SAV-15
#[test]
fn a_patch_path_taken_by_a_folder_aborts_the_run() {
    let sandbox = Sandbox::new("patch_write_failed");
    fs::create_dir_all(sandbox.root.join("output/aesthetics_patch.toml")).unwrap();
    sandbox.write(
        "exports/co Full Blocked/Players/05 - A/face_high.fmdl",
        &clean_model(),
    );
    sandbox.write("exports/co Full Blocked/notes.txt", b"A note\n");

    let run = sandbox.run(&pes21_settings(&sandbox), &["compile", "--no-deploy"]);

    let lines = run.messages();
    let path = sandbox.display("output/aesthetics_patch.toml");
    assert!(
        lines.iter().any(|line| line.starts_with(&format!(
            "Fatal patch_write_failed [AbortRun] (path={path}, error="
        ))),
        "{lines:#?}"
    );
    assert_eq!(run.exit_code(), 3);
    assert!(!sandbox.root.join("output/teamnotes.txt").exists());
}
