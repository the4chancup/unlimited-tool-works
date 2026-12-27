use super::*;

#[test]
fn same_version_same_engine_is_the_input() {
    let NativeModelBundle::Fox { model: fmdl, .. } = fox(HIGHNECK) else {
        unreachable!()
    };
    assert!(!needs_conversion(&fox(HIGHNECK), PesVersion::Pes21));
    let converted = convert(fox(HIGHNECK), PesVersion::Pes21).expect("convert");
    let NativeModelBundle::Fox { model, .. } = converted.bundle else {
        panic!("expected a Fox bundle");
    };
    assert_eq!(model, fmdl);
    assert_eq!(converted.findings, vec![]);

    let NativeModelBundle::PreFox { model: cap, .. } = prefox(CAP_M, CAP_T) else {
        unreachable!()
    };
    assert!(!needs_conversion(&prefox(CAP_M, CAP_T), PesVersion::Pes17));
    let converted = convert(prefox(CAP_M, CAP_T), PesVersion::Pes17).expect("convert");
    let NativeModelBundle::PreFox { model, .. } = converted.bundle else {
        panic!("expected a pre-Fox bundle");
    };
    assert_eq!(model, cap);
    assert_eq!(converted.findings, vec![]);
}

#[test]
fn nothing_drawn_right_is_flagged_on_its_own_version() {
    use PesVersion::{Pes15, Pes16, Pes17, Pes18, Pes19, Pes21};
    // Stock boots on the boots pose, a stock glove 0.0025 off the hand table, the
    // community's PES 15-posed gloves, a face with its own `skf_*` pose, a one-bone
    // model: every one draws right on these versions.
    /// A fixture's name, how to read it, and the versions it draws right on.
    type Case = (
        &'static str,
        fn() -> NativeModelBundle,
        &'static [PesVersion],
    );
    let cases: [Case; 7] = [
        (
            "konami17_boots_k0051",
            || prefox(BOOTS17_M, BOOTS17_T),
            &[Pes17, Pes16, Pes15],
        ),
        (
            "konami17_glove_r_g101",
            || prefox(GLOVE17_M, GLOVE17_T),
            &[Pes17, Pes16],
        ),
        (
            "tracer_prefox_boots",
            || prefox(TRACER_BOOTS_M, TRACER_BOOTS_T),
            &[Pes17, Pes16, Pes15],
        ),
        (
            "tracer_prefox_glove_l",
            || prefox(TRACER_GLOVE_M, TRACER_GLOVE_T),
            &[Pes17, Pes16, Pes15],
        ),
        (
            "tracer_prefox_face_high",
            || prefox(TRACER_FACE_M, TRACER_FACE_T),
            &[Pes17],
        ),
        (
            "konami21_boots_k0051",
            || fox_with_skl(BOOTS21_F, BOOTS21_S),
            &[Pes21, Pes19, Pes18],
        ),
        ("konami_card", || prefox(CARD_M, CARD_T), &[Pes15]),
    ];
    for (name, bundle, versions) in cases {
        for &version in versions {
            assert!(
                !needs_conversion(&bundle(), version),
                "{name} on {version:?}"
            );
        }
    }
}

#[test]
fn a_blend_of_differing_deltas_is_flagged() {
    // The stock boots' first mesh blends `sk_foot_l` with `dsk_toe_l` and with
    // `dsk_foot_l` (the right side likewise); the second blends nothing, and no
    // vertex blends the two sides.
    let moved = |names: &[&str]| {
        let NativeModelBundle::Fox { model, skl } = fox_with_skl(BOOTS21_F, BOOTS21_S) else {
            unreachable!()
        };
        let mut skl = skl.expect("skl");
        for bone in &mut skl.bones {
            if names.contains(&bone.name.as_str()) {
                bone.translation[0] += 0.05;
            }
        }
        NativeModelBundle::Fox {
            model,
            skl: Some(skl),
        }
    };
    assert!(needs_conversion(&moved(&["sk_foot_l"]), PesVersion::Pes21));
    assert!(needs_conversion(&moved(&["dsk_foot_l"]), PesVersion::Pes21));
    // The whole left foot moved together keeps one delta: drawn the same.
    assert!(!needs_conversion(
        &moved(&["sk_foot_l", "dsk_toe_l", "dsk_foot_l"]),
        PesVersion::Pes21
    ));
}

#[test]
fn only_a_vertex_blending_differing_deltas_counts() {
    let differing = [Some(Affine::IDENTITY), Some(shifted(0.1))];
    assert!(blends(&differing, &[([0, 1, 0, 0], [0.5, 0.5, 0.0, 0.0])]));
    // Each bone alone in its own vertex: moved rigidly, drawn the same.
    assert!(!blends(
        &differing,
        &[
            ([0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
            ([1, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
        ]
    ));
    // Two bones sharing one delta, however far it is from the identity.
    let shared = [Some(shifted(0.1)), Some(shifted(0.1))];
    assert!(!blends(&shared, &[([0, 1, 0, 0], [0.5, 0.5, 0.0, 0.0])]));
    // A slot with weight zero blends nothing.
    assert!(!blends(&differing, &[([0, 1, 0, 0], [1.0, 0.0, 0.0, 0.0])]));
    // A bone with no delta takes no part, and every pair is compared, not
    // only the first slot against the others.
    let later = [None, Some(Affine::IDENTITY), Some(shifted(0.1))];
    assert!(blends(&later, &[([0, 1, 2, 0], [0.4, 0.3, 0.3, 0.0])]));
    // A weighted slot past the group cannot be proven native.
    assert!(blends(&differing, &[([0, 7, 0, 0], [0.5, 0.5, 0.0, 0.0])]));
    assert!(!blends(&differing, &[([0, 7, 0, 0], [1.0, 0.0, 0.0, 0.0])]));
}

#[test]
fn a_face_bone_takes_no_part_in_the_pre_check() {
    // `skf_eyelid_b_l` 0.1 off the face table, blended with `sk_head` on the
    // body table: the face bone's pose is the face's own, so nothing differs.
    let tables = skeletons(PesVersion::Pes17);
    let head = tables.body.bone("sk_head").expect("sk_head").matrix;
    let eyelid = shifted(0.1).multiply(
        &tables
            .face
            .bone("skf_eyelid_b_l")
            .expect("skf_eyelid_b_l")
            .matrix,
    );
    let bundle = prefox_skinned(
        &[("sk_head", head), ("skf_eyelid_b_l", eyelid)],
        &[([0, 1, 0, 0], [0.5, 0.5, 0.0, 0.0])],
    );
    assert!(!needs_conversion(&bundle, PesVersion::Pes17));
}

#[test]
fn a_prefox_weight_below_a_fox_step_blends_nothing() {
    // `sk_neck` 0.1 off the table, `sk_head` on it: float noise on the neck's
    // slot (2^-24, as the tracer's boots carry) is no blend; half a 1/255 step is.
    let body = &skeletons(PesVersion::Pes17).body;
    let head = body.bone("sk_head").expect("sk_head").matrix;
    let neck = shifted(0.1).multiply(&body.bone("sk_neck").expect("sk_neck").matrix);
    let bones = [("sk_head", head), ("sk_neck", neck)];
    let noise = 2.0f32.powi(-24);
    assert!(!needs_conversion(
        &prefox_skinned(&bones, &[([0, 1, 0, 0], [1.0, noise, 0.0, 0.0])]),
        PesVersion::Pes17
    ));
    let step = 0.5 / 255.0;
    assert!(needs_conversion(
        &prefox_skinned(&bones, &[([0, 1, 0, 0], [1.0 - step, step, 0.0, 0.0])]),
        PesVersion::Pes17
    ));
}

#[test]
fn same_engine_other_version_checks_the_tables() {
    // Highneck's seven bones all exist in PES18 within tolerance.
    assert!(!needs_conversion(&fox(HIGHNECK), PesVersion::Pes18));
    // The cap's `dsk_deltoid_l`/`dsk_upperarm_long_l` are absent from PES15.
    assert!(needs_conversion(&prefox(CAP_M, CAP_T), PesVersion::Pes15));
}

#[test]
fn a_bone_the_fox_target_lacks_needs_conversion() {
    // `dsk_pos_trapezius_l` is a PES19 bone: PES18's tables lack it, PES19's
    // have it. Pushed into a used group it must flag conversion — a `continue`
    // would ship a model bound to a bone the target does not have.
    assert!(version_bone(skeletons(PesVersion::Pes18), "dsk_pos_trapezius_l").is_none());
    assert!(version_bone(skeletons(PesVersion::Pes19), "dsk_pos_trapezius_l").is_some());
    let NativeModelBundle::Fox { mut model, skl } = fox(HIGHNECK) else {
        unreachable!()
    };
    model.bones.push(::fmdl::Bone {
        name: "dsk_pos_trapezius_l".to_string(),
        parent: None,
        bounding_box: ::fmdl::BoundingBox {
            min: [0.0; 4],
            max: [0.0; 4],
        },
        local_position: [0.0; 4],
        world_position: [0.0; 4],
    });
    model.meshes[0].bone_group.push(model.bones.len() - 1);
    assert!(needs_conversion(
        &NativeModelBundle::Fox { model, skl },
        PesVersion::Pes18
    ));
}

#[test]
fn a_bone_matrix_with_no_inverse_goes_to_the_conversion_that_refuses_it() {
    let head = skeletons(PesVersion::Pes17)
        .body
        .bone("sk_head")
        .expect("sk_head")
        .matrix;
    let rows = [([0, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])];
    let mut prefox = prefox_skinned(&[("sk_head", head)], &rows);
    assert!(!needs_conversion(&prefox, PesVersion::Pes17));
    if let NativeModelBundle::PreFox { model, .. } = &mut prefox {
        model.bones[0].matrix = [0.0; 12];
    }

    let mut fox = fox_with_skl(BOOTS21_F, BOOTS21_S);
    assert!(!needs_conversion(&fox, PesVersion::Pes21));
    if let NativeModelBundle::Fox { skl: Some(skl), .. } = &mut fox {
        for bone in &mut skl.bones {
            bone.rotation = [[0.0; 3]; 3];
        }
    }

    for (bundle, target) in [(prefox, PesVersion::Pes17), (fox, PesVersion::Pes21)] {
        assert!(needs_conversion(&bundle, target), "{target:?}");
        assert!(
            matches!(
                convert(bundle, target),
                Err(ConvertError::SingularBoneMatrix(_))
            ),
            "{target:?}"
        );
    }
}

#[test]
fn a_bone_group_entry_past_the_bone_table_needs_conversion() {
    let NativeModelBundle::Fox { mut model, skl } = fox(ORAL) else {
        unreachable!()
    };
    model.meshes[0].bone_group = vec![9];
    assert!(needs_conversion(
        &NativeModelBundle::Fox { model, skl },
        PesVersion::Pes21
    ));

    let NativeModelBundle::PreFox { mut model, mtl } = prefox(CAP_M, CAP_T) else {
        unreachable!()
    };
    model.meshes[0].bone_group = vec![9];
    assert!(needs_conversion(
        &NativeModelBundle::PreFox { model, mtl },
        PesVersion::Pes17
    ));
}

#[test]
fn a_custom_bone_in_a_used_group_does_not_force_conversion() {
    // A non-table name is skipped, not sent to `version_bone`: the rest
    // of the bundle matches PES21, so it still passes through native.
    let NativeModelBundle::Fox { mut model, skl } = fox(HIGHNECK) else {
        unreachable!()
    };
    model.bones.push(::fmdl::Bone {
        name: "cup_flair".to_string(),
        parent: None,
        bounding_box: ::fmdl::BoundingBox {
            min: [0.0; 4],
            max: [0.0; 4],
        },
        local_position: [0.0; 4],
        world_position: [0.0; 4],
    });
    model.meshes[0].bone_group.push(model.bones.len() - 1);
    assert!(!needs_conversion(
        &NativeModelBundle::Fox { model, skl },
        PesVersion::Pes21
    ));

    // The same on pre-Fox: a custom bone in a used group takes no part, and
    // the cap's bones match PES17, so it still passes through native.
    let NativeModelBundle::PreFox { mut model, mtl } = prefox(CAP_M, CAP_T) else {
        unreachable!()
    };
    model.bones.push(::pes_model::format::Bone {
        name: "cup_flair".to_string(),
        matrix: Affine::IDENTITY.0,
    });
    model.meshes[0].bone_group.push(model.bones.len() - 1);
    assert!(!needs_conversion(
        &NativeModelBundle::PreFox { model, mtl },
        PesVersion::Pes17
    ));
}

#[test]
fn an_skl_pose_that_differs_needs_conversion() {
    // The SKL is the source pose; the PES21 table is only the fallback
    // for a name the SKL lacks. Highneck's vertices blend the moved bone
    // with bones the SKL does not move.
    let NativeModelBundle::Fox { model, .. } = fox(HIGHNECK) else {
        unreachable!()
    };
    let used = model.meshes[0]
        .bone_group
        .iter()
        .copied()
        .find(|&index| is_standard(&model.bones[index].name))
        .expect("a standard used bone");
    let moved = ::fmdl::format::SklBone {
        name: model.bones[used].name.clone(),
        parent: None,
        rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        translation: [9.0, 0.0, 0.0],
    };
    let skl = ::fmdl::SklFile {
        bones: vec![moved],
        trailing: Vec::new(),
    };
    assert!(needs_conversion(
        &NativeModelBundle::Fox {
            model,
            skl: Some(skl)
        },
        PesVersion::Pes21
    ));
}

#[test]
fn an_skl_pose_matching_the_table_does_not_convert() {
    // The name lookup must be an equality: with the used bone's SKL pose
    // equal to its PES21 table pose, nothing asks for conversion — even
    // with an unrelated SKL bone present.
    let NativeModelBundle::Fox { model, .. } = fox(HIGHNECK) else {
        unreachable!()
    };
    let used = model.meshes[0]
        .bone_group
        .iter()
        .copied()
        .find(|&index| is_standard(&model.bones[index].name))
        .expect("a standard used bone");
    let name = model.bones[used].name.clone();
    let pose = skeletons(PesVersion::Pes21)
        .body
        .bone(&name)
        .expect("a PES21 table bone")
        .matrix;
    let skl = ::fmdl::SklFile {
        bones: vec![
            ::fmdl::format::SklBone {
                name,
                parent: None,
                rotation: pose.rotation(),
                translation: pose.translation(),
            },
            ::fmdl::format::SklBone {
                name: "sk_decoy".to_string(),
                parent: None,
                rotation: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                translation: [9.0, 0.0, 0.0],
            },
        ],
        trailing: Vec::new(),
    };
    assert!(!needs_conversion(
        &NativeModelBundle::Fox {
            model,
            skl: Some(skl)
        },
        PesVersion::Pes21
    ));
}

#[test]
fn a_hand_bundle_on_the_hand_pose_needs_no_conversion() {
    // The glove's shared forearm is bound at the PES15 hand pose; with
    // the hand tables checked first the bundle is already native.
    let tables = skeletons(PesVersion::Pes15);
    let inverse = |name: &str| {
        tables
            .hand_l
            .bone(name)
            .expect("hand table")
            .matrix
            .inverse()
            .expect("invertible")
            .0
    };
    let model = ::pes_model::model::Model {
        flags: 0,
        bones: vec![
            ::pes_model::format::Bone {
                name: "skh_index_mcp_l".to_string(),
                matrix: inverse("skh_index_mcp_l"),
            },
            ::pes_model::format::Bone {
                name: "sk_forearm_l".to_string(),
                matrix: inverse("sk_forearm_l"),
            },
        ],
        materials: vec!["mat".to_string()],
        meshes: vec![::pes_model::model::Mesh {
            name: None,
            extension_headers: vec![],
            tags: vec![],
            vertices: ::pes_model::format::MeshVertices {
                positions: vec![[0.0; 3]],
                normals: None,
                tangents: None,
                bitangents: None,
                colors: None,
                uvs: vec![],
                bone_indices: Some(vec![[0, 1, 0, 0]]),
                bone_weights: Some(vec![[0.5, 0.5, 0.0, 0.0]]),
                bone_weight_width: 4,
            },
            faces: vec![[0, 0, 0]],
            lower_lods: vec![],
            bone_group: vec![0, 1],
            material: 0,
            bounds: ::pes_model::format::BoundingBox::of(&[[0.0; 3]]),
            order: 0,
            editor_data: vec![],
        }],
        extension_headers: vec![],
        bounds: ::pes_model::format::BoundingBox::of(&[[0.0; 3]]),
        lod: ::pes_model::format::LodRecord::for_levels(0),
    };
    assert!(!needs_conversion(
        &NativeModelBundle::PreFox {
            model,
            mtl: ::pes_model::format::mtl::MaterialSet {
                materials: vec![],
                style: ::pes_model::format::mtl::MtlStyle::default(),
            },
        },
        PesVersion::Pes15
    ));
}

#[test]
fn a_body_bundle_stays_on_the_body_table() {
    // A `skh_` name in the group without weight is not a hand model: the
    // shared forearm at the *body* pose is already native to PES15. It is
    // blended with the upper arm, which no hand table holds, so a forearm
    // conformed to the hand table would blend two differing deltas.
    let tables = skeletons(PesVersion::Pes15);
    let inverse = |skeleton: &crate::skeletons::Skeleton, name: &str| {
        skeleton
            .bone(name)
            .expect("table")
            .matrix
            .inverse()
            .expect("invertible")
            .0
    };
    let model = ::pes_model::model::Model {
        flags: 0,
        bones: vec![
            ::pes_model::format::Bone {
                name: "skh_index_mcp_l".to_string(),
                matrix: inverse(&tables.hand_l, "skh_index_mcp_l"),
            },
            ::pes_model::format::Bone {
                name: "sk_forearm_l".to_string(),
                matrix: inverse(&tables.body, "sk_forearm_l"),
            },
            ::pes_model::format::Bone {
                name: "sk_upperarm_l".to_string(),
                matrix: inverse(&tables.body, "sk_upperarm_l"),
            },
        ],
        materials: vec!["mat".to_string()],
        meshes: vec![::pes_model::model::Mesh {
            name: None,
            extension_headers: vec![],
            tags: vec![],
            vertices: ::pes_model::format::MeshVertices {
                positions: vec![[0.0; 3]],
                normals: None,
                tangents: None,
                bitangents: None,
                colors: None,
                uvs: vec![],
                bone_indices: Some(vec![[0, 1, 2, 0]]),
                // Weight lands on the forearm and upper arm only: `skh_` is a
                // group entry, not a weighted bone.
                bone_weights: Some(vec![[0.0, 0.5, 0.5, 0.0]]),
                bone_weight_width: 4,
            },
            faces: vec![[0, 0, 0]],
            lower_lods: vec![],
            bone_group: vec![0, 1, 2],
            material: 0,
            bounds: ::pes_model::format::BoundingBox::of(&[[0.0; 3]]),
            order: 0,
            editor_data: vec![],
        }],
        extension_headers: vec![],
        bounds: ::pes_model::format::BoundingBox::of(&[[0.0; 3]]),
        lod: ::pes_model::format::LodRecord::for_levels(0),
    };
    assert!(!needs_conversion(
        &NativeModelBundle::PreFox {
            model,
            mtl: ::pes_model::format::mtl::MaterialSet {
                materials: vec![],
                style: ::pes_model::format::mtl::MtlStyle::default(),
            },
        },
        PesVersion::Pes15
    ));
}
