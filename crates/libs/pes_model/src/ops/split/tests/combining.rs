use super::*;

// 12
#[test]
fn combine_limits_the_bone_group_to_u8() {
    // Two components of one split group weighted to disjoint halves of
    // 257 model bones: their combined group cannot fit a u8 slot.
    let component = |group: Vec<usize>| {
        let count = group.len();
        Mesh {
            name: None,
            extension_headers: vec!["Split-Mesh: 1".to_owned()],
            tags: Vec::new(),
            vertices: MeshVertices {
                positions: (0..count).map(|i| [i as f32, 0.0, 0.0]).collect(),
                normals: None,
                tangents: None,
                bitangents: None,
                colors: None,
                uvs: vec![vec![[0.0, 0.0]; count]],
                bone_indices: Some((0..count).map(|i| [i as u8, 0, 0, 0]).collect()),
                bone_weights: Some(vec![[1.0, 0.0, 0.0, 0.0]; count]),
                bone_weight_width: 4,
            },
            faces: vec![[0, 1, 2]],
            lower_lods: Vec::new(),
            bone_group: group,
            material: 0,
            bounds: BoundingBox::of(&[]),
            order: 0,
            editor_data: Vec::new(),
        }
    };
    let mut model = Model {
        flags: 0,
        bones: (0..257)
            .map(|index| bone(&format!("bone{index}")))
            .collect(),
        materials: vec!["Material".to_owned()],
        meshes: vec![
            component((0..129).collect()),
            component((129..257).collect()),
        ],
        extension_headers: Vec::new(),
        bounds: BoundingBox::of(&[]),
        lod: LodRecord::for_levels(0),
    };
    // Not one mesh: the group stays split.
    let before = model.clone();
    assert_eq!(decode(&mut model), Ok(()));
    assert_eq!(model, before);
}

// A foreign split group can hold coincident vertices that differ in one
// merge-key field — nontopological bytes, bone, or weight — and each
// difference must keep them apart in the combined mesh.
#[test]
fn merge_key_keeps_coincident_vertices_apart() {
    // Two `Split-Mesh: 1` components whose single vertices are identical
    // except where `mutate` changes the second.
    let welded_pair = |mutate: fn(&mut Mesh)| {
        let component = Mesh {
            name: None,
            extension_headers: vec!["Split-Mesh: 1".to_owned()],
            tags: Vec::new(),
            vertices: MeshVertices {
                positions: vec![[0.0; 3]],
                normals: Some(vec![[0.0, 0.0, 1.0]]),
                tangents: None,
                bitangents: None,
                colors: None,
                uvs: vec![vec![[0.0, 0.0]]],
                bone_indices: Some(vec![[0, 0, 0, 0]]),
                bone_weights: Some(vec![[1.0, 0.0, 0.0, 0.0]]),
                bone_weight_width: 4,
            },
            faces: Vec::new(),
            lower_lods: Vec::new(),
            bone_group: vec![0],
            material: 0,
            bounds: BoundingBox::of(&[]),
            order: 0,
            editor_data: Vec::new(),
        };
        let mut other = component.clone();
        mutate(&mut other);
        let mut model = grid_model(component, 2);
        model.meshes.push(other);
        model
    };
    let mutates: [fn(&mut Mesh); 3] = [
        // nontopological bytes (a uv)
        |mesh| mesh.vertices.uvs[0][0] = [1.0, 0.0],
        // the positive-weight bone
        |mesh| mesh.bone_group = vec![1],
        // the weight
        |mesh| mesh.vertices.bone_weights = Some(vec![[0.5, 0.0, 0.0, 0.0]]),
    ];
    for mutate in mutates {
        let mut model = welded_pair(mutate);
        decode(&mut model).unwrap();
        assert_eq!(model.meshes.len(), 1);
        assert_eq!(model.meshes[0].vertices.positions.len(), 2);
    }
}

// A combined mesh keeps the emission order when every referenced index
// fits u16: a loose loop stays right after its owner.
#[test]
fn combine_keeps_loose_loops_next_to_their_owners() {
    // [A0, A1, B, C] where A1 is an unreferenced loop of A0 (same
    // position, later uv); the face references A0, B, C.
    let component = Mesh {
        name: None,
        extension_headers: Vec::new(),
        tags: Vec::new(),
        vertices: MeshVertices {
            positions: vec![[0.0; 3], [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: Some(vec![[0.0, 0.0, 1.0]; 4]),
            tangents: None,
            bitangents: None,
            colors: None,
            uvs: vec![vec![[0.0, 0.0], [1.0, 0.0], [0.0, 0.0], [0.0, 0.0]]],
            bone_indices: None,
            bone_weights: None,
            bone_weight_width: 4,
        },
        faces: vec![[0, 2, 3]],
        lower_lods: Vec::new(),
        bone_group: Vec::new(),
        material: 0,
        bounds: BoundingBox::of(&[]),
        order: 0,
        editor_data: Vec::new(),
    };
    let combined = combine::combine(&[component], &[0]).unwrap();
    // Emission order stands: A1 is still right after A0.
    assert_eq!(
        combined.vertices.positions,
        vec![[0.0; 3], [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
    );
    // And the vertex decode still reads it as A0's loop.
    assert_eq!(
        crate::ops::vertex_enc::decode(&combined).unwrap(),
        vec![0, 0, 2, 3]
    );
}

// At exactly index 65535 every face index still fits u16, so the
// emission order stands; the reorder is only for `> u16::MAX`.
#[test]
fn combine_keeps_emission_order_at_index_65535() {
    let count = usize::from(u16::MAX) + 1;
    let component = Mesh {
        name: None,
        extension_headers: Vec::new(),
        tags: Vec::new(),
        vertices: MeshVertices {
            positions: (0..count).map(|index| [index as f32, 0.0, 0.0]).collect(),
            normals: Some(vec![[0.0, 0.0, 1.0]; count]),
            tangents: None,
            bitangents: None,
            colors: None,
            uvs: vec![vec![[0.0, 0.0]; count]],
            bone_indices: None,
            bone_weights: None,
            bone_weight_width: 4,
        },
        // Vertices 1 and 3..=65534 are loose; 65535 is the largest
        // referenced index and still fits u16.
        faces: vec![[0, 2, 65535]],
        lower_lods: Vec::new(),
        bone_group: Vec::new(),
        material: 0,
        bounds: BoundingBox::of(&[]),
        order: 0,
        editor_data: Vec::new(),
    };
    let combined = combine::combine(std::slice::from_ref(&component), &[0]).unwrap();
    assert_eq!(combined.vertices.positions, component.vertices.positions);
    assert_eq!(combined.faces, vec![[0, 2, 65535]]);
}

// A group whose combined mesh cannot be indexed in u16 stays split:
// its components and their `Split-Mesh` markers are kept as they are
// while another group still combines.
#[test]
fn a_group_over_65536_stays_split() {
    let component = |offset: usize, count: usize, faces: usize, key: &str| Mesh {
        name: None,
        extension_headers: vec![format!("{SPLIT_MESH_HEADER}: {key}")],
        tags: Vec::new(),
        vertices: MeshVertices {
            positions: (0..count)
                .map(|index| [(offset + index) as f32, 0.0, 0.0])
                .collect(),
            normals: Some(vec![[0.0, 0.0, 1.0]; count]),
            tangents: None,
            bitangents: None,
            colors: None,
            uvs: vec![vec![[0.0, 0.0]; count]],
            bone_indices: None,
            bone_weights: None,
            bone_weight_width: 4,
        },
        faces: (0..faces)
            .map(|face| {
                [
                    (3 * face) as u16,
                    (3 * face + 1) as u16,
                    (3 * face + 2) as u16,
                ]
            })
            .collect(),
        lower_lods: Vec::new(),
        bone_group: Vec::new(),
        material: 0,
        bounds: BoundingBox::of(&[]),
        order: 0,
        editor_data: Vec::new(),
    };
    // Group 1's two components reference 69999 distinct vertices
    // together; group 2's two components fit.
    let big_a = component(0, 40000, 13333, "1");
    let big_b = component(40000, 30000, 10000, "1");
    let small_a = component(70000, 4, 1, "2");
    let small_b = component(70004, 4, 1, "2");
    let mut model = grid_model(big_a.clone(), 0);
    model.meshes = vec![big_a.clone(), big_b.clone(), small_a, small_b];
    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 3);
    assert_eq!(model.meshes[0], big_a);
    assert_eq!(model.meshes[1], big_b);
    // The small group combined into one unmarked mesh of 8 vertices and
    // both faces.
    let combined = &model.meshes[2];
    assert!(combined.extension_headers.is_empty());
    assert_eq!(combined.vertices.positions.len(), 8);
    assert_eq!(combined.faces, vec![[0, 1, 2], [4, 5, 6]]);
}
