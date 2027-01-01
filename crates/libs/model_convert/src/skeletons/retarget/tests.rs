use std::collections::BTreeSet;

use super::*;
use crate::ir::{Material, Mesh, MeshGroup, SourceFormat, Vertices};
use crate::materials::MaterialFamily;

/// `names` reordered parent-first under the render hierarchy (parents absent from the
/// list are ignored), as the IR requires.
fn parent_first(names: &[&str]) -> Vec<usize> {
    let mut order = Vec::with_capacity(names.len());
    let mut placed = vec![false; names.len()];
    let mut stack = Vec::new();
    for index in 0..names.len() {
        if placed[index] {
            continue;
        }
        stack.push(index);
        while let Some(&top) = stack.last() {
            let parent = render_parent(names[top])
                .and_then(|parent| names.iter().position(|name| *name == parent));
            match parent {
                Some(parent) if !placed[parent] => stack.push(parent),
                _ => {
                    placed[top] = true;
                    order.push(top);
                    stack.pop();
                }
            }
        }
    }
    order
}

/// One bone per `name` with `source`'s bind pose (`IDENTITY` for names no table
/// knows), one mesh grouping every bone with one vertex fully weighted to each.
fn ir_with_bones(names: &[&str], source: PesVersion) -> CanonicalModel {
    let tables = skeletons(source);
    let order = parent_first(names);
    let mut bones: Vec<Bone> = Vec::with_capacity(names.len());
    for &old in &order {
        let name = names[old];
        bones.push(Bone {
            name: name.to_string(),
            parent: render_parent(name)
                .and_then(|parent| order.iter().position(|&o| names[o] == parent)),
            matrix: version_bone(tables, name)
                .map(|bone| bone.matrix)
                .unwrap_or(Affine::IDENTITY),
            global_position: None,
            local_position: None,
            bounding_box: None,
        });
    }
    CanonicalModel {
        meshes: vec![Mesh {
            vertices: Vertices {
                positions: bones.iter().map(|bone| bone.matrix.translation()).collect(),
                normals: Some(vec![[0.0, 1.0, 0.0, 1.0]; bones.len()]),
                bone_indices: Some((0..bones.len()).map(|slot| [slot as u8, 0, 0, 0]).collect()),
                bone_weights: Some(vec![[1.0, 0.0, 0.0, 0.0]; bones.len()]),
                bone_weight_width: Some(4),
                ..Vertices::default()
            },
            faces: vec![[0, 0, 0]],
            bone_group: (0..bones.len()).collect(),
            material: 0,
            extension_headers: Default::default(),
            custom_bounding_box: None,
        }],
        mesh_groups: vec![MeshGroup {
            name: "group".to_string(),
            parent: None,
            meshes: vec![0],
            visible: true,
        }],
        materials: vec![Material {
            name: "mat".to_string(),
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
        source_format: SourceFormat::Fox,
        bones,
    }
}

/// Every bone name of `version`'s body table.
fn body_names(version: PesVersion) -> Vec<String> {
    skeletons(version)
        .body
        .bones
        .iter()
        .map(|bone| bone.name.clone())
        .collect()
}

/// For each vertex of the one mesh of `ir`, the name of the bone that holds its whole weight.
fn holders(ir: &CanonicalModel) -> Vec<&str> {
    let mesh = &ir.meshes[0];
    let indices = mesh.vertices.bone_indices.as_ref().expect("indices");
    let weights = mesh.vertices.bone_weights.as_ref().expect("weights");
    indices
        .iter()
        .zip(weights)
        .map(|(row, ws)| {
            assert_eq!(*ws, [1.0, 0.0, 0.0, 0.0]);
            ir.bones[mesh.bone_group[usize::from(row[0])]].name.as_str()
        })
        .collect()
}

/// The `(code, detail)` pairs of `findings`.
fn codes(findings: &[Finding]) -> Vec<(&'static str, &str)> {
    findings
        .iter()
        .map(|finding| (finding.code, finding.detail.as_str()))
        .collect()
}

#[test]
fn pes17_to_pes15_folds_the_legacy_six() {
    let names: Vec<String> = body_names(PesVersion::Pes17);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let ir = ir_with_bones(&refs, PesVersion::Pes17);
    let (ir, findings) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let folds: Vec<&Finding> = findings
        .iter()
        .filter(|finding| finding.code == "bone_folded_for_version")
        .collect();
    assert_eq!(
        folds
            .iter()
            .map(|finding| finding.detail.as_str())
            .collect::<Vec<_>>(),
        [
            "dsk_deltoid_l -> dsk_upperarm_l",
            "dsk_deltoid_r -> dsk_upperarm_r",
            "dsk_trapezius_l -> sk_shoulder_l",
            "dsk_trapezius_r -> sk_shoulder_r",
            "dsk_upperarm_long_l -> dsk_upperarm_l",
            "dsk_upperarm_long_r -> dsk_upperarm_r",
        ]
    );
    assert!(
        !findings
            .iter()
            .any(|finding| finding.code == "bone_folded_by_position")
    );
    // These bones stay, re-bound to PES15's pose.
    let pes15 = &skeletons(PesVersion::Pes15).body;
    let pes17 = &skeletons(PesVersion::Pes17).body;
    for name in [
        "dsk_belly_scale",
        "dsk_pectoralis_l",
        "dsk_pectoralis_r",
        "dsk_scapula_r",
    ] {
        let bone = ir.bones.iter().find(|bone| bone.name == name).expect(name);
        assert_eq!(bone.matrix, pes15.bone(name).expect(name).matrix);
    }
    // Every surviving bone is exactly PES15's matrix, or PES17's when unmoved.
    for bone in &ir.bones {
        let target = pes15.bone(&bone.name).expect("target bone");
        let source = pes17.bone(&bone.name).expect("source bone");
        assert!(
            bone.matrix == target.matrix || bone.matrix == source.matrix,
            "{}",
            bone.name
        );
    }
    assert_eq!(
        findings
            .last()
            .map(|f| (f.code, f.subject.clone(), f.detail.as_str())),
        Some(("skeleton_retargeted", Subject::Model, "18"))
    );
    assert_eq!(findings.len(), 7);
}

#[test]
fn pes19_to_pes16_folds_46() {
    let names: Vec<String> = body_names(PesVersion::Pes19);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let ir = ir_with_bones(&refs, PesVersion::Pes19);
    let (ir, findings) = retarget(ir, PesVersion::Pes16).expect("retarget");
    assert_eq!(
        findings
            .iter()
            .filter(|f| f.code == "bone_folded_for_version")
            .count(),
        46
    );
    assert!(!findings.iter().any(|f| f.code == "bone_folded_by_position"));
    let details = codes(&findings);
    for want in [
        "dsk_pos_1_wrist_l -> sk_hand_l",
        "dsk_pos_trapezius_l -> dsk_trapezius_l",
        "dsk_upperarm_skin_t_l -> dsk_upperarm_l",
    ] {
        assert!(details.iter().any(|(_, detail)| *detail == want), "{want}");
    }
    // The result is exactly the bones both versions share, plus the fold targets.
    let pes16: BTreeSet<&str> = skeletons(PesVersion::Pes16)
        .body
        .bones
        .iter()
        .map(|bone| bone.name.as_str())
        .collect();
    let expected: BTreeSet<&str> = names
        .iter()
        .filter(|name| pes16.contains(name.as_str()))
        .map(String::as_str)
        .chain(
            findings
                .iter()
                .filter_map(|finding| finding.detail.split(" -> ").nth(1)),
        )
        .collect();
    let got: BTreeSet<&str> = ir.bones.iter().map(|bone| bone.name.as_str()).collect();
    assert_eq!(got, expected);
    // These bones survive the retarget (PES16 keeps them).
    for name in [
        "dsk_belly_scale",
        "dsk_pectoralis_l",
        "dsk_pectoralis_r",
        "dsk_scapula_r",
    ] {
        assert!(got.contains(name), "{name}");
    }
}

#[test]
fn pes19_to_pes21_folds_the_pos_helpers() {
    let names: Vec<String> = body_names(PesVersion::Pes19);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let ir = ir_with_bones(&refs, PesVersion::Pes19);
    let (_, findings) = retarget(ir, PesVersion::Pes21).expect("retarget");
    assert_eq!(
        findings
            .iter()
            .filter(|f| f.code == "bone_folded_for_version")
            .map(|f| f.detail.clone())
            .collect::<BTreeSet<_>>(),
        [
            "dsk_pos_1_wrist_l -> sk_hand_l",
            "dsk_pos_1_wrist_r -> sk_hand_r",
            "dsk_pos_2_wrist_l -> sk_hand_l",
            "dsk_pos_2_wrist_r -> sk_hand_r",
            "dsk_pos_3_wrist_l -> sk_hand_l",
            "dsk_pos_3_wrist_r -> sk_hand_r",
            "dsk_pos_clavicle_l -> dsk_clavicle_l",
            "dsk_pos_clavicle_r -> dsk_clavicle_r",
            "dsk_pos_trapezius_l -> dsk_trapezius_l",
            "dsk_pos_trapezius_r -> dsk_trapezius_r",
        ]
        .into_iter()
        .map(str::to_string)
        .collect()
    );
}

#[test]
fn a_two_hop_fold_follows_the_table_to_its_end() {
    // PES15 lacks both `dsk_pos_trapezius_l` and its fold entry
    // `dsk_trapezius_l`: the chain ends at `sk_shoulder_l`, two hops on.
    let ir = ir_with_bones(&["dsk_pos_trapezius_l"], PesVersion::Pes19);
    let (_, findings) = retarget(ir, PesVersion::Pes15).expect("retarget");
    assert_eq!(
        codes(&findings),
        [(
            "bone_folded_for_version",
            "dsk_pos_trapezius_l -> sk_shoulder_l"
        )]
    );
}

#[test]
fn same_version_is_a_noop() {
    let names: Vec<String> = body_names(PesVersion::Pes21);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let ir = ir_with_bones(&refs, PesVersion::Pes21);
    let before = ir.clone();
    let (ir, findings) = retarget(ir, PesVersion::Pes21).expect("retarget");
    assert_eq!(ir, before);
    assert_eq!(findings, Vec::<Finding>::new());
}

/// PES 2015's `dsk_thigh_*` sits at the top of the thigh, PES 2019's and 2021's halfway down it.
#[test]
fn a_thigh_bone_of_another_place_folds_and_one_of_the_same_place_stays() {
    for (source, target, folds) in [
        (PesVersion::Pes15, PesVersion::Pes21, true),
        (PesVersion::Pes15, PesVersion::Pes19, true),
        (PesVersion::Pes21, PesVersion::Pes15, true),
        (PesVersion::Pes19, PesVersion::Pes15, true),
        (PesVersion::Pes19, PesVersion::Pes21, false),
        (PesVersion::Pes15, PesVersion::Pes15, false),
        (PesVersion::Pes21, PesVersion::Pes21, false),
    ] {
        let names = ["sk_thigh_l", "sk_thigh_r", "dsk_thigh_l", "dsk_thigh_r"];
        let ir = ir_with_bones(&names, source);
        let before = ir.meshes[0].vertices.positions.clone();
        // One vertex on each bone, in the order of `names`.
        assert_eq!(holders(&ir), names, "{source:?}");
        let (ir, findings) = retarget(ir, target).expect("retarget");
        let left: Vec<&str> = ir.bones.iter().map(|bone| bone.name.as_str()).collect();
        let (expected, held): (&[(&str, &str)], _) = if folds {
            assert_eq!(left, names[..2], "{source:?} to {target:?}");
            (
                &[
                    ("bone_folded_for_version", "dsk_thigh_l -> sk_thigh_l"),
                    ("bone_folded_for_version", "dsk_thigh_r -> sk_thigh_r"),
                ],
                ["sk_thigh_l", "sk_thigh_r", "sk_thigh_l", "sk_thigh_r"],
            )
        } else {
            assert_eq!(left, names, "{source:?} to {target:?}");
            (&[], names)
        };
        assert_eq!(codes(&findings), expected, "{source:?} to {target:?}");
        assert_eq!(holders(&ir), held, "{source:?} to {target:?}");
        // The thighs are in one place on every version, so no vertex moves.
        assert_eq!(
            ir.meshes[0].vertices.positions, before,
            "{source:?} to {target:?}"
        );
    }
}

#[test]
fn a_bone_with_no_fold_entry_folds_by_position() {
    let ir = ir_with_bones(&["sk_belly", "dsk_back"], PesVersion::Pes21);
    let (ir, findings) = retarget(ir, PesVersion::Pes15).expect("retarget");
    assert!(findings.contains(&Finding {
        code: "bone_folded_by_position",
        subject: Subject::Bone(1),
        detail: "dsk_back -> sk_belly".to_string(),
    }));
    assert!(!ir.bones.iter().any(|bone| bone.name == "dsk_back"));
}

#[test]
fn a_custom_bone_passes_through() {
    let ir = ir_with_bones(&["sk_belly", "sk_flag"], PesVersion::Pes21);
    let (ir, findings) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let flag = ir
        .bones
        .iter()
        .find(|bone| bone.name == "sk_flag")
        .expect("sk_flag");
    assert_eq!(flag.matrix, Affine::IDENTITY);
    assert!(
        !findings
            .iter()
            .any(|finding| finding.detail.starts_with("sk_flag"))
    );
}

#[test]
fn weights_merge_into_the_earliest_slot() {
    let mut ir = ir_with_bones(
        &["sk_shoulder_l", "dsk_upperarm_l", "dsk_deltoid_l"],
        PesVersion::Pes17,
    );
    let vertices = &mut ir.meshes[0].vertices;
    vertices.bone_indices = Some(vec![[1, 2, 0, 0], [1, 0, 0, 0], [2, 0, 0, 0]]);
    vertices.bone_weights = Some(vec![
        [0.5, 0.5, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
        [1.0, 0.0, 0.0, 0.0],
    ]);
    let ir = retarget(ir, PesVersion::Pes15).expect("retarget").0;
    let vertices = &ir.meshes[0].vertices;
    assert_eq!(ir.meshes[0].bone_group, [0, 1]);
    assert_eq!(
        vertices.bone_indices,
        Some(vec![[1, 0, 0, 0], [1, 0, 0, 0], [1, 0, 0, 0]])
    );
    assert_eq!(
        vertices.bone_weights,
        Some(vec![
            [1.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0, 0.0]
        ])
    );
}

#[test]
fn rebind_moves_vertices_by_the_delta() {
    let target = skeletons(PesVersion::Pes15)
        .body
        .bone("sk_belly")
        .expect("sk_belly")
        .matrix;
    // Translation case: source pose is the target's shifted +0.1 on x.
    let mut ir = ir_with_bones(&["sk_belly"], PesVersion::Pes15);
    let mut source = target;
    source.0[3] += 0.1;
    ir.bones[0].matrix = source;
    let at = ir.meshes[0].vertices.positions[0];
    let (ir, findings) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let moved = ir.meshes[0].vertices.positions[0];
    for axis in 0..3 {
        let want = at[axis] + [-0.1, 0.0, 0.0][axis];
        assert!((moved[axis] - want).abs() < 1e-6, "axis {axis}");
    }
    let normal = ir.meshes[0].vertices.normals.as_ref().expect("normals")[0];
    for axis in 0..3 {
        assert!(
            (normal[axis] - [0.0, 1.0, 0.0][axis]).abs() < 1e-6,
            "axis {axis}: {normal:?}"
        );
    }
    assert_eq!(ir.bones[0].matrix, target);
    assert_eq!(
        findings,
        vec![Finding {
            code: "skeleton_retargeted",
            subject: Subject::Model,
            detail: "1".to_string(),
        }]
    );

    // Rotation case: the source pose is a 90° z-rotation composed before the table.
    let mut ir = ir_with_bones(&["sk_belly"], PesVersion::Pes15);
    ir.bones[0].matrix = Affine::from_rotation_translation(
        [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        target.translation(),
    )
    .multiply(&target);
    let ir = retarget(ir, PesVersion::Pes15).expect("retarget").0;
    let normal = ir.meshes[0].vertices.normals.as_ref().expect("normals")[0];
    for axis in 0..3 {
        assert!(
            (normal[axis] - [1.0, 0.0, 0.0][axis]).abs() < 1e-6,
            "axis {axis}: {normal:?}"
        );
    }
}

#[test]
fn a_part_weighted_vertex_tracks_the_full_delta() {
    // A single weight of 0.5 on a moved bone: the vertex moves by the
    // full delta, not by half the transformed position; stored weights
    // stay as authored.
    let target = skeletons(PesVersion::Pes15)
        .body
        .bone("sk_belly")
        .expect("sk_belly")
        .matrix;
    let mut ir = ir_with_bones(&["sk_belly"], PesVersion::Pes15);
    let mut source = target;
    source.0[3] += 0.1;
    ir.bones[0].matrix = source;
    ir.meshes[0].vertices.bone_weights = Some(vec![[0.5, 0.0, 0.0, 0.0]]);
    let at = ir.meshes[0].vertices.positions[0];
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let moved = ir.meshes[0].vertices.positions[0];
    for axis in 0..3 {
        assert!(
            (moved[axis] - (at[axis] + [-0.1, 0.0, 0.0][axis])).abs() < 1e-6,
            "axis {axis}: {moved:?}"
        );
    }
    assert_eq!(
        ir.meshes[0].vertices.bone_weights,
        Some(vec![[0.5, 0.0, 0.0, 0.0]])
    );
}

#[test]
fn unmoved_bones_and_vertices_are_untouched() {
    let ir = ir_with_bones(&["sk_belly", "dsk_deltoid_l"], PesVersion::Pes21);
    let before = ir.clone();
    let ir = retarget(ir, PesVersion::Pes18).expect("retarget").0;
    assert_eq!(ir.bones[0], before.bones[0]); // sk_belly, bit for bit
    assert_eq!(
        ir.meshes[0].vertices.positions[0],
        before.meshes[0].vertices.positions[0]
    );
    assert_eq!(
        ir.meshes[0].vertices.normals.as_ref().expect("n")[0],
        before.meshes[0].vertices.normals.as_ref().expect("n")[0]
    );
    assert_ne!(
        ir.meshes[0].vertices.positions[1],
        before.meshes[0].vertices.positions[1]
    );
}

#[test]
fn normalized_recovers_unit_length() {
    assert_eq!(normalized([2.0, 0.0, 0.0]), Some([1.0, 0.0, 0.0]));
    let out = normalized([1.0, 1.0, 1.0]).expect("normalizes");
    let len = (out[0] * out[0] + out[1] * out[1] + out[2] * out[2]).sqrt();
    assert!((len - 1.0).abs() < 1e-6, "{out:?}");
    assert!(normalized([0.0, 0.0, 0.0]).is_none());
}

#[test]
fn distance_is_a_difference_not_a_sum() {
    assert_eq!(distance([3.0, 0.0, 0.0], [1.0, 0.0, 0.0]), 2.0);
    assert_eq!(distance([0.0, 0.0, 3.0], [0.0, 0.0, 1.0]), 2.0);
    assert_eq!(distance([0.0, 3.0, 0.0], [0.0, 1.0, 0.0]), 2.0);
    // Two axes at once: 5, where a sum of the axes gives 7 and the largest gives 4.
    assert_eq!(distance([0.0, 3.0, 4.0], [0.0, 0.0, 0.0]), 5.0);
}

#[test]
fn a_delta_at_the_moved_bound_is_not_moved() {
    // Exactly 3e-3 is not "moved"; anything past it is. Konami's glove sits
    // 0.0025 off its table, the closest two versions' tables differ by 0.0042.
    let target = Affine::IDENTITY;
    let off = |x: f32| {
        Affine::from_rotation_translation(
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [-x, 0.0, 0.0],
        )
    };
    assert_eq!(bone_moved(&off(3e-3), &target), Some(false));
    assert_eq!(bone_moved(&off(6e-3), &target), Some(true));
    assert_eq!(bone_moved(&off(0.0025), &target), Some(false));
    assert_eq!(bone_moved(&off(0.0042), &target), Some(true));
}

#[test]
fn a_bone_at_the_moved_bound_keeps_its_pose() {
    // dsk_pos_belly_ba_l's table matrix is the identity; a source pose
    // translated by exactly MOVED_TOLERANCE is not re-bound.
    let mut ir = ir_with_bones(&["dsk_pos_belly_ba_l"], PesVersion::Pes21);
    let source = Affine::from_rotation_translation(
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [-MOVED_TOLERANCE, 0.0, 0.0],
    );
    ir.bones[0].matrix = source;
    let (ir, findings) = retarget(ir, PesVersion::Pes21).expect("retarget");
    assert_eq!(ir.bones[0].matrix, source);
    assert!(
        !findings
            .iter()
            .any(|finding| finding.code == "skeleton_retargeted")
    );
}

#[test]
fn an_inserted_fold_target_parents_to_its_render_parent() {
    // dsk_back folds onto sk_belly; the inserted belly's parent is its
    // render parent dsk_hip, not whichever bone the lookup happens to
    // hit first.
    let ir = ir_with_bones(&["dsk_hip", "dsk_back"], PesVersion::Pes21);
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let belly = ir
        .bones
        .iter()
        .position(|bone| bone.name == "sk_belly")
        .expect("inserted sk_belly");
    let hip = ir
        .bones
        .iter()
        .position(|bone| bone.name == "dsk_hip")
        .expect("dsk_hip");
    assert_eq!(ir.bones[belly].parent, Some(hip));
}

/// `actual` within `1e-5` of `expected`, component by component.
fn assert_close<const N: usize>(actual: [f32; N], expected: [f32; N]) {
    for axis in 0..N {
        assert!(
            (actual[axis] - expected[axis]).abs() < 1e-5,
            "{actual:?} vs {expected:?}"
        );
    }
}

/// The expected blend of `point`/`direction` over the vertex's `weights`
/// against the per-slot `deltas` (unmoved slots keep the identity).
fn blend_expected(
    weights: [f32; 4],
    deltas: &[Affine],
    point: [f32; 3],
    direction: [f32; 3],
) -> ([f32; 3], [f32; 3]) {
    let sum: f32 = weights.iter().sum();
    let mut out_point = [0.0; 3];
    let mut out_dir = [0.0; 3];
    for slot in 0..4 {
        if weights[slot] > 0.0 {
            let moved_point = deltas[slot].transform_point(point);
            let moved_dir = deltas[slot].transform_direction(direction);
            for axis in 0..3 {
                out_point[axis] += weights[slot] * moved_point[axis];
                out_dir[axis] += weights[slot] * moved_dir[axis];
            }
        }
    }
    for component in out_point.iter_mut().chain(&mut out_dir) {
        *component /= sum;
    }
    (
        out_point,
        normalized(out_dir).expect("a direction stays nonzero"),
    )
}

#[test]
fn a_vertex_blends_a_moved_and_an_unmoved_bone() {
    // sk_belly's source pose is rotated 90° about z from the PES15 table
    // (a real delta); sk_chest keeps the table pose. The vertex
    // weights them half and half: its position, normal, tangent (w = -1)
    // and bitangent each blend both deltas, the w components untouched.
    let tables = skeletons(PesVersion::Pes15);
    let target = tables.body.bone("sk_belly").expect("sk_belly").matrix;
    let source = Affine::from_rotation_translation(
        [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        target.translation(),
    )
    .multiply(&target);
    let mut ir = ir_with_bones(&["sk_belly", "sk_chest"], PesVersion::Pes15);
    ir.bones[0].matrix = source;
    let delta = bone_delta(&source, &target).expect("invertible");
    let weights = [0.5, 0.5, 0.0, 0.0];
    let deltas = [delta, Affine::IDENTITY];
    let point = ir.meshes[0].vertices.positions[0];
    let normal = [0.0, 1.0, 0.0];
    let tangent = [1.0, 0.0, 0.0];
    let bitangent = [0.0, 0.0, 1.0];
    let (want_point, want_normal) = blend_expected(weights, &deltas, point, normal);
    let (_, want_tangent) = blend_expected(weights, &deltas, [0.0; 3], tangent);
    let (_, want_bitangent) = blend_expected(weights, &deltas, [0.0; 3], bitangent);
    let mesh = &mut ir.meshes[0];
    mesh.vertices.bone_indices = Some(vec![[0, 1, 0, 0], [0, 0, 0, 0]]);
    mesh.vertices.bone_weights = Some(vec![weights, [1.0, 0.0, 0.0, 0.0]]);
    mesh.vertices.tangents = Some(vec![[1.0, 0.0, 0.0, -1.0], [1.0, 0.0, 0.0, -1.0]]);
    mesh.vertices.bitangents = Some(vec![bitangent, bitangent]);
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let vertices = &ir.meshes[0].vertices;
    assert_close(vertices.positions[0], want_point);
    let n = vertices.normals.as_ref().expect("normals")[0];
    assert_close([n[0], n[1], n[2]], want_normal);
    assert_eq!(n[3], 1.0);
    let t = vertices.tangents.as_ref().expect("tangents")[0];
    assert_close([t[0], t[1], t[2]], want_tangent);
    assert_eq!(t[3], -1.0);
    let b = vertices.bitangents.as_ref().expect("bitangents")[0];
    assert_close(b, want_bitangent);
}

#[test]
fn a_reposed_vertex_drops_every_box_it_weights() {
    // sk_belly carries the moved pose; sk_chest and sk_neck keep the table
    // pose. The belly vertex blends belly and chest half and half, so it
    // moves and both bones' cached boxes go stale; sk_neck's only vertex
    // weights it alone and stays put, so its box survives.
    let tables = skeletons(PesVersion::Pes15);
    let target = tables.body.bone("sk_belly").expect("sk_belly").matrix;
    let source = Affine::from_rotation_translation(
        [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        target.translation(),
    )
    .multiply(&target);
    let mut ir = ir_with_bones(&["sk_belly", "sk_chest", "sk_neck"], PesVersion::Pes15);
    let index = |name: &str| {
        ir.bones
            .iter()
            .position(|bone| bone.name == name)
            .expect(name)
    };
    let (belly, chest) = (index("sk_belly"), index("sk_chest"));
    ir.bones[belly].matrix = source;
    for bone in &mut ir.bones {
        bone.bounding_box = Some(crate::ir::BoundingBox {
            min: [0.0; 4],
            max: [1.0; 4],
        });
    }
    let mesh = &mut ir.meshes[0];
    mesh.vertices.bone_indices.as_mut().expect("indices")[belly] = [belly as u8, chest as u8, 0, 0];
    mesh.vertices.bone_weights.as_mut().expect("weights")[belly] = [0.5, 0.5, 0.0, 0.0];
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let bounding_box = |name: &str| {
        ir.bones
            .iter()
            .find(|bone| bone.name == name)
            .expect(name)
            .bounding_box
    };
    assert!(bounding_box("sk_belly").is_none());
    assert!(bounding_box("sk_chest").is_none());
    assert!(bounding_box("sk_neck").is_some());
}

#[test]
fn a_vertex_blends_two_moved_bones() {
    // Both bones carry a rotation+translation delta; the vertex's lanes
    // weight them 0.25/0.75, every attribute blending both.
    let tables = skeletons(PesVersion::Pes15);
    let mut ir = ir_with_bones(&["sk_belly", "sk_chest"], PesVersion::Pes15);
    let mut sources = Vec::new();
    for (index, name) in ["sk_belly", "sk_chest"].iter().enumerate() {
        let target = tables.body.bone(name).expect(name).matrix;
        let source = Affine::from_rotation_translation(
            [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
            target.translation(),
        )
        .multiply(&target);
        ir.bones[index].matrix = source;
        sources.push(source);
    }
    let weights = [0.25, 0.75, 0.0, 0.0];
    let deltas: Vec<Affine> = ["sk_belly", "sk_chest"]
        .iter()
        .enumerate()
        .map(|(index, name)| {
            bone_delta(&sources[index], &tables.body.bone(name).expect(name).matrix)
                .expect("invertible")
        })
        .collect();
    let point = ir.meshes[0].vertices.positions[0];
    let normal = [0.0, 1.0, 0.0];
    let tangent = [1.0, 0.0, 0.0];
    let bitangent = [0.0, 0.0, 1.0];
    let (want_point, want_normal) = blend_expected(weights, &deltas, point, normal);
    let (_, want_tangent) = blend_expected(weights, &deltas, [0.0; 3], tangent);
    let (_, want_bitangent) = blend_expected(weights, &deltas, [0.0; 3], bitangent);
    let mesh = &mut ir.meshes[0];
    mesh.vertices.bone_indices = Some(vec![[0, 1, 0, 0], [1, 0, 0, 0]]);
    mesh.vertices.bone_weights = Some(vec![weights, [1.0, 0.0, 0.0, 0.0]]);
    mesh.vertices.tangents = Some(vec![[1.0, 0.0, 0.0, -1.0], [1.0, 0.0, 0.0, -1.0]]);
    mesh.vertices.bitangents = Some(vec![bitangent, bitangent]);
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let vertices = &ir.meshes[0].vertices;
    assert_close(vertices.positions[0], want_point);
    let n = vertices.normals.as_ref().expect("normals")[0];
    assert_close([n[0], n[1], n[2]], want_normal);
    assert_eq!(n[3], 1.0);
    let t = vertices.tangents.as_ref().expect("tangents")[0];
    assert_close([t[0], t[1], t[2]], want_tangent);
    assert_eq!(t[3], -1.0);
    let b = vertices.bitangents.as_ref().expect("bitangents")[0];
    assert_close(b, want_bitangent);
}

#[test]
fn an_unweighted_missing_bone_just_disappears() {
    // `dsk_pos_1_wrist_l` is a PES19 bone PES15 lacks; the mesh's bone group
    // lists it but nothing weights it (the second vertex names it in a slot of
    // no weight), so it leaves the bone list and the group with no fold
    // finding and appends no `sk_hand_l` to either.
    let mut ir = ir_with_bones(&["sk_belly", "dsk_pos_1_wrist_l"], PesVersion::Pes19);
    assert_eq!(ir.meshes[0].bone_group, [0, 1]);
    ir.meshes[0].vertices.bone_indices = Some(vec![[0, 0, 0, 0], [0, 1, 0, 0]]);
    ir.meshes[0].vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]; 2]);
    let (ir, findings) = retarget(ir, PesVersion::Pes15).expect("retarget");
    assert_eq!(
        ir.bones
            .iter()
            .map(|bone| bone.name.as_str())
            .collect::<Vec<_>>(),
        ["sk_belly"]
    );
    assert_eq!(ir.meshes[0].bone_group, [0]);
    assert!(
        !findings
            .iter()
            .any(|finding| finding.detail.contains("dsk_pos_1_wrist_l")),
        "{findings:?}"
    );
}

#[test]
fn a_fold_targets_bounding_box_is_recomputed() {
    // `dsk_thigh_l` folds onto `sk_thigh_l` for PES18: the vertex that
    // lands on the target must be inside the box the export writes —
    // a cached box from before the fold would be stale.
    let mut ir = ir_with_bones(&["dsk_thigh_l", "sk_thigh_l"], PesVersion::Pes19);
    ir.bones[1].bounding_box = Some(crate::ir::BoundingBox {
        min: [99.0, 99.0, 99.0, 1.0],
        max: [100.0, 100.0, 100.0, 1.0],
    });
    let (ir, findings) = retarget(ir, PesVersion::Pes18).expect("retarget");
    assert_eq!(ir.bones.len(), 1);
    assert_eq!(ir.bones[0].name, "sk_thigh_l");
    assert!(ir.bones[0].bounding_box.is_none());
    assert!(findings.iter().any(|f| f.code == "bone_folded_for_version"));
    let exported = crate::formats::fmdl::ir_to_fmdl(&ir).expect("export");
    let bone = &exported.model.bones[0];
    let position = exported.model.meshes[0].vertices.positions[0];
    for axis in 0..3 {
        assert!(
            bone.bounding_box.min[axis] <= position[axis]
                && position[axis] <= bone.bounding_box.max[axis],
            "axis {axis}: {position:?} not in {:?}..{:?}",
            bone.bounding_box.min,
            bone.bounding_box.max
        );
    }
}

#[test]
fn a_hand_model_conforms_shared_bones_to_the_hand_table() {
    // PES15's hand table carries the wrist/forearm chain at a different
    // pose than its body table; a `skh_`-weighted model conforms to it.
    let tables = skeletons(PesVersion::Pes15);
    let hand_pose = tables
        .hand_l
        .bone("sk_forearm_l")
        .expect("hand table")
        .matrix;
    let body_pose = tables.body.bone("sk_forearm_l").expect("body table").matrix;
    assert!(hand_pose.max_component_delta(&body_pose) > MOVED_TOLERANCE);
    let mut ir = ir_with_bones(&["skh_index_mcp_l", "sk_forearm_l"], PesVersion::Pes15);
    // The glove's forearm sits at the PES15 hand pose, not the body pose.
    ir.bones[1].matrix = hand_pose;
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    assert_eq!(ir.bones[1].matrix, hand_pose);
}

#[test]
fn a_face_bone_keeps_its_own_matrix() {
    // A face's `skf_*` pose is per face, so no table is a reference for it: the
    // body bone off the target's pose re-binds, the `skf_*` bone keeps its matrix.
    let mut ir = ir_with_bones(&["sk_head", "skf_eyelid_b_l"], PesVersion::Pes17);
    let mut off = |name: &str| -> Affine {
        let bone = ir
            .bones
            .iter_mut()
            .find(|bone| bone.name == name)
            .expect(name);
        bone.matrix.0[3] += 0.1;
        bone.matrix
    };
    let face_pose = off("skf_eyelid_b_l");
    off("sk_head");
    let (ir, findings) = retarget(ir, PesVersion::Pes17).expect("retarget");
    let matrix = |name: &str| {
        ir.bones
            .iter()
            .find(|bone| bone.name == name)
            .expect(name)
            .matrix
    };
    assert_eq!(matrix("skf_eyelid_b_l"), face_pose);
    let head = skeletons(PesVersion::Pes17)
        .body
        .bone("sk_head")
        .expect("sk_head")
        .matrix;
    assert_eq!(matrix("sk_head"), head);
    assert_eq!(codes(&findings), [("skeleton_retargeted", "1")]);
}

#[test]
fn a_stale_unweighted_index_is_skipped_when_nothing_folds() {
    // No fold remaps the row: the out-of-group unweighted entry reaches
    // the delta pick as stored and must be skipped, not indexed.
    let mut ir = ir_with_bones(&["sk_belly"], PesVersion::Pes15);
    // A pose away from the PES15 table keeps `moved` on so the
    // per-vertex pass runs.
    ir.bones[0].matrix = Affine::IDENTITY;
    ir.meshes[0].vertices.bone_indices = Some(vec![[0, 5, 0, 0]]);
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    assert!(
        ir.meshes[0].vertices.positions[0]
            .iter()
            .all(|c| c.is_finite())
    );
}

#[test]
fn a_child_of_a_moved_bone_loses_its_local_position() {
    // `dsk_pectoralis_l`'s PES21 and PES15 poses differ past the moved
    // tolerance, `sk_belly`'s do not; each carries a custom child whose
    // parent-relative position was authored against the parent's old pose.
    let pose = |version: PesVersion, name: &str| {
        version_bone(skeletons(version), name).expect(name).matrix
    };
    assert_eq!(
        bone_moved(
            &pose(PesVersion::Pes21, "dsk_pectoralis_l"),
            &pose(PesVersion::Pes15, "dsk_pectoralis_l")
        ),
        Some(true)
    );
    assert_eq!(
        bone_moved(
            &pose(PesVersion::Pes21, "sk_belly"),
            &pose(PesVersion::Pes15, "sk_belly")
        ),
        Some(false)
    );
    let mut ir = ir_with_bones(
        &["dsk_pectoralis_l", "sk_belly", "cup_moved", "cup_still"],
        PesVersion::Pes21,
    );
    for (child, parent) in [("cup_moved", "dsk_pectoralis_l"), ("cup_still", "sk_belly")] {
        let parent = ir
            .bones
            .iter()
            .position(|bone| bone.name == parent)
            .expect(parent);
        let bone = ir
            .bones
            .iter_mut()
            .find(|bone| bone.name == child)
            .expect(child);
        bone.parent = Some(parent);
        bone.local_position = Some([0.25, 0.5, 0.75, 1.0]);
    }
    let (ir, _) = retarget(ir, PesVersion::Pes15).expect("retarget");
    let local_position = |name: &str| {
        ir.bones
            .iter()
            .find(|bone| bone.name == name)
            .expect(name)
            .local_position
    };
    // The export recomputes the moved parent's child's position from the
    // model-space positions; the unmoved parent's child's stays valid.
    assert_eq!(local_position("cup_moved"), None);
    assert_eq!(local_position("cup_still"), Some([0.25, 0.5, 0.75, 1.0]));
}

#[test]
fn a_stale_index_in_an_unweighted_slot_is_safe() {
    // This tests `remap_bone_group`: PES17 -> PES15 folds dsk_deltoid_l
    // onto dsk_upperarm_l; slot 1's index 5 is past the group but
    // unweighted and must not be remapped — the weighted slot moves to
    // the fold target's group slot and the stale entry zeroes.
    let mut ir = ir_with_bones(&["dsk_deltoid_l", "sk_belly"], PesVersion::Pes17);
    ir.meshes[0].vertices.bone_indices = Some(vec![[0, 5, 0, 0], [0, 0, 0, 0]]);
    ir.meshes[0].vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0], [1.0, 0.0, 0.0, 0.0]]);
    let ir = retarget(ir, PesVersion::Pes15).expect("retarget").0;
    let vertices = &ir.meshes[0].vertices;
    assert_eq!(
        vertices.bone_indices.as_ref().expect("indices")[0],
        [1, 0, 0, 0]
    );
    assert_eq!(
        vertices.bone_weights.as_ref().expect("weights")[0],
        [1.0, 0.0, 0.0, 0.0]
    );
}
