use super::*;

#[test]
fn a_reparented_bone_loses_its_local_position() {
    // `sk_forearm_l` hangs off `sk_hand_l`: on the body the hand drops and
    // the forearm reparents to `sk_upperarm_l`, so its parent-relative
    // position is stale. On the glove `skh_index_l` keeps its parent
    // `sk_hand_l`, so its position stays.
    let mut bones = vec![
        bone("sk_upperarm_l"),
        bone("sk_hand_l"),
        bone("skh_index_l"),
        bone("sk_forearm_l"),
    ];
    bones[1].parent = Some(0);
    bones[2].parent = Some(1);
    bones[3].parent = Some(1);
    for (index, bone) in bones.iter_mut().enumerate() {
        bone.local_position = Some([index as f32, 0.0, 0.0, 1.0]);
    }
    let mesh = Mesh {
        vertices: Vertices {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [5.0, 0.0, 0.0],
                [6.0, 0.0, 0.0],
                [5.0, 1.0, 0.0],
            ],
            bone_indices: Some(vec![
                [1, 2, 0, 0],
                [1, 2, 0, 0],
                [1, 2, 0, 0],
                [3, 0, 0, 0],
                [3, 0, 0, 0],
                [3, 0, 0, 0],
            ]),
            bone_weights: Some(vec![
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
            ]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 2], [3, 4, 5]],
        bone_group: vec![0, 1, 2, 3],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let split = split_by_skeleton_group(&model(bones, mesh));
    let glove = split.glove_l.as_ref().expect("left glove");
    // The glove's `skh_index_l` kept its parent `sk_hand_l`: position kept.
    let finger = glove
        .bones
        .iter()
        .find(|bone| bone.name == "skh_index_l")
        .expect("skh_index_l");
    assert_eq!(finger.local_position, Some([2.0, 0.0, 0.0, 1.0]));
    // The body's `sk_forearm_l` reparented past the dropped hand: its
    // parent-relative position is stale.
    let forearm = split
        .body
        .bones
        .iter()
        .find(|bone| bone.name == "sk_forearm_l")
        .expect("sk_forearm_l");
    assert_eq!(
        forearm
            .parent
            .map(|parent| split.body.bones[parent].name.as_str()),
        Some("sk_upperarm_l")
    );
    assert_eq!(forearm.local_position, None);
}

#[test]
fn a_parent_with_no_surviving_descendant_drops() {
    // The child's only mesh went whole to the glove; the root that held
    // nothing but the child drops on the body side too.
    let mesh = Mesh {
        vertices: Vertices {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            bone_indices: Some(vec![[0, 1, 0, 0]; 3]),
            bone_weights: Some(vec![[0.5, 0.5, 0.0, 0.0]; 3]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 2]],
        bone_group: vec![0, 1],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let mut ir = model(vec![bone("skh_index_l"), bone("skh_index_r")], mesh);
    ir.mesh_groups = vec![
        MeshGroup {
            name: "root".to_string(),
            parent: None,
            meshes: vec![],
            visible: true,
        },
        MeshGroup {
            name: "child".to_string(),
            parent: Some(0),
            meshes: vec![0],
            visible: true,
        },
    ];
    let split = split_by_skeleton_group(&ir);
    assert!(split.body.mesh_groups.is_empty());
    // The glove side keeps the chain: child holds the mesh, root its parent.
    let glove = split.glove_l.expect("left glove");
    assert_eq!(
        glove
            .mesh_groups
            .iter()
            .map(|g| (g.name.as_str(), g.parent))
            .collect::<Vec<_>>(),
        [("root", None), ("child", Some(0))]
    );
}

#[test]
fn pruned_bones_reparent_to_the_nearest_survivor() {
    let mut bones = vec![
        bone("sk_upperarm_l"),
        bone("sk_forearm_l"),
        bone("sk_hand_l"),
        bone("skh_index_l"),
    ];
    bones[1].parent = Some(0);
    bones[2].parent = Some(1);
    bones[3].parent = Some(2);
    // One glove triangle weighted sk_hand_l + skh_index_l, one disjoint body
    // triangle weighted sk_forearm_l.
    let mesh = Mesh {
        vertices: Vertices {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [5.0, 0.0, 0.0],
                [6.0, 0.0, 0.0],
                [5.0, 1.0, 0.0],
            ],
            bone_indices: Some(vec![
                [2, 3, 0, 0],
                [2, 3, 0, 0],
                [2, 3, 0, 0],
                [1, 0, 0, 0],
                [1, 0, 0, 0],
                [1, 0, 0, 0],
            ]),
            bone_weights: Some(vec![
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 2], [3, 4, 5]],
        bone_group: vec![0, 1, 2, 3],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let split = split_by_skeleton_group(&model(bones, mesh));
    let glove = split.glove_l.expect("left glove");
    assert_eq!(
        glove
            .bones
            .iter()
            .map(|b| (b.name.as_str(), b.parent))
            .collect::<Vec<_>>(),
        [("sk_hand_l", None), ("skh_index_l", Some(0))]
    );
    assert_eq!(
        split
            .body
            .bones
            .iter()
            .map(|b| (b.name.as_str(), b.parent))
            .collect::<Vec<_>>(),
        [("sk_forearm_l", None)]
    );
}
