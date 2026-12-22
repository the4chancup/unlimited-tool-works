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
    // Vertex pairs over the group [sk_forearm_l, skh_index_l], each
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
                [40.0, 0.0, 0.0],
                [40.0, 0.0, 0.0],
                [50.0, 0.0, 0.0],
                [50.0, 0.0, 0.0],
                [60.0, 0.0, 0.0],
                [60.0, 0.0, 0.0],
                [70.0, 0.0, 0.0],
                [70.0, 0.0, 0.0],
            ],
            // 4, 5: a seam pair differing only in the bone-index row —
            // 5's row weights the forearm where 4's weights the hand.
            // 6, 7: a seam pair differing only in weights — 7's all-zero
            // row is under MIN_CARRIED_WEIGHT where 6's is over.
            // 8, 9: same bones, different weights — 9's hand slot is over
            // zero but under MIN_CARRIED_WEIGHT where 8's is over it.
            // 10, 11: differing only in slot 1's bone index — 11's names
            // the forearm where 10's names the hand.
            // 12, 13: 12 all forearm, selected through a face with the two
            // seeds; 13 the same but for a hand lane over zero and under
            // MIN_CARRIED_WEIGHT, so no seed itself: every positive lane is
            // part of the key, not only the lanes selection counts.
            // 14, 15: differing only in slot 0's bone index, before a lane
            // they share: 15's names the forearm where 14's names the hand.
            bone_indices: Some(vec![
                arm,
                hand,
                hand,
                arm,
                hand,
                arm,
                hand,
                hand,
                [0, 1, 0, 0],
                [0, 1, 0, 0],
                [0, 1, 0, 0],
                [0, 0, 0, 0],
                arm,
                [0, 1, 0, 0],
                [1, 0, 0, 0],
                [0, 0, 0, 0],
            ]),
            bone_weights: Some(vec![
                unit,
                unit,
                unit,
                unit,
                unit,
                unit,
                unit,
                [0.0; 4],
                [0.5, 0.5, 0.0, 0.0],
                [0.999, 0.0009, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                unit,
                [1.0, 0.0009, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
            ]),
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
            [8, 8, 8],
            [9, 9, 9],
            [10, 10, 10],
            [11, 11, 11],
            [12, 1, 2],
            [12, 12, 12],
            [13, 13, 13],
            [14, 14, 14],
            [15, 15, 15],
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
    // The different-weights twin's face stays on the body: only the weight
    // values tell the pair apart.
    assert_eq!(faces_at(&split.body, [40.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [40.0, 0.0, 0.0]), 1);
    // And the slot-1-index twin's likewise.
    assert_eq!(faces_at(&split.body, [50.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [50.0, 0.0, 0.0]), 1);
    // And the under-threshold-lane twin's likewise.
    assert_eq!(faces_at(&split.body, [60.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [60.0, 0.0, 0.0]), 1);
    // And the slot-0-index twin's likewise.
    assert_eq!(faces_at(&split.body, [70.0, 0.0, 0.0]), 1);
    assert_eq!(faces_at(&glove, [70.0, 0.0, 0.0]), 1);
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

#[test]
fn a_part_keeps_each_vertex_column_of_its_source_vertex() {
    // normals, tangents, bitangents and colors are per-vertex columns
    // `part_mesh` takes through `order`: each part vertex keeps the values
    // of the source vertex its position names, not a dropped column nor a
    // whole clone.
    let mut positions = Vec::new();
    let mut indices = Vec::new();
    let mut weights = Vec::new();
    let mut normals = Vec::new();
    let mut tangents = Vec::new();
    let mut bitangents = Vec::new();
    let mut colors = Vec::new();
    for i in 0..6 {
        let i = i as f32;
        positions.push([i * 10.0, 0.0, 0.0]);
        indices.push([u8::from(i >= 3.0), 0, 0, 0]);
        weights.push([1.0, 0.0, 0.0, 0.0]);
        normals.push([i, i + 0.25, -i, 1.0]);
        tangents.push([i + 0.5, -i, 0.75, -1.0]);
        bitangents.push([i * 0.5, 1.0, i]);
        colors.push([i as u8, 255 - i as u8, (i * 7.0) as u8, 200]);
    }
    let mesh = Mesh {
        vertices: Vertices {
            positions,
            normals: Some(normals),
            tangents: Some(tangents),
            bitangents: Some(bitangents),
            colors: Some(colors),
            bone_indices: Some(indices),
            bone_weights: Some(weights),
            bone_weight_width: Some(4),
            ..Vertices::default()
        },
        faces: vec![[0, 1, 2], [3, 4, 5]],
        bone_group: vec![0, 1],
        material: 0,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    };
    let source = mesh.clone();
    let split = split_by_skeleton_group(&model(
        vec![bone("sk_forearm_l"), bone("skh_index_l")],
        mesh,
    ));
    for part in [&split.body, split.glove_l.as_ref().expect("left glove")] {
        let vertices = &part.meshes[0].vertices;
        assert_eq!(vertices.len(), 3);
        for vertex in 0..vertices.len() {
            let src = source
                .vertices
                .positions
                .iter()
                .position(|p| *p == vertices.positions[vertex])
                .expect("a source position");
            fn at<T: Copy>(column: &Option<Vec<T>>, index: usize) -> T {
                column.as_ref().expect("column")[index]
            }
            assert_eq!(
                vertices.normals.as_ref().expect("normals")[vertex],
                at(&source.vertices.normals, src)
            );
            assert_eq!(
                vertices.tangents.as_ref().expect("tangents")[vertex],
                at(&source.vertices.tangents, src)
            );
            assert_eq!(
                vertices.bitangents.as_ref().expect("bitangents")[vertex],
                at(&source.vertices.bitangents, src)
            );
            assert_eq!(
                vertices.colors.as_ref().expect("colors")[vertex],
                at(&source.vertices.colors, src)
            );
        }
    }
}
