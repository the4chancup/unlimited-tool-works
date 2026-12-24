use super::*;

#[test]
fn untouched_mesh() {
    let mut model = grid_model(grid(8, 8, 2), 2);
    let before = model.clone();
    assert!(!encode(&mut model, &[None, None]).unwrap());
    assert_eq!(model, before);
}

#[test]
fn split_bones() {
    let source = grid(70, 20, 70);
    let source_faces = face_tuples(&source);
    let mut model = grid_model(source, 70);
    let parents: Vec<Option<usize>> = vec![None; 70];
    assert!(encode(&mut model, &parents).unwrap());

    components_under_limits(&model);
    assert!(model.meshes.len() > 1);
    let mut union: Vec<[VertexTuple; 3]> = model.meshes.iter().flat_map(face_tuples).collect();
    union.sort();
    assert_eq!(union, source_faces);

    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 1);
    let combined = &model.meshes[0];
    assert_eq!(combined.vertices.positions.len(), 70 * 20);
    assert_eq!(face_tuples(combined), source_faces);
}

#[test]
fn split_vertices() {
    let source = grid(300, 300, 0);
    let source_faces = face_tuples(&source);
    let mut model = grid_model(source, 0);
    assert!(encode(&mut model, &[]).unwrap());

    components_under_limits(&model);
    assert!(model.meshes.len() > 1);
    let mut union: Vec<[VertexTuple; 3]> = model.meshes.iter().flat_map(face_tuples).collect();
    union.sort();
    assert_eq!(union, source_faces);
}

#[test]
fn lods_refuse_to_split() {
    let mut mesh = grid(150, 150, 0);
    mesh.lower_lods = vec![vec![[0, 1, 2]]];
    let mut model = grid_model(mesh, 0);
    assert!(matches!(
        encode(&mut model, &[]),
        Err(ModelError::InvalidModel(message)) if message == "cannot split a mesh with LOD levels"
    ));
}

// Copies of one vertex always travel together, so a component that cannot
// hold those of a face's three corners, or of a loose vertex, is refused.
#[test]
fn a_mesh_whose_vertex_copies_fit_no_component_is_refused() {
    // Past the soft limit for the three corners together alone: the faces
    // are what makes this mesh split.
    let corners = (0..VERTEX_LIMIT_SOFT + 3).map(|at| [(at % 3) as f32, 0.0, 0.0]);
    for (positions, faces) in [
        (corners.collect(), vec![[0, 1, 2]; FACE_LIMIT_HARD + 1]),
        (vec![[0.0; 3]; VERTEX_LIMIT_HARD + 1], Vec::new()),
    ] {
        let mut mesh = grid(2, 2, 0);
        mesh.vertices.positions = positions;
        mesh.vertices.normals = None;
        mesh.vertices.uvs = Vec::new();
        mesh.faces = faces;
        let mut model = grid_model(mesh, 0);
        assert!(matches!(
            encode(&mut model, &[]),
            Err(ModelError::InvalidModel(message))
                if message == "too many vertex copies to split the mesh"
        ));
    }
}

#[test]
fn split_parents_must_index_bones() {
    // `sk_foot_l` is the first preferred base bone; with nothing under it
    // it hands over to its parent, so a parent past the end reaches that
    // read and must error, not panic. All-zero weights leave every bone's
    // items empty, so the walk reaches the bad parent.
    let mut mesh = grid(8, 8, 65);
    mesh.vertices.bone_weights.as_mut().unwrap().fill([0.0; 4]);
    let mut model = Model {
        flags: 0,
        bones: std::iter::once(bone("sk_foot_l"))
            .chain((1..66).map(|index| bone(&format!("bone{index}"))))
            .collect(),
        materials: vec!["Material".to_owned()],
        meshes: vec![mesh],
        extension_headers: Vec::new(),
        bounds: BoundingBox::of(&[]),
        lod: LodRecord::for_levels(0),
    };
    let mut parents: Vec<Option<usize>> = vec![None; 66];
    parents[0] = Some(66);
    assert_eq!(
        encode(&mut model, &parents),
        Err(ModelError::VertexMismatch(
            "split parents index out of range"
        ))
    );
}

// A face export's bone-marker mesh — no vertices or faces, a bone group
// advertising the whole skeleton — needs splitting by bone count but
// yields no components: it stays in place, unsplit, with no marker.
#[test]
fn a_mesh_with_no_split_items_stays_unsplit() {
    let mut marker = grid(1, 1, 0);
    marker.vertices.positions.clear();
    marker.vertices.normals.as_mut().unwrap().clear();
    marker.vertices.uvs[0].clear();
    marker.faces.clear();
    marker.bone_group = (0..65).collect();
    marker.vertices.bone_indices = Some(Vec::new());
    marker.vertices.bone_weights = Some(Vec::new());
    let mut model = grid_model(marker.clone(), 65);
    assert_eq!(encode(&mut model, &[None; 65]), Ok(false));
    assert_eq!(model.meshes, vec![marker]);
    decode(&mut model).unwrap();
}

// A normal-mapped part carries tangents, bitangents and colors: a split
// must keep one value per vertex in every component.
#[test]
fn split_keeps_every_optional_attribute_per_vertex() {
    let mut mesh = grid(65, 1, 65);
    let count = mesh.vertices.positions.len();
    mesh.vertices.tangents = Some(vec![[1.0, 0.0, 0.0]; count]);
    mesh.vertices.bitangents = Some(vec![[0.0, 1.0, 0.0]; count]);
    mesh.vertices.colors = Some(vec![[255, 0, 0, 255]; count]);
    let mut model = grid_model(mesh, 65);
    let parents = vec![None; 65];
    assert!(encode(&mut model, &parents).unwrap());

    for component in &model.meshes {
        let vertices = &component.vertices;
        let count = vertices.positions.len();
        assert_eq!(vertices.tangents.as_ref().unwrap().len(), count);
        assert_eq!(vertices.bitangents.as_ref().unwrap().len(), count);
        assert_eq!(vertices.colors.as_ref().unwrap().len(), count);
    }
}

// Coincident vertices differing only in a zero-weight bone-index lane
// share one equipresent set: the split key is the positive-weight bone
// mapping, not the raw index lanes.
#[test]
fn coincident_vertices_share_the_mapping_key() {
    const FILLERS: usize = 65_532;
    let mut vertices = MeshVertices {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: Some(vec![[0.0, 0.0, 1.0]; 3]),
        tangents: None,
        bitangents: None,
        colors: None,
        uvs: vec![vec![[0.0; 2]; 3]],
        bone_indices: Some(vec![[0, 0, 0, 0]; 3]),
        bone_weights: Some(vec![[1.0, 0.0, 0.0, 0.0]; 3]),
        bone_weight_width: 4,
    };
    // Vertex 3: a loose copy of vertex 0 whose only difference is a
    // zero-weight lane (index 7, weight 0).
    vertices.positions.push([0.0; 3]);
    vertices.normals.as_mut().unwrap().push([0.0, 0.0, 1.0]);
    vertices.uvs[0].push([0.0, 0.0]);
    vertices.bone_indices.as_mut().unwrap().push([0, 7, 0, 0]);
    vertices
        .bone_weights
        .as_mut()
        .unwrap()
        .push([1.0, 0.0, 0.0, 0.0]);
    // Loose vertices at strictly higher projections fill the first
    // component, so the copy is what spills over.
    for filler in 0..FILLERS {
        vertices.positions.push([filler as f32 + 2.0, 0.0, 0.0]);
        vertices.normals.as_mut().unwrap().push([0.0, 0.0, 1.0]);
        vertices.uvs[0].push([0.0, 0.0]);
        vertices.bone_indices.as_mut().unwrap().push([0, 0, 0, 0]);
        vertices
            .bone_weights
            .as_mut()
            .unwrap()
            .push([1.0, 0.0, 0.0, 0.0]);
    }
    let mut mesh = grid(1, 1, 40);
    mesh.vertices = vertices;
    mesh.faces = vec![[0, 1, 2]];
    mesh.bone_group = (0..40).collect();
    let faces_before = face_tuples(&mesh);
    let count_before = mesh.vertices.positions.len();
    let mut model = grid_model(mesh, 40);
    assert!(encode(&mut model, &[None; 40]).unwrap());

    // One component holds both copies of position [0, 0, 0].
    let holders: Vec<usize> = model
        .meshes
        .iter()
        .enumerate()
        .filter(|(_, mesh)| mesh.vertices.positions.contains(&[0.0; 3]))
        .map(|(index, _)| index)
        .collect();
    assert_eq!(holders.len(), 1);
    assert_eq!(
        model.meshes[holders[0]]
            .vertices
            .positions
            .iter()
            .filter(|position| **position == [0.0; 3])
            .count(),
        2
    );

    // Nothing welds back apart: the combined mesh is the source mesh.
    decode(&mut model).unwrap();
    assert_eq!(model.meshes.len(), 1);
    assert_eq!(model.meshes[0].vertices.positions.len(), count_before);
    assert_eq!(face_tuples(&model.meshes[0]), faces_before);
}

#[test]
fn two_sources_number_from_one() {
    let mut model = Model {
        flags: 0,
        bones: (0..70).map(|index| bone(&format!("bone{index}"))).collect(),
        materials: vec!["Material".to_owned()],
        meshes: vec![grid(70, 20, 70), grid(8, 8, 2), grid(70, 20, 70)],
        extension_headers: Vec::new(),
        bounds: BoundingBox::of(&[]),
        lod: LodRecord::for_levels(0),
    };
    let parents: Vec<Option<usize>> = vec![None; 70];
    assert!(encode(&mut model, &parents).unwrap());

    // The fitting mesh sits between the two split groups.
    let fitting = model
        .meshes
        .iter()
        .position(|mesh| mesh.vertices.positions.len() == 8 * 8)
        .unwrap();
    for mesh in &model.meshes[..fitting] {
        assert_eq!(split_headers(mesh), ["Split-Mesh: 1".to_owned()]);
    }
    assert!(model.meshes[..fitting].len() > 1);
    for mesh in &model.meshes[fitting + 1..] {
        assert_eq!(split_headers(mesh), ["Split-Mesh: 2".to_owned()]);
    }
    assert!(model.meshes.len() > fitting + 2);
}
