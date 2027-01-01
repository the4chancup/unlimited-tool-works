//! A model folder's own `face.xml` on PES 2018 to 2021 (`spec/team_compiler/messages.md`
//! "User-supplied `face.xml`"): it chooses the folder's `.model` files and the `.mtl` each is
//! converted with, its Errors drop the folder, and one that chooses nothing is ignored. The
//! materials of a converted model are read from the package `compile` writes.

use std::collections::BTreeMap;

use fmdl::ops::paths::texture_paths;
use fmdl::{FmdlFile, MaterialInstance, Model};

use crate::common::Sandbox;
use crate::compile::{cpk_entries, pes21_settings};
use crate::conversion::{card_of, edited_card, fmdl_faces, model_faces_fox_winding};
use crate::models::{face_diff_fixture, package_names};
use crate::prefox_faces::{
    card_materials, card_model, materials_naming, pre_fox_fixture, small_dds,
};
use crate::prefox_hand_split::hand_split_fixture;
use crate::prefox_user_xml::{FACE_HIGH, IDENTIFIED, face_xml, write_common_kit_set, write_folder};
use crate::{clean_model, clean_model_naming_in, findings_of};

/// The export every test compiles.
const EXPORT: &str = "co Midcup Xml";

/// Planning's note on an export with no root `colors.txt`.
const NO_COLORS: &str = "Info team_colors_missing [Keep] ()";

/// The boots package of slot 05.
const BOOTS_05: &str = "Asset/model/character/boots/k0625/#Win/boots.fpk";

/// Writes `bytes` at `path` of the export.
fn write(sandbox: &Sandbox, path: &str, bytes: &[u8]) {
    sandbox.write(&format!("exports/{EXPORT}/{path}"), bytes);
}

/// The card head with its one material, `card`, renamed `material`.
pub(crate) fn card_binding(material: &str) -> Vec<u8> {
    edited_card(|model| model.materials = vec![material.to_owned()])
}

/// The card head's material set with its one material, `card`, renamed `material`, naming the
/// texture `./<texture>.dds`.
pub(crate) fn set_defining(material: &str, texture: &str) -> Vec<u8> {
    let text = String::from_utf8(materials_naming(texture)).unwrap();
    assert!(text.contains(r#"name="card""#), "{text}");
    text.replace(r#"name="card""#, &format!(r#"name="{material}""#))
        .into_bytes()
}

/// The card head's material set with its one material, `card`, on `shader`. It names the texture
/// `./skin.dds` as its colour picture when `coloured`, and as its normal map otherwise.
pub(crate) fn set_on_shader(shader: &str, coloured: bool) -> Vec<u8> {
    let text = String::from_utf8(card_materials()).unwrap();
    let (old_shader, sampler) = (r#"shader="Shadeless""#, r#"name="DiffuseMap""#);
    assert!(
        text.contains(old_shader) && text.contains(sampler),
        "{text}"
    );
    let text = text.replace(old_shader, &format!(r#"shader="{shader}""#));
    if coloured {
        text.into_bytes()
    } else {
        text.replace(sampler, r#"name="NormalMap""#).into_bytes()
    }
}

/// The card head with its one mesh twice, the second on a material of its own, `twin`.
fn card_pair() -> Vec<u8> {
    edited_card(|model| {
        let mut twin = model.meshes[0].clone();
        twin.material = model.materials.len();
        model.materials.push("twin".to_owned());
        model.meshes.push(twin);
    })
}

/// The material set `set`, whose one material is `card`, with a second, `twin`, alike but for
/// its name.
fn paired(set: &[u8]) -> Vec<u8> {
    let text = std::str::from_utf8(set).unwrap();
    let end = text.find("</materialset>").unwrap();
    let card = &text[text.find("  <material ").unwrap()..end];
    let twin = card.replace(r#"name="card""#, r#"name="twin""#);
    assert_ne!(twin, card, "{text}");
    [&text[..end], &twin, &text[end..]].concat().into_bytes()
}

/// Completes the export and compiles it for PES 21: the exit code, the export's findings and
/// the output CPK's entries, none when no CPK was written.
fn compiled(sandbox: &Sandbox) -> (u8, Vec<String>, BTreeMap<String, Vec<u8>>) {
    sandbox.complete(&format!("exports/{EXPORT}"));
    let run = sandbox.run(&pes21_settings(sandbox), &["compile", "--no-deploy"]);
    let findings = findings_of(&run.messages(), EXPORT)
        .into_iter()
        .map(str::to_owned)
        .collect();
    let cpk = sandbox.root.join("output/4cc_99_test.cpk");
    let entries = if cpk.exists() {
        cpk_entries(&cpk)
    } else {
        BTreeMap::new()
    };
    (run.exit_code(), findings, entries)
}

/// The face package of `slot`'s player among the CPK's `entries`.
fn face_of(entries: &BTreeMap<String, Vec<u8>>, slot: u8) -> &[u8] {
    &entries[&format!("Asset/model/character/face/real/714{slot:02}/#Win/face.fpk")]
}

/// The model `name` of the package `package`: the names of its materials, sorted, and the
/// directory and name of each texture of `textures` its paths name, sorted, each once.
fn converted(package: &[u8], name: &str, textures: &[&str]) -> (Vec<String>, Vec<String>) {
    let package = fpk::FpkFile::read(package).unwrap();
    let file = FmdlFile::read(package.get(name).unwrap()).unwrap();
    let mut materials: Vec<String> = Model::from_file(&file)
        .unwrap()
        .materials
        .into_iter()
        .map(|material| material.name)
        .collect();
    materials.sort();
    let mut named: Vec<String> = texture_paths(&file)
        .unwrap()
        .into_iter()
        .filter(|path| textures.contains(&path.file_name.as_str()))
        .map(|path| format!("{}{}", path.directory, path.file_name))
        .collect();
    named.sort();
    named.dedup();
    (materials, named)
}

/// The game's own textures of the characters, as an FMDL names their folder.
const GAME_COMMON: &str = "/Assets/pes16/model/character/common/sourceimages/";

/// Slot 05's texture home, and the team's Common output, as an FMDL names them.
const HOME_05: &str = "/Assets/pes16/model/character/common/714/05 - A/sourceimages/";
const COMMON: &str = "/Assets/pes16/model/character/common/714/sourceimages/";

/// Writes the folder `folder` of TC-XML-06: `body.model`, which binds `card`, `skin.mtl`, which
/// defines it, the `.mtl` the search by name would take, `body.mtl`, which defines only
/// `hat.model`'s `hat`, and a `face.xml` naming `body.model` with `skin.mtl` alone.
fn write_body_and_hat(sandbox: &Sandbox, folder: &str) {
    write(sandbox, &format!("{folder}/body.model"), &card_model());
    write(sandbox, &format!("{folder}/skin.mtl"), &card_materials());
    write(
        sandbox,
        &format!("{folder}/hat.model"),
        &card_binding("hat"),
    );
    write(
        sandbox,
        &format!("{folder}/body.mtl"),
        &set_defining("hat", "skin"),
    );
    write(sandbox, &format!("{folder}/skin.dds"), &small_dds());
    write(
        sandbox,
        &format!("{folder}/face.xml"),
        face_xml(&[r#"type="parts" path="./body.model" material="./skin.mtl""#]).as_bytes(),
    );
}

// TC-XML-06
#[test]
fn on_pes_21_the_xml_chooses_the_folder_s_models_and_their_mtl() {
    for (name, folder, combined) in [
        ("fox_xml_player", "Players/05 - A", &[][..]),
        (
            "fox_xml_shared_face",
            "Faces/Round",
            &["Info link_combined [Keep] at Players/05 - A (link=Round.face)"][..],
        ),
    ] {
        let sandbox = Sandbox::new(name);
        write_body_and_hat(&sandbox, folder);
        if !combined.is_empty() {
            write(&sandbox, "Players/05 - A/Round.face", b"");
        }

        let (code, findings, entries) = compiled(&sandbox);

        let unlisted =
            format!("Warning xml_model_unlisted [DropFile] at {folder}/hat.model (file=hat.model)");
        let fallback = format!("Info fmdl_fcl_hair_fallback [Keep] at {folder} (file=body.model)");
        assert_eq!(
            findings,
            [
                &[unlisted.as_str(), IDENTIFIED, fallback.as_str(), NO_COLORS][..],
                combined,
            ]
            .concat(),
            "{folder}"
        );
        assert_eq!(code, 0, "{folder}");
        assert_eq!(
            converted(face_of(&entries, 5), "fcl_hair.fmdl", &["skin.dds"]),
            (vec!["card".to_owned()], vec![format!("{HOME_05}skin.dds")]),
            "{folder}"
        );
    }
}

// TC-XML-06
#[test]
fn a_model_the_xml_leaves_out_stays_out_when_the_deep_pass_has_a_finding_too() {
    let sandbox = Sandbox::new("fox_xml_both_passes");
    let folder = "Players/05 - A";
    write_body_and_hat(&sandbox, folder);
    // The listed model's set names a texture nobody supplies, which the deep pass reports.
    write(
        &sandbox,
        &format!("{folder}/skin.mtl"),
        &materials_naming("absent"),
    );
    // So does the set that the search gives the model left out, which nothing reads.
    write(
        &sandbox,
        &format!("{folder}/body.mtl"),
        &set_defining("hat", "unread"),
    );

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(
        findings,
        [
            "Warning xml_model_unlisted [DropFile] at Players/05 - A/hat.model (file=hat.model)",
            "Warning mtl_texture_not_found [Keep] at Players/05 - A (file=skin.mtl, texture=./absent.dds, materials=card)",
            IDENTIFIED,
            "Info fmdl_fcl_hair_fallback [Keep] at Players/05 - A (file=body.model)",
            NO_COLORS,
        ]
    );
    assert_eq!(code, 0);
    let (materials, _) = converted(face_of(&entries, 5), "fcl_hair.fmdl", &[]);
    assert_eq!(materials, ["card"]);
}

// TC-XML-30
#[test]
fn an_entry_s_common_mtl_converts_its_model_and_its_texture_stays_in_common() {
    let sandbox = Sandbox::new("fox_xml_common_mtl");
    let player = "Players/05 - A";
    // The search would take `hat.mtl`, and no link of the folder leads to `Common/`.
    write(&sandbox, &format!("{player}/hat.model"), &card_model());
    write(
        &sandbox,
        &format!("{player}/hat.mtl"),
        &set_defining("other", "skin"),
    );
    write(
        &sandbox,
        &format!("{player}/face.xml"),
        face_xml(&[r#"type="parts" path="./hat.model" material="team_common_folder/cloth.mtl""#])
            .as_bytes(),
    );
    write(&sandbox, "Common/cloth.mtl", &card_materials());
    write(&sandbox, "Common/skin.dds", &small_dds());

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(
        findings,
        [
            IDENTIFIED,
            "Info fmdl_fcl_hair_fallback [Keep] at Players/05 - A (file=hat.model)",
            NO_COLORS,
        ]
    );
    assert_eq!(code, 0);
    assert_eq!(
        converted(face_of(&entries, 5), "fcl_hair.fmdl", &["skin.dds"]),
        (vec!["card".to_owned()], vec![format!("{COMMON}skin.dds")])
    );
    assert!(
        entries.contains_key("Asset/model/character/common/714/sourceimages/#windx11/skin.ftex"),
        "{:?}",
        entries.keys()
    );
}

// TC-XML-30
#[test]
fn an_entry_s_broken_common_mtl_leaves_the_folder_out_and_no_other_mtl_takes_its_place() {
    let sandbox = Sandbox::new("fox_xml_common_mtl_broken");
    let player = "Players/05 - A";
    // The set the search would take defines every material of the model.
    write(&sandbox, &format!("{player}/hat.model"), &card_model());
    write(&sandbox, &format!("{player}/hat.mtl"), &card_materials());
    write(&sandbox, &format!("{player}/skin.dds"), &small_dds());
    write(
        &sandbox,
        &format!("{player}/face.xml"),
        face_xml(&[r#"type="parts" path="./hat.model" material="team_common_folder/cloth.mtl""#])
            .as_bytes(),
    );
    write(&sandbox, "Common/cloth.mtl", b"not a material set");
    // Another player, so a CPK is written.
    write(&sandbox, "Players/07 - B/face_high.fmdl", &clean_model());

    let (code, findings, entries) = compiled(&sandbox);

    let error = pes_model::format::mtl::MaterialSet::read(b"not a material set").unwrap_err();
    assert_eq!(
        findings,
        [
            "Error model_mtl_not_found [DropFolder] at Players/05 - A (file=hat.model)",
            format!(
                "Error mtl_broken [DropFile] at Common/cloth.mtl (file=cloth.mtl, error={error})"
            )
            .as_str(),
            IDENTIFIED,
            NO_COLORS,
        ]
    );
    assert_eq!(code, 1);
    face_of(&entries, 7);
    assert!(
        entries.keys().all(|path| !path.contains("71405")),
        "{:?}",
        entries.keys()
    );
}

// TC-XML-30
#[test]
fn an_entry_brings_in_the_mtl_of_a_common_subfolder_that_it_names() {
    let broken = FmdlFile::read(b"not a model").unwrap_err();
    let dropped = format!(
        "Error model_broken [DropFolder] at Players/06 - B (file=face_high.fmdl, error={broken})"
    );
    // Whether or not the link of another player, whose folder is dropped, names the file too.
    for (name, linked) in [
        ("fox_xml_common_mtl_below_linked", true),
        ("fox_xml_common_mtl_below", false),
    ] {
        let sandbox = Sandbox::new(name);
        let player = "Players/05 - A";
        write(&sandbox, &format!("{player}/hat.model"), &card_model());
        write(
            &sandbox,
            &format!("{player}/face.xml"),
            face_xml(&[
                r#"type="parts" path="./hat.model" material="team_common_folder/sub/cloth.mtl""#,
            ])
            .as_bytes(),
        );
        write(&sandbox, "Common/sub/cloth.mtl", &card_materials());
        write(&sandbox, "Common/sub/skin.dds", &small_dds());
        if linked {
            write(&sandbox, "Players/06 - B/face_high.fmdl", b"not a model");
            write(&sandbox, "Players/06 - B/sub/cloth.mtl.common", b"");
        }

        let (code, findings, entries) = compiled(&sandbox);

        let expected: Vec<&str> = linked
            .then_some(dropped.as_str())
            .into_iter()
            .chain([
                IDENTIFIED,
                "Info fmdl_fcl_hair_fallback [Keep] at Players/05 - A (file=hat.model)",
                NO_COLORS,
            ])
            .collect();
        assert_eq!(findings, expected, "{name}");
        assert_eq!(code, u8::from(linked), "{name}");
        let below = "/Assets/pes16/model/character/common/714/sub/sourceimages/skin.dds";
        assert_eq!(
            converted(face_of(&entries, 5), "fcl_hair.fmdl", &["skin.dds"]),
            (vec!["card".to_owned()], vec![below.to_owned()]),
            "{name}"
        );
        let packed = "Asset/model/character/common/714/sub/sourceimages/#windx11/skin.ftex";
        assert!(entries.contains_key(packed), "{name}: {:?}", entries.keys());
    }
}

// TC-XML-31
#[test]
fn the_compiled_model_of_a_kit_set_takes_the_mtl_of_its_own_token() {
    let sandbox = Sandbox::new("fox_xml_kit_set");
    let player = "Players/05 - A";
    // Their numbers of faces tell the two models apart.
    for (kit, faces, texture) in [("kitF", 2, "plain"), ("kit2", 3, "away")] {
        write(
            &sandbox,
            &format!("{player}/pants_{kit}.model"),
            &card_of(faces, "card"),
        );
        write(
            &sandbox,
            &format!("{player}/pants_{kit}.mtl"),
            &materials_naming(texture),
        );
        write(&sandbox, &format!("{player}/{texture}.dds"), &small_dds());
    }
    // The one that the search by name would take.
    write(
        &sandbox,
        &format!("{player}/pants.mtl"),
        &set_defining("other", "away"),
    );
    write(
        &sandbox,
        &format!("{player}/face.xml"),
        face_xml(&[r#"type="parts" path="./pants_kitN.model" material="./pants_kitN.mtl""#])
            .as_bytes(),
    );

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(
        findings,
        [
            IDENTIFIED,
            "Info fmdl_fcl_hair_fallback [Keep] at Players/05 - A (file=pants_kitF.model)",
            NO_COLORS,
            "Warning kit_variant_model_left_out [Keep] at Players/05 - A (model=pants_kitN.model, used=pants_kitF.model)",
        ]
    );
    assert_eq!(code, 0);
    let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
    assert_eq!(
        fmdl_faces(&entries, face, "fcl_hair.fmdl"),
        model_faces_fox_winding(&card_of(2, "card"))
    );
    assert_eq!(
        converted(
            face_of(&entries, 5),
            "fcl_hair.fmdl",
            &["plain.dds", "away.dds"]
        ),
        (vec!["card".to_owned()], vec![format!("{HOME_05}plain.dds")])
    );
}

// TC-XML-32
#[test]
fn on_pes_21_an_entry_that_names_a_kit_s_set_in_common_brings_the_set_s_fallback() {
    let sandbox = Sandbox::new("fox_xml_common_kit_set");
    write_common_kit_set(&sandbox, EXPORT);

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(
        findings,
        [
            IDENTIFIED,
            NO_COLORS,
            "Warning kit_variant_model_left_out [Keep] at Players/05 - A (model=parts_kitN.model, used=parts_kit2.model)",
        ]
    );
    assert_eq!(code, 0);
    let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
    assert_eq!(
        fmdl_faces(&entries, face, "fcl_hair.fmdl"),
        model_faces_fox_winding(&card_of(2, "cloth"))
    );
    assert_eq!(
        converted(face_of(&entries, 5), "fcl_hair.fmdl", &["skin.dds"]),
        (vec!["cloth".to_owned()], vec![format!("{HOME_05}skin.dds")])
    );
}

// TC-XML-33
#[test]
fn on_pes_21_an_entry_that_names_a_model_of_common_brings_it_once() {
    for (name, linked) in [
        ("fox_xml_common_model", false),
        ("fox_xml_common_model_linked", true),
    ] {
        let sandbox = Sandbox::new(name);
        write_folder(
            &sandbox,
            EXPORT,
            "05 - A",
            "face_high",
            &face_xml(&[
                FACE_HIGH,
                r#"type="parts" path="team_common_folder/legs.model" material="./parts.mtl""#,
            ]),
        );
        write(
            &sandbox,
            "Players/05 - A/parts.mtl",
            &set_defining("cloth", "skin"),
        );
        write(&sandbox, "Common/legs.model", &card_of(2, "cloth"));
        // The search by name would take it.
        write(&sandbox, "Common/legs.mtl", &set_defining("other", "skin"));
        if linked {
            write(&sandbox, "Players/05 - A/legs.model.common", b"");
        }

        let (code, findings, entries) = compiled(&sandbox);

        // The note on a model's name is about his own link, not about the entry.
        let note = "Info fmdl_fcl_hair_fallback [Keep] at Players/05 - A (file=legs.model.common)";
        let expected: &[&str] = if linked {
            &[IDENTIFIED, note, NO_COLORS]
        } else {
            &[IDENTIFIED, NO_COLORS]
        };
        assert_eq!(findings, expected, "{name}");
        assert_eq!(code, 0, "{name}");
        let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
        assert_eq!(
            fmdl_faces(&entries, face, "fcl_hair.fmdl"),
            model_faces_fox_winding(&card_of(2, "cloth")),
            "{name}"
        );
        assert_eq!(
            converted(face_of(&entries, 5), "fcl_hair.fmdl", &["skin.dds"]),
            (vec!["cloth".to_owned()], vec![format!("{HOME_05}skin.dds")]),
            "{name}"
        );
    }
}

// TC-XML-32
#[test]
fn a_set_of_common_an_entry_names_is_checked_as_a_model_of_his_would_be() {
    let undefined = "Warning model_material_undefined [Keep] at Players/05 - A \
                     (file=Common/parts_kit2.model, mtl=parts.mtl, materials=cloth)";
    let dropped = "Error link_target_dropped [DropFolder] at Players/05 - A \
                   (link=parts_kitN.model.common, target=Common/parts_kit2.model, finding=model_broken)";
    let one_kit = "Warning kit_variant_model_left_out [Keep] at Players/05 - A \
                   (model=parts_kitN.model, used=parts_kit2.model)";
    let undefined_in_the_next = "Warning model_material_undefined [Keep] at Players/05 - A \
                                 (file=Common/parts_kit3.model, mtl=parts.mtl, materials=cloth)";
    // His package's converted model: its faces, its material, and the stand-in this one is given.
    let white = |faces| {
        (
            model_faces_fox_winding(&card_of(faces, "cloth")),
            (
                vec!["cloth".to_owned()],
                vec![format!("{GAME_COMMON}dummy_bsm.dds")],
            ),
        )
    };
    let without_cloth = ("Players/05 - A/parts.mtl", set_defining("other", "skin"));
    let broken = |path| (path, b"not a model".to_vec());
    for (name, files, expected, exit, in_his_package) in [
        // The `.mtl` that the entry gives the set lacks its material.
        (
            "fox_xml_common_kit_set_mtl",
            vec![without_cloth.clone()],
            &[undefined, one_kit][..],
            0,
            Some(white(2)),
        ),
        // The set's first model can't be read, so the `.mtl` is checked against the next one.
        (
            "fox_xml_common_kit_set_one_broken",
            vec![broken("Common/parts_kit2.model"), without_cloth],
            &[undefined_in_the_next],
            1,
            Some(white(3)),
        ),
        // No model of the set can be read.
        (
            "fox_xml_common_kit_set_broken",
            vec![
                broken("Common/parts_kit2.model"),
                broken("Common/parts_kit3.model"),
            ],
            &[dropped],
            1,
            None,
        ),
    ] {
        let sandbox = Sandbox::new(name);
        write_common_kit_set(&sandbox, EXPORT);
        for (path, bytes) in &files {
            write(&sandbox, path, bytes);
        }

        let (code, findings, entries) = compiled(&sandbox);

        let on_folder: Vec<&String> = findings
            .iter()
            .filter(|line| line.contains("Players/05 - A") && !line.starts_with("Info"))
            .collect();
        assert_eq!(on_folder, expected, "{findings:#?}");
        assert_eq!(code, exit, "{name}");
        let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
        let package = entries.get(face).map(|package| {
            (
                fmdl_faces(&entries, face, "fcl_hair.fmdl"),
                converted(package, "fcl_hair.fmdl", &["dummy_bsm.dds"]),
            )
        });
        assert_eq!(package, in_his_package, "{name}");
    }
}

/// The low and the high corner of the box around `positions`.
fn corners<'a>(positions: impl Iterator<Item = &'a [f32; 3]>) -> [[f32; 3]; 2] {
    positions.fold([[f32::MAX; 3], [f32::MIN; 3]], |[low, high], position| {
        [
            std::array::from_fn(|axis| low[axis].min(position[axis])),
            std::array::from_fn(|axis| high[axis].max(position[axis])),
        ]
    })
}

// TC-XML-36
#[test]
fn on_pes_21_a_model_without_bones_typed_head_stands_on_the_head() {
    let boneless = edited_card(|model| {
        assert!(!model.bones.is_empty(), "the card has bones to take away");
        model.bones.clear();
        for mesh in &mut model.meshes {
            mesh.bone_group.clear();
            mesh.vertices.bone_indices = None;
            mesh.vertices.bone_weights = None;
        }
        // Each mesh is bound by itself.
        model.meshes.push(model.meshes[0].clone());
    });
    let source = pes_model::format::PreFoxModel::read(&boneless).unwrap();
    let source = pes_model::model::Model::from_file(&source).unwrap();
    let as_stored = corners(
        source
            .meshes
            .iter()
            .flat_map(|mesh| &mesh.vertices.positions),
    );
    // The head bone rests 1.6401 up and 0.0543 forward. Its own x points up, its y back, and its
    // z against the player's x.
    let [low, high] = as_stored;
    let on_the_head = [
        [-high[2], 1.6401 + low[0], 0.0543 - high[1]],
        [-low[2], 1.6401 + high[0], 0.0543 - low[1]],
    ];
    let boned = card_model();
    let cases = [
        // The type of the entry, whatever the model's name says.
        (5, "hat", Some("head"), &boneless, on_the_head),
        (
            6,
            "hat_model_type_head",
            Some("parts"),
            &boneless,
            as_stored,
        ),
        // The type that the name gives, with no xml.
        (7, "hat_model_type_head", None, &boneless, on_the_head),
        (8, "hat", None, &boneless, as_stored),
        // A model with bones of its own stands where they hold it.
        (9, "hat", Some("head"), &boned, as_stored),
    ];
    let sandbox = Sandbox::new("fox_typed_head");
    for (slot, stem, xml_type, model, _) in cases {
        let player = format!("Players/{slot:02} - A");
        write(&sandbox, &format!("{player}/{stem}.model"), model);
        write(&sandbox, &format!("{player}/{stem}.mtl"), &card_materials());
        write(&sandbox, &format!("{player}/skin.dds"), &small_dds());
        if let Some(xml_type) = xml_type {
            let entry =
                format!(r#"type="{xml_type}" path="./{stem}.model" material="./{stem}.mtl""#);
            write(
                &sandbox,
                &format!("{player}/face.xml"),
                face_xml(&[&entry]).as_bytes(),
            );
        }
    }

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(code, 0, "{findings:#?}");
    for (slot, stem, xml_type, source, expected) in cases {
        let package = fpk::FpkFile::read(face_of(&entries, slot)).unwrap();
        let file = FmdlFile::read(package.get("fcl_hair.fmdl").unwrap()).unwrap();
        let model = Model::from_file(&file).unwrap();
        let source = pes_model::format::PreFoxModel::read(source).unwrap();
        let source = pes_model::model::Model::from_file(&source).unwrap();
        assert_eq!(model.meshes.len(), source.meshes.len(), "slot {slot}");
        if expected == on_the_head {
            for mesh in &model.meshes {
                let indices = mesh.vertices.bone_indices.as_ref().unwrap();
                let weights = mesh.vertices.bone_weights.as_ref().unwrap();
                let bound = indices.iter().zip(weights).all(|(indices, weights)| {
                    indices.iter().zip(weights).any(|(&bone, &weight)| {
                        weight > 0
                            && model.bones[mesh.bone_group[usize::from(bone)]].name == "sk_head"
                    })
                });
                assert!(bound, "slot {slot}");
            }
        }
        let stands = corners(
            model
                .meshes
                .iter()
                .flat_map(|mesh| &mesh.vertices.positions),
        );
        let near = stands
            .iter()
            .flatten()
            .zip(expected.iter().flatten())
            .all(|(at, wanted)| (at - wanted).abs() < 1e-3);
        assert!(
            near,
            "slot {slot}, {stem} typed {xml_type:?}: {stands:?}, not {expected:?}"
        );
        let follows_the_head = model.meshes.iter().all(|mesh| {
            mesh.bone_group
                .iter()
                .any(|bone| model.bones[*bone].name == "sk_head")
        });
        assert_eq!(
            follows_the_head,
            expected == on_the_head || slot == 9,
            "slot {slot}"
        );
    }
}

// TC-XML-34
#[test]
fn on_pes_21_a_missing_material_is_the_kit_for_the_types_that_wear_it_and_white_for_others() {
    let sandbox = Sandbox::new("fox_missing_material_look");
    let kit = format!("{COMMON}dummy_kit.dds");
    let white = format!("{GAME_COMMON}dummy_bsm.dds");
    let lacking = set_defining("other", "skin");
    write(&sandbox, "Common/legs.model", &card_binding("kit"));
    write(&sandbox, "Common/legs.mtl", &lacking);
    let cases = [
        // The type of the entry, whatever the model's name says.
        (5, "hat", Some("shirt"), &kit),
        (6, "hat", Some("collar"), &kit),
        (7, "hat", Some("uniform"), &kit),
        (8, "hat", Some("head"), &white),
        (9, "body_uniform", Some("parts"), &white),
        // The type that the name gives, with no xml.
        (10, "body_uniform", None, &kit),
        (11, "hat", None, &white),
        // PES 2015's name for `uniform`, and the type of a face's own model.
        (15, "hat", Some("uniform_sub"), &kit),
        (16, "hat", Some("face_neck"), &white),
        // A type on which a kit's shader shows the kit, but a missing material does not.
        (17, "hat", Some("pants_sub"), &white),
    ];
    for (slot, stem, xml_type, _) in cases {
        let player = format!("Players/{slot:02} - A");
        write(
            &sandbox,
            &format!("{player}/{stem}.model"),
            &card_binding("kit"),
        );
        write(&sandbox, &format!("{player}/{stem}.mtl"), &lacking);
        if let Some(xml_type) = xml_type {
            let entry =
                format!(r#"type="{xml_type}" path="./{stem}.model" material="./{stem}.mtl""#);
            write(
                &sandbox,
                &format!("{player}/face.xml"),
                face_xml(&[&entry]).as_bytes(),
            );
        }
    }
    // A model of `Common/`, by an entry and by his own link.
    write_folder(
        &sandbox,
        EXPORT,
        "12 - A",
        "face_high",
        &face_xml(&[
            FACE_HIGH,
            r#"type="shirt" path="team_common_folder/legs.model" material="team_common_folder/legs.mtl""#,
        ]),
    );
    write(&sandbox, "Players/13 - A/legs.model.common", b"");
    // By an entry that leaves the `.mtl` to the search, with no link in his folder.
    write_folder(
        &sandbox,
        EXPORT,
        "14 - A",
        "face_high",
        &face_xml(&[
            FACE_HIGH,
            r#"type="shirt" path="team_common_folder/legs.model""#,
        ]),
    );

    let (code, findings, entries) = compiled(&sandbox);

    let reported: Vec<&String> = findings
        .iter()
        .filter(|line| !line.starts_with("Info"))
        .collect();
    assert_eq!(reported.len(), 13, "{findings:#?}");
    assert!(
        reported
            .iter()
            .all(|line| line.starts_with("Warning model_material_undefined [Keep]")),
        "{findings:#?}"
    );
    let unlinked = "Warning model_material_undefined [Keep] at Players/14 - A \
                    (file=Common/legs.model, mtl=Common/legs.mtl, materials=kit)";
    assert!(
        reported.iter().any(|line| *line == unlinked),
        "{findings:#?}"
    );
    assert_eq!(code, 0);
    let linked = [
        (12, "", None, &kit),
        (13, "", None, &white),
        (14, "", None, &kit),
    ];
    for (slot, _, xml_type, texture) in cases.into_iter().chain(linked) {
        let colours: Vec<(String, String)> = face_model(&entries, slot)
            .materials
            .iter()
            .map(|material| {
                let colour = sampler_textures(material)["Base_Tex_SRGB"].clone();
                (material.name.clone(), colour)
            })
            .collect();
        assert_eq!(
            colours,
            [("kit".to_owned(), texture.clone())],
            "slot {slot}, {xml_type:?}"
        );
    }
}

// TC-XML-37
#[test]
fn on_pes_21_a_kit_s_shader_on_clothes_shows_the_kit_and_any_other_material_its_own_picture() {
    let sandbox = Sandbox::new("fox_kit_material");
    let kit = || Some(format!("{COMMON}dummy_kit.dds"));
    let skin = || Some(format!("{GAME_COMMON}skin_color_1_bsm.dds"));
    let own = |slot: u8| Some(own_skin(slot));
    let cases = [
        (3, "Sleeve", "sleeve_sub", false, kit()),
        (4, "Sleeve", "sleeve_sub", true, kit()),
        (5, "Shirt_NB", "shirt", false, kit()),
        (6, "Shirt_NB", "shirt", true, kit()),
        (7, "Shirt_NB", "collar", false, kit()),
        (8, "Shirt_NB", "collar", true, kit()),
        (9, "Pants_NB", "pants_nocloth", false, kit()),
        (10, "Pants_NB", "pants_nocloth", true, kit()),
        (11, "Pants_NB", "pants_sub", false, kit()),
        (12, "Pants_NB", "pants_sub", true, kit()),
        (13, "Uniform", "uniform", false, kit()),
        (14, "Uniform", "uniform", true, kit()),
        (15, "Sleeve", "uniform", false, kit()),
        (16, "Sleeve", "uniform", true, kit()),
        (17, "Shirt_NB", "parts", false, None),
        (18, "Shirt_NB", "parts", true, own(18)),
        (19, "Basic_C", "shirt", false, None),
        (20, "Skin_New", "parts", false, skin()),
        (21, "Skin_New", "parts", true, own(21)),
        (22, "Shirt_NB", "uniform_sub", false, kit()),
        (23, "Shirt_NB", "uniform_sub", true, kit()),
    ];
    for (slot, shader, xml_type, coloured, _) in &cases {
        let player = format!("Players/{slot:02} - A");
        write(&sandbox, &format!("{player}/cap.model"), &card_pair());
        write(
            &sandbox,
            &format!("{player}/cap.mtl"),
            &paired(&set_on_shader(shader, *coloured)),
        );
        write(&sandbox, &format!("{player}/skin.dds"), &small_dds());
        let entry = format!(r#"type="{xml_type}" path="./cap.model" material="./cap.mtl""#);
        write(
            &sandbox,
            &format!("{player}/face.xml"),
            face_xml(&[&entry]).as_bytes(),
        );
    }

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(code, 0, "{findings:#?}");
    for (slot, shader, xml_type, coloured, expected) in cases {
        let textures = cap_textures(&entries, slot);
        let colour = textures.get("Base_Tex_SRGB").cloned();
        assert_eq!(
            colour, expected,
            "slot {slot}, {shader} typed {xml_type}, naming a picture: {coloured}"
        );
        if !coloured {
            let normal = textures.get("NormalMap_Tex_NRM");
            assert_eq!(normal, Some(&own_skin(slot)), "slot {slot}");
        }
    }
}

// TC-XML-37
#[test]
fn on_pes_21_two_models_that_share_a_kit_material_show_it_each_by_its_own_type() {
    let sandbox = Sandbox::new("fox_kit_material_shared");
    let player = "Players/05 - A";
    let (shirt, parts) = (card_model(), card_of(2, "card"));
    write(&sandbox, &format!("{player}/cap.model"), &shirt);
    write(&sandbox, &format!("{player}/mask.model"), &parts);
    write(
        &sandbox,
        &format!("{player}/cap.mtl"),
        &set_on_shader("Shirt_NB", true),
    );
    write(&sandbox, &format!("{player}/skin.dds"), &small_dds());
    write(
        &sandbox,
        &format!("{player}/face.xml"),
        face_xml(&[
            r#"type="shirt" path="./cap.model" material="./cap.mtl""#,
            r#"type="parts" path="./mask.model" material="./cap.mtl""#,
        ])
        .as_bytes(),
    );

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(code, 0, "{findings:#?}");
    let merged = face_model(&entries, 5);
    // Each model's one mesh is told by its number of faces.
    let faces: Vec<usize> = merged.meshes.iter().map(|mesh| mesh.faces.len()).collect();
    assert_eq!(
        faces,
        [&shirt, &parts].map(|model| model_faces_fox_winding(model).len()),
        "both models are in the package"
    );
    let colours: Vec<String> = merged
        .meshes
        .iter()
        .map(|mesh| sampler_textures(&merged.materials[mesh.material])["Base_Tex_SRGB"].clone())
        .collect();
    assert_eq!(colours, [format!("{COMMON}dummy_kit.dds"), own_skin(5)]);
}

/// The path of the `skin.dds` in the folder of `slot`'s player, as an FMDL names it.
fn own_skin(slot: u8) -> String {
    format!("/Assets/pes16/model/character/common/714/{slot:02} - A/sourceimages/skin.dds")
}

/// The `fcl_hair.fmdl` of the face package of `slot`'s player, which holds his converted models.
fn face_model(entries: &BTreeMap<String, Vec<u8>>, slot: u8) -> Model {
    packed_model(face_of(entries, slot), "fcl_hair.fmdl")
}

/// The model `name` of the package `package`.
fn packed_model(package: &[u8], name: &str) -> Model {
    let package = fpk::FpkFile::read(package).unwrap();
    let file = FmdlFile::read(package.get(name).unwrap()).unwrap();
    Model::from_file(&file).unwrap()
}

/// The path of each texture that `material` names, by its sampler.
fn sampler_textures(material: &MaterialInstance) -> BTreeMap<String, String> {
    material
        .textures
        .iter()
        .map(|(sampler, texture)| {
            let path = format!("{}{}", texture.directory, texture.file_name);
            (sampler.clone(), path)
        })
        .collect()
}

/// The path of each texture that the two materials of `slot`'s converted `cap.model`, a
/// `card_pair`, name alike, by its sampler.
fn cap_textures(entries: &BTreeMap<String, Vec<u8>>, slot: u8) -> BTreeMap<String, String> {
    let model = face_model(entries, slot);
    let [first, second] = model.materials.as_slice() else {
        panic!("two materials: {:?}", model.materials)
    };
    let textures = sampler_textures(first);
    assert_eq!(sampler_textures(second), textures, "slot {slot}");
    textures
}

// TC-XML-38
#[test]
fn on_pes_21_the_older_games_own_pictures_give_way_to_the_newer_ones_and_the_export_s_stay() {
    let sandbox = Sandbox::new("fox_game_pictures");
    let game = |name: &str| format!("/Assets/pes16/model/character/common/sourceimages/{name}");
    let [own, held] = ["06", "08"]
        .map(|slot| format!("{COMMON}skin.dds").replace("/714/", &format!("/714/{slot} - A/")));
    let cloth = format!("{COMMON}cloth.dds");
    let skin = "model/character/body/skin_bsm_1.dds";
    // Each player's colour, normal and specular maps, as his `.mtl` and as the FMDL name them.
    let cases = [
        (
            5,
            [
                "model/character/face/common/face_eyelash.dds",
                "model/character/body/skin_nrm.dds",
                "common_folder/specular.dds",
            ],
            [
                game("face_eyelash_alp.dds"),
                game("dummy_nrm.dds"),
                game("dummy_srm.dds"),
            ],
        ),
        (
            6,
            ["./skin.dds", "./skin.dds", "./skin.dds"],
            [own.clone(), own.clone(), own],
        ),
        (
            7,
            [
                skin,
                "team_common_folder/cloth.dds",
                "model/character/uniform/common/team_folder/cloth.dds",
            ],
            [skin.to_owned(), cloth.clone(), cloth],
        ),
        (
            8,
            [
                "./skin.dds",
                "model/character/uniform/common/skin.dds",
                "model/character/body/skin.dds",
            ],
            [held.clone(), held.clone(), held],
        ),
        (
            9,
            [
                "model/character/face/common/Face_Eyelash",
                "model/character/body/skin_nrm.dds",
                "common_folder/specular.dds",
            ],
            [
                game("face_eyelash_alp.dds"),
                game("dummy_nrm.dds"),
                game("dummy_srm.dds"),
            ],
        ),
        // The kit stand-ins, which the games' modded programs replace.
        (
            10,
            [
                "./skin.dds",
                "common_folder/team_kit_nrm.dds",
                "common_folder/team_kit_srm.dds",
            ],
            [
                format!("{COMMON}skin.dds").replace("/714/", "/714/10 - A/"),
                "model/character/uniform/common/dummy_kit_nrm.dds".to_owned(),
                "model/character/uniform/common/dummy_kit_srm.dds".to_owned(),
            ],
        ),
    ];
    write(&sandbox, "Common/cloth.dds", &small_dds());
    for (slot, [colour, normal, specular], _) in &cases {
        let player = format!("Players/{slot:02} - A");
        let set = format!(
            r#"<materialset>
  <material name="card" shader="Basic_CNSR">
    <sampler name="DiffuseMap" path="{colour}" srgb="1" />
    <sampler name="NormalMap" path="{normal}" srgb="0" />
    <sampler name="SpecularMap" path="{specular}" srgb="1" />
  </material>
</materialset>
"#
        );
        write(&sandbox, &format!("{player}/cap.model"), &card_pair());
        write(
            &sandbox,
            &format!("{player}/cap.mtl"),
            &paired(set.as_bytes()),
        );
        write(&sandbox, &format!("{player}/skin.dds"), &small_dds());
        let entry = r#"type="parts" path="./cap.model" material="./cap.mtl""#;
        write(
            &sandbox,
            &format!("{player}/face.xml"),
            face_xml(&[entry]).as_bytes(),
        );
    }
    // A member's own FMDL keeps what it names.
    let kept = "model/character/body/skin_nrm.dds";
    write(
        &sandbox,
        "Players/11 - A/cap.fmdl",
        &clean_model_naming_in("dummy_nrm.dds", "skin_nrm.dds", "model/character/body/"),
    );

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(code, 0, "{findings:#?}");
    for (slot, _, expected) in cases {
        let textures = cap_textures(&entries, slot);
        let samplers = ["Base_Tex_SRGB", "NormalMap_Tex_NRM", "SpecularMap_Tex_LIN"];
        assert_eq!(
            samplers.map(|sampler| textures[sampler].clone()),
            expected,
            "slot {slot}"
        );
    }
    let normals: Vec<String> = face_model(&entries, 11)
        .materials
        .iter()
        .filter_map(|material| sampler_textures(material).remove("NormalMap_Tex_NRM"))
        .collect();
    assert!(
        !normals.is_empty() && normals.iter().all(|normal| normal == kept),
        "slot 11: {normals:?}"
    );
}

// TC-XML-31
#[test]
fn an_entry_into_a_subfolder_names_the_model_and_the_mtl_there() {
    let sandbox = Sandbox::new("fox_xml_subfolder");
    let player = "Players/05 - A";
    write(
        &sandbox,
        &format!("{player}/boots/oral_boots_win32.model"),
        &card_model(),
    );
    write(
        &sandbox,
        &format!("{player}/boots/leather.mtl"),
        &card_materials(),
    );
    // The one that the search by name would take.
    write(
        &sandbox,
        &format!("{player}/boots/boots.mtl"),
        &set_defining("other", "skin"),
    );
    write(&sandbox, &format!("{player}/boots/skin.dds"), &small_dds());
    // Of the name that the entry asks for, but directly in the folder.
    write(
        &sandbox,
        &format!("{player}/leather.mtl"),
        &set_defining("other", "skin"),
    );
    write(
        &sandbox,
        &format!("{player}/face.xml"),
        face_xml(&[
            r#"type="parts" path="./boots/oral_boots_*.model" material="./boots/leather.mtl""#,
        ])
        .as_bytes(),
    );

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(findings, [IDENTIFIED, NO_COLORS]);
    assert_eq!(code, 0);
    let below = "/Assets/pes16/model/character/common/714/05 - A/boots/sourceimages/skin.dds";
    assert_eq!(
        converted(&entries[BOOTS_05], "boots.fmdl", &["skin.dds"]),
        (vec!["card".to_owned()], vec![below.to_owned()])
    );
}

// TC-XML-26
#[test]
fn on_pes_21_an_xml_that_chooses_nothing_is_ignored_and_its_folder_compiles_as_without_it() {
    let of = |name: &str, with_xml: bool| {
        let sandbox = Sandbox::new(name);
        for player in ["Players/05 - A", "Players/06 - B"] {
            write(
                &sandbox,
                &format!("{player}/face_high.fmdl"),
                &clean_model(),
            );
            write(&sandbox, &format!("{player}/Crocs.boots"), b"");
        }
        write(&sandbox, "Players/06 - B/face_high.model", &card_model());
        write(&sandbox, "Players/06 - B/face_high.mtl", &card_materials());
        write(&sandbox, "Boots/Crocs/boots.model", &card_model());
        write(&sandbox, "Boots/Crocs/boots.mtl", &card_materials());
        write(&sandbox, "Boots/Crocs/skin.dds", &small_dds());
        if with_xml {
            // Slot 05's and the boots folder's name an absent model: an Error, were either
            // followed.
            let absent = face_xml(&[r#"type="parts" path="./absent.model""#]);
            write(&sandbox, "Players/05 - A/face.xml", absent.as_bytes());
            write(&sandbox, "Boots/Crocs/face.xml", absent.as_bytes());
            write(
                &sandbox,
                "Players/06 - B/face.xml",
                face_xml(&[FACE_HIGH]).as_bytes(),
            );
        }
        compiled(&sandbox)
    };

    let (with_code, with_findings, with_entries) = of("fox_xml_ignored", true);
    let (without_code, without_findings, without_entries) = of("fox_xml_ignored_without", false);

    assert_eq!((with_code, without_code), (0, 0));
    let ids_unrecorded = "Warning shared_ids_unrecorded [Keep] (team=714)";
    assert_eq!(
        with_findings,
        [
            IDENTIFIED,
            "Info xml_ignored_fox [Keep] at Players/05 - A (file=face.xml)",
            "Info xml_ignored_fox [Keep] at Players/06 - B (file=face.xml)",
            "Info xml_ignored_fox [Keep] at Boots/Crocs (file=face.xml)",
            ids_unrecorded,
            NO_COLORS,
        ]
    );
    assert_eq!(without_findings, [IDENTIFIED, ids_unrecorded, NO_COLORS]);
    let boots: Vec<&String> = with_entries
        .keys()
        .filter(|path| path.ends_with("/boots.fpk"))
        .collect();
    let [boots] = boots.as_slice() else {
        panic!("{:?}", with_entries.keys());
    };
    assert_eq!(
        converted(&with_entries[*boots], "boots.fmdl", &[]).0,
        ["card"]
    );
    for slot in [5, 6] {
        let (materials, _) = converted(face_of(&with_entries, slot), "face_high.fmdl", &[]);
        assert!(!materials.contains(&"card".to_owned()), "{materials:?}");
    }
    assert_eq!(with_entries, without_entries);
}

// TC-XML-27
#[test]
fn on_pes_21_an_xml_s_errors_drop_its_folder_and_its_dif_and_warnings_say_nothing() {
    let sandbox = Sandbox::new("fox_xml_errors");
    let empty_dif = format!("<config><model level=\"0\" {FACE_HIGH}/><dif></dif></config>");
    let odd = r#"<config><model level="0" glow="1" type="cape" path="./face_high.model" material="./face_high.mtl"/></config>"#;
    let absent = face_xml(&[FACE_HIGH, r#"type="parts" path="./hat.model""#]);
    for (folder, xml) in [
        ("05 - A", absent.as_str()),
        ("06 - B", "<config><model"),
        ("07 - C", empty_dif.as_str()),
        ("08 - D", odd),
    ] {
        write_folder(&sandbox, EXPORT, folder, "face_high", xml);
    }
    // Slot 05's Error hides what the deep pass would say of his `.mtl`.
    write(
        &sandbox,
        "Players/05 - A/face_high.mtl",
        &materials_naming("absent"),
    );
    let bin = face_diff_fixture("plain.bin");
    write(&sandbox, "Players/07 - C/face_diff.bin", &bin);

    let (code, findings, entries) = compiled(&sandbox);

    let [not_found, broken, rest @ ..] = findings.as_slice() else {
        panic!("{findings:#?}");
    };
    assert_eq!(
        not_found,
        "Error xml_model_not_found [DropFolder] at Players/05 - A (attribute=path, value=./hat.model)"
    );
    assert!(
        broken.starts_with("Error xml_broken [DropFolder] at Players/06 - B (file=face.xml, "),
        "{broken}"
    );
    assert_eq!(rest, [IDENTIFIED, NO_COLORS]);
    assert_eq!(code, 1);
    for dropped in ["71405", "71406"] {
        assert!(
            entries.keys().all(|path| !path.contains(dropped)),
            "{:?}",
            entries.keys()
        );
    }
    let face = fpk::FpkFile::read(face_of(&entries, 7)).unwrap();
    assert_eq!(face.get("face_diff.bin").unwrap(), bin);
    for slot in [7, 8] {
        assert_eq!(
            converted(face_of(&entries, slot), "face_high.fmdl", &[]).0,
            ["card"],
            "{slot}"
        );
    }
}

// TC-XML-35
#[test]
fn on_pes_21_a_model_named_only_at_another_level_is_left_out_and_the_hair_stays() {
    let sandbox = Sandbox::new("fox_xml_level");
    let hidden = format!("<config><model level=\"4\" {FACE_HIGH}/></config>");
    let shown = format!(
        "<config><model level=\"4\" {FACE_HIGH}/><model level=\"0\" {FACE_HIGH}/>\
         <model level=\"4\" type=\"parts\" path=\"team_common_folder/legs.model\" material=\"./face_high.mtl\"/></config>"
    );
    for (folder, xml) in [("05 - A", &hidden), ("06 - B", &shown)] {
        write_folder(&sandbox, EXPORT, folder, "face_high", xml);
        let player = format!("Players/{folder}");
        write(
            &sandbox,
            &format!("{player}/hair_high_win32.model"),
            &card_binding("strand"),
        );
        write(
            &sandbox,
            &format!("{player}/hair.mtl"),
            &set_defining("strand", "skin"),
        );
    }
    write(&sandbox, "Common/legs.model", &card_model());

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(
        findings,
        [
            "Info xml_level_lod [DropFile] at Players/05 - A/face_high.model (file=face_high.model, level=4)",
            IDENTIFIED,
            NO_COLORS,
        ]
    );
    assert_eq!(code, 0);
    assert_eq!(
        package_names(face_of(&entries, 5)),
        ["face_diff.bin", "hair_high.fmdl"]
    );
    assert_eq!(
        converted(face_of(&entries, 5), "hair_high.fmdl", &[]).0,
        ["strand"]
    );
    assert_eq!(
        package_names(face_of(&entries, 6)),
        ["face_diff.bin", "face_high.fmdl", "hair_high.fmdl"]
    );
}

// TC-XML-28
#[test]
fn on_pes_21_the_near_hair_is_compiled_and_the_distant_one_is_not_with_an_xml_or_without() {
    let sandbox = Sandbox::new("fox_xml_hair");
    for folder in ["05 - A", "06 - A"] {
        let player = format!("Players/{folder}");
        for (name, bytes) in [
            ("face_high.model", card_model()),
            ("face_high.mtl", card_materials()),
            ("hair_high_win32.model", card_binding("strand")),
            ("hair.mtl", set_defining("strand", "skin")),
            // The game's own, whose material `hair.mtl` does not define.
            (
                "hair_d_win32.model",
                pre_fox_fixture("konami_hair_d_win32.model"),
            ),
            ("skin.dds", small_dds()),
        ] {
            write(&sandbox, &format!("{player}/{name}"), &bytes);
        }
    }
    write(
        &sandbox,
        "Players/05 - A/face.xml",
        face_xml(&[FACE_HIGH]).as_bytes(),
    );

    let (code, findings, entries) = compiled(&sandbox);

    assert_eq!(findings, [IDENTIFIED, NO_COLORS]);
    assert_eq!(code, 0);
    for slot in [5, 6] {
        let face = face_of(&entries, slot);
        assert_eq!(
            package_names(face),
            ["face_diff.bin", "face_high.fmdl", "hair_high.fmdl"],
            "{slot}"
        );
        assert_eq!(converted(face, "face_high.fmdl", &[]).0, ["card"], "{slot}");
        assert_eq!(
            converted(face, "hair_high.fmdl", &["skin.dds"]),
            (vec!["strand".to_owned()], vec![own_skin(slot)]),
            "{slot}"
        );
    }
}

// TC-MOD-115
#[test]
fn the_parts_of_a_split_hand_model_name_the_texture_of_the_mtl_that_the_xml_gives_it() {
    // The full-body strip (`tests/fixtures/hand_split/README.md`) as a hand model. Its `.mtl`,
    // which names no texture, gets a colour picture, `./skin.dds`.
    let set = String::from_utf8(hand_split_fixture("body.mtl")).unwrap();
    let material = r#"<material name="body_mat" shader="Basic_C">"#;
    assert!(set.contains(material), "{set}");
    let sampler = r#"<sampler name="DiffuseMap" path="./skin.dds" srgb="1" minfilter="linear" magfilter="linear" />"#;
    let set = set.replace(material, &format!("{material}{sampler}"));
    for (name, set_folder, entry_mtl, texture) in [
        (
            "fox_xml_hand_split_subfolder_mtl",
            "Players/05 - A/cards",
            "./cards/glove.mtl",
            "/Assets/pes16/model/character/common/714/05 - A/cards/sourceimages/skin.dds",
        ),
        (
            "fox_xml_hand_split_common_mtl",
            "Common",
            "team_common_folder/glove.mtl",
            "/Assets/pes16/model/character/common/714/sourceimages/skin.dds",
        ),
    ] {
        let sandbox = Sandbox::new(name);
        let player = "Players/05 - A";
        write(
            &sandbox,
            &format!("{player}/glove_l.model"),
            &hand_split_fixture("body.model"),
        );
        // A picture of the same name that is not the one the `.mtl` means.
        write(&sandbox, &format!("{player}/skin.dds"), &small_dds());
        write(&sandbox, &format!("{set_folder}/glove.mtl"), set.as_bytes());
        write(&sandbox, &format!("{set_folder}/skin.dds"), &small_dds());
        let entry = format!(r#"type="parts" path="./glove_l.model" material="{entry_mtl}""#);
        write(
            &sandbox,
            &format!("{player}/face.xml"),
            face_xml(&[&entry]).as_bytes(),
        );

        let (code, findings, entries) = compiled(&sandbox);

        assert_eq!(
            findings,
            [
                IDENTIFIED,
                NO_COLORS,
                "Info dummy_texture_added [Keep] at Players/05 - A (model=glove_l.model, material=0, sampler=NormalMap_Tex_NRM)",
                "Info dummy_texture_added [Keep] at Players/05 - A (model=glove_l.model, material=0, sampler=SpecularMap_Tex_LIN)",
                "Info model_hand_split [Keep] at Players/05 - A (model=glove_l.model, gloves=glove_l, glove_r)",
            ],
            "{name}"
        );
        assert_eq!(code, 0, "{name}");
        let face = "Asset/model/character/face/real/71405/#Win/face.fpk";
        let gloves = "Asset/model/character/glove/g0625/#Win/glove.fpk";
        for (package, model, faces) in [
            (face, "fcl_hair.fmdl", 24),
            (gloves, "glove_l.fmdl", 8),
            (gloves, "glove_r.fmdl", 8),
        ] {
            assert_eq!(
                fmdl_faces(&entries, package, model).len(),
                faces,
                "{name}: {model}"
            );
            let colours: Vec<String> = packed_model(&entries[package], model)
                .materials
                .iter()
                .map(|material| sampler_textures(material)["Base_Tex_SRGB"].clone())
                .collect();
            assert_eq!(colours, [texture], "{name}: {model}");
        }
    }
}
