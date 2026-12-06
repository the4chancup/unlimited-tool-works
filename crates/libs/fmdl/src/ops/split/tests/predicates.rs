use super::*;

// S1
#[test]
fn needs_splitting_limits() {
    for bytes in FIXTURES {
        let model = fixture_model(bytes);
        for mesh in &model.meshes {
            assert!(!needs_splitting(mesh));
        }
    }
    assert!(needs_splitting(&grid(60, 20, 40)));
    assert!(needs_splitting(&grid(300, 300, 0)));
    assert!(needs_splitting(&grid(150, 150, 0)));
}

// S8
#[test]
fn effective_parents_chain() {
    let model = Model {
        bones: vec![
            bone("dsk_hip", None),
            bone("sk_belly", Some(0)),
            bone("sk_chest", Some(1)),
        ],
        materials: Vec::new(),
        meshes: Vec::new(),
        mesh_groups: Vec::new(),
        extensions: Extensions::default(),
        bone_matrices: None,
    };
    let parents = effective_parents(&model, &[None, Some(0), Some(1)]);
    assert_eq!(parents[2], None); // sk_chest is the root
    assert_eq!(parents[1], Some(2)); // sk_belly's parent is the chest
    assert_eq!(parents[0], Some(1)); // dsk_hip's parent is the belly

    let highneck = fixture_model(HIGHNECK);
    let raw: Vec<Option<usize>> = highneck.bones.iter().map(|bone| bone.parent).collect();
    let parents = effective_parents(&highneck, &raw);
    assert_eq!(parents, raw);
}

// S14
#[test]
fn needs_splitting_boundaries() {
    let mut mesh = grid(4, 4, 0);
    mesh.bone_group = vec![0; BONE_LIMIT_HARD];
    assert!(!needs_splitting(&mesh));
    mesh.bone_group = vec![0; BONE_LIMIT_HARD + 1];
    assert!(needs_splitting(&mesh));

    let mut mesh = grid(4, 4, 0);
    mesh.vertices.positions = vec![[0.0; 3]; VERTEX_LIMIT_HARD];
    assert!(!needs_splitting(&mesh));
    mesh.vertices.positions.push([0.0; 3]);
    assert!(needs_splitting(&mesh));

    let mut mesh = grid(4, 4, 0);
    mesh.faces = vec![[0, 1, 2]; FACE_LIMIT_HARD];
    assert!(!needs_splitting(&mesh));
    mesh.faces.push([0, 1, 2]);
    assert!(needs_splitting(&mesh));
}
