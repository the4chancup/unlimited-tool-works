use super::*;

// S2
#[test]
fn split_bones() {
    let source = grid(60, 20, 40);
    let source_faces = face_tuples(&source);
    let mut model = grid_model(source, 40);
    assert!(encode(&mut model, None).unwrap());

    components_under_limits(&model);
    assert!(model.meshes.len() > 1);
    let mut union: Vec<[VertexTuple; 3]> = model.meshes.iter().flat_map(face_tuples).collect();
    union.sort();
    assert_eq!(union, source_faces);
    assert_eq!(
        model
            .meshes
            .iter()
            .map(|mesh| mesh.faces.len())
            .sum::<usize>(),
        source_faces.len()
    );

    assert_eq!(model.mesh_groups.len(), 2);
    assert_eq!(model.mesh_groups[0].name, "group");
    assert!(model.mesh_groups[0].meshes.is_empty());
    let split = &model.mesh_groups[1];
    assert_eq!(split.name, "split-mesh");
    assert_eq!(split.parent, Some(0));
    assert!(split.split_mesh_group);
    assert_eq!(split.bounding_box, model.mesh_groups[0].bounding_box);
    assert_eq!(split.visible, model.mesh_groups[0].visible);
    assert_eq!(
        split.meshes,
        (0..model.meshes.len()).collect::<Vec<usize>>()
    );
    assert!(model.extensions.mesh_splitting);
}

// S3
#[test]
fn split_vertices() {
    let source = grid(300, 300, 0);
    let source_faces = face_tuples(&source);
    let mut model = grid_model(source, 0);
    assert!(encode(&mut model, None).unwrap());

    components_under_limits(&model);
    assert!(model.meshes.len() > 1);
    let mut union: Vec<[VertexTuple; 3]> = model.meshes.iter().flat_map(face_tuples).collect();
    union.sort();
    assert_eq!(union, source_faces);
    assert_eq!(
        model
            .meshes
            .iter()
            .map(|mesh| mesh.faces.len())
            .sum::<usize>(),
        source_faces.len()
    );
}

// A face written twice in the source must come back twice — the multiset
// comparison in `check_round_trip` would not see a collapsed copy.
#[test]
fn a_repeated_triangle_survives_the_round_trip() {
    let mut source = grid(60, 20, 40);
    source.faces.push(source.faces[0]);
    check_round_trip(grid_model(source.clone(), 40), source);
}

// A referenced vertex can land past index 65535 in the merged emission
// order even though every source face index fits u16: the first
// component fills on the 20000-face cap and tops up on loose vertices,
// so the one remaining face lands in the second component behind the
// loose sets — and `combine` must reorder rather than wrap.
#[test]
fn a_referenced_vertex_past_u16_reorders_the_combine() {
    const LOOSE_BEFORE: usize = 2537; // deferred to component 2, emit first
    const FILLERS: usize = 20000; // the per-component face cap
    const LOOSE_FILL: usize = 3000; // taken into component 1's loose fill
    let mut vertices = MeshVertices {
        positions: Vec::new(),
        normals: Some(Vec::new()),
        tangents: Some(Vec::new()),
        colors: Some(Vec::new()),
        uvs: vec![Vec::new()],
        uv_high_precision: vec![false],
        bone_weights: Some(Vec::new()),
        bone_indices: Some(Vec::new()),
    };
    let push = |vertices: &mut MeshVertices, position: [f32; 3]| {
        vertices.positions.push(position);
        push_attrs(vertices, position, [0.0, 0.0]);
        vertices.bone_weights.as_mut().unwrap().push([255, 0, 0, 0]);
        vertices.bone_indices.as_mut().unwrap().push([0, 0, 0, 0]);
    };
    // Component-2 loose vertices first: projection 0, the lowest scores.
    for index in 0..LOOSE_BEFORE {
        push(&mut vertices, [0.0, index as f32 + 1.0, 0.0]);
    }
    // Filler faces: three distinct vertices each, all scoring above 0.
    for index in 0..FILLERS * 3 {
        push(&mut vertices, [index as f32 + 1.0, 0.0, 0.0]);
    }
    let target = vertices.positions.len();
    push(&mut vertices, [0.0, 0.0, 0.0]);
    push(&mut vertices, [0.0, 0.0, 1.0]);
    push(&mut vertices, [0.0, 1.0, 0.0]);
    // Component-1 loose vertices: the highest scores of the loose sets.
    for index in 0..LOOSE_FILL {
        push(&mut vertices, [index as f32 + 60001.0, 0.0, 0.0]);
    }
    // Face-referenced vertices carry two weight patterns, so a dropped
    // weight permute in `combine` misaligns them; the loose sets keep
    // one pattern so equipresence still merges.
    for (offset, weights) in vertices
        .bone_weights
        .as_mut()
        .unwrap()
        .iter_mut()
        .enumerate()
        .take(target + 3)
        .skip(LOOSE_BEFORE)
    {
        *weights = if offset % 2 == 0 {
            [255, 0, 0, 0]
        } else {
            [200, 55, 0, 0]
        };
    }
    // The three face-referenced vertices carry different bone indices,
    // so a dropped bone-index permute in `combine` misaligns them too.
    let indices = vertices.bone_indices.as_mut().unwrap();
    indices[target] = [0, 0, 0, 0];
    indices[target + 1] = [1, 0, 0, 0];
    indices[target + 2] = [0, 1, 0, 0];
    let mut faces: Vec<[u16; 3]> = (0..FILLERS)
        .map(|face| {
            let first = LOOSE_BEFORE + 3 * face;
            [first as u16, (first + 1) as u16, (first + 2) as u16]
        })
        .collect();
    faces.push([target as u16, (target + 1) as u16, (target + 2) as u16]);
    let mesh = Mesh {
        vertices,
        faces,
        bone_group: vec![0, 1],
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    check_round_trip(grid_model(mesh.clone(), 2), mesh);
}

#[test]
fn round_trip_bones() {
    let source = grid(60, 20, 40);
    let model = grid_model(source.clone(), 40);
    check_round_trip(model, source);
}

#[test]
fn round_trip_vertices() {
    let source = grid(300, 300, 0);
    let model = grid_model(source.clone(), 0);
    check_round_trip(model, source);
}

// S5: two byte-identical vertices, each referenced by faces that must
// land in different components (disjoint bone sets over the limit).
#[test]
fn duplicate_vertices() {
    let bones = 40;
    let mut mesh = grid(1, 1, bones);
    mesh.vertices.positions.clear();
    mesh.vertices.normals.as_mut().unwrap().clear();
    mesh.vertices.tangents.as_mut().unwrap().clear();
    mesh.vertices.colors.as_mut().unwrap().clear();
    mesh.vertices.uvs[0].clear();
    mesh.vertices.bone_weights.as_mut().unwrap().clear();
    mesh.vertices.bone_indices.as_mut().unwrap().clear();
    mesh.faces.clear();
    let add = |mesh: &mut Mesh, position: [f32; 3], bone: u8| {
        mesh.vertices.positions.push(position);
        push_attrs(
            &mut mesh.vertices,
            position,
            [position[0] / 200.0, position[1]],
        );
        mesh.vertices
            .bone_weights
            .as_mut()
            .unwrap()
            .push([255, 0, 0, 0]);
        mesh.vertices
            .bone_indices
            .as_mut()
            .unwrap()
            .push([bone, 0, 0, 0]);
    };
    // Vertices 0 and 1: identical in every stored byte.
    add(&mut mesh, [0.0, 0.0, 0.0], 0);
    add(&mut mesh, [0.0, 0.0, 0.0], 0);
    // Cluster A: 16 vertices on bones 0..16, faces through vertex 0.
    for i in 0..16 {
        add(&mut mesh, [10.0 + i as f32, 0.0, 0.0], i);
    }
    for i in 0..15usize {
        mesh.faces.push([0, (2 + i) as u16, (2 + i + 1) as u16]);
    }
    // Cluster B: 20 vertices on bones 20..40, faces through vertex 1.
    for i in 0..20 {
        add(&mut mesh, [100.0 + i as f32, 1.0, 0.0], 20 + i);
    }
    for i in 0..19usize {
        mesh.faces.push([1, (18 + i) as u16, (18 + i + 1) as u16]);
    }
    let source_faces = face_tuples(&mesh);
    let source_count = mesh.vertices.positions.len();
    let mut model = grid_model(mesh, bones);
    assert!(encode(&mut model, None).unwrap());

    // The duplicate key: position [0,0,0], uv [0,0].
    let is_dup = |mesh: &Mesh, index: usize| {
        mesh.vertices.positions[index] == [0.0, 0.0, 0.0]
            && mesh.vertices.uvs[0][index] == [0.0, 0.0]
    };
    let mut components_with_dups = 0;
    for component in &model.meshes {
        let dups: Vec<usize> = (0..component.vertices.positions.len())
            .filter(|&index| is_dup(component, index))
            .collect();
        if !dups.is_empty() {
            assert_eq!(dups.len(), 2);
            assert!(dups[0] < dups[1]);
            components_with_dups += 1;
        }
    }
    assert!(components_with_dups >= 2);

    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 1);
    let combined = &model.meshes[0];
    let dups: Vec<usize> = (0..combined.vertices.positions.len())
        .filter(|&index| is_dup(combined, index))
        .collect();
    assert_eq!(dups.len(), 2);
    assert_eq!(combined.vertices.positions.len(), source_count);
    assert_eq!(face_tuples(combined), source_faces);
}

// S6: a small mesh alongside an oversized one.
#[test]
fn untouched_mesh() {
    let small = grid(8, 8, 2);
    let source = grid(60, 20, 40);
    let source_faces = face_tuples(&source);
    let source_bones = used_bones(&source);
    let mut model = Model {
        bones: (0..40usize)
            .map(|index| bone(&format!("bone{index}"), index.checked_sub(1)))
            .collect(),
        materials: vec![material()],
        meshes: vec![small.clone(), source],
        mesh_groups: vec![MeshGroup {
            name: "group".to_owned(),
            parent: None,
            meshes: vec![0, 1],
            bounding_box: Some(BoundingBox {
                max: [10.0, 10.0, 10.0, 1.0],
                min: [-10.0, -10.0, -10.0, 1.0],
            }),
            visible: true,
            split_mesh_group: false,
        }],
        extensions: Extensions::default(),
        bone_matrices: None,
    };

    assert!(encode(&mut model, None).unwrap());
    assert_eq!(model.meshes[0], small);
    assert_eq!(model.mesh_groups[0].meshes, vec![0]);
    assert!(model.mesh_groups[1].split_mesh_group);

    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 2);
    assert_eq!(model.meshes[0], small);
    let combined = &model.meshes[1];
    // Vertex order is not restored by construction; compare the face
    // tuple set, vertex count, and every non-order field.
    assert_eq!(combined.vertices.positions.len(), 60 * 20);
    assert_eq!(face_tuples(combined), source_faces);
    assert_eq!(combined.bone_group, source_bones);
    assert_eq!(combined.material, 0);
    assert_eq!(combined.alpha_flags, 0);
    assert_eq!(combined.shadow_flags, 0);
    assert_eq!(model.mesh_groups.len(), 1);
    assert_eq!(model.mesh_groups[0].meshes, vec![0, 1]);
    assert!(!model.extensions.mesh_splitting);
}

// A face export's bone-marker mesh — no vertices or faces, its bone
// group advertising the skeleton — needs splitting by bone count but
// yields no components: it stays in place, unsplit, with no container
// and no marker.
#[test]
fn a_mesh_with_no_split_items_stays_unsplit() {
    let mut marker = grid(1, 1, 0);
    marker.vertices.positions.clear();
    marker.vertices.normals.as_mut().unwrap().clear();
    marker.vertices.tangents.as_mut().unwrap().clear();
    marker.vertices.colors.as_mut().unwrap().clear();
    marker.vertices.uvs[0].clear();
    marker.faces.clear();
    marker.bone_group = (0..33).collect();
    marker.vertices.bone_indices = Some(Vec::new());
    marker.vertices.bone_weights = Some(Vec::new());
    let mut model = grid_model(marker.clone(), 33);
    assert_eq!(encode(&mut model, None), Ok(false));
    assert_eq!(model.meshes, vec![marker]);
    decode(&mut model).unwrap();
}

// S7
#[test]
fn file_round_trip() {
    let mut model = grid_model(grid(60, 20, 40), 40);
    assert!(encode(&mut model, None).unwrap());
    // The grid's uv values do not survive half precision; the file leg
    // runs at full precision.
    for mesh in &mut model.meshes {
        mesh.vertices.uv_high_precision = vec![true];
    }
    let written = model.to_file().unwrap();
    let again = Model::from_file(&FmdlFile::read(&written.write()).unwrap()).unwrap();
    assert_eq!(again, model);
}

// S10
#[test]
fn encode_face_index_out_of_range_errors() {
    // 16 vertices; face index 16 does not exist.
    let mut mesh = grid(4, 4, 0);
    mesh.faces = vec![[0, 0, 16]; FACE_LIMIT_HARD + 1];
    let mut model = grid_model(mesh, 0);
    assert!(matches!(
        encode(&mut model, None),
        Err(FmdlError::BadReference {
            what: "face vertex",
            index: 16
        })
    ));
}

#[test]
fn encode_rejects_a_wrong_length_parents() {
    // The model has no bones; one entry is one too many.
    let mut model = grid_model(grid(4, 4, 0), 0);
    assert!(matches!(
        encode(&mut model, Some(&[None])),
        Err(FmdlError::VertexMismatch(
            "parents length does not match bone count"
        ))
    ));

    // Two bones; a parent index past the count is refused up front.
    let mut model = grid_model(grid(4, 4, 0), 2);
    assert!(matches!(
        encode(&mut model, Some(&[None, Some(5)])),
        Err(FmdlError::VertexMismatch(
            "split parents index out of range"
        ))
    ));
}

// A supplied parent list gets the same chest/belly/hip inversion the
// model's own parents do: with `sk_chest`'s parent `sk_belly`,
// `sk_belly`'s `dsk_hip` and `dsk_hip` a root, `sk_chest` is the
// effective root on both arms and the split components match.
#[test]
fn a_supplied_parents_list_inverts_the_chest_chain() {
    let build = || {
        let mut model = grid_model(grid(60, 20, 40), 40);
        // grid_model chain-parents bone i to i-1: renaming the first
        // three bones makes the intact chest/belly/hip chain.
        model.bones[0].name = "dsk_hip".to_owned();
        model.bones[1].name = "sk_belly".to_owned();
        model.bones[2].name = "sk_chest".to_owned();
        model
    };
    let mut none_arm = build();
    assert!(encode(&mut none_arm, None).unwrap());
    let mut supplied = build();
    let parents: Vec<Option<usize>> = supplied.bones.iter().map(|bone| bone.parent).collect();
    assert!(encode(&mut supplied, Some(&parents)).unwrap());
    assert_eq!(supplied, none_arm);
}

// S15: a weighted slot past the component's group is a bad reference;
// the same slot at zero weight writes 0.
#[test]
fn zero_weight_slot_past_the_bone_group() {
    let mut mesh = grid(60, 20, 40);
    mesh.vertices.bone_indices.as_mut().unwrap()[0] = [40, 0, 0, 0];
    mesh.vertices.bone_weights.as_mut().unwrap()[0] = [0, 0, 0, 0];
    // The zero-weight slot does not appear in the vertex's bone mapping.
    assert!(bone_mapping(&mesh, 0).unwrap().is_empty());
    let mut model = grid_model(mesh, 40);
    assert!(encode(&mut model, None).unwrap());
    // The component holding vertex 0's position wrote slot 0.
    let (component, index) = model
        .meshes
        .iter()
        .enumerate()
        .flat_map(|(m, mesh)| (0..mesh.vertices.positions.len()).map(move |v| (m, v)))
        .find(|&(m, v)| model.meshes[m].vertices.positions[v] == [0.0, 0.0, 0.0])
        .unwrap();
    assert_eq!(
        model.meshes[component]
            .vertices
            .bone_indices
            .as_ref()
            .unwrap()[index][0],
        0
    );

    // With weight the same slot is a bad reference.
    let mut mesh = grid(60, 20, 40);
    mesh.vertices.bone_indices.as_mut().unwrap()[0] = [40, 0, 0, 0];
    assert!(matches!(
        bone_mapping(&mesh, 0),
        Err(FmdlError::BadReference {
            what: "bone",
            index: 40
        })
    ));
    let mut model = grid_model(mesh, 40);
    assert!(matches!(
        encode(&mut model, None),
        Err(FmdlError::BadReference {
            what: "bone",
            index: 40
        })
    ));
}

// S18: a fitting subtree climbs from a preferred bone to its ancestors.
#[test]
fn a_fitting_subtree_climbs() {
    let mut model = grid_model(grid(60, 20, 40), 40);
    model.bones[20].name = "sk_hand_l".to_owned();
    assert!(encode(&mut model, None).unwrap());
    // The first component's bone group covers the whole fitting subtree
    // (without the climb it would stop at bone 20's own, about 21 bones).
    assert!(model.meshes[0].bone_group.len() >= 28);
}

#[test]
fn loose_vertices_unskinned() {
    loose_vertices_travel(grid(400, 400, 0), 0);
}

// A caller-supplied hierarchy with a cycle must not hang the climb; the
// same cycle cut `effective_parents` applies runs on the slice.
#[test]
fn a_cyclic_parents_override_terminates() {
    let model = grid_model(grid(60, 20, 40), 40);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut model = model;
        // Every bone's parent is its successor, the last pointing at 0.
        let parents: Vec<Option<usize>> = (0..40).map(|index| Some((index + 1) % 40)).collect();
        assert!(encode(&mut model, Some(&parents)).unwrap());
        tx.send(model).expect("send the encoded model");
    });
    let model = rx
        .recv_timeout(std::time::Duration::from_secs(120))
        .expect("encode hung on a cyclic parents slice");
    components_under_limits(&model);
}

// Vertex-limit binding in the fragment's face and loose loops: every
// position carries eight loops, so a component keeps filling on loose
// sets after the faces are in, and a few sets defer to the next
// component.
#[test]
fn vertex_limit_binds_before_faces() {
    const WIDTH: usize = 96;
    const HEIGHT: usize = 81;
    let mut vertices = MeshVertices {
        positions: Vec::new(),
        normals: Some(Vec::new()),
        tangents: Some(Vec::new()),
        colors: Some(Vec::new()),
        uvs: vec![Vec::new()],
        uv_high_precision: vec![false],
        bone_weights: None,
        bone_indices: None,
    };
    for base in 0..WIDTH * HEIGHT {
        for copy in 0..8 {
            let position = [base as f32, 0.0, 0.0];
            vertices.positions.push(position);
            push_attrs(&mut vertices, position, [copy as f32, 0.0]);
        }
    }
    // Loose vertices in 16-copy sets: a mis-scaled bound in either loop
    // moves the count by whole sets, and a `+`-as-`-` bound overshoots
    // the cap instead of landing on it.
    for loose in 0..500 {
        for _ in 0..16 {
            let position = [0.0, 0.0, loose as f32 + 1.0];
            vertices.positions.push(position);
            push_attrs(&mut vertices, position, [0.0, 0.0]);
        }
    }
    let mut mesh = Mesh {
        vertices,
        faces: Vec::new(),
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    for y in 0..HEIGHT - 1 {
        for x in 0..WIDTH - 1 {
            let v00 = 8 * (y * WIDTH + x);
            let v10 = v00 + 8;
            let v01 = v00 + 8 * WIDTH;
            let v11 = v01 + 8;
            mesh.faces.push([v00 as u16, v10 as u16, v11 as u16]);
            mesh.faces.push([v00 as u16, v11 as u16, v01 as u16]);
        }
    }
    let model = loose_vertices_travel(mesh, 0);
    // The loose loop keeps filling: the first component ends within one
    // set of the vertex cap.
    assert!(model.meshes[0].vertices.positions.len() >= VERTEX_LIMIT_SOFT - 8);
}

// Bone-limit binding in the loose loop: one face on bone 0 plus 40 loose
// vertices weighted to a different bone each; the root's items do not fit
// a 30-bone group, so the fragment path must bound the loose loop by it.
#[test]
fn bone_limit_binds_in_the_loose_loop() {
    let mut vertices = MeshVertices {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
        tangents: Some(vec![[1.0, 0.0, 0.0, 1.0]; 3]),
        colors: Some(vec![[255, 255, 255, 255]; 3]),
        uvs: vec![vec![[0.0; 2]; 3]],
        uv_high_precision: vec![false],
        bone_weights: Some(vec![[255, 0, 0, 0]; 3]),
        bone_indices: Some(vec![[0, 0, 0, 0]; 3]),
    };
    for bone in 0..40u8 {
        let position = [0.0, f32::from(bone) + 1.0, 0.0];
        vertices.positions.push(position);
        push_attrs(&mut vertices, position, [0.0, 0.0]);
        vertices.bone_weights.as_mut().unwrap().push([255, 0, 0, 0]);
        vertices
            .bone_indices
            .as_mut()
            .unwrap()
            .push([bone, 0, 0, 0]);
    }
    let mesh = Mesh {
        vertices,
        faces: vec![[0, 1, 2]],
        bone_group: (0..40).collect(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let source: BTreeSet<VertexTuple> = (0..mesh.vertices.positions.len())
        .map(|index| vertex_tuple(&mesh, index))
        .collect();
    let mut model = grid_model(mesh, 40);
    assert!(encode(&mut model, None).unwrap());
    for component in &model.meshes {
        assert!(component.bone_group.len() <= BONE_LIMIT_SOFT);
    }
    let covered: BTreeSet<VertexTuple> = model
        .meshes
        .iter()
        .flat_map(|mesh| (0..mesh.vertices.positions.len()).map(|index| vertex_tuple(mesh, index)))
        .collect();
    assert_eq!(covered, source);
}

// A loose vertex weighted to a bone lands in the climbed subtree's
// component, not with whatever lower subtree owned it.
#[test]
fn a_loose_vertex_joins_the_climbed_subtree() {
    let mut mesh = grid(60, 20, 40);
    let position = [999.0, -999.0, 999.0];
    mesh.vertices.positions.push(position);
    push_attrs(&mut mesh.vertices, position, [0.0, 0.0]);
    mesh.vertices
        .bone_weights
        .as_mut()
        .unwrap()
        .push([255, 0, 0, 0]);
    mesh.vertices
        .bone_indices
        .as_mut()
        .unwrap()
        .push([39, 0, 0, 0]);
    let mut model = grid_model(mesh, 40);
    model.bones[20].name = "sk_hand_l".to_owned();
    assert!(encode(&mut model, None).unwrap());
    assert!(
        model.meshes[0]
            .vertices
            .positions
            .contains(&[999.0, -999.0, 999.0])
    );
}

/// The weight and index lanes `positions_mesh` installs together.
type BoneLanes = (Vec<[u8; 4]>, Vec<[u8; 4]>);

/// A `Mesh` carrying only positions, optional bone lanes, faces and a
/// bone group: the split key reads no other attribute, so normals,
/// tangents, colours and uvs keep their defaults.
fn positions_mesh(
    positions: Vec<[f32; 3]>,
    skin: Option<BoneLanes>,
    faces: Vec<[u16; 3]>,
    bones: usize,
) -> Mesh {
    let (bone_weights, bone_indices) = match skin {
        Some((weights, indices)) => (Some(weights), Some(indices)),
        None => (None, None),
    };
    Mesh {
        vertices: MeshVertices {
            positions,
            bone_weights,
            bone_indices,
            ..MeshVertices::default()
        },
        faces,
        bone_group: (0..bones).collect(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    }
}

/// The 30 bones a coincident-vertex case's columns sit on: bones
/// 0..=14 and 18..=32 of a 33-bone group, leaving 15, 16 and 17 free
/// for the coincident pair.
fn column_bones() -> Vec<u8> {
    (0..=14u8).chain(18..=32).collect()
}

// Coincident vertices differing only in a zero-weight bone-index lane
// share one equipresent set: the split key is the positive-weight bone
// mapping, not the raw index lanes. The pair sits at one end of a
// 33-bone grid whose bone limit forces a split, and the set travels
// whole into the component its face lands in.
#[test]
fn coincident_vertices_share_the_mapping_key() {
    const BONES: usize = 33;
    const SEAM: [f32; 3] = [0.0, 0.0, 1.0];
    let mut positions = vec![SEAM, SEAM];
    let mut weights = vec![[255, 0, 0, 0]; 2];
    // Vertex 1 is a loose copy of vertex 0 whose only difference is a
    // zero-weight lane (index 7, weight 0).
    let mut indices = vec![[15, 0, 0, 0], [15, 7, 0, 0]];
    let mut faces = Vec::new();
    for (column, &bone) in column_bones().iter().enumerate() {
        let base = positions.len() as u16;
        for corner in 0..3 {
            positions.push([column as f32, corner as f32, 0.0]);
            weights.push([255, 0, 0, 0]);
            indices.push([bone, 0, 0, 0]);
        }
        faces.push([base, base + 1, base + 2]);
    }
    // The first face holds vertex 0 at the low-projection end; vertex 1
    // stays unreferenced, so the pair's set travels with that face.
    faces[0] = [0, 3, 4];
    let mesh = positions_mesh(positions, Some((weights, indices)), faces, BONES);
    let faces_before = face_tuples(&mesh);
    let count_before = mesh.vertices.positions.len();
    let mut model = grid_model(mesh, BONES);
    assert!(encode(&mut model, None).unwrap());

    // One component holds both copies of the seam position.
    let holders: Vec<usize> = model
        .meshes
        .iter()
        .enumerate()
        .filter(|(_, mesh)| mesh.vertices.positions.contains(&SEAM))
        .map(|(index, _)| index)
        .collect();
    assert_eq!(holders.len(), 1);
    assert_eq!(
        model.meshes[holders[0]]
            .vertices
            .positions
            .iter()
            .filter(|position| **position == SEAM)
            .count(),
        2
    );

    // Nothing welds back apart: the combined mesh is the source mesh.
    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].vertices.positions.len(), count_before);
    assert_eq!(face_tuples(&model.meshes[0]), faces_before);
}

/// A mesh whose bone group is over the hard limit splits along the bone
/// chain, each face or loose vertex climbing to every ancestor's bucket:
/// the first component is the highest ancestor's whole bucket, so it
/// holds items weighted to bones under the preferred base bone, items
/// that reach that bucket only by the climb. Without it each bone keeps
/// only its own items, and the first component shrinks to one bone's.
///
/// 33 chain bones, bone 16 named sk_hand_l, one item per bone on bones
/// 0..=14 and 17..=32: 31 bones used, over the 30-bone soft limit. The
/// cluster under bone 16 fits alone; each ancestor adds its own bone's
/// item until bone 1 reaches 30 bones and bone 0 would make 31. An item
/// is a face when `with_faces`, else a loose vertex; bones 0 and 1 swap
/// X so the projection order disagrees with the bone order the climb
/// walks, and every other item's first corner sits at `[bone, 0, 0]`.
fn an_ancestor_bucket_holds_its_descendants(with_faces: bool) {
    let bones_used: Vec<usize> = (0..=14).chain(17..=32).collect();
    let corners: u16 = if with_faces { 3 } else { 1 };
    let mut vertices = MeshVertices {
        positions: Vec::new(),
        normals: Some(Vec::new()),
        tangents: Some(Vec::new()),
        colors: Some(Vec::new()),
        uvs: vec![Vec::new()],
        uv_high_precision: vec![false],
        bone_weights: Some(Vec::new()),
        bone_indices: Some(Vec::new()),
    };
    let mut faces = Vec::new();
    for &bone in &bones_used {
        let base = vertices.positions.len() as u16;
        for corner in 0..corners {
            let x = match bone {
                0 => 1.0,
                1 => 0.0,
                _ => bone as f32,
            };
            let position = [x, f32::from(corner), 0.0];
            vertices.positions.push(position);
            push_attrs(&mut vertices, position, [0.0, 0.0]);
            vertices.bone_weights.as_mut().unwrap().push([255, 0, 0, 0]);
            vertices
                .bone_indices
                .as_mut()
                .unwrap()
                .push([bone as u8, 0, 0, 0]);
        }
        if with_faces {
            faces.push([base, base + 1, base + 2]);
        }
    }
    let mesh = Mesh {
        vertices,
        faces,
        bone_group: (0..33).collect(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let mut model = grid_model(mesh, 33);
    model.bones[16].name = "sk_hand_l".to_owned();
    assert!(encode(&mut model, None).unwrap());

    assert_eq!(model.meshes.len(), 2);
    components_under_limits(&model);
    // The partition is exact, resolved to model bones rather than read
    // off positions (bones 0 and 1 swapped X): the first component is
    // the climbed bucket, bones 1..=14 and 17..=32, and bone 0's item
    // alone is left over.
    let item_bones = |mesh: &Mesh| -> BTreeSet<usize> {
        let indices: Vec<usize> = if with_faces {
            mesh.faces
                .iter()
                .flatten()
                .map(|&vertex| usize::from(vertex))
                .collect()
        } else {
            (0..mesh.vertices.positions.len()).collect()
        };
        indices
            .iter()
            .flat_map(|&index| bone_mapping(mesh, index).unwrap())
            .map(|(bone, _)| bone)
            .collect()
    };
    assert_eq!(
        item_bones(&model.meshes[0]),
        (1..=14).chain(17..=32).collect()
    );
    assert_eq!(item_bones(&model.meshes[1]), BTreeSet::from([0]));
}

#[test]
fn an_ancestor_bucket_holds_its_descendants_faces() {
    an_ancestor_bucket_holds_its_descendants(true);
}

#[test]
fn an_ancestor_bucket_holds_its_descendants_loose_vertices() {
    an_ancestor_bucket_holds_its_descendants(false);
}

/// Two coincident vertices at `SEAM` — `a` weighted fully to bone 15,
/// `b` carrying `b_weights`/`b_indices` — each referenced by a face at
/// the opposite end of a column chain on a 33-bone group, so the bone
/// limit puts the two faces in different components, with loose
/// vertices between. Asserts the position is held by exactly two
/// components, one vertex each, and that each emitted vertex keeps its
/// own source's bone mapping: a split that copied the first vertex's
/// skinning onto both coincident vertices would pass a position count.
fn coincident_vertices_split_apart(b_weights: [u8; 4], b_indices: [u8; 4]) {
    const BONES: usize = 33;
    const SEAM: [f32; 3] = [0.0, 0.0, 1.0];
    const LOOSE: usize = 12;
    // One column of three vertices per used bone at x = column index,
    // weighted to that bone, so the fragment order runs first column to
    // last and the bone limit takes the high columns first. The first
    // and last faces hold the coincident pair instead of their column's
    // first vertex, which stays behind as a loose vertex.
    let mut positions = vec![SEAM, SEAM];
    let mut weights = vec![[255, 0, 0, 0], b_weights];
    let mut indices = vec![[15, 0, 0, 0], b_indices];
    let mut faces = Vec::new();
    for (column, &bone) in column_bones().iter().enumerate() {
        let base = positions.len() as u16;
        for corner in 0..3 {
            positions.push([column as f32, corner as f32, 0.0]);
            weights.push([255, 0, 0, 0]);
            indices.push([bone, 0, 0, 0]);
        }
        faces.push([base, base + 1, base + 2]);
    }
    faces[0] = [0, 3, 4];
    let last = column_bones().len() - 1;
    faces[last] = [1, (2 + 3 * last + 1) as u16, (2 + 3 * last + 2) as u16];
    for loose in 0..LOOSE {
        positions.push([10.0 + loose as f32, 0.0, 5.0]);
        weights.push([255, 0, 0, 0]);
        indices.push([2 + loose as u8, 0, 0, 0]);
    }
    let mesh = positions_mesh(positions, Some((weights, indices)), faces, BONES);
    let mut model = grid_model(mesh, BONES);
    let expected = [
        bone_mapping(&model.meshes[0], 0).unwrap(),
        bone_mapping(&model.meshes[0], 1).unwrap(),
    ];
    assert!(encode(&mut model, None).unwrap());
    assert_eq!(model.meshes.len(), 2);
    components_under_limits(&model);

    let mut emitted = Vec::new();
    for component in &model.meshes {
        let seam: Vec<usize> = (0..component.vertices.positions.len())
            .filter(|&index| component.vertices.positions[index] == SEAM)
            .collect();
        assert_eq!(seam.len(), 1);
        emitted.push(bone_mapping(component, seam[0]).unwrap());
    }
    emitted.sort();
    let mut expected = expected.to_vec();
    expected.sort();
    assert_eq!(emitted, expected);
}

// Coincident vertices weighted to different bones are different
// equipresent sets even at the same position: their faces sort to
// opposite ends of the fragment order, so each component holds one copy.
#[test]
fn coincident_vertices_on_different_bones_split_apart() {
    coincident_vertices_split_apart([255, 0, 0, 0], [16, 0, 0, 0]);
}

// Coincident vertices whose lanes name the same bone but carry different
// weights are still different equipresent sets: the weight is part of
// the split key, so each component again holds one copy.
#[test]
fn coincident_vertices_with_different_weights_split_apart() {
    coincident_vertices_split_apart([128, 0, 0, 0], [15, 0, 0, 0]);
}

// Vertex sets together past the soft vertex limit are equipresent sets
// no fragment can hold: encode refuses the mesh rather than emit an
// over-limit component.
#[test]
fn a_vertex_copied_past_the_soft_limit_is_refused() {
    let mesh = positions_mesh(vec![[0.0; 3]; 65536], None, vec![[0, 1, 2]], 0);
    let mut model = grid_model(mesh, 0);
    assert_eq!(
        encode(&mut model, None),
        Err(FmdlError::TooManyVertices(65536))
    );
}
