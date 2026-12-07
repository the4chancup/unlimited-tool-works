use super::*;

// A container whose combined mesh cannot be indexed in u16 stays split:
// the group, its flag and its components are kept as they are while
// another container still combines.
#[test]
fn a_group_over_65536_stays_split() {
    let component = |offset: usize, count: usize, faces: usize| Mesh {
        vertices: MeshVertices {
            positions: (0..count)
                .map(|index| [(offset + index) as f32, 0.0, 0.0])
                .collect(),
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; count]),
            tangents: None,
            colors: None,
            uvs: vec![vec![[0.0, 0.0]; count]],
            uv_high_precision: vec![true],
            bone_weights: None,
            bone_indices: None,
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
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    // Container 1's two components reference 69999 distinct vertices
    // together; container 2's two fit.
    let big_a = component(0, 40000, 13333);
    let big_b = component(40000, 30000, 10000);
    let small_a = component(70000, 4, 1);
    let small_b = component(70004, 4, 1);
    let container = |name: &str, meshes: Vec<usize>| MeshGroup {
        name: name.to_owned(),
        parent: Some(0),
        meshes,
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    let mut model = Model {
        bones: Vec::new(),
        materials: vec![material()],
        meshes: vec![big_a.clone(), big_b.clone(), small_a, small_b],
        mesh_groups: vec![
            MeshGroup {
                name: "root".to_owned(),
                parent: None,
                meshes: Vec::new(),
                bounding_box: None,
                visible: true,
                split_mesh_group: false,
            },
            container("split-mesh", vec![0, 1]),
            container("split-mesh.001", vec![2, 3]),
        ],
        extensions: Extensions::default(),
        bone_matrices: None,
    };
    model.extensions.mesh_splitting = true;
    decode(&mut model).unwrap();
    // The oversized container kept its flag and its components; the
    // fitting one collapsed into the root group.
    assert_eq!(model.meshes.len(), 3);
    assert_eq!(model.meshes[0], big_a);
    assert_eq!(model.meshes[1], big_b);
    assert_eq!(model.mesh_groups.len(), 2);
    assert_eq!(model.mesh_groups[0].meshes, vec![2]);
    assert!(model.mesh_groups[1].split_mesh_group);
    assert_eq!(model.mesh_groups[1].meshes, vec![0, 1]);
    assert!(model.extensions.mesh_splitting);
}

// S9
#[test]
fn decode_errors() {
    let mut model = grid_model(grid(4, 4, 0), 0);
    model.mesh_groups.push(MeshGroup {
        name: "split-mesh".to_owned(),
        parent: None,
        meshes: vec![0],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    });
    model.mesh_groups[0].meshes.clear();
    assert!(matches!(
        decode(&mut model),
        Err(FmdlError::BadMeshGroupAssignment(_))
    ));

    let mut model = grid_model(grid(4, 4, 0), 0);
    model.mesh_groups.push(MeshGroup {
        name: "split-mesh".to_owned(),
        parent: Some(0),
        meshes: vec![0],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    });
    model.mesh_groups[0].meshes.clear();
    model.mesh_groups.push(MeshGroup {
        name: "child".to_owned(),
        parent: Some(1),
        meshes: Vec::new(),
        bounding_box: None,
        visible: true,
        split_mesh_group: false,
    });
    assert!(matches!(
        decode(&mut model),
        Err(FmdlError::BadMeshGroupAssignment(_))
    ));
}

// S11
#[test]
fn decode_face_index_out_of_range_errors() {
    let mut mesh = grid(4, 4, 0); // 16 vertices
    mesh.faces = vec![[0, 0, 16]];
    let mut model = grid_model(mesh, 0);
    model.mesh_groups[0].meshes.clear();
    model.mesh_groups.push(MeshGroup {
        name: "split-mesh".to_owned(),
        parent: Some(0),
        meshes: vec![0],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    });
    assert!(matches!(
        decode(&mut model),
        Err(FmdlError::BadReference {
            what: "face vertex",
            index: 16
        })
    ));
}

// S12
#[test]
fn decode_mesh_index_out_of_range_errors() {
    // A split group naming a mesh that does not exist.
    let mut model = grid_model(grid(4, 4, 0), 0);
    model.mesh_groups.push(MeshGroup {
        name: "split-mesh".to_owned(),
        parent: Some(0),
        meshes: vec![9],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    });
    assert!(matches!(
        decode(&mut model),
        Err(FmdlError::BadReference {
            what: "mesh",
            index: 9
        })
    ));
    // A normal group naming a mesh that does not exist.
    let mut model = grid_model(grid(4, 4, 0), 0);
    model.mesh_groups[0].meshes = vec![9];
    assert!(matches!(
        decode(&mut model),
        Err(FmdlError::BadReference {
            what: "mesh",
            index: 9
        })
    ));
}

// S20
#[test]
fn decode_group_parent_out_of_range_errors() {
    let mut model = grid_model(grid(4, 4, 0), 0);
    model.mesh_groups.push(MeshGroup {
        name: "orphan".to_owned(),
        parent: Some(9),
        meshes: Vec::new(),
        bounding_box: None,
        visible: true,
        split_mesh_group: false,
    });
    assert!(matches!(
        decode(&mut model),
        Err(FmdlError::BadReference {
            what: "mesh group",
            index: 9
        })
    ));
}

// A combine failure leaves the model untouched: the second split group's
// second component weights a slot past its bone group, so combine errors —
// with the mesh list still populated.
#[test]
fn a_failed_combine_leaves_the_model_intact() {
    let mut model = grid_model(grid(2, 2, 0), 0);
    // Group 0 stays a plain parent; add two split groups under it.
    let parent = MeshGroup {
        name: "parent".to_owned(),
        parent: None,
        meshes: Vec::new(),
        bounding_box: None,
        visible: true,
        split_mesh_group: false,
    };
    let split_group = |meshes: Vec<usize>| MeshGroup {
        name: "split".to_owned(),
        parent: Some(0),
        meshes,
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    let component = |colors: Option<Vec<[u8; 4]>>| Mesh {
        vertices: MeshVertices {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
            colors,
            uvs: vec![vec![[0.0; 2]; 3]],
            uv_high_precision: vec![true],
            ..MeshVertices::default()
        },
        faces: vec![[0, 1, 2]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    model.mesh_groups[0] = parent;
    // Group 1's components are identical, so its combine succeeds.
    model.meshes = vec![
        component(Some(vec![[1, 2, 3, 4]; 3])),
        component(Some(vec![[1, 2, 3, 4]; 3])),
        component(None),
        component(None),
    ];
    model.mesh_groups.push(split_group(vec![0, 1]));
    // The second group's second component weights a slot past its bone
    // group: a real combine error, not a kept group.
    for mesh in &mut model.meshes[2..] {
        mesh.vertices.bone_weights = Some(vec![[255, 0, 0, 0]; 3]);
        mesh.vertices.bone_indices = Some(vec![[0, 0, 0, 0]; 3]);
        mesh.bone_group = vec![0];
    }
    model.meshes[3].vertices.bone_indices = Some(vec![[9, 0, 0, 0]; 3]);
    model.mesh_groups.push(split_group(vec![2, 3]));

    let before = model.clone();
    assert!(decode(&mut model).is_err());
    assert_eq!(model, before);
}

// A group whose components are not one mesh stays split: their vertex
// layouts disagree, so the components and flag pass through while the
// other groups combine.
#[test]
fn a_group_whose_components_are_not_one_mesh_stays_split() {
    let mut model = grid_model(grid(2, 2, 0), 0);
    let split_group = |meshes: Vec<usize>| MeshGroup {
        name: "split".to_owned(),
        parent: Some(0),
        meshes,
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    let component = |normals: Option<Vec<[f32; 4]>>| Mesh {
        vertices: MeshVertices {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals,
            uvs: vec![vec![[0.0; 2]; 3]],
            uv_high_precision: vec![true],
            ..MeshVertices::default()
        },
        faces: vec![[0, 1, 2]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let normals = Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]);
    model.meshes = vec![
        component(normals.clone()),
        component(None),
        component(normals.clone()),
        component(normals),
    ];
    model.mesh_groups[0].meshes = Vec::new();
    // Group 1's components disagree on layout; group 2's combine.
    model.mesh_groups.push(split_group(vec![0, 1]));
    model.mesh_groups.push(split_group(vec![2, 3]));
    let components = model.meshes[..2].to_vec();

    decode(&mut model).expect("an incompatible group stays split");

    assert_eq!(model.meshes.len(), 3);
    assert_eq!(model.meshes[..2], components[..]);
    // The kept container stays flagged and lists its components; the
    // combined group's container is gone and its mesh joined the parent.
    assert_eq!(model.mesh_groups.len(), 2);
    assert!(model.mesh_groups[1].split_mesh_group);
    assert_eq!(model.mesh_groups[1].meshes, vec![0, 1]);
    assert_eq!(model.mesh_groups[0].meshes, vec![2]);
    assert!(model.extensions.mesh_splitting);
}

// Every field a combined mesh takes from its first component —
// material, the flag words, the anti-blur pair, the custom box — marks
// the group as never-one-mesh when components disagree on it.
#[test]
fn a_group_whose_components_disagree_on_fields_stays_split() {
    let mutates: [fn(&mut Mesh); 6] = [
        |component| component.material = 1,
        |component| component.alpha_flags = 2,
        |component| component.shadow_flags = 1,
        |component| component.has_antiblur_meshes = true,
        |component| component.is_antiblur_mesh = true,
        |component| {
            component.custom_bounding_box = Some(BoundingBox {
                max: [1.0; 4],
                min: [0.0; 4],
            })
        },
    ];
    for mutate in mutates {
        let mut model = grid_model(grid(2, 2, 0), 0);
        let split_group = |meshes: Vec<usize>| MeshGroup {
            name: "split".to_owned(),
            parent: Some(0),
            meshes,
            bounding_box: None,
            visible: true,
            split_mesh_group: true,
        };
        let component = || Mesh {
            vertices: MeshVertices {
                positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
                uvs: vec![vec![[0.0; 2]; 3]],
                uv_high_precision: vec![true],
                ..MeshVertices::default()
            },
            faces: vec![[0, 1, 2]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        };
        let mut second = component();
        mutate(&mut second);
        model.materials.push(material());
        model.meshes = vec![component(), second, component(), component()];
        model.mesh_groups[0].meshes = Vec::new();
        model.mesh_groups.push(split_group(vec![0, 1]));
        model.mesh_groups.push(split_group(vec![2, 3]));
        let components = model.meshes[..2].to_vec();

        decode(&mut model).expect("an incompatible group stays split");

        assert_eq!(model.meshes.len(), 3);
        assert_eq!(model.meshes[..2], components[..]);
        assert_eq!(model.mesh_groups[1].meshes, vec![0, 1]);
    }
}

// A combined split-mesh group sitting before a surviving parent group
// shifts the survivors' indices: the child's parent must be remapped to
// the parent's new index, not left at its old one.
#[test]
fn decode_remaps_a_childs_parent_past_a_combined_group() {
    let component = || Mesh {
        vertices: MeshVertices {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
            uvs: vec![vec![[0.0; 2]; 3]],
            uv_high_precision: vec![true],
            ..MeshVertices::default()
        },
        faces: vec![[0, 1, 2]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let plain = || Mesh {
        vertices: MeshVertices::default(),
        faces: Vec::new(),
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let group = |name: &str, parent: Option<usize>, meshes: Vec<usize>, split: bool| MeshGroup {
        name: name.to_owned(),
        parent,
        meshes,
        bounding_box: None,
        visible: true,
        split_mesh_group: split,
    };
    let mut model = Model {
        bones: Vec::new(),
        materials: vec![material()],
        meshes: vec![component(), plain()],
        mesh_groups: vec![
            group("split-mesh", Some(1), vec![0], true),
            group("parent", None, vec![1], false),
            group("child", Some(1), Vec::new(), false),
        ],
        extensions: Extensions {
            mesh_splitting: true,
            ..Extensions::default()
        },
        bone_matrices: None,
    };

    decode(&mut model).unwrap();

    assert_eq!(model.mesh_groups.len(), 2);
    assert_eq!(model.mesh_groups[0].name, "parent");
    // The combined mesh joins the parent's list after its own mesh.
    assert_eq!(model.mesh_groups[0].meshes, vec![1, 0]);
    assert_eq!(model.mesh_groups[1].name, "child");
    assert_eq!(model.mesh_groups[1].parent, Some(0));
    assert!(!model.extensions.mesh_splitting);
}
