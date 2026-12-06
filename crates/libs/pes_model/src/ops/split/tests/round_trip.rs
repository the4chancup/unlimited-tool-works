use super::*;

#[test]
fn round_trip_bones() {
    let source = grid(70, 20, 70);
    let model = grid_model(source.clone(), 70);
    check_round_trip(model, source, &vec![None; 70]);
}

#[test]
fn round_trip_vertices() {
    let source = grid(300, 300, 0);
    let model = grid_model(source.clone(), 0);
    check_round_trip(model, source, &[]);
}

// A face written twice in the source must come back twice — the multiset
// comparison in `check_round_trip` would not see a collapsed copy.
#[test]
fn a_repeated_triangle_survives_the_round_trip() {
    let mut source = grid(70, 20, 70);
    source.faces.push(source.faces[0]);
    let model = grid_model(source.clone(), 70);
    check_round_trip(model, source, &vec![None; 70]);
}

// 7: two byte-identical vertices, each referenced by faces that must
// land in different components (disjoint bone sets over the limit).
#[test]
fn duplicate_vertices() {
    let bones = 70;
    let mut mesh = grid(1, 1, bones);
    mesh.vertices.positions.clear();
    mesh.vertices.normals.as_mut().unwrap().clear();
    mesh.vertices.uvs[0].clear();
    mesh.vertices.bone_weights.as_mut().unwrap().clear();
    mesh.vertices.bone_indices.as_mut().unwrap().clear();
    mesh.faces.clear();
    let add = |mesh: &mut Mesh, position: [f32; 3], bone: u8| {
        mesh.vertices.positions.push(position);
        mesh.vertices
            .normals
            .as_mut()
            .unwrap()
            .push([0.0, 0.0, 1.0]);
        mesh.vertices.uvs[0].push([position[0] / 200.0, position[1]]);
        mesh.vertices
            .bone_weights
            .as_mut()
            .unwrap()
            .push([1.0, 0.0, 0.0, 0.0]);
        mesh.vertices
            .bone_indices
            .as_mut()
            .unwrap()
            .push([bone, 0, 0, 0]);
    };
    // Vertices 0 and 1: identical in every stored byte.
    add(&mut mesh, [0.0, 0.0, 0.0], 0);
    add(&mut mesh, [0.0, 0.0, 0.0], 0);
    // Cluster A: 45 vertices on bones 0..45, faces through vertex 0.
    for i in 0..45 {
        add(&mut mesh, [10.0 + i as f32, 0.0, 0.0], i);
    }
    for i in 0..44usize {
        mesh.faces.push([0, (2 + i) as u16, (2 + i + 1) as u16]);
    }
    // Cluster B: 25 vertices on bones 45..70, faces through vertex 1.
    for i in 0..25 {
        add(&mut mesh, [100.0 + i as f32, 1.0, 0.0], 45 + i);
    }
    for i in 0..24usize {
        mesh.faces.push([1, (47 + i) as u16, (47 + i + 1) as u16]);
    }
    let source_faces = face_tuples(&mesh);
    let source_count = mesh.vertices.positions.len();
    let mut model = grid_model(mesh, bones);
    let parents: Vec<Option<usize>> = vec![None; bones];
    assert!(encode(&mut model, &parents).unwrap());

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

// 10
#[test]
fn file_round_trip() {
    let mut model = grid_model(grid(70, 20, 70), 70);
    let parents: Vec<Option<usize>> = vec![None; 70];
    assert!(encode(&mut model, &parents).unwrap());
    let count = model.meshes.len();
    let written = model.to_file().unwrap().write().unwrap();
    let mut again = Model::from_file(&PreFoxModel::read(&written).unwrap()).unwrap();
    assert_eq!(again.meshes.len(), count);
    for mesh in &again.meshes {
        assert_eq!(split_headers(mesh), ["Split-Mesh: 1".to_owned()]);
    }
    decode(&mut again).unwrap();
    assert_eq!(again.meshes.len(), 1);
}
