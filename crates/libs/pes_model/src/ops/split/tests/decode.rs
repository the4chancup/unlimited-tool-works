use super::*;

// 8
#[test]
fn decode_errors() {
    // A component with a face index past its vertices.
    let mut model = grid_model(grid(4, 4, 0), 0);
    let mut second = model.meshes[0].clone();
    model.meshes[0]
        .extension_headers
        .push("Split-Mesh: 1".to_owned());
    second.extension_headers.push("Split-Mesh: 1".to_owned());
    second.faces[0][0] = u16::MAX;
    model.meshes.push(second);
    let before = model.clone();
    assert!(matches!(
        decode(&mut model),
        Err(ModelError::BadReference { what: "vertex", .. })
    ));
    // A failed decode leaves the model as it was.
    assert_eq!(model, before);

    // A split component carrying LOD levels is not one mesh with the
    // others: the group stays split, components and markers as they are.
    let mut model = grid_model(grid(4, 4, 0), 0);
    let mut second = model.meshes[0].clone();
    model.meshes[0]
        .extension_headers
        .push("Split-Mesh: 1".to_owned());
    second.lower_lods = vec![vec![[0, 1, 2]]];
    second.extension_headers.push("Split-Mesh: 1".to_owned());
    model.meshes.push(second);
    let before = model.clone();
    assert_eq!(decode(&mut model), Ok(()));
    assert_eq!(model, before);

    // A later group that passes `Model::validate` but fails inside
    // `combine` still leaves the whole model unchanged.
    let mut model = grid_model(grid(2, 2, 0), 2);
    let mut first = model.meshes[0].clone();
    let mut second = model.meshes[0].clone();
    first.extension_headers.push("Split-Mesh: 1".to_owned());
    second.extension_headers.push("Split-Mesh: 1".to_owned());
    let mut bad = grid(2, 2, 2);
    bad.extension_headers.push("Split-Mesh: 2".to_owned());
    bad.vertices.bone_indices.as_mut().unwrap()[0][0] = 5;
    model.meshes = vec![first, second, bad];
    let before = model.clone();
    assert_eq!(
        decode(&mut model),
        Err(ModelError::BadReference {
            what: "bone",
            offset: 5
        })
    );
    assert_eq!(model, before);
}

#[test]
fn a_group_whose_components_are_not_one_mesh_stays_split() {
    // Material, bone weight width and vertex layout: a group whose
    // components disagree was never one mesh, so it stays split while
    // the other groups combine.
    let mutates: [fn(&mut Mesh); 3] = [
        |component| component.material = 1,
        |component| component.vertices.bone_weight_width = 3,
        |component| {
            component
                .vertices
                .uvs
                .push(vec![[0.0; 2]; component.vertices.uvs[0].len()])
        },
    ];
    for mutate in mutates {
        let mut model = grid_model(grid(4, 4, 2), 2);
        model.materials.push("Other".to_owned());
        let mut second = model.meshes[0].clone();
        model.meshes[0]
            .extension_headers
            .push("Split-Mesh: 1".to_owned());
        mutate(&mut second);
        second.extension_headers.push("Split-Mesh: 1".to_owned());
        model.meshes.push(second);
        // A second group whose components do combine.
        for _ in 0..2 {
            let mut component = model.meshes[0].clone();
            component.extension_headers = vec!["Split-Mesh: 2".to_owned()];
            model.meshes.push(component);
        }
        let components = model.meshes[..2].to_vec();
        decode(&mut model).expect("incompatible groups stay split");
        assert_eq!(model.meshes.len(), 3);
        assert_eq!(model.meshes[..2], components[..]);
        assert!(model.meshes[2].extension_headers.is_empty());
    }
}

#[test]
fn decode_combines_two_groups_in_place() {
    let mut a = grid(2, 2, 0);
    a.extension_headers.push("Split-Mesh: 1".to_owned());
    a.vertices.positions[0] = [10.0, 0.0, 0.0];
    let mut b = a.clone();
    b.vertices.positions[0] = [20.0, 0.0, 0.0];
    let mut c = grid(2, 2, 0);
    c.extension_headers.push("Split-Mesh: 2".to_owned());
    c.vertices.positions[0] = [30.0, 0.0, 0.0];
    let mut d = c.clone();
    d.vertices.positions[0] = [40.0, 0.0, 0.0];
    let plain = grid(2, 2, 0);
    let mut model = grid_model(plain.clone(), 0);
    model.meshes = vec![a, b, plain.clone(), c, d];
    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 3);
    // Each group sits where its first component sat.
    assert!(
        model.meshes[0]
            .vertices
            .positions
            .contains(&[10.0, 0.0, 0.0])
    );
    assert!(
        model.meshes[0]
            .vertices
            .positions
            .contains(&[20.0, 0.0, 0.0])
    );
    assert_eq!(model.meshes[1], plain);
    assert!(
        model.meshes[2]
            .vertices
            .positions
            .contains(&[30.0, 0.0, 0.0])
    );
    assert!(
        model.meshes[2]
            .vertices
            .positions
            .contains(&[40.0, 0.0, 0.0])
    );
}
