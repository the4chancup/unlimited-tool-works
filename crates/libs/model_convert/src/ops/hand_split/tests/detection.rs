use super::*;

#[test]
fn detection_follows_weights_not_names() {
    let mut mesh = wrist_mesh();
    // Every vertex weighted to sk_hand_l (group entry 1); the group still names
    // skh_index_l, which must not trigger a split.
    mesh.vertices.bone_indices = Some(vec![[1, 0, 0, 0]; mesh.vertices.len()]);
    mesh.vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]; mesh.vertices.len()]);
    let ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        mesh,
    );
    assert!(!has_hand_weights(&ir));
    let split = split_by_skeleton_group(&ir);
    assert_eq!(split.body, ir);
    assert_eq!(split.glove_l, None);
    assert_eq!(split.glove_r, None);
}

#[test]
fn float_noise_on_a_hand_slot_splits_nothing() {
    let ir = noisy_wrist_model();
    assert!(!has_hand_weights(&ir));
    let split = split_by_skeleton_group(&ir);
    assert_eq!(split.body, ir);
    assert_eq!(split.glove_l, None);
    assert_eq!(split.glove_r, None);
}

#[test]
fn float_noise_on_a_hand_slot_is_no_hand_weight_in_a_model() {
    let model = crate::formats::pes_model::ir_to_model(&noisy_wrist_model())
        .unwrap()
        .model;
    let noisy = model.meshes.iter().any(|mesh| {
        mesh.vertices
            .bone_weights
            .as_ref()
            .is_some_and(|weights| weights.iter().any(|ws| ws[1] == 2.0f32.powi(-24)))
    });
    assert!(noisy, "the written model keeps the noise weight");
    assert!(!prefox_has_hand_weights(&model));
}

#[test]
fn float_noise_on_a_body_vertex_keeps_no_hand_bone() {
    // The wrist mesh splits (column x = 4 weighs `skh_index_l`), and a
    // body vertex (column x = 0) carries 2^-24 of exporter noise on the
    // `skh_index_l` slot: below the split's weight threshold it selects
    // nothing, and the body's bone prune must drop the hand bone too.
    let mut mesh = wrist_mesh();
    let mut indices = mesh.vertices.bone_indices.take().expect("indices");
    let mut weights = mesh.vertices.bone_weights.take().expect("weights");
    for (vertex, position) in mesh.vertices.positions.iter().enumerate() {
        if position[0] == 0.0 {
            indices[vertex] = [0, 2, 0, 0];
            weights[vertex] = [1.0, 2.0f32.powi(-24), 0.0, 0.0];
        }
    }
    mesh.vertices.bone_indices = Some(indices);
    mesh.vertices.bone_weights = Some(weights);
    let ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        mesh,
    );
    let split = split_by_skeleton_group(&ir);
    assert!(split.glove_l.is_some(), "the weighted column still splits");
    assert!(
        !split
            .body
            .bones
            .iter()
            .any(|bone| bone.name.starts_with("skh_")),
        "the body's bones: {:?}",
        split.body.bones.iter().map(|b| &b.name).collect::<Vec<_>>()
    );
    // The noise slot is zeroed by the remap, not carried: no weight sits
    // between zero and the split's threshold.
    let body = &split.body.meshes[0];
    assert!(
        body.vertices
            .bone_weights
            .as_ref()
            .expect("weights")
            .iter()
            .all(|ws| ws.iter().all(|&w| w == 0.0 || w >= MIN_CARRIED_WEIGHT))
    );
}

#[test]
fn the_fmdl_check_follows_weights_not_names() {
    // The wrist mesh written as an FMDL: its column x = 4 weighs fully on skh_index_l.
    let ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        wrist_mesh(),
    );
    let mut fmdl = crate::formats::fmdl::ir_to_fmdl(&ir).unwrap().model;
    assert!(fox_has_hand_weights(&fmdl));

    // Every slot naming the hand bone weighted 0: the bone stays in the group.
    let hand = fmdl
        .bones
        .iter()
        .position(|bone| bone.name == "skh_index_l")
        .unwrap();
    let mut listed = false;
    for mesh in &mut fmdl.meshes {
        let Some(entry) = mesh.bone_group.iter().position(|&bone| bone == hand) else {
            continue;
        };
        listed = true;
        let indices = mesh.vertices.bone_indices.as_ref().unwrap();
        let weights = mesh.vertices.bone_weights.as_mut().unwrap();
        for (row, ws) in indices.iter().zip(weights.iter_mut()) {
            for (slot, &index) in row.iter().enumerate() {
                if usize::from(index) == entry {
                    ws[slot] = 0;
                }
            }
        }
    }
    assert!(listed, "a bone group still lists skh_index_l");
    assert!(!fox_has_hand_weights(&fmdl));
}

#[test]
fn the_model_check_follows_weights_not_names() {
    // The wrist mesh written as a `.model`: its column x = 4 weighs fully on skh_index_l.
    let ir = model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        wrist_mesh(),
    );
    let weighted = crate::formats::pes_model::ir_to_model(&ir).unwrap().model;
    assert!(prefox_has_hand_weights(&weighted));

    // Every slot naming the hand bone weighted 0: the bone stays in the group.
    let mut unweighted = weighted.clone();
    let hand = unweighted
        .bones
        .iter()
        .position(|bone| bone.name == "skh_index_l")
        .unwrap();
    let mut listed = false;
    for mesh in &mut unweighted.meshes {
        let Some(entry) = mesh.bone_group.iter().position(|&bone| bone == hand) else {
            continue;
        };
        listed = true;
        let indices = mesh.vertices.bone_indices.as_ref().unwrap();
        let weights = mesh.vertices.bone_weights.as_mut().unwrap();
        for (row, ws) in indices.iter().zip(weights.iter_mut()) {
            for (slot, &index) in row.iter().enumerate() {
                if usize::from(index) == entry {
                    ws[slot] = 0.0;
                }
            }
        }
    }
    assert!(listed, "a bone group still lists skh_index_l");
    assert!(!prefox_has_hand_weights(&unweighted));

    // No bone weights at all: nothing to read a hand from.
    let mut rigid = weighted;
    for mesh in &mut rigid.meshes {
        mesh.vertices.bone_indices = None;
        mesh.vertices.bone_weights = None;
    }
    assert!(!prefox_has_hand_weights(&rigid));
}

/// The wrist mesh as a `.model` of the bones `sk_forearm_l`, `name` and `skh_index_l`, the
/// column x = 0 weighing `weight` on `name` and the rest of its weight on the forearm, every
/// other vertex fully on the forearm.
fn model_weighing_on(name: &str, weight: f32) -> ::pes_model::model::Model {
    let mut mesh = wrist_mesh();
    let column: Vec<bool> = mesh
        .vertices
        .positions
        .iter()
        .map(|p| p[0] == 0.0)
        .collect();
    mesh.vertices.bone_indices = Some(vec![[0, 1, 0, 0]; column.len()]);
    // Exported with a full weight, so the bone group lists the bone whatever `weight` is.
    mesh.vertices.bone_weights = Some(vec![[0.5, 0.5, 0.0, 0.0]; column.len()]);
    let ir = model(
        vec![bone("sk_forearm_l"), bone(name), bone("skh_index_l")],
        mesh,
    );
    let mut written = crate::formats::pes_model::ir_to_model(&ir).unwrap().model;
    let position = written.bones.iter().position(|bone| bone.name == name);
    let position = position.expect("the written model holds the bone");
    let mesh = &mut written.meshes[0];
    let entry = mesh.bone_group.iter().position(|&bone| bone == position);
    let entry = u8::try_from(entry.expect("its group lists the bone")).unwrap();
    let indices = mesh.vertices.bone_indices.as_ref().unwrap();
    let weights = mesh.vertices.bone_weights.as_mut().unwrap();
    for ((row, ws), in_column) in indices.iter().zip(weights).zip(column) {
        let weight = if in_column { weight } else { 0.0 };
        for (slot, &index) in row.iter().enumerate() {
            if ws[slot] > 0.0 {
                ws[slot] = if index == entry { weight } else { 1.0 - weight };
            }
        }
    }
    written
}

#[test]
fn a_body_only_bone_is_one_a_body_skeleton_has_and_no_hand_skeleton_does() {
    let weighs = |name: &str| prefox_has_body_only_weights(&model_weighing_on(name, 1.0));

    // The arms and knees a hand model holds, and an upper arm bone only PES 15's body has.
    for name in ["dsk_elbow_l", "sk_upperarm_l", "dsk_knee_l", "sk_leg_l"] {
        assert!(weighs(name), "{name}");
    }
    assert!(weighs("dsk_upperarm_m_l"));
    // Every bone of the hand skeletons, the wrist and forearm ones a body shares included.
    // The left forearm is in every model the test writes.
    let tables = crate::skeletons::skeletons(pes_version::PesVersion::Pes21);
    for hand in [&tables.hand_l, &tables.hand_r] {
        for bone in hand.bones.iter().filter(|bone| bone.name != "sk_forearm_l") {
            assert!(!weighs(&bone.name), "{}", bone.name);
        }
    }
    // A face bone, and one no skeleton of the games has.
    assert!(tables.face.bone("skf_cheek_l").is_some());
    assert!(!weighs("skf_cheek_l"));
    assert!(!weighs("my_elbow"));
}

#[test]
fn a_right_side_bone_counts_as_a_left_side_one_does() {
    // The rest of each model is on the left forearm, which is neither kind, so each model is a
    // yes to one question alone.
    for (name, hand, body_only) in [("skh_index_r", true, false), ("dsk_elbow_r", false, true)] {
        let model = model_weighing_on(name, 1.0);
        assert_eq!(prefox_has_hand_weights(&model), hand, "{name}");
        assert_eq!(prefox_has_body_only_weights(&model), body_only, "{name}");
    }
}

#[test]
fn a_body_only_bone_counts_from_the_least_carried_weight() {
    let weighs = |weight| prefox_has_body_only_weights(&model_weighing_on("dsk_elbow_l", weight));

    assert!(weighs(MIN_CARRIED_WEIGHT));
    assert!(!weighs(MIN_CARRIED_WEIGHT / 2.0));
    // Exporter float noise, and a bone the group lists that no vertex weighs on.
    assert!(!weighs(2.0f32.powi(-24)));
    assert!(!weighs(0.0));

    // No bone weights at all.
    let mut rigid = model_weighing_on("dsk_elbow_l", 1.0);
    for mesh in &mut rigid.meshes {
        mesh.vertices.bone_indices = None;
        mesh.vertices.bone_weights = None;
    }
    assert!(!prefox_has_body_only_weights(&rigid));
}

#[test]
fn hand_of_names() {
    assert_eq!(hand_of("skh_thumb_mata_l"), Some(Hand::Left));
    assert_eq!(hand_of("skh_index_dip_r"), Some(Hand::Right));
    assert_eq!(hand_of("skf_jaw"), None);
    assert_eq!(hand_of("sk_hand_l"), None);
    assert_eq!(hand_of("skh_x"), None);
}
