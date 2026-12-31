//! Cross-format conversion (`spec/team_compiler/pipeline.md` "Format conversion"): on PES
//! 2015 to 2017 a player folder's `.fmdl` with no `.model` of its stem beside it is converted to
//! a `.model` and its material set, which the face packs and lists in its `face.xml` as it
//! does a member's own; its paired `.skl` is the conversion's bind pose, packed nowhere. On PES
//! 2018 to 2021 a player folder's `.model` with no `.fmdl` of its stem is converted with its
//! `.mtl` to an FMDL, which the Models task packs as it packs a member's FMDL, with the skeleton
//! the conversion writes, when it writes one, as the part's. A model of the other format beside
//! one of the target's is ignored with no finding, and a converted model whose conversion fails
//! or whose converted form the game cannot load leaves its package out, the folder's other
//! packages and its textures standing.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use crate::common::Sandbox;
use crate::compile::{cpk_entries, pes_settings, tracer_player_file};
use crate::fox_user_xml::{set_defining, set_on_shader};
use crate::models::{body_skl, package_names};
use pes_model::format::mtl::{
    Address, Filter, Material, MaterialEntry, MaterialSet, Sampler, Vector,
};

use pes_version::PesVersion;
use studio_core::FolderStatus;

use crate::prefox_faces::{
    BOOTS_K0625, CLEAN, card_materials, card_model, common_output, complete_pes17, entries_under,
    face_cpk, face_folder, materials_naming, materials_with_textures, nested_entries,
    ordered_entries, pes17, pre_fox_fixture, sampler_paths, small_dds, write_round_hat,
    write_slot_05_face,
};
use crate::prefox_hand_split::hand_split_fixture;
use crate::textures::texture_fixture;
use crate::{Face, clean_model, findings_of, patch_written, sorted_faces};

/// The outer CPK path of the tracer's player's face CPK: team 792, slot 05.
const TRACER_FACE_CPK: &str = "common/character0/model/character/face/real/79205.cpk";

/// The folder every entry of the tracer's player's face CPK sits in.
const TRACER_FACE_FOLDER: &str = "common/character0/model/character/face/real/79205/";

/// The tracer team's Common texture directory on PES 15-17, as a `.mtl` names it.
const TRACER_COMMON: &str = "model/character/uniform/common/792/";

/// The tracer's player's texture home on PES 15-17, as a `.mtl` names it.
const TRACER_HOME: &str = "model/character/uniform/common/792/05 - The Chad Stormworks Player/";

/// The meshes of the `.model` `bytes`, as `pes_model` reads them.
fn model_mesh_count(bytes: &[u8]) -> usize {
    let file = pes_model::format::PreFoxModel::read(bytes).unwrap();
    pes_model::model::Model::from_file(&file)
        .unwrap()
        .meshes
        .len()
}

/// The meshes of the FMDL `bytes`, as `fmdl` reads them.
fn fmdl_mesh_count(bytes: &[u8]) -> usize {
    let file = fmdl::FmdlFile::read(bytes).unwrap();
    fmdl::Model::from_file(&file).unwrap().meshes.len()
}

/// The entries of the face CPK `face` by their names in `folder`.
fn face_names<'a>(face: &'a BTreeMap<String, Vec<u8>>, folder: &str) -> Vec<&'a str> {
    face.keys()
        .map(|path| path.strip_prefix(folder).unwrap())
        .collect()
}

// TC-MOD-27
#[test]
fn the_tracer_s_fox_models_compile_for_pes_17_as_model_files_with_their_materials() {
    let sandbox = Sandbox::new("conversion_tracer_pes17");
    sandbox.copy_tracer("egg Midcup Tracer");
    complete_pes17(&sandbox, "egg Midcup Tracer");

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    let lines = run.messages();
    let folder = "at Players/05 - The Chad Stormworks Player";
    let expected = [
        "Info bin_source [Keep] (bin=TeamColor.bin, cpk=bundled)".to_owned(),
        "Info bin_source [Keep] (bin=UniColor.bin, cpk=bundled)".to_owned(),
        format!(
            "egg Midcup Tracer: Info fmdl_weights_not_normalized [Keep] {folder} (file=boots.fmdl, count=1662)"
        ),
        format!(
            "egg Midcup Tracer: Info fmdl_weights_not_normalized [Keep] {folder} (file=fcl_hair.fmdl, count=1662)"
        ),
        format!(
            "egg Midcup Tracer: Info fmdl_weights_not_normalized [Keep] {folder} (file=glove_l.fmdl, count=2)"
        ),
        "egg Midcup Tracer: Info export_identified [Keep] (team=/egg/, id=792)".to_owned(),
        // What each conversion drops: the hair's `.skl` parents the FMDL's win over, and
        // the `shirt` mesh's no-shadow flag, which a `.mtl` cannot express.
        format!(
            "egg Midcup Tracer: Warning mesh_flags_dropped [Keep] {folder} (model=boots.fmdl, material=1, field=no_shadow_cast)"
        ),
        format!(
            "egg Midcup Tracer: Info native_field_dropped [Keep] {folder} (model=fcl_hair.fmdl, bone=8, field=skl_parent)"
        ),
        format!(
            "egg Midcup Tracer: Info native_field_dropped [Keep] {folder} (model=fcl_hair.fmdl, bone=25, field=skl_parent)"
        ),
        format!(
            "egg Midcup Tracer: Warning mesh_flags_dropped [Keep] {folder} (model=fcl_hair.fmdl, material=1, field=no_shadow_cast)"
        ),
        // No model is typed `face_neck`: the hair and the boots are `parts`.
        format!("egg Midcup Tracer: Info xml_face_neck_added [Keep] {folder} ()"),
        format!(
            "Info deploy_skipped_by_flag [Keep] (path={})",
            sandbox.display("output/4cc_99_test.cpk")
        ),
        patch_written(&sandbox, "792"),
    ];
    assert_eq!(lines, expected);
    assert_eq!(run.exit_code(), 0);

    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let shirt = format!("common/character1/{TRACER_HOME}shirt.dds");
    assert!(entries.contains_key(&shirt), "{:?}", entries.keys());
    let face = nested_entries(&entries[TRACER_FACE_CPK]);
    // Every model converted, with its material set; no Fox file packed (the `.skl` is the
    // hair's bind pose, the `.fclo` has no PES 17 counterpart).
    assert_eq!(
        face_names(&face, TRACER_FACE_FOLDER),
        [
            "boots.mtl",
            "dummy.mtl",
            "face.xml",
            "fcl_hair.mtl",
            "glove_l.mtl",
            "glove_r.mtl",
            "oral_boots_win32.model",
            "oral_dummy_win32.model",
            "oral_fcl_hair_win32.model",
            "oral_glove_l_win32.model",
            "oral_glove_r_win32.model",
        ]
    );
    for path in entries.keys() {
        assert!(
            [".fmdl", ".skl", ".fclo"]
                .iter()
                .all(|extension| !path.ends_with(extension)),
            "{path}"
        );
    }
    // The hair and the boots carry an anti-blur mesh (the third), which a `.model` has no
    // counterpart for: the conversion folds it back into its source material.
    for (stem, meshes) in [
        ("fcl_hair", (3, 2)),
        ("boots", (3, 2)),
        ("glove_l", (1, 1)),
        ("glove_r", (1, 1)),
    ] {
        let model = &face[&format!("{TRACER_FACE_FOLDER}oral_{stem}_win32.model")];
        let counts = (
            fmdl_mesh_count(&tracer_player_file(&format!("{stem}.fmdl"))),
            model_mesh_count(model),
        );
        assert_eq!(counts, meshes, "{stem}");
    }
    let hair_mtl = &face[&format!("{TRACER_FACE_FOLDER}fcl_hair.mtl")];
    let hair_samplers = sampler_paths(hair_mtl);
    assert!(
        hair_samplers.contains(&format!("{TRACER_HOME}shirt.dds")),
        "{hair_samplers:?}"
    );
    // The FMDL's Fox dummy normal and specular maps are no texture on PES 17, so its `kit`
    // material takes the lowest `Basic_*` rung; its reserved `dummy_kit` is named where the
    // modded exes substitute it, the team's Common directory. No Fox path survives.
    let hair = pes_model::format::mtl::MaterialSet::read(hair_mtl).unwrap();
    let kit = hair
        .materials
        .iter()
        .find(|material| material.name == "kit")
        .unwrap();
    assert_eq!(kit.shader, "Basic_C");
    let kit_samplers: Vec<(String, String)> = pes_model::ops::paths::texture_paths(&hair)
        .into_iter()
        .filter(|path| path.material == "kit")
        .map(|path| {
            (
                path.sampler,
                format!("{}{}", path.directory, path.file_name),
            )
        })
        .collect();
    assert_eq!(
        kit_samplers,
        [(
            "DiffuseMap".to_owned(),
            format!("{TRACER_COMMON}dummy_kit.dds")
        )]
    );
    for stem in ["boots", "fcl_hair", "glove_l", "glove_r"] {
        for path in sampler_paths(&face[&format!("{TRACER_FACE_FOLDER}{stem}.mtl")]) {
            assert!(path.starts_with(TRACER_COMMON), "{stem}.mtl: {path}");
        }
    }
    // No material of the tracer is metal: no environment sampler, and no template
    // environment map emitted (TC-MOD-36 has a metal one).
    for stem in ["boots", "fcl_hair", "glove_l", "glove_r"] {
        let set = MaterialSet::read(&face[&format!("{TRACER_FACE_FOLDER}{stem}.mtl")]).unwrap();
        assert_eq!(
            environment_samplers(&set),
            Vec::<&Sampler>::new(),
            "{stem}.mtl"
        );
    }
    assert!(
        entries.keys().all(|path| !path.ends_with("/env.dds")),
        "{:?}",
        entries.keys()
    );
    let entry = |xml_type: &str, stem: &str| {
        (
            xml_type.to_owned(),
            format!("./oral_{stem}_*.model"),
            format!("./{stem}.mtl"),
        )
    };
    assert_eq!(
        ordered_entries(&face[&format!("{TRACER_FACE_FOLDER}face.xml")]),
        [
            entry("parts", "boots"),
            entry("parts", "fcl_hair"),
            entry("gloveL", "glove_l"),
            entry("gloveR", "glove_r"),
            entry("face_neck", "dummy"),
        ]
    );
}

// TC-MOD-27
#[test]
fn a_fox_model_re_bound_to_pes_15_s_skeleton_is_reported_naming_it() {
    let sandbox = Sandbox::new("conversion_tracer_pes15");
    sandbox.copy_tracer("egg Midcup Tracer");
    sandbox.complete_for("exports/egg Midcup Tracer", PesVersion::Pes15, &[]);

    let run = sandbox.run(&pes_settings(&sandbox, 15), &["compile", "--no-deploy"]);

    let lines = run.messages();
    // Seven of the bones the hair and the boots use sit elsewhere in PES 2015's skeleton;
    // the gloves use none of them.
    let folder = "at Players/05 - The Chad Stormworks Player";
    assert_eq!(
        findings_of(&lines, "egg Midcup Tracer"),
        [
            format!(
                "Info fmdl_weights_not_normalized [Keep] {folder} (file=boots.fmdl, count=1662)"
            ),
            format!(
                "Info fmdl_weights_not_normalized [Keep] {folder} (file=fcl_hair.fmdl, count=1662)"
            ),
            format!(
                "Info fmdl_weights_not_normalized [Keep] {folder} (file=glove_l.fmdl, count=2)"
            ),
            "Info export_identified [Keep] (team=/egg/, id=792)".to_owned(),
            // Each model's losses in the order the conversion reports them, the re-binding
            // between the import's and the `.model` export's.
            format!("Info skeleton_retargeted [Keep] {folder} (model=boots.fmdl, bones=7)"),
            format!(
                "Warning mesh_flags_dropped [Keep] {folder} (model=boots.fmdl, material=1, field=no_shadow_cast)"
            ),
            format!(
                "Info native_field_dropped [Keep] {folder} (model=fcl_hair.fmdl, bone=8, field=skl_parent)"
            ),
            format!(
                "Info native_field_dropped [Keep] {folder} (model=fcl_hair.fmdl, bone=25, field=skl_parent)"
            ),
            format!("Info skeleton_retargeted [Keep] {folder} (model=fcl_hair.fmdl, bones=7)"),
            format!(
                "Warning mesh_flags_dropped [Keep] {folder} (model=fcl_hair.fmdl, material=1, field=no_shadow_cast)"
            ),
            format!("Info xml_face_neck_added [Keep] {folder} ()"),
        ]
    );
    assert_eq!(run.exit_code(), 0);
}

/// `compile --no-deploy` for PES 17 of the sandbox's exports, `exports/<name>` completed for
/// it first: the lines of the export `name` and slot 05's face CPK entries.
fn compiled_slot_05(sandbox: &Sandbox, name: &str) -> (Vec<String>, BTreeMap<String, Vec<u8>>) {
    complete_pes17(sandbox, name);
    let run = sandbox.run(&pes17(sandbox), &["compile", "--no-deploy"]);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let findings = findings_of(&lines, name)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    (findings, nested_entries(&entries[&face_cpk(5)]))
}

// TC-MOD-26
#[test]
fn an_fmdl_a_model_of_its_stem_beats_on_pes_17_is_ignored_with_no_finding() {
    let export = "co Midcup Card";
    let without = Sandbox::new("conversion_beaten_without");
    write_slot_05_face(&without, export);
    let with = Sandbox::new("conversion_beaten_with");
    write_slot_05_face(&with, export);
    with.write(
        &format!("exports/{export}/Players/05 - A/face_high.fmdl"),
        &clean_model(),
    );

    let (findings_without, face_without) = compiled_slot_05(&without, export);
    let (findings_with, face_with) = compiled_slot_05(&with, export);

    assert_eq!(findings_without, CLEAN);
    assert_eq!(findings_with, findings_without);
    assert_eq!(face_with, face_without);
}

// TC-MOD-29
#[test]
fn a_fox_model_whose_conversion_fails_leaves_its_part_out_naming_the_model() {
    let sandbox = Sandbox::new("conversion_failed");
    sandbox.copy_tracer("egg Midcup Tracer");
    // The hair's skeleton with one of the FMDL's bones parented past the skeleton's own bone
    // count: `fmdl` reads it, nothing checks a `.skl` before the conversion, which refuses it
    // (`model_convert`'s `out_of_range_parents_error`).
    let mut skeleton = fmdl::SklFile::read(&tracer_player_file("fcl_hair.skl")).unwrap();
    let parent = skeleton.bones.len() + 5;
    let hair = fmdl::Model::from_file(
        &fmdl::FmdlFile::read(&tracer_player_file("fcl_hair.fmdl")).unwrap(),
    )
    .unwrap();
    let bone = skeleton
        .bones
        .iter_mut()
        .find(|bone| hair.bones.iter().any(|used| used.name == bone.name))
        .unwrap();
    bone.parent = Some(parent);
    sandbox.write(
        "exports/egg Midcup Tracer/Players/05 - The Chad Stormworks Player/fcl_hair.skl",
        &skeleton.write(),
    );

    let run = sandbox.run(&pes_settings(&sandbox, 17), &["compile", "--no-deploy"]);

    let lines = run.messages();
    let error = fmdl::FmdlError::BadReference {
        what: "skl parent",
        index: parent,
    };
    let failed = format!(
        "egg Midcup Tracer: Error model_conversion_failed [DropPart] at Players/05 - The Chad Stormworks Player (model=fcl_hair.fmdl, error={error}, stage=conversion, part=face)"
    );
    assert!(lines.contains(&failed), "{lines:#?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    assert!(
        !entries.contains_key(TRACER_FACE_CPK),
        "{:?}",
        entries.keys()
    );
}

// TC-MOD-64
#[test]
fn a_hidden_fox_mesh_is_left_out_of_the_converted_model_with_no_finding() {
    let player = "exports/egg Midcup Tracer/Players/05 - The Chad Stormworks Player";
    // The tracer with `face_high.fmdl`, the tracer's one-mesh glove (`clean_model`), as it
    // is; and with a copy of its mesh, on its material, moved 1 along x (so the test sees
    // which of the two survives) and flagged invisible.
    let plain = Sandbox::new("conversion_hidden_mesh_plain");
    plain.copy_tracer("egg Midcup Tracer");
    plain.write(&format!("{player}/face_high.fmdl"), &clean_model());
    let hidden = Sandbox::new("conversion_hidden_mesh");
    hidden.copy_tracer("egg Midcup Tracer");
    let mut model = fmdl::Model::from_file(&fmdl::FmdlFile::read(&clean_model()).unwrap()).unwrap();
    assert_eq!(model.meshes.len(), 1);
    let visible = &model.meshes[0];
    let visible_faces = sorted_faces(std::iter::once((
        visible.vertices.positions.as_slice(),
        visible.faces.as_slice(),
    )));
    let mut copy = visible.clone();
    for position in &mut copy.vertices.positions {
        position[0] += 1.0;
    }
    copy.shadow_flags |= 2;
    model.meshes.push(copy);
    model
        .mesh_groups
        .iter_mut()
        .find(|group| group.meshes.contains(&0))
        .unwrap()
        .meshes
        .push(1);
    hidden.write(
        &format!("{player}/face_high.fmdl"),
        &model.to_file().unwrap().write(),
    );
    for sandbox in [&plain, &hidden] {
        complete_pes17(sandbox, "egg Midcup Tracer");
    }

    let compiled = |sandbox: &Sandbox| {
        let run = sandbox.run(&pes_settings(sandbox, 17), &["compile", "--no-deploy"]);
        let lines = run.messages();
        assert_eq!(run.exit_code(), 0, "{lines:#?}");
        let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
        (lines, nested_entries(&entries[TRACER_FACE_CPK]))
    };
    let (plain_lines, _) = compiled(&plain);
    let (lines, face) = compiled(&hidden);

    let face_high = &face[&format!("{TRACER_FACE_FOLDER}oral_face_high_win32.model")];
    assert_eq!(model_mesh_count(face_high), 1);
    assert_eq!(
        model_faces_fox_winding(face_high),
        visible_faces,
        "the visible mesh survives, not the hidden one"
    );
    assert!(
        !lines
            .iter()
            .any(|line| line.contains("mesh_flags_dropped") && line.contains("field=invisible")),
        "{lines:#?}"
    );
    // The plain tracer's findings, and one more: the import splits the FMDL material the two
    // meshes share by their flags, and the `.mtl` keeps the hidden mesh's half.
    let mut expected = findings_of(&plain_lines, "egg Midcup Tracer");
    let after_face_high = expected
        .iter()
        .position(|line| line.contains("(model=fcl_hair.fmdl"))
        .unwrap();
    expected.insert(
        after_face_high,
        "Info material_split_by_flags [Keep] at Players/05 - The Chad Stormworks Player \
         (model=face_high.fmdl, material=1, name=kit_2)",
    );
    assert_eq!(findings_of(&lines, "egg Midcup Tracer"), expected);
}

/// Slot 05's folder in the export `export` of team /co/ 714.
fn slot_05(export: &str) -> String {
    format!("exports/{export}/Players/05 - A")
}

/// `compile --no-deploy` of the sandbox's exports for PES `version` (`pes_settings`, with
/// `extra` settings appended), `exports/<name>` completed for it first: the run's exit code,
/// the lines of the export `name`, and the output CPK's entries, none when the run wrote no
/// CPK.
pub(crate) fn compiled_for(
    sandbox: &Sandbox,
    version: u8,
    extra: &str,
    name: &str,
) -> (u8, Vec<String>, BTreeMap<String, Vec<u8>>) {
    let pes = PesVersion::from_number(version.into()).unwrap();
    sandbox.complete_for(&format!("exports/{name}"), pes, &[]);
    let settings = format!("{}{extra}", pes_settings(sandbox, version));
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);
    let lines = findings_of(&run.messages(), name)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    let entries = if cpk.exists() {
        cpk_entries(&cpk)
    } else {
        BTreeMap::new()
    };
    (run.exit_code(), lines, entries)
}

/// The card head's face model with `edit` applied to its parsed form, written back.
pub(crate) fn edited_card(edit: impl FnOnce(&mut pes_model::model::Model)) -> Vec<u8> {
    edited_model(&card_model(), edit)
}

/// The card head cut to its first `faces` faces, its one material renamed `material`: a kit's
/// version of a model, told from another by its number of faces.
pub(crate) fn card_of(faces: usize, material: &str) -> Vec<u8> {
    edited_card(|model| {
        assert!(faces < model.meshes[0].faces.len(), "{faces}");
        model.meshes[0].faces.truncate(faces);
        model.materials = vec![material.to_owned()];
    })
}

/// The `.model` `bytes` with `edit` applied to its parsed form, written back.
fn edited_model(bytes: &[u8], edit: impl FnOnce(&mut pes_model::model::Model)) -> Vec<u8> {
    let file = pes_model::format::PreFoxModel::read(bytes).unwrap();
    let mut model = pes_model::model::Model::from_file(&file).unwrap();
    edit(&mut model);
    model.to_file().unwrap().write().unwrap()
}

/// Writes slot 05 of the export `export`: `boots.model` holding `model`, the card head's
/// material set naming `skin` as `boots.mtl`, and `skin.dds`.
fn write_boots_model(sandbox: &Sandbox, export: &str, model: &[u8]) {
    let player = slot_05(export);
    sandbox.write(&format!("{player}/boots.model"), model);
    sandbox.write(&format!("{player}/boots.mtl"), &card_materials());
    sandbox.write(&format!("{player}/skin.dds"), &small_dds());
}

/// The boots package of slot 05 of team 714 on PES 21.
const BOOTS_FPK: &str = "Asset/model/character/boots/k0625/#Win/boots.fpk";

/// Slot 05's texture home on PES 21, as an FMDL names it.
pub(crate) const HOME_714_05: &str =
    "/Assets/pes16/model/character/common/714/05 - A/sourceimages/";

// TC-MOD-26
#[test]
fn a_model_beside_the_fmdl_of_its_stem_is_ignored_on_pes_21_and_used_on_pes_17() {
    let export = "co Midcup Boots";
    // Writes slot 05: `skin.dds` when `skin`, the tracer's boots texture, the tracer's boots
    // FMDL (naming `shirt`) when `fmdl`, and the card head as boots with its material set
    // (naming `skin`) when `model`.
    let write = |sandbox: &Sandbox, skin: bool, fmdl: bool, model: bool| {
        let player = slot_05(export);
        if skin {
            sandbox.write(&format!("{player}/skin.dds"), &small_dds());
        }
        sandbox.write(
            &format!("{player}/shirt.dds"),
            &tracer_player_file("shirt.dds"),
        );
        if fmdl {
            sandbox.write(
                &format!("{player}/boots.fmdl"),
                &tracer_player_file("boots.fmdl"),
            );
        }
        if model {
            sandbox.write(&format!("{player}/boots.model"), &card_model());
            sandbox.write(&format!("{player}/boots.mtl"), &card_materials());
        }
    };
    // The tracer's boots report their weights where they are the selected model, and the
    // beaten one reports nothing: on PES 17 neither the beaten FMDL's weights nor, on PES 21,
    // with no `skin.dds`, the beaten `.model`'s `.mtl` naming the missing `skin`.
    let weights =
        "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)";
    let identified = "Info export_identified [Keep] (team=/co/, id=714)";
    let no_colors = "Info team_colors_missing [Keep] ()";
    let neck = "Info xml_face_neck_added [Keep] at Players/05 - A ()";
    for (version, skin, alone_fmdl, alone_model, run_name, expected) in [
        (
            21,
            false,
            true,
            false,
            "pes21",
            vec![weights, identified, no_colors],
        ),
        (
            17,
            true,
            false,
            true,
            "pes17",
            vec![identified, no_colors, neck],
        ),
    ] {
        let both = Sandbox::new(&format!("conversion_twins_{run_name}_both"));
        write(&both, skin, true, true);
        let alone = Sandbox::new(&format!("conversion_twins_{run_name}_alone"));
        write(&alone, skin, alone_fmdl, alone_model);

        let (both_code, both_lines, both_entries) = compiled_for(&both, version, "", export);
        let (alone_code, alone_lines, alone_entries) = compiled_for(&alone, version, "", export);

        assert_eq!(
            (both_code, alone_code),
            (0, 0),
            "PES {version}: {both_lines:#?}"
        );
        assert_eq!(both_lines, expected, "PES {version}");
        assert_eq!(alone_lines, expected, "PES {version}");
        assert!(
            both_entries == alone_entries,
            "PES {version}: the CPKs differ: {:?} against {:?}",
            both_entries.keys(),
            alone_entries.keys()
        );
    }
}

// TC-MOD-101
#[test]
fn a_model_alone_is_converted_to_the_boots_fmdl_with_its_texture_in_the_player_s_folder() {
    let sandbox = Sandbox::new("conversion_model_for_fox");
    let export = "co Midcup Boots";
    write_boots_model(&sandbox, export, &card_model());

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(
        lines,
        [
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
        ]
    );
    assert_eq!(code, 0);
    let skin = "Asset/model/character/common/714/05 - A/sourceimages/#windx11/skin.ftex";
    assert!(entries.contains_key(skin), "{:?}", entries.keys());
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    assert_eq!(
        package_names(&entries[BOOTS_FPK]),
        ["boots.fmdl", "boots.skl"]
    );
    let file = fmdl::FmdlFile::read(package.get("boots.fmdl").unwrap()).unwrap();
    let boots = fmdl::Model::from_file(&file).unwrap();
    // The card's one mesh, flagged neither way, and no fuzzblock material.
    assert_eq!(
        (model_mesh_count(&card_model()), boots.meshes.len()),
        (1, 1)
    );
    assert!(
        boots
            .meshes
            .iter()
            .all(|mesh| !mesh.has_antiblur_meshes && !mesh.is_antiblur_mesh)
    );
    assert!(
        boots
            .materials
            .iter()
            .all(|material| !material.shader.contains("fuzzblock"))
    );
    // The `.mtl`'s `./skin.dds`, pointed at the player's texture home by its stem.
    let skin_paths: Vec<(String, String)> = fmdl::ops::paths::texture_paths(&file)
        .unwrap()
        .into_iter()
        .filter(|path| path.file_name.starts_with("skin."))
        .map(|path| (path.directory, path.file_name))
        .collect();
    assert!(!skin_paths.is_empty());
    for path in &skin_paths {
        assert_eq!(path, &(HOME_714_05.to_owned(), "skin.dds".to_owned()));
    }
    // The card's one bone is the game's own, at its pose: the conversion writes no skeleton,
    // so the boots get the bundled one.
    assert_eq!(package.get("boots.skl").unwrap(), body_skl("pes21"));
}

// TC-MOD-88
#[test]
fn a_converted_path_into_the_pre_fox_common_folder_names_the_fox_one_when_common_holds_it() {
    let export = "co Midcup Boots";
    // The card head's material set naming `shirt` in the team's pre-Fox Common folder, the way
    // a member's own `.mtl` names a texture in `Common/`.
    let text = String::from_utf8(pre_fox_fixture("cardhead_materials.mtl")).unwrap();
    let pre_fox_path = "team_common_folder/shirt.dds";
    let mtl = text.replace("./texture.dds", pre_fox_path).into_bytes();
    let write = |sandbox: &Sandbox, common: bool| {
        let player = slot_05(export);
        sandbox.write(&format!("{player}/boots.model"), &card_model());
        sandbox.write(&format!("{player}/boots.mtl"), &mtl);
        if common {
            sandbox.write(
                &format!("exports/{export}/Common/shirt.dds"),
                &tracer_player_file("shirt.dds"),
            );
        }
    };
    // The directories of the boots FMDL's paths naming `shirt.dds`.
    let shirt_directories = |entries: &BTreeMap<String, Vec<u8>>| -> Vec<String> {
        let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
        let file = fmdl::FmdlFile::read(package.get("boots.fmdl").unwrap()).unwrap();
        fmdl::ops::paths::texture_paths(&file)
            .unwrap()
            .into_iter()
            .filter(|path| path.file_name == "shirt.dds")
            .map(|path| path.directory)
            .collect()
    };
    let identified = "Info export_identified [Keep] (team=/co/, id=714)";
    let no_colors = "Info team_colors_missing [Keep] ()";

    // With `Common/shirt.dds`: pointed at the team's Fox Common output, which holds it.
    let held = Sandbox::new("conversion_pre_fox_common_path_held");
    write(&held, true);
    let (code, lines, entries) = compiled_for(&held, 21, "", export);
    assert_eq!(lines, [identified, no_colors]);
    assert_eq!(code, 0);
    assert!(
        entries.contains_key("Asset/model/character/common/714/sourceimages/#windx11/shirt.ftex"),
        "{:?}",
        entries.keys()
    );
    let directories = shirt_directories(&entries);
    assert!(!directories.is_empty());
    assert!(
        directories
            .iter()
            .all(|directory| directory == "/Assets/pes16/model/character/common/714/sourceimages/"),
        "{directories:?}"
    );

    // Without: pointed at the team's Fox Common output all the same. A converted `.model`'s
    // paths are its `.mtl`'s, which the deep check's `mtl_texture_not_found` covers: the
    // FMDL texture check leaves it alone.
    let missing = Sandbox::new("conversion_pre_fox_common_path_missing");
    write(&missing, false);
    let (code, lines, entries) = compiled_for(&missing, 21, "", export);
    assert_eq!(
        lines,
        [
            "Warning mtl_texture_not_found [Keep] at Players/05 - A (file=boots.mtl, texture=team_common_folder/shirt.dds, materials=card)",
            identified,
            no_colors,
        ]
    );
    assert_eq!(code, 0);
    let directories = shirt_directories(&entries);
    assert!(!directories.is_empty());
    assert!(
        directories
            .iter()
            .all(|directory| directory == "/Assets/pes16/model/character/common/714/sourceimages/"),
        "{directories:?}"
    );
}

// TC-MOD-29
#[test]
fn a_model_whose_conversion_fails_leaves_its_package_out_even_with_pass_through() {
    let export = "co Midcup Boots";
    // The card head's one bone stores an all-zero matrix: `pes_model` reads it and its check
    // finds nothing, and the conversion cannot invert it.
    let singular = edited_card(|model| model.bones[0].matrix = [0.0; 12]);
    for (pass_through, extra) in [(false, ""), (true, "[compiler]\npass_through = true\n")] {
        let sandbox = Sandbox::new(&format!("conversion_singular_{pass_through}"));
        write_boots_model(&sandbox, export, &singular);

        let (code, lines, entries) = compiled_for(&sandbox, 21, extra, export);

        let failed = "Error model_conversion_failed [DropPart] at Players/05 - A (model=boots.model, error=bone 0's stored matrix is singular, stage=conversion, part=boots)";
        assert!(lines.iter().any(|line| line == failed), "{lines:#?}");
        assert_eq!(code, 1, "pass_through {pass_through}");
        // No boots. The folder's other package, its blank face, and its textures commit as
        // beside any failed package (the writer's group rule).
        let paths: Vec<&str> = entries.keys().map(String::as_str).collect();
        assert_eq!(
            paths,
            [
                "Asset/model/character/common/714/05 - A/sourceimages/#windx11/skin.ftex",
                "Asset/model/character/face/real/71405/#Win/face.fpk",
                "Asset/model/character/face/real/71405/#Win/face.fpkd",
                "common/character0/model/character/uniform/team/UniColor.bin",
                "common/etc/TeamColor.bin",
                "common/render/symbol/player/71405.dds",
            ],
            "pass_through {pass_through}"
        );
    }
}

/// A triangle `width` metres wide, 50 m below the pitch, on the bone and the UV map of the
/// card head's mesh `card` and on the material at `material`.
fn low_triangle(
    card: &pes_model::model::Mesh,
    width: f32,
    material: usize,
) -> pes_model::model::Mesh {
    let mut vertices = card.vertices.clone();
    vertices.positions = vec![[0.0, -50.0, 0.0], [width, -50.0, 0.0], [0.0, -50.0, width]];
    for column in [
        &mut vertices.normals,
        &mut vertices.tangents,
        &mut vertices.bitangents,
    ]
    .into_iter()
    .flatten()
    {
        column.truncate(3);
    }
    if let Some(colors) = &mut vertices.colors {
        colors.truncate(3);
    }
    for map in &mut vertices.uvs {
        map.truncate(3);
    }
    if let Some(indices) = &mut vertices.bone_indices {
        indices.truncate(3);
    }
    if let Some(weights) = &mut vertices.bone_weights {
        weights.truncate(3);
    }
    pes_model::model::Mesh {
        vertices,
        faces: vec![[0, 1, 2]],
        material,
        ..card.clone()
    }
}

/// The card head on "skin", with a triangle `width` metres wide on "eye" (`low_triangle`) and
/// the card's own vertices with no face on "lash".
fn card_with_triangle(width: f32) -> Vec<u8> {
    edited_card(|model| {
        model.materials = ["skin", "eye", "lash"].map(str::to_owned).to_vec();
        let card = model.meshes[0].clone();
        let mut faceless = card.clone();
        faceless.faces.clear();
        faceless.material = 2;
        model.meshes.push(low_triangle(&card, width, 1));
        model.meshes.push(faceless);
    })
}

/// The card head's material set defining "skin" alone, with no texture, so that nothing in it
/// is pointed when it is packed.
fn skin_materials() -> Vec<u8> {
    let text = String::from_utf8(card_materials()).unwrap();
    let named = text.replace(r#"name="card""#, r#"name="skin""#);
    let skin: String = named
        .split_inclusive('\n')
        .filter(|line| !line.contains("<sampler"))
        .collect();
    assert_ne!(skin, named, "the set held a sampler");
    skin.into_bytes()
}

/// Writes slot 05 holding `model` as `face_high.model` and `skin_materials` as its `.mtl`.
fn write_skin_face(sandbox: &Sandbox, export: &str, model: &[u8]) {
    let player = slot_05(export);
    sandbox.write(&format!("{player}/face_high.model"), model);
    sandbox.write(&format!("{player}/face_high.mtl"), &skin_materials());
}

/// The face package of slot 05 of team 714 on PES 21.
const FACE_71405_FPK: &str = "Asset/model/character/face/real/71405/#Win/face.fpk";

// TC-XML-29
#[test]
fn a_model_with_missing_materials_is_compiled_and_only_one_that_can_be_seen_is_reported() {
    let export = "co Midcup Small";
    let eye = "Warning model_material_undefined [Keep] at Players/05 - A (file=face_high.model, mtl=face_high.mtl, materials=eye)";
    let faceless =
        "Warning model_mesh_empty [Keep] at Players/05 - A (file=face_high.model, count=1)";
    for (name, width, reported) in [
        ("conversion_tiny_mesh", 0.0005, &[faceless][..]),
        ("conversion_small_mesh", 0.002, &[faceless, eye]),
    ] {
        let source = card_with_triangle(width);
        let compiled = |version: u8| {
            let sandbox = Sandbox::new(&format!("{name}_{version}"));
            write_skin_face(&sandbox, export, &source);
            let (code, lines, entries) = compiled_for(&sandbox, version, "", export);
            let found: Vec<&String> = lines
                .iter()
                .filter(|line| !line.starts_with("Info"))
                .collect();
            assert_eq!(found, reported, "{name}, PES {version}");
            assert_eq!(code, 0, "{name}, PES {version}");
            entries
        };

        let entries = compiled(17);
        let face = nested_entries(&entries[&face_cpk(5)]);
        let folder = face_folder(5);
        assert!(
            face[&format!("{folder}oral_face_high_win32.model")] == source,
            "{name}"
        );
        assert!(
            face[&format!("{folder}face_high.mtl")] == skin_materials(),
            "{name}"
        );

        let entries = compiled(21);
        // Every face of the source, the triangle's included, and the material each is drawn with.
        assert_eq!(
            fmdl_faces(&entries, FACE_71405_FPK, "face_high.fmdl"),
            model_faces_fox_winding(&source),
            "{name}"
        );
        let package = fpk::FpkFile::read(&entries[FACE_71405_FPK]).unwrap();
        let file = fmdl::FmdlFile::read(package.get("face_high.fmdl").unwrap()).unwrap();
        let model = fmdl::Model::from_file(&file).unwrap();
        let drawn: Vec<(&str, &str, usize)> = model
            .meshes
            .iter()
            .filter(|mesh| !mesh.faces.is_empty())
            .map(|mesh| {
                let material = &model.materials[mesh.material];
                let (name, shader) = (material.name.as_str(), material.shader.as_str());
                (name, shader, mesh.faces.len())
            })
            .collect();
        let card_faces = model_faces_fox_winding(&card_model()).len();
        // `skin` is unlit in the `.mtl`; `eye`, which the `.mtl` lacks, is lit.
        assert_eq!(
            drawn,
            [
                ("skin", "fox3dfw_constant_srgb_ndr_solid", card_faces),
                ("eye", "fox3ddf_blin", 1)
            ],
            "{name}"
        );
    }
}

// TC-MOD-29
#[test]
fn a_model_of_a_face_and_hands_whose_conversion_fails_is_reported_for_each_part_by_name() {
    let export = "co Midcup Hands";
    let sandbox = Sandbox::new("conversion_singular_hands");
    let player = slot_05(export);
    let singular = edited_model(&hand_split_fixture("body.model"), |model| {
        model.bones[0].matrix = [0.0; 12];
    });
    sandbox.write(&format!("{player}/body.model"), &singular);
    sandbox.write(
        &format!("{player}/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    let errors: Vec<&String> = lines
        .iter()
        .filter(|line| line.starts_with("Error"))
        .collect();
    let failed = |part: &str| {
        format!(
            "Error model_conversion_failed [DropPart] at Players/05 - A (model=body.model, error=bone 0's stored matrix is singular, stage=conversion, part={part})"
        )
    };
    assert_eq!(errors, [&failed("face"), &failed("gloves")]);
    assert_eq!(code, 1);
    assert!(!entries.is_empty(), "premise: the CPK was written");
    assert!(
        entries
            .keys()
            .all(|path| !path.ends_with(".fpk") && !path.ends_with(".fpkd")),
        "neither part is in the CPK: {:?}",
        entries.keys()
    );
}

// TC-MOD-29
#[test]
fn a_failed_package_of_a_written_folder_reports_done_with_errors_not_error() {
    let export = "co Midcup Boots";
    let singular = edited_card(|model| model.bones[0].matrix = [0.0; 12]);
    let sandbox = Sandbox::new("conversion_singular_outcomes");
    write_boots_model(&sandbox, export, &singular);
    sandbox.complete_for(&format!("exports/{export}"), PesVersion::Pes21, &[]);

    let run = sandbox.run(&pes_settings(&sandbox, 21), &["compile", "--no-deploy"]);

    assert!(
        run.messages()
            .iter()
            .any(|line| line.contains("model_conversion_failed")),
        "premise: the boots conversion failed: {:?}",
        run.messages()
    );
    let outcomes = run.folder_outcomes("Players/05 - A");
    assert_eq!(
        outcomes
            .iter()
            .filter(|status| **status == FolderStatus::DoneWithErrors)
            .count(),
        1,
        "the boots task alone reports done with errors: {outcomes:?}"
    );
    assert!(
        outcomes
            .iter()
            .all(|status| matches!(status, FolderStatus::Done | FolderStatus::DoneWithErrors)),
        "the folder was written, so no task reports Error: {outcomes:?}"
    );
}

/// One face more than a mesh may have, in either format.
const OVER_THE_FACE_LIMIT: usize = 21_846;

/// `OVER_THE_FACE_LIMIT` faces of the vertices at `positions`, no two of them drawing the
/// same three places, so that each can be told from the others once split.
fn over_the_face_limit(positions: &[[f32; 3]]) -> Vec<[u16; 3]> {
    // One vertex of each place, since a face is told by the places it draws.
    let places: BTreeMap<[u32; 3], u16> = (0..)
        .zip(positions)
        .map(|(index, position)| (position.map(f32::to_bits), index))
        .collect();
    let vertices: Vec<u16> = places.into_values().collect();
    let count = vertices.len();
    let faces: Vec<[u16; 3]> = (0..count)
        .flat_map(|a| (a + 1..count).map(move |b| (a, b)))
        .flat_map(|(a, b)| (b + 1..count).map(move |c| [a, b, c]))
        .map(|corners| corners.map(|corner| vertices[corner]))
        .take(OVER_THE_FACE_LIMIT)
        .collect();
    assert_eq!(faces.len(), OVER_THE_FACE_LIMIT, "{count} places");
    faces
}

/// The CPK's entries of the export `export` of `sandbox`, compiled for PES `version`: neither
/// the compile nor `check` reports an Error, or a mesh past a limit.
fn compiled_past_the_limit(
    sandbox: &Sandbox,
    version: u8,
    export: &str,
) -> BTreeMap<String, Vec<u8>> {
    let (code, compiled, entries) = compiled_for(sandbox, version, "", export);
    let check = sandbox.run(&pes_settings(sandbox, version), &["check"]);
    let checked = check.messages();
    assert_eq!(
        (code, check.exit_code()),
        (0, 0),
        "{compiled:#?} {checked:#?}"
    );
    assert!(
        compiled
            .iter()
            .chain(&checked)
            .all(|line| !line.contains("_limit")),
        "{compiled:#?} {checked:#?}"
    );
    entries
}

/// Gives `vertices`, the card head's, three more copies of each, every copy a centimetre
/// further along x: its own 16 places are too few for that many faces to differ.
fn add_places(vertices: &mut pes_model::format::MeshVertices) {
    let own = vertices.positions.len();
    for offset in [0.01, 0.02, 0.03] {
        for vertex in 0..own {
            let [x, y, z] = vertices.positions[vertex];
            vertices.positions.push([x + offset, y, z]);
        }
        for values in [
            &mut vertices.normals,
            &mut vertices.tangents,
            &mut vertices.bitangents,
        ]
        .into_iter()
        .flatten()
        {
            values.extend_from_within(..own);
        }
        for map in &mut vertices.uvs {
            map.extend_from_within(..own);
        }
        if let Some(colors) = &mut vertices.colors {
            colors.extend_from_within(..own);
        }
        if let Some(indices) = &mut vertices.bone_indices {
            indices.extend_from_within(..own);
        }
        if let Some(weights) = &mut vertices.bone_weights {
            weights.extend_from_within(..own);
        }
    }
}

/// That a converted model, whose meshes have `meshes` faces each and draw `drawn`, draws every
/// face of `source`, none of its meshes past the limit. Both face lists are sorted
/// (`sorted_faces`).
fn assert_split(meshes: &[usize], drawn: &[Face], source: &[Face]) {
    assert!(
        source.windows(2).all(|pair| pair[0] != pair[1]),
        "premise: every face of the source is told from the others"
    );
    assert!(
        meshes.iter().all(|&count| count < OVER_THE_FACE_LIMIT),
        "{meshes:?}"
    );
    // Not `assert_eq!`, whose message would list every face of both.
    assert!(
        drawn == source,
        "{} faces drawn of {}, {meshes:?} a mesh",
        drawn.len(),
        source.len()
    );
}

// TC-CHK-10
#[test]
fn a_model_converted_for_pes_21_has_a_mesh_past_the_face_limit_split() {
    let sandbox = Sandbox::new("conversion_over_limit_for_fox");
    let export = "co Midcup Boots";
    let dense = edited_card(|model| {
        add_places(&mut model.meshes[0].vertices);
        model.meshes[0].faces = over_the_face_limit(&model.meshes[0].vertices.positions);
    });
    write_boots_model(&sandbox, export, &dense);

    let entries = compiled_past_the_limit(&sandbox, 21, export);

    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    let file = fmdl::FmdlFile::read(package.get("boots.fmdl").unwrap()).unwrap();
    let boots = fmdl::Model::from_file(&file).unwrap();
    let meshes: Vec<usize> = boots.meshes.iter().map(|mesh| mesh.faces.len()).collect();
    assert_split(
        &meshes,
        &fmdl_faces(&entries, BOOTS_FPK, "boots.fmdl"),
        &model_faces_fox_winding(&dense),
    );
}

// TC-CHK-10
#[test]
fn an_fmdl_converted_for_pes_17_has_a_mesh_past_the_face_limit_split() {
    let sandbox = Sandbox::new("conversion_over_limit_for_pre_fox");
    let export = "co Midcup Boots";
    let file = fmdl::FmdlFile::read(&clean_model()).unwrap();
    let mut model = fmdl::Model::from_file(&file).unwrap();
    model.meshes.truncate(1);
    for group in &mut model.mesh_groups {
        group.meshes.retain(|&mesh| mesh == 0);
    }
    model.meshes[0].faces = over_the_face_limit(&model.meshes[0].vertices.positions);
    let source = sorted_faces(
        [(
            model.meshes[0].vertices.positions.as_slice(),
            model.meshes[0].faces.as_slice(),
        )]
        .into_iter(),
    );
    let dense = model.to_file().unwrap().write();
    sandbox.write(&format!("{}/boots.fmdl", slot_05(export)), &dense);

    let entries = compiled_past_the_limit(&sandbox, 17, export);

    let face = nested_entries(&entries[&face_cpk(5)]);
    let packed = &face[&format!("{}oral_boots_win32.model", face_folder(5))];
    let file = pes_model::format::PreFoxModel::read(packed).unwrap();
    let boots = pes_model::model::Model::from_file(&file).unwrap();
    let meshes: Vec<usize> = boots.meshes.iter().map(|mesh| mesh.faces.len()).collect();
    assert_split(&meshes, &model_faces_fox_winding(packed), &source);
}

// TC-MOD-30
#[test]
fn a_model_with_a_far_vertex_drops_its_folder_on_pes_21() {
    let sandbox = Sandbox::new("conversion_far_model");
    let export = "co Midcup Boots";
    let far = edited_card(|model| model.meshes[0].vertices.positions[0] = [6000.0, 0.0, 0.0]);
    write_boots_model(&sandbox, export, &far);

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    let far_line = "Error vertex_too_far_from_origin [DropFolder] at Players/05 - A (file=boots.model, count=1)";
    assert!(lines.iter().any(|line| line == far_line), "{lines:#?}");
    assert_eq!(code, 1);
    assert!(
        entries
            .keys()
            .all(|path| !path.contains("k0625") && !path.contains("71405")),
        "{:?}",
        entries.keys()
    );
}

// TC-MOD-26
#[test]
fn a_model_an_fmdl_beats_on_pes_21_drops_nothing_with_its_far_vertex() {
    let sandbox = Sandbox::new("conversion_far_model_beaten");
    let export = "co Midcup Boots";
    let player = slot_05(export);
    sandbox.write(&format!("{player}/boots.fmdl"), &clean_model());
    let far = edited_card(|model| model.meshes[0].vertices.positions[0] = [6000.0, 0.0, 0.0]);
    sandbox.write(&format!("{player}/boots.model"), &far);
    sandbox.write(&format!("{player}/boots.mtl"), &card_materials());

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert!(
        lines
            .iter()
            .all(|line| !line.contains("vertex_too_far_from_origin")),
        "{lines:#?}"
    );
    assert_eq!(code, 0, "{lines:#?}");
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    assert_eq!(
        fmdl_mesh_count(package.get("boots.fmdl").unwrap()),
        fmdl_mesh_count(&clean_model())
    );
}

// TC-MOD-28
#[test]
fn a_selected_gltf_drops_its_folder_on_pes_21_and_one_an_fmdl_beats_is_ignored() {
    let export = "co Midcup Gltf";
    let player = slot_05(export);
    // The glTF is never read, so any bytes stand for one.
    let gltf: &[u8] = b"glTF";
    // The glTF beats the `.model` beside it, which has no `.mtl` it would need if it were
    // converted.
    let selected = Sandbox::new("conversion_gltf_selected");
    selected.write(&format!("{player}/boots.glb"), gltf);
    selected.write(&format!("{player}/boots.model"), &card_model());
    selected.write(&format!("{player}/skin.png"), &texture_fixture("skin.png"));
    // Slot 07 compiles, so the run writes a CPK slot 05 is missing from.
    selected.write(
        &format!("exports/{export}/Players/07 - B/boots.fmdl"),
        &clean_model(),
    );
    // The FMDL beats the glTF beside it.
    let beaten = Sandbox::new("conversion_gltf_beaten");
    beaten.write(&format!("{player}/boots.glb"), gltf);
    beaten.write(&format!("{player}/boots.fmdl"), &clean_model());
    let identified = "Info export_identified [Keep] (team=/co/, id=714)";
    let no_colors = "Info team_colors_missing [Keep] ()";

    let (code, lines, entries) = compiled_for(&selected, 21, "", export);

    assert_eq!(
        lines,
        [
            identified,
            "Error model_gltf_unsupported [DropFolder] at Players/05 - A (file=boots.glb)",
            no_colors,
        ]
    );
    assert_eq!(code, 1);
    assert!(
        entries.contains_key("Asset/model/character/boots/k0627/#Win/boots.fpk"),
        "{:?}",
        entries.keys()
    );
    assert!(
        entries.keys().all(|path| !path.contains("k0625")
            && !path.contains("71405")
            && !path.contains("skin")),
        "{:?}",
        entries.keys()
    );

    let (code, lines, entries) = compiled_for(&beaten, 21, "", export);

    assert_eq!(lines, [identified, no_colors]);
    assert_eq!(code, 0);
    assert_eq!(
        package_names(&entries[BOOTS_FPK]),
        ["boots.fmdl", "boots.skl"]
    );
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    assert_eq!(
        fmdl_mesh_count(package.get("boots.fmdl").unwrap()),
        fmdl_mesh_count(&clean_model())
    );

    // `check` reports neither the glTF nor the `.model` it beats.
    for sandbox in [&selected, &beaten] {
        let run = sandbox.run(&pes_settings(sandbox, 21), &["check"]);
        assert_eq!(
            findings_of(&run.messages(), export),
            [identified],
            "{}",
            sandbox.root.display()
        );
        assert_eq!(run.exit_code(), 0);
    }
}

/// The boots package of team 714's first shared boots folder on PES 21.
const SHARED_BOOTS_FPK: &str = "Asset/model/character/boots/k0644/#Win/boots.fpk";

// TC-MOD-101, TC-MOD-05
#[test]
fn a_shared_boots_folder_s_model_is_converted_to_its_boots_fmdl_on_pes_21() {
    let sandbox = Sandbox::new("conversion_shared_model_for_fox");
    let export = "co Midcup Shared";
    sandbox.write(&format!("{}/Crocs.boots", slot_05(export)), b"");
    // A second wearer: Crocs takes a shared id, which the package's path names.
    sandbox.write(&format!("exports/{export}/Players/07 - B/Crocs.boots"), b"");
    let crocs = format!("exports/{export}/Boots/Crocs");
    sandbox.write(&format!("{crocs}/boots.model"), &card_model());
    sandbox.write(&format!("{crocs}/boots.mtl"), &card_materials());
    sandbox.write(&format!("{crocs}/skin.dds"), &small_dds());

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(
        lines,
        [
            CLEAN[0],
            "Warning shared_ids_unrecorded [Keep] (team=714)",
            CLEAN[1]
        ]
    );
    assert_eq!(code, 0);
    let skin = "Asset/model/character/boots/k0644/#windx11/skin.ftex";
    assert!(entries.contains_key(skin), "{:?}", entries.keys());
    assert_eq!(
        package_names(&entries[SHARED_BOOTS_FPK]),
        ["boots.fmdl", "boots.skl"]
    );
    let package = fpk::FpkFile::read(&entries[SHARED_BOOTS_FPK]).unwrap();
    let file = fmdl::FmdlFile::read(package.get("boots.fmdl").unwrap()).unwrap();
    let boots = fmdl::Model::from_file(&file).unwrap();
    // The card's one mesh, and no anti-blur copy of it.
    let anti_blur = boots
        .meshes
        .iter()
        .filter(|mesh| mesh.is_antiblur_mesh)
        .count();
    assert_eq!(
        (
            model_mesh_count(&card_model()),
            boots.meshes.len(),
            anti_blur
        ),
        (1, 1, 0)
    );
    // The `.mtl`'s `./skin.dds`, pointed at the shared output's folder by its stem.
    let skin_paths: Vec<(String, String)> = fmdl::ops::paths::texture_paths(&file)
        .unwrap()
        .into_iter()
        .filter(|path| path.file_name.starts_with("skin."))
        .map(|path| (path.directory, path.file_name))
        .collect();
    assert!(!skin_paths.is_empty());
    for path in &skin_paths {
        assert_eq!(
            path,
            &(
                "/Assets/pes16/model/character/boots/k0644/".to_owned(),
                "skin.dds".to_owned()
            )
        );
    }
}

// TC-MOD-28
#[test]
fn a_shared_folder_s_selected_gltf_drops_every_player_linking_it_on_pes_21_and_17() {
    let export = "co Midcup Gltf";
    let gltf_error =
        "Error model_gltf_unsupported [DropFolder] at Players/05 - A (file=Boots/Crocs/boots.glb)";
    let identified = "Info export_identified [Keep] (team=/co/, id=714)";
    let no_colors = "Info team_colors_missing [Keep] ()";
    let slot_06 = format!("exports/{export}/Players/06 - B");
    for (version, findings, kept, dropped) in [
        (
            21,
            vec![identified, gltf_error, no_colors],
            "Asset/model/character/boots/k0626/#Win/boots.fpk".to_owned(),
            ["k0625", "71405", "k0644"],
        ),
        (
            17,
            vec![
                identified,
                gltf_error,
                no_colors,
                "Info xml_face_neck_added [Keep] at Players/06 - B ()",
            ],
            face_cpk(6),
            ["71405", "boots/k0625", "05 - A"],
        ),
    ] {
        let sandbox = Sandbox::new(&format!("conversion_shared_gltf_pes{version}"));
        sandbox.write(&format!("{}/Crocs.boots", slot_05(export)), b"");
        // The glTF is never read, so any bytes stand for one.
        sandbox.write(&format!("exports/{export}/Boots/Crocs/boots.glb"), b"glTF");
        // Slot 06 compiles, so the run writes a CPK slot 05 is missing from.
        if version == 21 {
            sandbox.write(&format!("{slot_06}/boots.fmdl"), &clean_model());
        } else {
            sandbox.write(&format!("{slot_06}/boots.model"), &card_model());
            sandbox.write(&format!("{slot_06}/boots.mtl"), &card_materials());
            sandbox.write(&format!("{slot_06}/skin.dds"), &small_dds());
        }

        let (code, lines, entries) = compiled_for(&sandbox, version, "", export);

        assert_eq!(lines, findings, "PES {version}");
        assert_eq!(code, 1, "PES {version}");
        assert!(entries.contains_key(&kept), "{:?}", entries.keys());
        assert!(
            entries
                .keys()
                .all(|path| dropped.iter().all(|part| !path.contains(part))),
            "PES {version}: {:?}",
            entries.keys()
        );

        // `check` reports neither drop, which is planning's. No folder takes a shared id
        // either (Crocs's only wearer is dropped with the glTF), so no `shared_ids_unrecorded`.
        let run = sandbox.run(&pes_settings(&sandbox, version), &["check"]);
        assert_eq!(
            findings_of(&run.messages(), export),
            [identified],
            "PES {version}"
        );
        assert_eq!(run.exit_code(), 0, "PES {version}");
    }
}

// TC-XML-07
#[test]
fn a_selected_model_s_mtl_naming_a_texture_nobody_supplies_is_a_warning_on_pes_21() {
    let sandbox = Sandbox::new("conversion_mtl_texture_missing");
    let export = "co Midcup Boots";
    let player = slot_05(export);
    // No `skin.dds`, which the `.mtl` names.
    sandbox.write(&format!("{player}/boots.model"), &card_model());
    sandbox.write(&format!("{player}/boots.mtl"), &card_materials());

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(
        lines,
        [
            "Warning mtl_texture_not_found [Keep] at Players/05 - A (file=boots.mtl, texture=./skin.dds, materials=card)",
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
        ]
    );
    assert_eq!(code, 0);
    assert!(
        package_names(&entries[BOOTS_FPK]).contains(&"boots.fmdl".to_owned()),
        "{:?}",
        entries.keys()
    );
}

// TC-XML-07
#[test]
fn a_selected_model_s_mtl_naming_a_texture_below_its_folder_is_reported_once_on_pes_21() {
    let sandbox = Sandbox::new("conversion_mtl_texture_below_missing");
    let export = "co Midcup Boots";
    let player = slot_05(export);
    // No `textures/skin.dds`, which the `.mtl` names below its own folder.
    sandbox.write(&format!("{player}/boots.model"), &card_model());
    sandbox.write(
        &format!("{player}/boots.mtl"),
        &materials_naming("textures/skin"),
    );

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    // The `.mtl` check's one warning; the converted model's package does not report the
    // same missing texture again.
    assert_eq!(
        lines,
        [
            "Warning mtl_texture_not_found [Keep] at Players/05 - A (file=boots.mtl, texture=./textures/skin.dds, materials=card)",
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
        ]
    );
    assert_eq!(code, 0);
    assert!(
        package_names(&entries[BOOTS_FPK]).contains(&"boots.fmdl".to_owned()),
        "{:?}",
        entries.keys()
    );
}

/// The faces of the model `name` in the package at `path` in `entries`, read back with `fmdl`.
fn face_count(entries: &BTreeMap<String, Vec<u8>>, path: &str, name: &str) -> usize {
    let package = fpk::FpkFile::read(&entries[path]).unwrap();
    let file = fmdl::FmdlFile::read(package.get(name).unwrap()).unwrap();
    let model = fmdl::Model::from_file(&file).unwrap();
    model.meshes.iter().map(|mesh| mesh.faces.len()).sum()
}

/// The faces of the model `name` in the package at `path` in `entries`, read back with
/// `fmdl`, sorted (`sorted_faces`).
pub(crate) fn fmdl_faces(entries: &BTreeMap<String, Vec<u8>>, path: &str, name: &str) -> Vec<Face> {
    let package = fpk::FpkFile::read(&entries[path]).unwrap();
    let file = fmdl::FmdlFile::read(package.get(name).unwrap()).unwrap();
    let model = fmdl::Model::from_file(&file).unwrap();
    sorted_faces(
        model
            .meshes
            .iter()
            .map(|mesh| (mesh.vertices.positions.as_slice(), mesh.faces.as_slice())),
    )
}

/// The faces of the `.model` `bytes`, read back with `pes_model`, in FMDL winding: a `.model`
/// lists a face's last two vertices the other way round (`[a, c, b]` for an FMDL's
/// `[a, b, c]`), so each is swapped back. Sorted (`sorted_faces`).
pub(crate) fn model_faces_fox_winding(bytes: &[u8]) -> Vec<Face> {
    let file = pes_model::format::PreFoxModel::read(bytes).unwrap();
    let model = pes_model::model::Model::from_file(&file).unwrap();
    let swapped: Vec<Vec<[u16; 3]>> = model
        .meshes
        .iter()
        .map(|mesh| mesh.faces.iter().map(|&[a, c, b]| [a, b, c]).collect())
        .collect();
    sorted_faces(
        model
            .meshes
            .iter()
            .zip(&swapped)
            .map(|(mesh, faces)| (mesh.vertices.positions.as_slice(), faces.as_slice())),
    )
}

// TC-MOD-31
#[test]
fn a_hand_weighted_model_is_converted_then_gives_its_hands_to_the_player_s_gloves() {
    let sandbox = Sandbox::new("conversion_hand_split");
    let export = "co Midcup Hands";
    // The hand-split strip as a pre-Fox pair (`tests/fixtures/hand_split/README.md`): 40
    // faces, of which each hand's split takes 8 and the body keeps 24. Its `.mtl` names no
    // texture.
    let fixture = |name: &str| {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/hand_split")
                .join(name),
        )
        .unwrap()
    };
    let player = slot_05(export);
    sandbox.write(&format!("{player}/body.model"), &fixture("body.model"));
    sandbox.write(&format!("{player}/body.mtl"), &fixture("body.mtl"));

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(
        lines,
        [
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info fmdl_fcl_hair_fallback [Keep] at Players/05 - A (file=body.model)",
            "Info team_colors_missing [Keep] ()",
            // The face's conversion reports once; the gloves' conversion of the same model,
            // for its hands, reports nothing.
            "Info dummy_texture_added [Keep] at Players/05 - A (model=body.model, material=0, sampler=NormalMap_Tex_NRM)",
            "Info dummy_texture_added [Keep] at Players/05 - A (model=body.model, material=0, sampler=SpecularMap_Tex_LIN)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body.model, gloves=glove_l, glove_r)",
        ]
    );
    assert_eq!(code, 0);
    let gloves = "Asset/model/character/glove/g0625/#Win/glove.fpk";
    assert_eq!(
        package_names(&entries[gloves]),
        ["glove_l.fmdl", "glove_r.fmdl"]
    );
    let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
    let split = [
        face_count(&entries, gloves, "glove_l.fmdl"),
        face_count(&entries, gloves, "glove_r.fmdl"),
        face_count(&entries, face, "fcl_hair.fmdl"),
    ];
    assert_eq!(split, [8, 8, 24]);
    // In FMDL winding, the source's faces swapped back from the `.model`'s.
    let mut packed = [
        fmdl_faces(&entries, gloves, "glove_l.fmdl"),
        fmdl_faces(&entries, gloves, "glove_r.fmdl"),
        fmdl_faces(&entries, face, "fcl_hair.fmdl"),
    ]
    .concat();
    packed.sort_unstable();
    assert_eq!(
        packed,
        model_faces_fox_winding(&fixture("body.model")),
        "every face of the source, once"
    );
}

/// The card head's face model with its one bone renamed to one no game skeleton holds, which
/// the conversion keeps and writes a skeleton for.
fn card_with_its_own_bone() -> Vec<u8> {
    edited_card(|model| model.bones[0].name = "my_bone".to_owned())
}

// TC-MOD-89
#[test]
fn the_skeleton_a_conversion_writes_is_the_boots_or_beside_a_member_s_a_conflict() {
    let export = "co Midcup Boots";
    let alone = Sandbox::new("conversion_skeleton_alone");
    write_boots_model(&alone, export, &card_with_its_own_bone());

    let (code, lines, entries) = compiled_for(&alone, 21, "", export);

    assert_eq!(code, 0, "{lines:#?}");
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    let skeleton = fmdl::SklFile::read(package.get("boots.skl").unwrap()).unwrap();
    assert!(
        skeleton.bones.iter().any(|bone| bone.name == "my_bone"),
        "{:?}",
        skeleton
            .bones
            .iter()
            .map(|bone| &bone.name)
            .collect::<Vec<_>>()
    );

    let generated = package.get("boots.skl").unwrap().to_vec();

    // A member's `.skl` of the boots' stem holding the same bytes is the same skeleton.
    let same = Sandbox::new("conversion_skeleton_same");
    write_boots_model(&same, export, &card_with_its_own_bone());
    same.write(&format!("{}/boots.skl", slot_05(export)), &generated);

    let (code, lines, entries) = compiled_for(&same, 21, "", export);

    assert_eq!(code, 0, "{lines:#?}");
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    assert!(package.get("boots.skl").unwrap() == generated.as_slice());

    // A member's `.skl` of the boots' stem, the bundled PES 21 one, which lacks the bone.
    let beside = Sandbox::new("conversion_skeleton_beside");
    write_boots_model(&beside, export, &card_with_its_own_bone());
    beside.write(
        &format!("{}/boots.skl", slot_05(export)),
        &body_skl("pes21"),
    );

    let (code, lines, entries) = compiled_for(&beside, 21, "", export);

    let conflict = "Error skl_merge_conflict [DropPart] at Players/05 - A (skeleton=differs, parts=boots.model, part=boots)";
    assert!(lines.iter().any(|line| line == conflict), "{lines:#?}");
    assert_eq!(code, 1);
    assert!(!entries.contains_key(BOOTS_FPK), "{:?}", entries.keys());
}

// TC-MOD-48
#[test]
fn the_skeleton_a_slotless_model_s_conversion_writes_is_left_out_with_no_finding() {
    // A model directly in the player's folder, and one in a subfolder.
    for (sandbox_name, directory) in [
        ("conversion_skeleton_slotless", ""),
        ("conversion_skeleton_slotless_face", "face/"),
    ] {
        let sandbox = Sandbox::new(sandbox_name);
        let export = "co Midcup Face";
        let player = slot_05(export);
        sandbox.write(
            &format!("{player}/{directory}face_high.model"),
            &card_with_its_own_bone(),
        );
        sandbox.write(
            &format!("{player}/{directory}face_high.mtl"),
            &card_materials(),
        );
        sandbox.write(&format!("{player}/skin.dds"), &small_dds());

        let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

        // The member authored no skeleton: the one the conversion writes is dropped silently.
        assert_eq!(lines, CLEAN, "{directory}");
        assert_eq!(code, 0);
        assert_eq!(
            package_names(&entries["Asset/model/character/face/real/71405/#Win/face.fpk"]),
            ["face_diff.bin", "face_high.fmdl"]
        );
    }
}

// TC-MOD-48
#[test]
fn a_linked_common_model_s_conversion_is_reported_on_the_player_naming_its_export_path() {
    // A Common `.model` converts in the linking player's face task, its findings named as a
    // shared folder's file converted there is: by its export path.
    let sandbox = Sandbox::new("conversion_skeleton_slotless_common");
    let export = "co Midcup Face";
    sandbox.write(&format!("{}/face_high.model.common", slot_05(export)), b"");
    let common = format!("exports/{export}/Common");
    // The card head's one bone, bound at the head's pose, named as the neck: the conversion
    // moves it onto the neck's pose and says so.
    sandbox.write(
        &format!("{common}/face_high.model"),
        &edited_card(|model| model.bones[0].name = "sk_neck".to_owned()),
    );
    sandbox.write(&format!("{common}/face_high.mtl"), &card_materials());
    sandbox.write(&format!("{common}/skin.dds"), &small_dds());

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(
        lines,
        [
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info skeleton_retargeted [Keep] at Players/05 - A (model=Common/face_high.model, bones=1)",
        ]
    );
    assert_eq!(code, 0);
    assert_eq!(
        package_names(&entries["Asset/model/character/face/real/71405/#Win/face.fpk"]),
        ["face_diff.bin", "face_high.fmdl"]
    );
}

/// The bones and meshes of the FMDL `bytes`: what a move onto another skeleton changes, and
/// what the texture paths the compiler points do not touch.
fn fmdl_rig(bytes: &[u8]) -> (Vec<fmdl::Bone>, Vec<fmdl::Mesh>) {
    let model = fmdl::Model::from_file(&fmdl::FmdlFile::read(bytes).unwrap()).unwrap();
    (model.bones, model.meshes)
}

/// The bundled PES 2021 body skeleton with the bone `name` raised 5 cm.
fn body_skl_raised(name: &str) -> Vec<u8> {
    let mut skeleton = fmdl::SklFile::read(&body_skl("pes21")).unwrap();
    let bone = skeleton
        .bones
        .iter_mut()
        .find(|bone| bone.name == name)
        .unwrap();
    bone.translation[1] += 0.05;
    skeleton.write()
}

// TC-MOD-46
#[test]
fn a_member_s_fmdl_posed_off_the_target_s_skeleton_is_moved_onto_it_and_one_posed_on_it_kept() {
    let export = "co Midcup Boots";
    let player = slot_05(export);
    // The bundled PES 2021 body skeleton with `sk_hand_r`, a bone the tracer's boots use,
    // raised: the member's model is posed off the game's skeleton, a vertex blending the
    // hand with a bone that did not move. Every bone the boots use is in it.
    let on_pose = body_skl("pes21");
    let source = tracer_player_file("boots.fmdl");
    let weights =
        "Info fmdl_weights_not_normalized [Keep] at Players/05 - A (file=boots.fmdl, count=1662)";

    let moved = Sandbox::new("conversion_precheck_fox_moved");
    moved.write(&format!("{player}/boots.fmdl"), &source);
    moved.write(
        &format!("{player}/boots.skl"),
        &body_skl_raised("sk_hand_r"),
    );

    let (code, lines, entries) = compiled_for(&moved, 21, "", export);

    assert_eq!(
        lines,
        [
            weights,
            CLEAN[0],
            CLEAN[1],
            // The game's skeleton parents two of the boots' bones otherwise than the FMDL.
            "Info native_field_dropped [Keep] at Players/05 - A (model=boots.fmdl, bone=2, field=skl_parent)",
            "Info native_field_dropped [Keep] at Players/05 - A (model=boots.fmdl, bone=12, field=skl_parent)",
            "Info skeleton_retargeted [Keep] at Players/05 - A (model=boots.fmdl, bones=1)",
        ]
    );
    assert_eq!(code, 0);
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    let (_, meshes) = fmdl_rig(package.get("boots.fmdl").unwrap());
    assert!(meshes != fmdl_rig(&source).1, "the vertices are re-bound");
    // The member's skeleton describes the pose the model was moved off: every bone is the
    // game's own, so the conversion writes none and the boots get the bundled one.
    assert!(package.get("boots.skl").unwrap() == on_pose.as_slice());

    // A member's skeleton that differs from the bundled one only in `dsk_ear_t_l`, a bone the
    // boots do not use: every bone they use is posed on the game's skeleton.
    let unused_moved = body_skl_raised("dsk_ear_t_l");
    let kept = Sandbox::new("conversion_precheck_fox_kept");
    kept.write(&format!("{player}/boots.fmdl"), &source);
    kept.write(&format!("{player}/boots.skl"), &unused_moved);

    let (code, lines, entries) = compiled_for(&kept, 21, "", export);

    assert_eq!(lines, [weights, CLEAN[0], CLEAN[1]]);
    assert_eq!(code, 0);
    let package = fpk::FpkFile::read(&entries[BOOTS_FPK]).unwrap();
    // Packed from its source bytes: its bones and meshes as the member wrote them (only its
    // texture paths are pointed), and his skeleton beside it.
    assert!(fmdl_rig(package.get("boots.fmdl").unwrap()) == fmdl_rig(&source));
    assert!(package.get("boots.skl").unwrap() == unused_moved.as_slice());
}

// TC-MOD-47
#[test]
fn a_hand_split_face_s_skl_moves_its_hands_in_the_gloves_too() {
    let export = "co Midcup Hands";
    let player = slot_05(export);
    // The hand-split strip (`tests/fixtures/hand_split/README.md`): its column 4 blends
    // `sk_hand_l` with `skh_index_mcp_l`, so raising the hand alone gives the two bones
    // different deltas; nothing on the right side moves.
    let body =
        fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/hand_split/body.fmdl"))
            .unwrap();
    let compiled = |sandbox_name: &str, skeleton: &[u8]| {
        let sandbox = Sandbox::new(sandbox_name);
        sandbox.write(&format!("{player}/fcl_hair.fmdl"), &body);
        sandbox.write(&format!("{player}/fcl_hair.skl"), skeleton);
        compiled_for(&sandbox, 21, "", export)
    };

    let (moved_code, moved_lines, moved) = compiled(
        "conversion_precheck_hands_moved",
        &body_skl_raised("sk_hand_l"),
    );
    let (kept_code, kept_lines, kept) =
        compiled("conversion_precheck_hands_kept", &body_skl("pes21"));

    let retargeted =
        "Info skeleton_retargeted [Keep] at Players/05 - A (model=fcl_hair.fmdl, bones=1)";
    assert!(
        moved_lines.iter().any(|line| line == retargeted),
        "{moved_lines:#?}"
    );
    assert!(
        !kept_lines
            .iter()
            .any(|line| line.contains("skeleton_retargeted")),
        "{kept_lines:#?}"
    );
    assert_eq!((moved_code, kept_code), (0, 0));
    let gloves = "Asset/model/character/glove/g0625/#Win/glove.fpk";
    let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
    for entries in [&moved, &kept] {
        assert_eq!(
            [
                face_count(entries, gloves, "glove_l.fmdl"),
                face_count(entries, gloves, "glove_r.fmdl"),
                face_count(entries, face, "fcl_hair.fmdl"),
            ],
            [8, 8, 24]
        );
    }
    let glove_meshes = |entries: &BTreeMap<String, Vec<u8>>, name: &str| {
        let package = fpk::FpkFile::read(&entries[gloves]).unwrap();
        fmdl_rig(package.get(name).unwrap()).1
    };
    // The gloves task re-converts the face's model for its hands with the face's skeleton:
    // the left hand is moved as the face's body is, the right one untouched.
    assert!(
        glove_meshes(&moved, "glove_l.fmdl") != glove_meshes(&kept, "glove_l.fmdl"),
        "the left glove is re-bound"
    );
    assert!(glove_meshes(&moved, "glove_r.fmdl") == glove_meshes(&kept, "glove_r.fmdl"));
}

// TC-MOD-48
#[test]
fn a_pre_fox_face_converted_for_pes_21_reports_no_skl_no_slot() {
    let sandbox = Sandbox::new("conversion_prefox_face_for_pes_21");
    let export = "co Midcup Face";
    let player = slot_05(export);
    // The pre-Fox tracer's face: its `skf_*` bones keep their own pose through the
    // conversion, so it writes a skeleton, which a face has no slot for.
    let tracer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/tracer_prefox/studio/jp Midcup Tracer/Players/20 - Fumos");
    for name in [
        "face_high.model",
        "face.mtl",
        "face_diff.bin",
        "face.dds",
        "face_normal.dds",
        "face_normal_detail.dds",
        "face_specular_roughness.dds",
        "eye_occlusion.dds",
    ] {
        sandbox.write(
            &format!("{player}/{name}"),
            &fs::read(tracer.join(name)).unwrap(),
        );
    }

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert!(
        !lines.iter().any(|line| line.contains("skl_no_slot")),
        "{lines:#?}"
    );
    // What the tracer's files and their conversion report, and nothing about a skeleton.
    let converted = |rest: &str| format!("at Players/05 - A (model=face_high.model, {rest})");
    let expected = [
        "Info mtl_state_missing [Keep] at Players/05 - A (file=face.mtl, count=14)".to_owned(),
        // The tracer's `.mtl` names a texture of its own the player folder does not hold.
        "Warning mtl_texture_not_found [Keep] at Players/05 - A (file=face.mtl, texture=./face_edithair_specular_roughness.dds, materials=head_phong)".to_owned(),
        CLEAN[0].to_owned(),
        CLEAN[1].to_owned(),
        format!("Warning material_family_approximated [Keep] {}", converted("material=0, name=face_phong")),
        format!("Warning material_family_approximated [Keep] {}", converted("material=3, name=head_phong")),
        format!("Info native_field_dropped [Keep] {}", converted("mesh=0, field=tags")),
        format!("Info native_field_dropped [Keep] {}", converted("mesh=1, field=tags")),
        format!("Info native_field_dropped [Keep] {}", converted("mesh=2, field=tags")),
        format!("Info native_field_dropped [Keep] {}", converted("mesh=3, field=tags")),
        format!("Info material_texture_unused [Keep] {}", converted("material=0, texture=Normal2")),
        format!("Info material_texture_unused [Keep] {}", converted("material=0, texture=Mapping")),
        format!("Info material_texture_unused [Keep] {}", converted("material=0, texture=DetailBump")),
        format!("Info material_parameter_dropped [Keep] {}", converted("material=2, parameter=DepthBias")),
        format!("Info material_texture_unused [Keep] {}", converted("material=3, texture=Normal2")),
        format!("Info material_texture_unused [Keep] {}", converted("material=3, texture=Mapping")),
        format!("Info material_texture_unused [Keep] {}", converted("material=3, texture=DetailBump")),
        format!("Info vertex_bitangents_dropped [Keep] {}", converted("mesh=0")),
        format!("Info vertex_bitangents_dropped [Keep] {}", converted("mesh=3")),
    ];
    assert_eq!(lines, expected);
    assert_eq!(code, 0);
    assert_eq!(
        package_names(&entries["Asset/model/character/face/real/71405/#Win/face.fpk"]),
        ["face_diff.bin", "face_high.fmdl"]
    );
}

/// The stock PES 2017 cap model (`konami_modD_cap.model`) and its `.mtl`: its mesh uses
/// `dsk_deltoid_l` and `dsk_upperarm_long_l`, bones PES 2015's skeleton lacks, so the
/// conversion pre-check flags it on PES 2015 alone.
fn cap() -> (Vec<u8>, Vec<u8>) {
    (
        pre_fox_fixture("konami_modD_cap.model"),
        pre_fox_fixture("konami_modD_cap.mtl"),
    )
}

/// What moving the cap onto PES 2015's skeleton prints at `scope` (`at Players/05 - A`) for
/// the model named `name`: its mesh's Konami tags, which the conversion does not carry, and
/// the two bones PES 2015 lacks folded into `dsk_upperarm_l`. The bones it keeps sit on PES
/// 2015's pose already, so none is re-bound and `skeleton_retargeted` is not printed.
fn moved_cap_lines(scope: &str, name: &str) -> Vec<String> {
    let line =
        |code: &str, rest: &str| format!("Info {code} [Keep] {scope} (model={name}, {rest})");
    vec![
        line("native_field_dropped", "mesh=0, field=tags"),
        line(
            "bone_folded_for_version",
            "bone=dsk_deltoid_l -> dsk_upperarm_l",
        ),
        line(
            "bone_folded_for_version",
            "bone=dsk_upperarm_long_l -> dsk_upperarm_l",
        ),
    ]
}

/// `lines` followed by `moved`, as one list of lines.
fn followed_by(lines: &[&str], moved: Vec<String>) -> Vec<String> {
    lines
        .iter()
        .map(|line| (*line).to_owned())
        .chain(moved)
        .collect()
}

/// Every material the `.model` `model` names is defined by the `.mtl` `mtl`.
fn assert_materials_defined(model: &[u8], mtl: &[u8]) {
    let materials = MaterialSet::read(mtl).unwrap();
    let model =
        pes_model::model::Model::from_file(&pes_model::format::PreFoxModel::read(model).unwrap())
            .unwrap();
    for name in &model.materials {
        assert!(
            materials
                .materials
                .iter()
                .any(|material| &material.name == name),
            "{name}"
        );
    }
}

// TC-MOD-49
#[test]
fn a_member_s_model_posed_off_pes_15_s_skeleton_is_moved_onto_it_its_mtl_packed_as_written() {
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    let compiled = |version: u8| {
        let sandbox = Sandbox::new(&format!("conversion_precheck_prefox_face_{version}"));
        let player = slot_05(export);
        sandbox.write(&format!("{player}/face_high.model"), &source);
        sandbox.write(&format!("{player}/face_high.mtl"), &mtl);
        let (code, lines, entries) = compiled_for(&sandbox, version, "", export);
        assert_eq!(code, 0, "PES {version}: {lines:#?}");
        (lines, nested_entries(&entries[&face_cpk(5)]))
    };
    let model = format!("{}oral_face_high_win32.model", face_folder(5));
    let packed_mtl = format!("{}face_high.mtl", face_folder(5));

    let (lines_15, face_15) = compiled(15);
    let (lines_16, face_16) = compiled(16);

    // Konami's `.mtl` sets few states, which the deep pass notes on every version.
    let states = "Info mtl_state_missing [Keep] at Players/05 - A (file=face_high.mtl, count=7)";
    assert_eq!(
        lines_15,
        followed_by(
            &[states, CLEAN[0], CLEAN[1]],
            moved_cap_lines("at Players/05 - A", "face_high.model")
        )
    );
    assert_eq!(lines_16, [states, CLEAN[0], CLEAN[1]]);
    // On PES 2016 the model is packed from its source bytes; on PES 2015 moved.
    assert!(face_16[&model] == source);
    assert!(face_15[&model] != source);
    // The member's `.mtl` is the one packed, pointed as on any version: the move changes no
    // material, and every material the moved model names is the member's.
    assert!(face_15[&packed_mtl] == face_16[&packed_mtl]);
    assert_materials_defined(&face_15[&model], &face_15[&packed_mtl]);
}

// TC-MOD-50
#[test]
fn a_shared_boots_folder_s_model_posed_off_pes_15_s_skeleton_is_moved_onto_it() {
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    let compiled = |version: u8| {
        let sandbox = Sandbox::new(&format!("conversion_precheck_prefox_boots_{version}"));
        sandbox.write(&format!("{}/Cap.boots", slot_05(export)), b"");
        let boots = format!("exports/{export}/Boots/Cap");
        sandbox.write(&format!("{boots}/boots.model"), &source);
        sandbox.write(&format!("{boots}/boots.mtl"), &mtl);
        let (code, lines, entries) = compiled_for(&sandbox, version, "", export);
        assert_eq!(code, 0, "PES {version}: {lines:#?}");
        let output = entries_under(&entries, BOOTS_K0625);
        let names: Vec<&str> = output.keys().copied().collect();
        assert_eq!(names, ["boots.model", "boots.mtl"], "PES {version}");
        (
            lines,
            output["boots.model"].clone(),
            output["boots.mtl"].clone(),
        )
    };

    let (lines_15, model_15, mtl_15) = compiled(15);
    let (lines_16, model_16, _) = compiled(16);

    let states = "Info mtl_state_missing [Keep] at Boots/Cap (file=boots.mtl, count=7)";
    // The shared folder's own task reports on the folder, naming the model below it.
    assert_eq!(
        lines_15,
        followed_by(
            &[states, CLEAN[0], CLEAN[1]],
            moved_cap_lines("at Boots/Cap", "boots.model")
        )
    );
    assert_eq!(lines_16, [states, CLEAN[0], CLEAN[1]]);
    // One part: on PES 2016 the output's model is the source as it is.
    assert!(model_16 == source);
    assert!(model_15 != source);
    assert_materials_defined(&model_15, &mtl_15);
}

// TC-MOD-50
#[test]
fn a_shared_gloves_folder_s_model_posed_off_pes_15_s_skeleton_is_moved_its_mtl_as_written() {
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    let compiled = |version: u8| {
        let sandbox = Sandbox::new(&format!("conversion_precheck_prefox_gloves_{version}"));
        sandbox.write(&format!("{}/Cap.gloves", slot_05(export)), b"");
        let gloves = format!("exports/{export}/Gloves/Cap");
        sandbox.write(&format!("{gloves}/glove_l.model"), &source);
        sandbox.write(&format!("{gloves}/glove_l.mtl"), &mtl);
        let (code, lines, entries) = compiled_for(&sandbox, version, "", export);
        assert_eq!(code, 0, "PES {version}: {lines:#?}");
        let output = entries_under(&entries, "common/character0/model/character/glove/g0625/");
        let names: Vec<&str> = output.keys().copied().collect();
        assert_eq!(
            names,
            ["glove.xml", "glove_l.model", "glove_l.mtl"],
            "PES {version}"
        );
        (
            lines,
            output["glove_l.model"].clone(),
            output["glove_l.mtl"].clone(),
        )
    };

    let (lines_15, model_15, mtl_15) = compiled(15);
    let (lines_16, model_16, mtl_16) = compiled(16);

    let states = "Info mtl_state_missing [Keep] at Gloves/Cap (file=glove_l.mtl, count=7)";
    assert_eq!(
        lines_15,
        followed_by(
            &[states, CLEAN[0], CLEAN[1]],
            moved_cap_lines("at Gloves/Cap", "glove_l.model")
        )
    );
    assert_eq!(lines_16, [states, CLEAN[0], CLEAN[1]]);
    assert!(model_16 == source);
    assert!(model_15 != source);
    // The member's `.mtl`, packed as on any version.
    assert!(mtl_15 == mtl_16);
    assert_materials_defined(&model_15, &mtl_15);
}

// TC-MOD-51
#[test]
fn a_common_model_posed_off_pes_15_s_skeleton_is_moved_in_the_common_output() {
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    let compiled = |version: u8| {
        let sandbox = Sandbox::new(&format!("conversion_precheck_prefox_common_{version}"));
        sandbox.write(&format!("{}/cap.model.common", slot_05(export)), b"");
        let common = format!("exports/{export}/Common");
        sandbox.write(&format!("{common}/cap.model"), &source);
        sandbox.write(&format!("{common}/cap.mtl"), &mtl);
        let (code, lines, entries) = compiled_for(&sandbox, version, "", export);
        assert_eq!(code, 0, "PES {version}: {lines:#?}");
        let output = common_output(&entries);
        let names: Vec<&str> = output.keys().copied().collect();
        assert_eq!(names, ["cap.mtl", "oral_cap_win32.model"], "PES {version}");
        (
            lines,
            output["oral_cap_win32.model"].clone(),
            output["cap.mtl"].clone(),
        )
    };

    let (lines_15, model_15, mtl_15) = compiled(15);
    let (lines_16, model_16, _) = compiled(16);

    let states = "Info mtl_state_missing [Keep] at Common/cap.mtl (file=cap.mtl, count=7)";
    // The cap is typed `parts`, so the face gets the dummy as its `face_neck`.
    let face_neck = "Info xml_face_neck_added [Keep] at Players/05 - A ()";
    // The Common models task reports on `Common`, naming the model below it.
    assert_eq!(
        lines_15,
        followed_by(
            &[states, CLEAN[0], CLEAN[1], face_neck],
            moved_cap_lines("at Common", "cap.model")
        )
    );
    assert_eq!(lines_16, [states, CLEAN[0], CLEAN[1], face_neck]);
    assert!(model_16 == source);
    assert!(model_15 != source);
    assert_materials_defined(&model_15, &mtl_15);
}

// TC-MOD-52
#[test]
fn a_member_s_model_whose_mtl_is_a_common_file_is_moved_too() {
    let sandbox = Sandbox::new("conversion_precheck_prefox_common_mtl");
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    let player = slot_05(export);
    sandbox.write(&format!("{player}/face_high.model"), &source);
    sandbox.write(&format!("{player}/face_high.mtl.common"), b"");
    sandbox.write(&format!("exports/{export}/Common/face_high.mtl"), &mtl);

    let (code, lines, entries) = compiled_for(&sandbox, 15, "", export);

    assert_eq!(
        lines,
        followed_by(
            &[
                "Info mtl_state_missing [Keep] at Common/face_high.mtl (file=face_high.mtl, count=7)",
                CLEAN[0],
                CLEAN[1],
            ],
            moved_cap_lines("at Players/05 - A", "face_high.model")
        )
    );
    assert_eq!(code, 0);
    let face = nested_entries(&entries[&face_cpk(5)]);
    let model = &face[&format!("{}oral_face_high_win32.model", face_folder(5))];
    assert!(*model != source);
    let common = common_output(&entries);
    assert_materials_defined(model, common["face_high.mtl"]);
}

// TC-MOD-52
#[test]
fn two_mtl_common_links_read_both_common_mtl_files() {
    // Two models, each with its own `.mtl.common` link to its own Common `.mtl`: the face task
    // reads both Common files, and each model is pre-checked with its own.
    let sandbox = Sandbox::new("conversion_precheck_prefox_two_common_mtl");
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    let player = slot_05(export);
    for stem in ["face_high", "hair_high"] {
        sandbox.write(&format!("{player}/{stem}.model"), &source);
        sandbox.write(&format!("{player}/{stem}.mtl.common"), b"");
        sandbox.write(&format!("exports/{export}/Common/{stem}.mtl"), &mtl);
    }

    let (code, lines, entries) = compiled_for(&sandbox, 15, "", export);

    let mut expected = followed_by(
        &[
            "Info mtl_state_missing [Keep] at Common/face_high.mtl (file=face_high.mtl, count=7)",
            "Info mtl_state_missing [Keep] at Common/hair_high.mtl (file=hair_high.mtl, count=7)",
            CLEAN[0],
            CLEAN[1],
        ],
        moved_cap_lines("at Players/05 - A", "face_high.model"),
    );
    expected.extend(moved_cap_lines("at Players/05 - A", "hair_high.model"));
    assert_eq!(lines, expected);
    assert_eq!(code, 0);
    let face = nested_entries(&entries[&face_cpk(5)]);
    for stem in ["face_high", "hair_high"] {
        let model = &face[&format!("{}oral_{stem}_win32.model", face_folder(5))];
        assert!(*model != source, "{stem}");
    }
}

/// The `EnvironmentMap` samplers of `set`, every material's.
fn environment_samplers(set: &MaterialSet) -> Vec<&Sampler> {
    set.materials
        .iter()
        .flat_map(|material| &material.entries)
        .filter_map(|entry| match entry {
            MaterialEntry::Sampler(sampler) if sampler.name == "EnvironmentMap" => Some(sampler),
            MaterialEntry::Sampler(_) | MaterialEntry::State(_) | MaterialEntry::Vector(_) => None,
        })
        .collect()
}

/// `clean_model()` (the tracer's right glove) with every material's shader set to
/// `fox3ddf_ggx`, the Fox shader of the `metal` family, naming no environment texture.
fn metal_model() -> Vec<u8> {
    let mut model = fmdl::Model::from_file(&fmdl::FmdlFile::read(&clean_model()).unwrap()).unwrap();
    for material in &mut model.materials {
        "fox3ddf_ggx".clone_into(&mut material.shader);
    }
    model.to_file().unwrap().write()
}

/// The bundled template environment map, `resources/templates/env.dds`.
fn environment_template() -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../resources/templates/env.dds"))
        .unwrap()
}

/// Slot 05's texture home on PES 15-17, as a `.mtl` names it.
const PRE_FOX_HOME_714_05: &str = "model/character/uniform/common/714/05 - A/";

/// The CPK path of the environment map in slot 05's texture home on PES 15-17.
const ENVIRONMENT_714_05: &str =
    "common/character1/model/character/uniform/common/714/05 - A/env.dds";

/// Writes slot 05 of the export `export` holding `boots.fmdl` made of `metal_model()`,
/// completes the export, and gives `compiled_metal` of its face's `boots.mtl`.
fn compiled_metal_boots(sandbox: &Sandbox, export: &str) -> (Vec<String>, MaterialSet, Vec<u8>) {
    sandbox.write(&format!("{}/boots.fmdl", slot_05(export)), &metal_model());
    complete_pes17(sandbox, export);
    compiled_metal(sandbox, "boots.mtl")
}

/// Compiles the sandbox's exports for PES 17 with `dds_compression` on, and gives the run's
/// lines, the `.mtl` named `mtl` of slot 05's face as `pes_model` reads it, and the bytes of
/// the CPK's `env.dds` in the slot's texture home, unwrapped: it is zlibbed as every DDS the
/// run emits. The run must exit 0.
fn compiled_metal(sandbox: &Sandbox, mtl: &str) -> (Vec<String>, MaterialSet, Vec<u8>) {
    let settings = format!("{}[compiler]\ndds_compression = true\n", pes17(sandbox));
    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);
    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let face = nested_entries(&entries[&face_cpk(5)]);
    let materials = MaterialSet::read(&face[&format!("{}{mtl}", face_folder(5))]).unwrap();
    let environment = entries
        .get(ENVIRONMENT_714_05)
        .unwrap_or_else(|| panic!("no {ENVIRONMENT_714_05}: {:?}", entries.keys()));
    let environment = wezlib::decompress(environment).unwrap();
    (lines, materials, environment)
}

/// Asserts that each of `materials` is the `metal` family's on PES 15-17 with its environment
/// map `env.dds` in the texture home `home` (`assert_metal_naming`).
fn assert_metal(materials: &[Material], home: &str) {
    assert_metal_naming(materials, &format!("{home}env.dds"));
}

/// Asserts that each of `materials` is the `metal` family's on PES 15-17: `Basic_CNSR`, its
/// samplers ending with the environment sampler naming `environment` as a `.mtl` names it,
/// with the `environment` role's settings, and the `Reflection` and `Shininess` vectors.
fn assert_metal_naming(materials: &[Material], environment: &str) {
    let expected = Sampler {
        name: "EnvironmentMap".to_owned(),
        path: environment.to_owned(),
        srgb: Some(false),
        minfilter: Some(Filter::Anisotropic),
        maxfilter: None,
        magfilter: Some(Filter::Linear),
        mipfilter: None,
        uaddr: Some(Address::Wrap),
        vaddr: Some(Address::Wrap),
        waddr: Some(Address::Wrap),
        maxaniso: Some(2),
    };
    assert!(!materials.is_empty());
    for material in materials {
        assert_eq!(material.shader, "Basic_CNSR", "{}", material.name);
        let samplers: Vec<&Sampler> = material
            .entries
            .iter()
            .filter_map(|entry| match entry {
                MaterialEntry::Sampler(sampler) => Some(sampler),
                MaterialEntry::State(_) | MaterialEntry::Vector(_) => None,
            })
            .collect();
        assert_eq!(samplers.last(), Some(&&expected), "{}", material.name);
        assert_eq!(
            samplers
                .iter()
                .filter(|sampler| sampler.name == "EnvironmentMap")
                .count(),
            1,
            "{}",
            material.name
        );
        // The samplers come first, as the converter writes them, the added one with them.
        let first_other = material
            .entries
            .iter()
            .position(|entry| !matches!(entry, MaterialEntry::Sampler(_)));
        assert_eq!(first_other, Some(samplers.len()), "{}", material.name);
        let vectors: Vec<&Vector> = material
            .entries
            .iter()
            .filter_map(|entry| match entry {
                MaterialEntry::Vector(vector) => Some(vector),
                MaterialEntry::Sampler(_) | MaterialEntry::State(_) => None,
            })
            .collect();
        assert_eq!(
            vectors,
            [
                &Vector {
                    name: "Reflection".to_owned(),
                    components: vec![1.0, 1.0, 1.0, 0.0],
                },
                &Vector {
                    name: "Shininess".to_owned(),
                    components: vec![0.9, 0.0, 0.0, 1.0],
                },
            ],
            "{}",
            material.name
        );
    }
}

// TC-MOD-36
#[test]
fn a_fox_metal_material_compiled_for_pes_17_reflects_the_template_environment_map() {
    let sandbox = Sandbox::new("conversion_metal_template");
    let export = "co Midcup Metal";

    let (lines, materials, environment) = compiled_metal_boots(&sandbox, export);

    assert!(
        lines
            .iter()
            .all(|line| !line.contains("template_override_active")),
        "{lines:#?}"
    );
    assert_metal(&materials.materials, PRE_FOX_HOME_714_05);
    assert!(
        environment == environment_template(),
        "env.dds is the bundled template"
    );
}

// TC-MOD-36
#[test]
fn a_linked_face_folder_s_metal_material_reflects_the_environment_map_in_the_player_s_home() {
    let sandbox = Sandbox::new("conversion_metal_shared_face");
    write_round_hat(&sandbox, "co Midcup Metal", &metal_model());
    complete_pes17(&sandbox, "co Midcup Metal");

    let (_, materials, environment) = compiled_metal(&sandbox, "hat.mtl");

    assert_metal(&materials.materials, PRE_FOX_HOME_714_05);
    assert!(
        environment == environment_template(),
        "env.dds is the bundled template"
    );
}

// TC-MOD-90
#[test]
fn a_member_s_own_env_dds_is_the_environment_map_a_metal_material_names() {
    let sandbox = Sandbox::new("conversion_metal_own");
    let export = "co Midcup Metal";
    // Already WESYS-wrapped, so it is emitted as it is, not re-encoded, and its bytes tell it
    // from any other.
    sandbox.write(
        &format!("{}/env.dds", slot_05(export)),
        &wezlib::compress(&small_dds()),
    );

    let (_, materials, environment) = compiled_metal_boots(&sandbox, export);

    assert_metal(&materials.materials, PRE_FOX_HOME_714_05);
    assert!(environment == small_dds(), "env.dds is the member's");
}

// TC-MOD-90
#[test]
fn an_env_texture_link_is_the_environment_map_a_metal_material_names() {
    let sandbox = Sandbox::new("conversion_metal_env_link");
    let export = "co Midcup Metal";
    sandbox.write(&format!("{}/boots.fmdl", slot_05(export)), &metal_model());
    sandbox.write(&format!("{}/env.dds.common", slot_05(export)), b"");
    // Already WESYS-wrapped, so it is emitted as it is and its bytes tell it from the template.
    sandbox.write(
        &format!("exports/{export}/Common/env.dds"),
        &wezlib::compress(&small_dds()),
    );
    complete_pes17(&sandbox, export);
    let settings = format!("{}[compiler]\ndds_compression = true\n", pes17(&sandbox));

    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    // The template is not emitted into the home: the link's Common texture is the map.
    assert!(
        !entries.contains_key(ENVIRONMENT_714_05),
        "{:?}",
        entries.keys()
    );
    let face = nested_entries(&entries[&face_cpk(5)]);
    let materials = MaterialSet::read(&face[&format!("{}boots.mtl", face_folder(5))]).unwrap();
    assert_metal_naming(
        &materials.materials,
        "model/character/uniform/common/714/env.dds",
    );
    let common = common_output(&entries);
    let environment = wezlib::decompress(common["env.dds"]).unwrap();
    assert!(environment == small_dds(), "env.dds is the Common one");
}

// TC-MOD-90
#[test]
fn a_templates_env_dds_replaces_the_bundled_environment_map() {
    let sandbox = Sandbox::new("conversion_metal_override");
    let export = "co Midcup Metal";
    sandbox.write("data/templates/env.dds", &small_dds());

    let (lines, materials, environment) = compiled_metal_boots(&sandbox, export);

    let active = format!(
        "Info template_override_active [Keep] (path={})",
        sandbox.display("data/templates/env.dds")
    );
    assert!(lines.contains(&active), "{lines:#?}");
    assert_metal(&materials.materials, PRE_FOX_HOME_714_05);
    assert!(environment == small_dds(), "env.dds is the override");
}

// TC-MOD-36
#[test]
fn a_shared_boots_folder_s_metal_material_reflects_the_environment_map_beside_its_models() {
    let sandbox = Sandbox::new("conversion_metal_shared_boots");
    let export = "co Midcup Metal";
    write_slot_05_face(&sandbox, export);
    sandbox.write(&format!("{}/Mud.boots", slot_05(export)), b"");
    sandbox.write(
        &format!("exports/{export}/Boots/Mud/boots.fmdl"),
        &metal_model(),
    );
    complete_pes17(&sandbox, export);
    let settings = format!("{}[compiler]\ndds_compression = true\n", pes17(&sandbox));

    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let boots = entries_under(&entries, BOOTS_K0625);
    let names: Vec<&str> = boots.keys().copied().collect();
    assert_eq!(names, ["boots.model", "boots.mtl", "env.dds"]);
    // The shared output's textures sit beside its models, the template's among them.
    let materials = MaterialSet::read(boots["boots.mtl"]).unwrap();
    assert_metal(&materials.materials, "./");
    assert!(
        wezlib::decompress(boots["env.dds"]).unwrap() == environment_template(),
        "env.dds is the bundled template"
    );
    // The player's face converts nothing: his home gets no environment map.
    assert!(
        !entries.contains_key(ENVIRONMENT_714_05),
        "{:?}",
        entries.keys()
    );
}

/// Compiles for PES 17 with `dds_compression` on an export holding slot 05's own face and
/// `Common/legs.fmdl` made of `metal_model()`, with `env`, when given, as `Common/env.dds`,
/// the export completed first. Gives the Common output's `legs.mtl` as `pes_model` reads it,
/// and its `env.dds`, unwrapped.
fn compiled_common_metal(sandbox: &Sandbox, env: Option<&[u8]>) -> (MaterialSet, Vec<u8>) {
    let export = "co Midcup Metal";
    write_slot_05_face(sandbox, export);
    let common = format!("exports/{export}/Common");
    sandbox.write(&format!("{common}/legs.fmdl"), &metal_model());
    if let Some(env) = env {
        sandbox.write(&format!("{common}/env.dds"), env);
    }
    complete_pes17(sandbox, export);
    let settings = format!("{}[compiler]\ndds_compression = true\n", pes17(sandbox));

    let run = sandbox.run(&settings, &["compile", "--no-deploy"]);

    let lines = run.messages();
    assert_eq!(run.exit_code(), 0, "{lines:#?}");
    let entries = cpk_entries(&sandbox.root.join("output/4cc_99_test.cpk"));
    let output = common_output(&entries);
    let names: Vec<&str> = output.keys().copied().collect();
    assert_eq!(names, ["env.dds", "legs.mtl", "oral_legs_win32.model"]);
    let materials = MaterialSet::read(output["legs.mtl"]).unwrap();
    (materials, wezlib::decompress(output["env.dds"]).unwrap())
}

// TC-MOD-36
#[test]
fn a_common_fmdl_s_metal_material_reflects_the_template_in_the_common_output() {
    let sandbox = Sandbox::new("conversion_metal_common");

    let (materials, environment) = compiled_common_metal(&sandbox, None);

    assert_metal_naming(
        &materials.materials,
        "model/character/uniform/common/714/env.dds",
    );
    assert!(
        environment == environment_template(),
        "env.dds is the bundled template"
    );
}

// TC-MOD-51
#[test]
fn a_common_model_with_no_mtl_in_common_is_packed_as_it_is() {
    // The cap, which PES 2015's pre-check flags, alone in `Common/`: its materials are the
    // linking player's own `cap.mtl`, or nobody's when no player links it. The conversion
    // has no set to read it with, so the Common output holds it as written.
    let export = "co Midcup Cap";
    let (source, mtl) = cap();
    for (name, linked) in [
        ("conversion_precheck_prefox_common_override", true),
        ("conversion_precheck_prefox_common_unlinked", false),
    ] {
        let sandbox = Sandbox::new(name);
        write_slot_05_face(&sandbox, export);
        if linked {
            let player = slot_05(export);
            sandbox.write(&format!("{player}/cap.model.common"), b"");
            sandbox.write(&format!("{player}/cap.mtl"), &mtl);
        }
        sandbox.write(&format!("exports/{export}/Common/cap.model"), &source);

        let (code, lines, entries) = compiled_for(&sandbox, 15, "", export);

        assert_eq!(code, 0, "{name}: {lines:#?}");
        assert!(
            !lines.iter().any(|line| line.contains("bone_folded")),
            "{name}: {lines:#?}"
        );
        let output = common_output(&entries);
        assert!(*output["oral_cap_win32.model"] == source, "{name}");
    }
}

// TC-MOD-90
#[test]
fn a_common_env_dds_is_the_environment_map_a_common_fmdl_s_metal_material_names() {
    let sandbox = Sandbox::new("conversion_metal_common_own");

    // Already WESYS-wrapped, so it is emitted as it is and its bytes tell it from the template.
    let (materials, environment) =
        compiled_common_metal(&sandbox, Some(&wezlib::compress(&small_dds())));

    assert_metal_naming(
        &materials.materials,
        "model/character/uniform/common/714/env.dds",
    );
    assert!(environment == small_dds(), "env.dds is the Common one");
}

/// Slot 05's packed `fcl_hair.fmdl`.
fn hair_71405(entries: &BTreeMap<String, Vec<u8>>) -> fmdl::Model {
    let package = fpk::FpkFile::read(&entries[FACE_71405_FPK]).unwrap();
    let file = fmdl::FmdlFile::read(package.get("fcl_hair.fmdl").unwrap()).unwrap();
    fmdl::Model::from_file(&file).unwrap()
}

/// `hair_71405`, once it is seen to hold a material of each of `merged_models`' two parts:
/// `rat` of `parts_rat.model`, `uni_shirts` of `uniform_rat.model`.
fn both_rat_parts_merged(entries: &BTreeMap<String, Vec<u8>>) -> fmdl::Model {
    let model = hair_71405(entries);
    let materials: Vec<&str> = model
        .materials
        .iter()
        .map(|material| material.name.as_str())
        .collect();
    for name in ["rat", "uni_shirts"] {
        assert!(materials.contains(&name), "{name} in {materials:?}");
    }
    model
}

// TC-MOD-110
#[test]
fn a_pre_fox_face_s_model_parts_merge_after_their_conversion_for_pes_21() {
    let sandbox = Sandbox::new("conversion_model_parts_merged");
    let export = "co Midcup Merged Models";
    // `parts_rat.model` and `uniform_rat.model` of a real member export the compiler
    // refused on PES 21 with `skl_merge_conflict` at `bone=dsk_hip`
    // (`tests/fixtures/merged_models/README.md`): converted one by one, the parts' shared
    // bones disagree only by float noise and a missing parent, which the FMDL merge's
    // tolerance and root rule accept.
    let fixture = |name: &str| {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/merged_models")
                .join(name),
        )
        .unwrap()
    };
    let player = slot_05(export);
    for name in [
        "parts_rat.model",
        "uniform_rat.model",
        "materials.mtl",
        "rat.dds",
        "boot_c.dds",
        "boot_n.dds",
        "boot_sr.dds",
    ] {
        sandbox.write(&format!("{player}/{name}"), &fixture(name));
    }

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(code, 0, "{lines:#?}");
    assert!(
        lines
            .iter()
            .any(|line| line.contains("fmdl_merged") && line.contains("fcl_hair.fmdl")),
        "{lines:#?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("skl_merge_conflict")),
        "{lines:#?}"
    );
    let model = both_rat_parts_merged(&entries);
    let chest = model
        .bones
        .iter()
        .position(|bone| bone.name == "sk_chest")
        .expect("the merged model keeps sk_chest");
    let parent = model.bones[chest]
        .parent
        .expect("sk_chest keeps its parent");
    assert_eq!(model.bones[parent].name, "sk_belly");
}

// TC-MOD-114
#[test]
fn two_parts_whose_mtl_files_define_one_name_differently_each_keep_their_own_material() {
    let export = "co Midcup Two Cards";
    let hair = tracer_player_file("fcl_hair.fmdl");
    let mut fmdl_card = fmdl::Model::from_file(&fmdl::FmdlFile::read(&hair).unwrap()).unwrap();
    fmdl_card.materials[0].name = "card".to_owned();
    let fmdl_card = fmdl_card.to_file().unwrap().write();
    let home = |below: &str| format!("{HOME_714_05}{below}");
    let body_colour = home("body.dds");
    let jessie_colour = HOME_714_05.replace("/sourceimages/", "/jessie/sourceimages/") + "body.dds";
    // A normal map of the older games' own for the body and another for the hat, both of
    // which the newer games draw as their neutral one.
    let older_normal_maps = Some([
        "model/character/body/skin_nrm.dds",
        "model/character/uniform/common/socks_nrm.dds",
    ]);
    // Each case's body, the hat's folder and picture, the two `.mtl` files' normal maps, and
    // the colour picture of `card_2` when the hat's material is renamed.
    for (case, body, hat_folder, hat_texture, normal_maps, card_2) in [
        ("two_textures", None, "", "hat", None, Some(home("hat.dds"))),
        ("one_texture", None, "", "body", None, None),
        // One name for two textures, each in the folder of its `.mtl`.
        (
            "two_folders",
            None,
            "jessie/",
            "body",
            None,
            Some(jessie_colour),
        ),
        (
            "an_fmdl",
            Some(&fmdl_card),
            "",
            "hat",
            None,
            Some(home("hat.dds")),
        ),
        ("two_normal_maps", None, "", "body", older_normal_maps, None),
    ] {
        let sandbox = Sandbox::new(&format!("conversion_two_cards_{case}"));
        let player = slot_05(export);
        let materials = |stem: &str, of: usize| match normal_maps {
            Some(normal_maps) => materials_with_textures(&format!("./{stem}.dds"), normal_maps[of]),
            None => materials_naming(stem),
        };
        match body {
            Some(body) => sandbox.write(&format!("{player}/body.fmdl"), body),
            None => {
                sandbox.write(&format!("{player}/body.model"), &card_model());
                sandbox.write(&format!("{player}/body.mtl"), &materials("body", 0));
            }
        }
        let hat = format!("{player}/{hat_folder}hat");
        sandbox.write(&format!("{hat}.model"), &card_model());
        sandbox.write(&format!("{hat}.mtl"), &materials(hat_texture, 1));
        for texture in ["body".to_owned(), format!("{hat_folder}{hat_texture}")] {
            sandbox.write(&format!("{player}/{texture}.dds"), &small_dds());
        }

        let (_, lines, entries) = compiled_for(&sandbox, 21, "", export);

        assert!(
            lines.iter().all(|line| !line.starts_with("Error")),
            "{case}: {lines:#?}"
        );
        let model = hair_71405(&entries);
        // Each mesh's material and the path of its colour picture, the parts in file-name
        // order.
        let drawn = drawn_materials(&model);
        let (hat, body) = drawn.split_last().unwrap();
        assert_eq!(
            *hat,
            card_2.map_or(("card", body_colour.clone()), |colour| ("card_2", colour)),
            "{case}: {drawn:?}"
        );
        // The FMDL body is the tracer's hair, whose `team_kit` is read as `dummy_kit`.
        let body_drawn = if case == "an_fmdl" {
            let kit =
                "/Assets/pes16/model/character/common/714/sourceimages/dummy_kit.dds".to_owned();
            let shirt = "/Assets/pes16/model/character/face/real/00000/sourceimages/shirt.dds";
            vec![
                ("card", kit),
                ("shirt", shirt.to_owned()),
                ("shirt antiblur", shirt.to_owned()),
            ]
        } else {
            vec![("card", body_colour.clone())]
        };
        assert_eq!(body, body_drawn, "{case}: {drawn:?}");
    }
}

/// Each mesh's material name in `model` and the path of the colour picture it names.
fn drawn_materials(model: &fmdl::Model) -> Vec<(&str, String)> {
    model
        .meshes
        .iter()
        .map(|mesh| {
            let material = &model.materials[mesh.material];
            let (_, colour) = material
                .textures
                .iter()
                .find(|(sampler, _)| sampler == "Base_Tex_SRGB")
                .unwrap();
            (
                material.name.as_str(),
                format!("{}{}", colour.directory, colour.file_name),
            )
        })
        .collect()
}

// TC-MOD-114
#[test]
fn the_gloves_cut_from_two_model_bodies_keep_each_body_s_material() {
    let export = "co Midcup Two Bodies";
    let sandbox = Sandbox::new("conversion_two_bodies");
    let player = slot_05(export);
    let materials = String::from_utf8(hand_split_fixture("body.mtl")).unwrap();
    let shadeless = materials.replace(r#"shader="Basic_C""#, r#"shader="Shadeless""#);
    assert_ne!(
        shadeless, materials,
        "premise: the two define it differently"
    );
    // The second body is the first lifted past the strip's own size, so a piece's height says
    // which body it is cut from.
    let body = hand_split_fixture("body.model");
    let legs = edited_model(&body, |model| {
        for mesh in &mut model.meshes {
            for position in &mut mesh.vertices.positions {
                position[1] += 2.0;
            }
        }
    });
    let heights = |bytes: &[u8]| {
        model_faces_fox_winding(bytes)
            .into_iter()
            .flatten()
            .map(|vertex| f32::from_bits(vertex[1]))
    };
    let body_top = heights(&body).fold(f32::MIN, f32::max);
    let legs_bottom = heights(&legs).fold(f32::MAX, f32::min);
    assert!(
        body_top < legs_bottom,
        "premise: the two bodies stand apart"
    );
    for (name, model, materials) in [("body", &body, materials), ("legs", &legs, shadeless)] {
        sandbox.write(&format!("{player}/{name}.model"), model);
        sandbox.write(&format!("{player}/{name}.mtl"), materials.as_bytes());
    }

    let (_, lines, entries) = compiled_for(&sandbox, 21, "", export);

    let glove = "Asset/model/character/glove/g0625/#Win/glove.fpk";
    for (package, model) in [
        (FACE_71405_FPK, "fcl_hair.fmdl"),
        (glove, "glove_l.fmdl"),
        (glove, "glove_r.fmdl"),
    ] {
        let bytes = entries
            .get(package)
            .unwrap_or_else(|| panic!("{package}: {lines:#?}"));
        let package = fpk::FpkFile::read(bytes).unwrap();
        let file = fmdl::FmdlFile::read(package.get(model).unwrap()).unwrap();
        let merged = fmdl::Model::from_file(&file).unwrap();
        let names: Vec<&str> = merged
            .materials
            .iter()
            .map(|material| material.name.as_str())
            .collect();
        assert_eq!(names, ["body_mat", "body_mat_2"], "{model}: {lines:#?}");
        // Each mesh's body, by where it stands, with the material it is drawn with and that
        // material's shader.
        let drawn: BTreeSet<(&str, &str, &str)> = merged
            .meshes
            .iter()
            .map(|mesh| {
                let positions = &mesh.vertices.positions;
                let from = if positions.iter().all(|position| position[1] <= body_top) {
                    "body"
                } else {
                    assert!(
                        positions.iter().all(|position| position[1] >= legs_bottom),
                        "{model}: a mesh of neither body: {positions:?}"
                    );
                    "legs"
                };
                let material = &merged.materials[mesh.material];
                (from, material.name.as_str(), material.shader.as_str())
            })
            .collect();
        assert_eq!(
            drawn,
            BTreeSet::from([
                ("body", "body_mat", "fox3ddf_blin"),
                ("legs", "body_mat_2", "fox3dfw_constant_srgb_ndr_solid"),
            ]),
            "{model}: {lines:#?}"
        );
    }
}

// TC-MOD-114
#[test]
fn every_piece_of_a_split_mesh_of_a_renamed_part_keeps_its_material() {
    let export = "co Midcup Two Cards";
    let sandbox = Sandbox::new("conversion_split_renamed");
    let player = slot_05(export);
    sandbox.write(&format!("{player}/body.model"), &card_model());
    sandbox.write(&format!("{player}/body.mtl"), &materials_naming("body"));
    // The hat's second material is named as the body's is, so it is renamed, and its mesh is
    // the one past the face limit.
    let hat = edited_card(|model| {
        model.materials = vec!["brim".to_owned(), "card".to_owned()];
        let mut dense = model.meshes[0].clone();
        dense.material = 1;
        add_places(&mut dense.vertices);
        dense.faces = over_the_face_limit(&dense.vertices.positions);
        model.meshes.push(dense);
    });
    let mut materials = MaterialSet::read(&set_defining("brim", "brim")).unwrap();
    let crown = MaterialSet::read(&set_defining("card", "crown")).unwrap();
    materials.materials.extend(crown.materials);
    sandbox.write(&format!("{player}/hat.model"), &hat);
    sandbox.write(&format!("{player}/hat.mtl"), &materials.write());
    for texture in ["body", "brim", "crown"] {
        sandbox.write(&format!("{player}/{texture}.dds"), &small_dds());
    }

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(code, 0, "{lines:#?}");
    let model = hair_71405(&entries);
    let drawn = drawn_materials(&model);
    let home = |below: &str| format!("{HOME_714_05}{below}");
    assert_eq!(
        drawn[..2],
        [("card", home("body.dds")), ("brim", home("brim.dds"))],
        "{drawn:?}"
    );
    let pieces = &drawn[2..];
    assert!(
        pieces.len() > 1
            && pieces
                .iter()
                .all(|piece| *piece == ("card_2", home("crown.dds"))),
        "{drawn:?}"
    );
    let split: usize = model.meshes[2..].iter().map(|mesh| mesh.faces.len()).sum();
    assert_eq!(split, OVER_THE_FACE_LIMIT);
}

// TC-MOD-114
#[test]
fn two_shirts_that_differ_in_alphatest_share_a_material_and_keep_their_own_transparency() {
    let export = "co Midcup Two Shirts";
    let sandbox = Sandbox::new("conversion_two_shirts");
    let player = slot_05(export);
    let tested = String::from_utf8(set_on_shader("Shirt_NB", true))
        .unwrap()
        .replace(
            r#"name="alphablend" value="1""#,
            r#"name="alphablend" value="0""#,
        );
    let untested = tested.replace(
        r#"name="alphatest" value="1""#,
        r#"name="alphatest" value="0""#,
    );
    assert!(
        tested.contains(r#"name="alphablend" value="0""#) && tested != untested,
        "premise: the two differ in alphatest alone: {tested}"
    );
    // The mesh of the second shirt is told from the first's by its number of faces.
    let shirts = [
        ("a_shirt", card_model(), tested),
        ("b_shirt", card_of(2, "card"), untested),
    ];
    for (name, model, materials) in &shirts {
        sandbox.write(&format!("{player}/{name}.model"), model);
        sandbox.write(&format!("{player}/{name}.mtl"), materials.as_bytes());
    }
    sandbox.write(&format!("{player}/skin.dds"), &small_dds());

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(code, 0, "{lines:#?}");
    let model = hair_71405(&entries);
    let kit = "/Assets/pes16/model/character/common/714/sourceimages/dummy_kit.dds".to_owned();
    assert_eq!(
        drawn_materials(&model),
        [("card", kit.clone()), ("card", kit)]
    );
    assert_eq!(model.materials.len(), 1);
    let faces: Vec<usize> = model.meshes.iter().map(|mesh| mesh.faces.len()).collect();
    assert_eq!(
        faces,
        [&shirts[0].1, &shirts[1].1].map(|shirt| model_faces_fox_winding(shirt).len())
    );
    let transparent: Vec<bool> = model
        .meshes
        .iter()
        .map(|mesh| mesh.alpha_flags & 128 != 0)
        .collect();
    assert_eq!(transparent, [true, false]);
}

// TC-MOD-111
#[test]
fn a_pre_fox_face_s_model_parts_merge_across_their_material_files_folders() {
    let sandbox = Sandbox::new("conversion_model_parts_across_mtl_folders");
    let export = "co Midcup Merged Models";
    // The same fixture parts as TC-MOD-110, but `uniform_rat.model` sits in `kit/` with a
    // copy of `materials.mtl`: its `.mtl` is another folder's, which no longer keeps the
    // parts apart — each converts on its own and the FMDL merge takes them.
    let fixture = |name: &str| {
        fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/merged_models")
                .join(name),
        )
        .unwrap()
    };
    let player = slot_05(export);
    sandbox.write(
        &format!("{player}/parts_rat.model"),
        &fixture("parts_rat.model"),
    );
    sandbox.write(
        &format!("{player}/materials.mtl"),
        &fixture("materials.mtl"),
    );
    sandbox.write(
        &format!("{player}/kit/uniform_rat.model"),
        &fixture("uniform_rat.model"),
    );
    sandbox.write(
        &format!("{player}/kit/materials.mtl"),
        &fixture("materials.mtl"),
    );
    for name in ["rat.dds", "boot_c.dds", "boot_n.dds", "boot_sr.dds"] {
        sandbox.write(&format!("{player}/{name}"), &fixture(name));
    }

    let (code, lines, entries) = compiled_for(&sandbox, 21, "", export);

    assert_eq!(code, 0, "{lines:#?}");
    assert!(
        !lines.iter().any(|line| line.contains("skl_merge_conflict")),
        "{lines:#?}"
    );
    let merged: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("fmdl_merged"))
        .collect();
    assert_eq!(merged.len(), 1, "{lines:#?}");
    assert!(merged[0].contains("fcl_hair.fmdl"), "{lines:#?}");
    both_rat_parts_merged(&entries);
}
