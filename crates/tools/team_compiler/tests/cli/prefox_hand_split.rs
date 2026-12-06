//! `compile` for PES 2017: the hand auto-split of a face model whose vertices weigh on the
//! hand bones, its hands packed into the player's face CPK as two more models, typed `gloveL`
//! and `gloveR` in the generated `face.xml`.

use std::fs;
use std::path::Path;

use model_convert::affine::Affine;
use model_convert::formats::{fmdl::ir_to_fmdl, pes_model::ir_to_model};
use model_convert::ir::{
    Bone, CanonicalModel, Material, MaterialFamily, Mesh, MeshGroup, SourceFormat, Vertices,
};
use model_convert::skeletons::{Skeleton, skeletons};
use pes_model::format::PreFoxModel;
use pes_model::model::Model;
use pes_version::PesVersion;

use crate::common::Sandbox;
use crate::compile::tracer_kit;
use crate::prefox_faces::{
    compile_pes15, compile_pes17, face_cpk, face_folder, nested_entries, ordered_entries, pes17,
};
use crate::{Face, findings_of, sorted_faces};

/// The `hand_split` fixture `name`: the full-body strip with both hands on, as a pre-Fox
/// pair (`tests/fixtures/hand_split/README.md`).
fn hand_split_fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/hand_split")
            .join(name),
    )
    .unwrap()
}

/// The faces of the `.model` `bytes`, read back with `pes_model`, each in the `.model`'s own
/// winding, sorted (`sorted_faces`).
fn faces(bytes: &[u8]) -> Vec<Face> {
    let model = Model::from_file(&PreFoxModel::read(bytes).unwrap()).unwrap();
    sorted_faces(
        model
            .meshes
            .iter()
            .map(|mesh| (mesh.vertices.positions.as_slice(), mesh.faces.as_slice())),
    )
}

/// The (vertices, faces) of the `.model` `bytes`, read back with `pes_model`.
fn counts(bytes: &[u8]) -> (usize, usize) {
    let model = Model::from_file(&PreFoxModel::read(bytes).unwrap()).unwrap();
    model.meshes.iter().fold((0, 0), |(vertices, faces), mesh| {
        (
            vertices + mesh.vertices.positions.len(),
            faces + mesh.faces.len(),
        )
    })
}

// TC-MOD-43
#[test]
fn a_face_model_weighted_to_the_hand_bones_gives_its_face_two_glove_entries() {
    let sandbox = Sandbox::new("prefox_hand_split");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    // A full-body model with both hands on: 40 faces, of which each hand's split takes 8 and
    // the body keeps 24.
    sandbox.write(
        &format!("{player}/body.model"),
        &hand_split_fixture("body.model"),
    );
    sandbox.write(
        &format!("{player}/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info model_hand_split [Keep] at Players/05 - A (model=body.model, gloves=glove_l, glove_r)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "body.mtl",
            "dummy.mtl",
            "face.xml",
            "oral_body_glove_l_win32.model",
            "oral_body_glove_r_win32.model",
            "oral_body_win32.model",
            "oral_dummy_win32.model",
        ]
    );
    let entry = |xml_type: &str, path: &str, material: &str| {
        (xml_type.to_owned(), path.to_owned(), material.to_owned())
    };
    assert_eq!(
        ordered_entries(&face[&format!("{folder}face.xml")]),
        [
            entry("parts", "./oral_body_*.model", "./body.mtl"),
            entry("gloveL", "./oral_body_glove_l_*.model", "./body.mtl"),
            entry("gloveR", "./oral_body_glove_r_*.model", "./body.mtl"),
            entry("face_neck", "./oral_dummy_*.model", "./dummy.mtl"),
        ]
    );
    let parts = [
        "oral_body_win32.model",
        "oral_body_glove_l_win32.model",
        "oral_body_glove_r_win32.model",
    ]
    .map(|name| &face[&format!("{folder}{name}")]);
    assert_eq!(parts.map(|part| counts(part)), [(21, 24), (9, 8), (9, 8)]);
    // Source and parts are all `.model` files, compared in that format's winding.
    let mut packed: Vec<Face> = parts.iter().flat_map(|part| faces(part)).collect();
    packed.sort_unstable();
    assert_eq!(
        packed,
        faces(&hand_split_fixture("body.model")),
        "every face of the source, once"
    );
    assert!(
        !entries
            .keys()
            .any(|path| path.starts_with("common/character0/model/character/glove/")),
        "{:?}",
        entries.keys()
    );

    // `check` has nothing to say about the folder.
    let check = sandbox.run(&pes17(&sandbox), &["check"]);
    let lines = check.messages();
    assert_eq!(
        findings_of(&lines, export),
        ["Info export_identified [Keep] (team=/co/, id=714)"],
        "{lines:#?}"
    );
    assert_eq!(check.exit_code(), 0, "{lines:#?}");
}

// TC-MOD-43
#[test]
fn a_subfolder_s_hand_split_model_packs_and_lists_its_hands_beside_it() {
    let sandbox = Sandbox::new("prefox_hand_split_subfolder");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    sandbox.write(
        &format!("{player}/jessie/body.model"),
        &hand_split_fixture("body.model"),
    );
    sandbox.write(
        &format!("{player}/jessie/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info model_hand_split [Keep] at Players/05 - A (model=jessie/body.model, gloves=glove_l, glove_r)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "dummy.mtl",
            "face.xml",
            "jessie/body.mtl",
            "jessie/oral_body_glove_l_win32.model",
            "jessie/oral_body_glove_r_win32.model",
            "jessie/oral_body_win32.model",
            "oral_dummy_win32.model",
        ]
    );
    let entry = |xml_type: &str, path: &str, material: &str| {
        (xml_type.to_owned(), path.to_owned(), material.to_owned())
    };
    assert_eq!(
        ordered_entries(&face[&format!("{folder}face.xml")]),
        [
            entry("parts", "./jessie/oral_body_*.model", "./jessie/body.mtl"),
            entry(
                "gloveL",
                "./jessie/oral_body_glove_l_*.model",
                "./jessie/body.mtl"
            ),
            entry(
                "gloveR",
                "./jessie/oral_body_glove_r_*.model",
                "./jessie/body.mtl"
            ),
            entry("face_neck", "./oral_dummy_*.model", "./dummy.mtl"),
        ]
    );
}

// TC-MOD-43
#[test]
fn a_linked_face_folder_s_hand_split_model_is_named_by_its_export_path() {
    let sandbox = Sandbox::new("prefox_hand_split_shared");
    let export = "co Midcup Hands";
    let round = format!("exports/{export}/Faces/Round");
    sandbox.write(
        &format!("{round}/body.model"),
        &hand_split_fixture("body.model"),
    );
    sandbox.write(
        &format!("{round}/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );
    sandbox.write(&format!("exports/{export}/Players/05 - A/Round.face"), b"");

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info link_combined [Keep] at Players/05 - A (link=Round.face)",
            "Info model_hand_split [Keep] at Players/05 - A (model=Faces/Round/body.model, gloves=glove_l, glove_r)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    // Copied in under his face as his own would be.
    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let entry = |xml_type: &str, path: &str, material: &str| {
        (xml_type.to_owned(), path.to_owned(), material.to_owned())
    };
    assert_eq!(
        ordered_entries(&face[&format!("{folder}face.xml")]),
        [
            entry("parts", "./oral_body_*.model", "./body.mtl"),
            entry("gloveL", "./oral_body_glove_l_*.model", "./body.mtl"),
            entry("gloveR", "./oral_body_glove_r_*.model", "./body.mtl"),
            entry("face_neck", "./oral_dummy_*.model", "./dummy.mtl"),
        ]
    );
}

// TC-MOD-43, TC-CMN-07
#[test]
fn a_hand_weighted_per_kit_set_lists_its_hands_once_as_its_reference() {
    let sandbox = Sandbox::new("prefox_hand_split_kit_variants");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    for name in ["body_kit1.model", "body_kit2.model"] {
        sandbox.write(
            &format!("{player}/{name}"),
            &hand_split_fixture("body.model"),
        );
    }
    sandbox.write(
        &format!("{player}/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info model_hand_split [Keep] at Players/05 - A (model=body_kit1.model, gloves=glove_l, glove_r)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body_kit2.model, gloves=glove_l, glove_r)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "body.mtl",
            "dummy.mtl",
            "face.xml",
            "oral_body_kit1_glove_l_win32.model",
            "oral_body_kit1_glove_r_win32.model",
            "oral_body_kit1_win32.model",
            "oral_body_kit2_glove_l_win32.model",
            "oral_body_kit2_glove_r_win32.model",
            "oral_body_kit2_win32.model",
            "oral_dummy_win32.model",
        ]
    );
    let entry = |xml_type: &str, path: &str, material: &str| {
        (xml_type.to_owned(), path.to_owned(), material.to_owned())
    };
    assert_eq!(
        ordered_entries(&face[&format!("{folder}face.xml")]),
        [
            entry("parts", "./oral_body_kitN_*.model", "./body.mtl"),
            entry("gloveL", "./oral_body_kitN_glove_l_*.model", "./body.mtl"),
            entry("gloveR", "./oral_body_kitN_glove_r_*.model", "./body.mtl"),
            entry("face_neck", "./oral_dummy_*.model", "./dummy.mtl"),
        ]
    );
}

// TC-MOD-43, TC-CMN-17
#[test]
fn a_hand_weighted_per_kit_set_lacking_a_kit_number_gets_its_lowest_body_and_hands() {
    let sandbox = Sandbox::new("prefox_hand_split_kit_variant_missing");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    for name in ["body_kit1.model", "body_kit2.model"] {
        sandbox.write(
            &format!("{player}/{name}"),
            &hand_split_fixture("body.model"),
        );
    }
    sandbox.write(
        &format!("{player}/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );
    for kit in ["p1", "p2", "p3"] {
        sandbox.write(
            &format!("exports/{export}/Kits/{kit}/kit.dds"),
            &tracer_kit(),
        );
    }

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info model_hand_split [Keep] at Players/05 - A (model=body_kit1.model, gloves=glove_l, glove_r)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body_kit2.model, gloves=glove_l, glove_r)",
            "Warning kit_variant_missing [Keep] at Players/05 - A (model=body_kitN, kit=3, copied=body_kit1)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
            "Info kit_config_generated [Keep] at Kits/p1 ()",
            "Info kit_config_generated [Keep] at Kits/p2 ()",
            "Info kit_config_generated [Keep] at Kits/p3 ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    // The shared `body.mtl` serves every number as it is.
    assert_eq!(
        names,
        [
            "body.mtl",
            "dummy.mtl",
            "face.xml",
            "oral_body_kit1_glove_l_win32.model",
            "oral_body_kit1_glove_r_win32.model",
            "oral_body_kit1_win32.model",
            "oral_body_kit2_glove_l_win32.model",
            "oral_body_kit2_glove_r_win32.model",
            "oral_body_kit2_win32.model",
            "oral_body_kit3_glove_l_win32.model",
            "oral_body_kit3_glove_r_win32.model",
            "oral_body_kit3_win32.model",
            "oral_dummy_win32.model",
        ]
    );
    for part in ["", "_glove_l", "_glove_r"] {
        let packed = |kit: u8| &face[&format!("{folder}oral_body_kit{kit}{part}_win32.model")];
        assert_eq!(packed(3), packed(1), "{part}");
    }
}

// TC-MOD-43, TC-CMN-27
#[test]
fn a_hand_weighted_set_s_kitf_fallback_serves_the_kit_it_lacks() {
    let sandbox = Sandbox::new("prefox_hand_split_kit_fallback");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    // The variant `body_kit1` is the strip's authored pre-Fox pair, the fallback
    // `body_kitF` the same strip converted from its `.fmdl`
    // (`tests/fixtures/hand_split/README.md`): same split shape, different bytes, so the
    // kit 2 copy shows its source, which keeps the converted hand-split path covered.
    for name in ["model", "mtl"] {
        sandbox.write(
            &format!("{player}/body_kit1.{name}"),
            &hand_split_fixture(&format!("body.{name}")),
        );
    }
    sandbox.write(
        &format!("{player}/body_kitF.fmdl"),
        &hand_split_fixture("body.fmdl"),
    );
    for kit in ["p1", "p2"] {
        sandbox.write(
            &format!("exports/{export}/Kits/{kit}/kit.dds"),
            &tracer_kit(),
        );
    }

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info native_field_dropped [Keep] at Players/05 - A (model=body_kitF.fmdl, field=bone_matrices)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body_kit1.model, gloves=glove_l, glove_r)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body_kitF.fmdl, gloves=glove_l, glove_r)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
            "Info kit_config_generated [Keep] at Kits/p1 ()",
            "Info kit_config_generated [Keep] at Kits/p2 ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "body_kit1.mtl",
            "body_kit2.mtl",
            "dummy.mtl",
            "face.xml",
            "oral_body_kit1_glove_l_win32.model",
            "oral_body_kit1_glove_r_win32.model",
            "oral_body_kit1_win32.model",
            "oral_body_kit2_glove_l_win32.model",
            "oral_body_kit2_glove_r_win32.model",
            "oral_body_kit2_win32.model",
            "oral_dummy_win32.model",
        ]
    );
    for part in ["", "_glove_l", "_glove_r"] {
        let packed = |kit: u8| &face[&format!("{folder}oral_body_kit{kit}{part}_win32.model")];
        assert_ne!(packed(2), packed(1), "{part}");
    }
    let entry = |xml_type: &str, path: &str, material: &str| {
        (xml_type.to_owned(), path.to_owned(), material.to_owned())
    };
    assert_eq!(
        ordered_entries(&face[&format!("{folder}face.xml")]),
        [
            entry("parts", "./oral_body_kitN_*.model", "./body_kitN.mtl"),
            entry(
                "gloveL",
                "./oral_body_kitN_glove_l_*.model",
                "./body_kitN.mtl"
            ),
            entry(
                "gloveR",
                "./oral_body_kitN_glove_r_*.model",
                "./body_kitN.mtl"
            ),
            entry("face_neck", "./oral_dummy_*.model", "./dummy.mtl"),
        ]
    );
}

// TC-MOD-43
#[test]
fn a_hand_weighted_model_whose_mtl_is_a_common_file_is_split_with_it() {
    let sandbox = Sandbox::new("prefox_hand_split_common_mtl");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    sandbox.write(
        &format!("{player}/body.model"),
        &hand_split_fixture("body.model"),
    );
    sandbox.write(&format!("{player}/body.mtl.common"), b"");
    sandbox.write(
        &format!("exports/{export}/Common/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );

    let entries = compile_pes17(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info model_hand_split [Keep] at Players/05 - A (model=body.model, gloves=glove_l, glove_r)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    // The body and its two hands, as with a local `.mtl`; the Common `.mtl` is the Common
    // output's, not the face's.
    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    let names: Vec<&str> = face
        .keys()
        .map(|path| path.strip_prefix(folder.as_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "dummy.mtl",
            "face.xml",
            "oral_body_glove_l_win32.model",
            "oral_body_glove_r_win32.model",
            "oral_body_win32.model",
            "oral_dummy_win32.model",
        ]
    );
    let entry = |xml_type: &str, path: &str, material: &str| {
        (xml_type.to_owned(), path.to_owned(), material.to_owned())
    };
    // Each entry names the Common `.mtl` by its path in the team's Common output, as an
    // unsplit model's entry does.
    let common_mtl = "model/character/uniform/common/714/body.mtl";
    assert_eq!(
        ordered_entries(&face[&format!("{folder}face.xml")]),
        [
            entry("parts", "./oral_body_*.model", common_mtl),
            entry("gloveL", "./oral_body_glove_l_*.model", common_mtl),
            entry("gloveR", "./oral_body_glove_r_*.model", common_mtl),
            entry("face_neck", "./oral_dummy_*.model", "./dummy.mtl"),
        ]
    );
    let split = [
        "oral_body_win32.model",
        "oral_body_glove_l_win32.model",
        "oral_body_glove_r_win32.model",
    ]
    .map(|name| counts(&face[&format!("{folder}{name}")]));
    assert_eq!(split, [(21, 24), (9, 8), (9, 8)]);
}

/// The four bones the hand-split model is authored on: the left arm chain at PES 15's
/// `body` poses and `skh_index_mcp_l` at `hand_l`'s.
fn test_bones() -> Vec<Bone> {
    let tables = skeletons(PesVersion::Pes15);
    let pose = |table: &Skeleton, name: &str| table.bone(name).unwrap().matrix;
    [
        ("sk_upperarm_l", &tables.body),
        ("sk_forearm_l", &tables.body),
        ("sk_hand_l", &tables.body),
        ("skh_index_mcp_l", &tables.hand_l),
    ]
    .into_iter()
    .map(|(name, table)| Bone {
        name: name.to_owned(),
        parent: None,
        matrix: pose(table, name),
        global_position: None,
        local_position: None,
        bounding_box: None,
    })
    .collect()
}

/// The hand-split test mesh: an elbow vertex blending upper arm and forearm, a wrist
/// vertex on the forearm alone, a hand vertex blending `sk_hand_l` and
/// `skh_index_mcp_l`, and a finger vertex on `skh_index_mcp_l` alone; the faces give a
/// body (no `skh_` weight) and a `glove_l`.
fn split_mesh() -> Mesh {
    Mesh {
        vertices: Vertices {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [3.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            bone_indices: Some(vec![
                [0, 1, 0, 0],
                [1, 0, 0, 0],
                [2, 3, 0, 0],
                [3, 0, 0, 0],
                [1, 0, 0, 0],
            ]),
            bone_weights: Some(vec![
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 4], [1, 2, 3]],
        bone_group: vec![0, 1, 2, 3],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    }
}

/// The hand-split test model on `body_mat`, `format` its source engine.
fn authored(format: SourceFormat) -> CanonicalModel {
    CanonicalModel {
        bones: test_bones(),
        meshes: vec![split_mesh()],
        mesh_groups: vec![MeshGroup {
            name: "strip".to_owned(),
            parent: None,
            meshes: vec![0],
            visible: true,
        }],
        materials: vec![Material {
            name: "body_mat".to_owned(),
            family: MaterialFamily::Shaded,
            two_sided: None,
            transparent: None,
            textures: vec![],
            parameters: vec![],
            fox: None,
            prefox: None,
        }],
        textures: vec![],
        extension_headers: Default::default(),
        source_format: format,
    }
}

/// The premise every test stands on: PES 15's `body` and `hand_l` poses of
/// `sk_forearm_l` and `sk_hand_l` differ, so a body conformed to the hand tables is
/// measurably wrong.
fn premise() {
    let tables = skeletons(PesVersion::Pes15);
    for bone in ["sk_forearm_l", "sk_hand_l"] {
        let body = tables.body.bone(bone).unwrap().matrix;
        let hand = tables.hand_l.bone(bone).unwrap().matrix;
        assert!(
            body.max_component_delta(&hand) > 0.01,
            "{bone}: the test cannot tell the right version from the wrong one"
        );
    }
}

/// The bind pose `bone` of a packed `.model` part carries: its stored inverse bind
/// inverted.
fn written_pose(model: &Model, bone: &str) -> Affine {
    let stored = model
        .bones
        .iter()
        .find(|b| b.name == bone)
        .unwrap_or_else(|| panic!("no bone {bone}"));
    Affine(stored.matrix)
        .inverse()
        .expect("a bind matrix inverts")
}

/// The `.model` `bytes` read back, its `sk_forearm_l` and `sk_hand_l` poses asserted:
/// the body's against `body`'s table, the glove's against `hand_l`'s.
fn assert_part_poses(body: &[u8], glove: &[u8]) {
    let tables = skeletons(PesVersion::Pes15);
    let body = Model::from_file(&PreFoxModel::read(body).unwrap()).unwrap();
    let glove = Model::from_file(&PreFoxModel::read(glove).unwrap()).unwrap();
    let tolerance = 1e-5;
    assert!(
        written_pose(&body, "sk_forearm_l")
            .max_component_delta(&tables.body.bone("sk_forearm_l").unwrap().matrix)
            < tolerance,
        "the body keeps the body pose"
    );
    assert!(
        written_pose(&glove, "sk_hand_l")
            .max_component_delta(&tables.hand_l.bone("sk_hand_l").unwrap().matrix)
            < tolerance,
        "the glove keeps the hand pose"
    );
}

// TC-MOD-43
#[test]
fn a_prefox_hand_split_model_is_split_before_it_is_conformed() {
    premise();
    let sandbox = Sandbox::new("prefox_hand_split_pes15");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    // The same model as the `hand_split` fixture's `body.model`, authored on PES 15's
    // `body.skl`, written here through `pes_model`; its `body.mtl` is the fixture's,
    // which defines `body_mat`.
    let exported = ir_to_model(&authored(SourceFormat::PreFox)).unwrap();
    let bytes = exported.model.to_file().unwrap().write().unwrap();
    sandbox.write(&format!("{player}/body.model"), &bytes);
    sandbox.write(
        &format!("{player}/body.mtl"),
        &hand_split_fixture("body.mtl"),
    );

    let entries = compile_pes15(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info skeleton_retargeted [Keep] at Players/05 - A (model=body.model, bones=2)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body.model, gloves=glove_l)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    assert_part_poses(
        &face[&format!("{folder}oral_body_win32.model")],
        &face[&format!("{folder}oral_body_glove_l_win32.model")],
    );
}

// TC-MOD-43
#[test]
fn a_fox_hand_split_model_is_split_before_it_is_conformed() {
    premise();
    let sandbox = Sandbox::new("prefox_hand_split_fmdl_pes15");
    let export = "co Midcup Hands";
    let player = format!("exports/{export}/Players/05 - A");
    // The same model as a slot's `body.fmdl`, its `body.skl` the one the export writes
    // (it carries the poses off PES 21's tables).
    let exported = ir_to_fmdl(&authored(SourceFormat::Fox)).unwrap();
    let model = exported.model.to_file().unwrap().write();
    let skl = exported
        .skl
        .expect("the PES 15 poses write an `.skl`")
        .write();
    sandbox.write(&format!("{player}/body.fmdl"), &model);
    sandbox.write(&format!("{player}/body.skl"), &skl);

    let entries = compile_pes15(
        &sandbox,
        export,
        &[
            "Info export_identified [Keep] (team=/co/, id=714)",
            "Info team_colors_missing [Keep] ()",
            "Info native_field_dropped [Keep] at Players/05 - A (model=body.fmdl, field=bone_matrices)",
            "Info skeleton_retargeted [Keep] at Players/05 - A (model=body.fmdl, bones=2)",
            "Info model_hand_split [Keep] at Players/05 - A (model=body.fmdl, gloves=glove_l)",
            "Info xml_face_neck_added [Keep] at Players/05 - A ()",
        ],
    );

    let face = nested_entries(&entries[&face_cpk(5)]);
    let folder = face_folder(5);
    assert_part_poses(
        &face[&format!("{folder}oral_body_win32.model")],
        &face[&format!("{folder}oral_body_glove_l_win32.model")],
    );
}
