use super::*;

#[test]
fn a_uv_seam_is_one_topological_vertex() {
    let bones = || vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")];
    let seamed = split_by_skeleton_group(&model(bones(), wrist_mesh_uv_seam()));
    let plain = split_by_skeleton_group(&model(bones(), wrist_mesh()));
    // The seam changes no topology: the body keeps the Blender reference's face
    // set (asserted literally in `blender_reference_wrist`), and the glove gets
    // that set plus the discriminating face on the column-2 originals.
    assert_eq!(face_set(&seamed.body), face_set(&plain.body));
    let glove_part = seamed.glove_l.expect("left glove");
    let glove_faces = face_set(&glove_part);
    assert_eq!(glove_faces.len(), 10);
    assert!(
        glove_faces.contains(&[[1.5, 3.0, 0.0], [2.0, 0.0, 0.0], [2.0, 1.0, 0.0]]),
        "the face on the column-2 originals landed in the glove"
    );
    for face in face_set(&plain.glove_l.expect("left glove")) {
        assert!(glove_faces.contains(&face), "reference face {face:?}");
    }
    let body = &seamed.body.meshes[0];
    let glove = &glove_part.meshes[0];
    // Body: columns 0-1 (6), column 2's originals (3), the fan's copy (1) and the
    // fan vertex — 11 vertices, 9 faces. Glove: column 2's copies (3), the
    // originals (2,0)/(2,1) on the extra face (2), columns 3-4 (6), the fan
    // vertex — 12 vertices, 10 faces.
    assert_eq!(body.vertices.len(), 11);
    assert_eq!(body.faces.len(), 9);
    assert_eq!(glove.vertices.len(), 12);
    assert_eq!(glove.faces.len(), 10);
    // Each copy lands in the part its faces use: column 2 is body-side at UV
    // [0, 0] on the originals plus [1, 0] for the fan's copy, and glove-side at
    // [1, 0] on the three copies plus [0, 0] on the originals the extra
    // face references.
    let column2_uv = |mesh: &Mesh| -> Vec<[f32; 2]> {
        mesh.vertices
            .positions
            .iter()
            .zip(&mesh.vertices.uvs[0])
            .filter(|(position, _)| position[0] == 2.0)
            .map(|(_, uv)| *uv)
            .collect()
    };
    assert_eq!(
        column2_uv(body),
        vec![[0.0, 0.0], [0.0, 0.0], [0.0, 0.0], [1.0, 0.0]]
    );
    assert_eq!(
        column2_uv(glove),
        vec![[1.0, 0.0], [1.0, 0.0], [1.0, 0.0], [0.0, 0.0], [0.0, 0.0]]
    );
}

#[test]
fn a_stale_index_in_an_unweighted_slot_is_safe() {
    // Slot 1's index 5 is past the two-entry group but unweighted; the split's
    // bone-group remap must not look it up.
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
                [0, 5, 0, 0],
                [0, 5, 0, 0],
                [0, 5, 0, 0],
                [1, 0, 0, 0],
                [1, 0, 0, 0],
                [1, 0, 0, 0],
            ]),
            bone_weights: Some(vec![
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 2], [3, 4, 5]],
        bone_group: vec![0, 1],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let split = split_by_skeleton_group(&model(
        vec![bone("sk_forearm_l"), bone("skh_index_l")],
        mesh,
    ));
    let body = &split.body.meshes[0];
    assert_eq!(body.faces.len(), 1);
    assert_eq!(
        body.vertices.bone_indices.as_ref().expect("indices"),
        &vec![[0, 0, 0, 0]; 3]
    );
    assert!(split.glove_l.is_some());
}

#[test]
fn a_zero_weight_lane_s_index_does_not_split_a_vertex() {
    // Entries 1 and 2 are one wrist vertex's two loops: same position,
    // same weighted lanes (forearm + hand, no `skh_` weight, so the
    // grow selects them, not a seed), differing only in a zero-weight
    // lane's stale index. As one class the grow through face [0, 1, 1]
    // selects both loops' faces for the glove; as two, the second
    // loop's face would stay on the body.
    let mesh = Mesh {
        vertices: Vertices {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [1.0, 0.0, 0.0]],
            bone_indices: Some(vec![[2, 0, 0, 0], [0, 1, 5, 0], [0, 1, 9, 0]]),
            bone_weights: Some(vec![
                [1.0, 0.0, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
            ]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 0, 0], [1, 1, 1], [2, 2, 2], [0, 1, 1]],
        bone_group: vec![0, 1, 2],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let split = split_by_skeleton_group(&model(
        vec![bone("sk_forearm_l"), bone("sk_hand_l"), bone("skh_index_l")],
        mesh,
    ));
    let glove = split.glove_l.expect("left glove");
    assert_eq!(glove.meshes[0].faces.len(), 4);
    assert!(
        split.body.meshes.iter().all(|mesh| mesh.faces.is_empty()),
        "every face grew into the glove: {:?}",
        split.body.meshes
    );
}

#[test]
fn each_class_key_part_splits_its_own_pair() {
    // Three vertex pairs over the group [sk_forearm_l, skh_index_l], each
    // pair's entries identical but for one `class_key` part — position,
    // bone-index row, weights. In each pair one entry is selected (a seed,
    // or grown through the seed triangle's face) and its twin's own face
    // must stay on the body; merging the pair's classes is what a lost
    // key part would do.
    let unit = [1.0, 0.0, 0.0, 0.0];
    let arm = [0u8, 0, 0, 0];
    let hand = [1u8, 0, 0, 0];
    let mesh = Mesh {
        vertices: Vertices {
            // 0: the seed triangle's forearm corner, selected by the grow.
            // 1, 2: seeds. 3: entry 0's twin at a distant position.
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [10.0, 0.0, 0.0],
                [20.0, 0.0, 0.0],
                [20.0, 0.0, 0.0],
                [30.0, 0.0, 0.0],
                [30.0, 0.0, 0.0],
            ],
            // 4, 5: a seam pair differing only in the bone-index row —
            // 5's row weights the forearm where 4's weights the hand.
            // 6, 7: a seam pair differing only in weights — 7's all-zero
            // row is under MIN_CARRIED_WEIGHT where 6's is over.
            bone_indices: Some(vec![arm, hand, hand, arm, hand, arm, hand, hand]),
            bone_weights: Some(vec![unit, unit, unit, unit, unit, unit, unit, [0.0; 4]]),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![
            [0, 1, 2],
            [3, 3, 3],
            [4, 4, 4],
            [5, 5, 5],
            [6, 6, 6],
            [7, 7, 7],
        ],
        bone_group: vec![0, 1],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let ir = model(vec![bone("sk_forearm_l"), bone("skh_index_l")], mesh);
    let split = split_by_skeleton_group(&ir);
    let glove = split.glove_l.expect("left glove");
    let faces_at = |part: &CanonicalModel, position: [f32; 3]| {
        face_set(part)
            .iter()
            .filter(|face| **face == [position; 3])
            .count()
    };
    // The distant twin is its own class: the grow never reaches it.
    assert_eq!(faces_at(&split.body, [10.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [10.0, 0.0, 0.0]), 0);
    // One face per position on each side: the seed's in the glove, the
    // forearm twin's on the body.
    assert_eq!(faces_at(&split.body, [20.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [20.0, 0.0, 0.0]), 1);
    // And the all-zero twin's face stays on the body likewise.
    assert_eq!(faces_at(&split.body, [30.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [30.0, 0.0, 0.0]), 1);
}

#[test]
fn the_65536th_vertex_keeps_its_own_index() {
    // Faces referencing every u16 index once, then the last one again: part
    // index 65,535 is a real index, not "unmapped" — the repeat must not
    // re-emit the vertex and wrap the face to 0.
    let mut faces: Vec<[u16; 3]> = (0..21845u32)
        .map(|face| {
            [
                (3 * face) as u16,
                (3 * face + 1) as u16,
                (3 * face + 2) as u16,
            ]
        })
        .collect();
    faces.push([u16::MAX, u16::MAX, u16::MAX]);
    faces.push([u16::MAX, 0, 0]);
    let mesh = Mesh {
        vertices: Vertices {
            positions: vec![[0.0; 3]; 65_537],
            ..Vertices::default()
        },
        faces,
        bone_group: vec![],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let part = part_mesh(&mesh, &mesh.faces.clone());
    assert_eq!(part.vertices.len(), 65_536);
    assert_eq!(part.faces.last(), Some(&[u16::MAX, 0, 0]));
}
