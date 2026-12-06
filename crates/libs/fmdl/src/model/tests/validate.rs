use super::*;

// --- validate ---------------------------------------------------------------

#[test]
fn every_fixture_model_validates() {
    for bytes in FIXTURES {
        model(bytes).validate().unwrap();
    }
}

#[test]
fn validate_rejects_dangling_bone_and_group_indices() {
    // A bone parent past the end of the list.
    let mut bad = model(HIGHNECK);
    bad.bones[0].parent = Some(bad.bones.len());
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::BadReference {
            what: "bone",
            index: 7
        })
    ));

    // A bone-parent loop.
    let mut bad = model(HIGHNECK);
    bad.bones[0].parent = Some(0);
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::ParentCycle("bone"))
    ));

    // A mesh-group parent past the end of the list.
    let mut bad = model(HIGHNECK);
    bad.mesh_groups[0].parent = Some(1);
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::BadReference {
            what: "mesh group",
            index: 1
        })
    ));

    // A mesh-group parent loop.
    let mut bad = model(HIGHNECK);
    bad.mesh_groups[0].parent = Some(0);
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::ParentCycle("mesh group"))
    ));

    // A group naming a mesh that does not exist.
    let mut bad = model(HIGHNECK);
    bad.mesh_groups[0].meshes.push(9);
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::BadReference {
            what: "mesh",
            index: 9
        })
    ));
}

#[test]
fn validate_rejects_bad_mesh_references() {
    // A material past the end of the list.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].material = 9;
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::BadReference {
            what: "material instance",
            index: 9
        })
    ));

    // A bone-group entry past the end of the bone list.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].bone_group.push(bad.bones.len());
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::BadReference {
            what: "bone",
            index: 7
        })
    ));

    // A face index at the vertex count.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].faces[0][0] = u16::try_from(bad.meshes[0].vertices.positions.len()).unwrap();
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::BadReference {
            what: "face vertex",
            index: 204
        })
    ));
}

#[test]
fn validate_rejects_misshapen_vertices() {
    // An attribute vector one value short.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].vertices.normals.as_mut().unwrap().pop();
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::VertexMismatch("attribute count mismatch"))
    ));

    // A uv map one value short.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].vertices.uvs[0].pop();
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::VertexMismatch("attribute count mismatch"))
    ));

    // Five uv maps.
    let mut bad = model(HIGHNECK);
    let count = bad.meshes[0].vertices.positions.len();
    bad.meshes[0].vertices.uvs = vec![vec![[0.0, 0.0]; count]; 5];
    bad.meshes[0].vertices.uv_high_precision = vec![false; 5];
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::InvalidVertexFormat("more than four uv maps"))
    ));

    // Fewer precision flags than maps.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].vertices.uv_high_precision.pop();
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::InvalidVertexFormat(
            "uv precision flags do not match uv maps"
        ))
    ));

    // Weights without indices.
    let mut bad = model(HIGHNECK);
    bad.meshes[0].vertices.bone_indices = None;
    assert!(matches!(
        bad.validate(),
        Err(FmdlError::InvalidVertexFormat(
            "bone weights and bone indices must come together"
        ))
    ));
}

#[test]
fn from_file_rejects_a_face_index_at_the_vertex_count() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    let mut faces = file.decode_faces(0).unwrap();
    faces[0][0] = file.meshes[0].vertex_count;
    file.encode_faces(0, &faces).unwrap();
    assert!(matches!(
        Model::from_file(&file),
        Err(FmdlError::BadReference {
            what: "face vertex",
            index: 204
        })
    ));
}

#[test]
fn to_file_refuses_bad_group_assignment() {
    // Mesh 0 in two groups.
    let mut bad = model(HIGHNECK);
    bad.mesh_groups.push(MeshGroup {
        name: "second".to_owned(),
        parent: None,
        meshes: vec![0],
        bounding_box: None,
        visible: true,
        split_mesh_group: false,
    });
    assert!(matches!(
        bad.to_file(),
        Err(FmdlError::BadMeshGroupAssignment(
            "mesh assigned to two groups"
        ))
    ));

    // Mesh 0 in no group.
    let mut bad = model(HIGHNECK);
    bad.mesh_groups[0].meshes.clear();
    assert!(matches!(
        bad.to_file(),
        Err(FmdlError::BadMeshGroupAssignment(
            "mesh not assigned to a group"
        ))
    ));
}

#[test]
fn bone_parent_past_i16_overflows() {
    // A chain of 32770 bones: bone 32769's parent is 32768, one past the
    // signed 16-bit field's range.
    let mut model = plain_model();
    model.bones = (0usize..32_770)
        .map(|index| Bone {
            name: format!("bone{index}"),
            parent: index.checked_sub(1),
            bounding_box: BoundingBox {
                max: [0.0; 4],
                min: [0.0; 4],
            },
            local_position: [0.0; 4],
            world_position: [0.0; 4],
        })
        .collect();
    assert!(matches!(
        model.to_file(),
        Err(FmdlError::TableOverflow {
            what: "bones",
            count: 32_768
        })
    ));
}

#[test]
fn custom_bounding_boxes() {
    // A file whose tail marks mesh 0 reads that mesh with its group's box.
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    let mut table = file.string_table.clone().unwrap();
    table.extend_from_slice(b"X-FMDL-Extensions: \nCustom-Bounding-Box-Meshes: 0\n\0");
    file.string_table = Some(table);
    let marked = Model::from_file(&file).unwrap();
    assert_eq!(
        marked.meshes[0].custom_bounding_box,
        marked.mesh_groups[0].bounding_box
    );
    assert!(marked.meshes[0].custom_bounding_box.is_some());

    // It writes the header back and round-trips.
    let written = marked.to_file().unwrap();
    let tail = std::str::from_utf8(written.extension_tail()).unwrap();
    assert!(tail.contains("Custom-Bounding-Box-Meshes: 0"));
    assert_eq!(Model::from_file(&written).unwrap(), marked);

    // A group without a box uses a marked mesh's custom box (w forced to 1).
    let mut mesh = mesh_with(plain_vertices());
    mesh.custom_bounding_box = Some(BoundingBox {
        max: [10.0, 10.0, 10.0, 0.0],
        min: [-10.0, -10.0, -10.0, 0.0],
    });
    let file = grouped_model(vec![mesh.clone()], vec![vec![0]])
        .to_file()
        .unwrap();
    let assignment = file
        .mesh_group_assignments
        .iter()
        .find(|record| record.mesh_group_id == 0)
        .unwrap();
    let box_record = &file.bounding_boxes[usize::from(assignment.bounding_box_id)];
    assert_eq!(box_record.max, [10.0, 10.0, 10.0, 1.0]);
    assert_eq!(box_record.min, [-10.0, -10.0, -10.0, 1.0]);

    // A second, unmarked mesh in the group widens the box to the union.
    let wide = mesh_with(MeshVertices {
        positions: vec![[20.0, 0.0, 0.0], [0.0, 20.0, 0.0], [0.0, 0.0, 20.0]],
        ..MeshVertices::default()
    });
    let file = grouped_model(vec![mesh, wide], vec![vec![0, 1]])
        .to_file()
        .unwrap();
    let assignment = file
        .mesh_group_assignments
        .iter()
        .find(|record| record.mesh_group_id == 0)
        .unwrap();
    let box_record = &file.bounding_boxes[usize::from(assignment.bounding_box_id)];
    assert_eq!(box_record.max, [20.0, 20.0, 20.0, 1.0]);
    assert_eq!(box_record.min, [-10.0, -10.0, -10.0, 1.0]);
}
