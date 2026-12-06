use super::*;

// 1
#[test]
fn needs_splitting_limits() {
    let mut mesh = grid(8, 8, 0);
    assert!(!needs_splitting(&mesh));
    mesh.bone_group = (0..BONE_LIMIT_HARD).collect();
    assert!(!needs_splitting(&mesh));
    mesh.bone_group = (0..BONE_LIMIT_HARD + 1).collect();
    assert!(needs_splitting(&mesh));
    mesh.bone_group = Vec::new();

    mesh.vertices.positions = vec![[0.0; 3]; VERTEX_LIMIT_HARD];
    assert!(!needs_splitting(&mesh));
    mesh.vertices.positions.push([0.0; 3]);
    assert!(needs_splitting(&mesh));
    mesh.vertices.positions = vec![[0.0; 3]; 4];

    mesh.faces = vec![[0, 1, 2]; FACE_LIMIT_HARD];
    assert!(!needs_splitting(&mesh));
    mesh.faces.push([0, 1, 2]);
    assert!(needs_splitting(&mesh));
}

// 2
#[test]
fn effective_parents_chain() {
    let model = Model {
        flags: 0,
        bones: vec![bone("dsk_hip"), bone("sk_belly"), bone("sk_chest")],
        materials: Vec::new(),
        meshes: Vec::new(),
        extension_headers: Vec::new(),
        bounds: BoundingBox::of(&[]),
        lod: LodRecord::for_levels(0),
    };
    let parents = effective_parents(&model, &[None, Some(0), Some(1)]);
    assert_eq!(parents[2], None); // sk_chest is the root
    assert_eq!(parents[1], Some(2)); // sk_belly's parent is the chest
    assert_eq!(parents[0], Some(1)); // dsk_hip's parent is the belly

    // A parent cycle is cut.
    let cycle = effective_parents(&model, &[Some(1), Some(0), None]);
    assert_eq!(cycle[1], None);

    // All roots stays all roots.
    assert_eq!(
        effective_parents(&model, &[None, None, None]),
        [None, None, None]
    );
}

// The group key recognizes only `Split-Mesh` headers.
#[test]
fn split_group_key_matches_only_split_headers() {
    assert_eq!(split_group_key("Split-Mesh: 1"), Some("1".to_owned()));
    assert_eq!(split_group_key(" split-mesh :  7 "), Some("7".to_owned()));
    assert!(split_group_key(crate::ops::vertex_enc::VERTEX_LOOP_PRESERVATION).is_none());
    assert!(split_group_key("Material: 1").is_none());
    assert!(split_group_key("no colon").is_none());
}

#[test]
fn bone_mapping_excludes_zero_weights() {
    let mut mesh = grid(1, 1, 8);
    mesh.vertices.bone_indices = Some(vec![[0, 5, 0, 0]]);
    mesh.vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]]);
    assert_eq!(bone_mapping(&mesh, 0).unwrap(), vec![(0, 1.0)]);
}

// A lane past the bone group with no weight writes 0 (Konami files
// carry those); a positive weight past the group is an error.
#[test]
fn push_vertex_guards_past_group_slots() {
    let mut mesh = grid(1, 1, 1);
    mesh.vertices.bone_indices = Some(vec![[5, 0, 0, 0]]);
    mesh.vertices.bone_weights = Some(vec![[0.0, 0.0, 0.0, 0.0]]);
    let index_of: std::collections::HashMap<usize, u8> = [(0usize, 0u8)].into_iter().collect();
    let mut vertices = empty_like(&mesh.vertices, 0);
    push_vertex(&mut vertices, &mesh, 0, &index_of).unwrap();
    assert_eq!(vertices.bone_indices.as_ref().unwrap()[0], [0, 0, 0, 0]);

    mesh.vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]]);
    let mut vertices = empty_like(&mesh.vertices, 0);
    assert_eq!(
        push_vertex(&mut vertices, &mesh, 0, &index_of),
        Err(ModelError::BadReference {
            what: "bone",
            offset: 5
        })
    );
}
