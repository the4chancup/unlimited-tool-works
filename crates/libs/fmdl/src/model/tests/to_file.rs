use super::*;

#[test]
fn to_file_round_trips_semantically() {
    for bytes in FIXTURES {
        let model = model(bytes);
        let written = model.to_file().unwrap();
        let again = Model::from_file(&written).unwrap();
        assert_eq!(again, model);
    }
}

#[test]
fn written_file_is_a_valid_container() {
    for (bytes, has_bones) in [
        (HIGHNECK, true),
        (MOUTH, true),
        (AU_LOW, true),
        (ORAL, true),
        (PLACEHOLDER, false),
    ] {
        let model = model(bytes);
        let written = model.to_file().unwrap().write();
        let file = FmdlFile::read(&written).unwrap();
        let container = FmdlContainer::read(&written).unwrap();
        assert_eq!(file.bones.is_empty(), !has_bones);
        assert_eq!(
            container.section1.iter().any(|block| block.id == 1),
            has_bones || model.bone_matrices.is_some()
        );
        assert!(container.section1.iter().any(|block| block.id == 0));
        assert!(container.section1.iter().any(|block| block.id == 2));
        assert!(container.section1.iter().any(|block| block.id == 3));
    }
}

#[test]
fn shared_uv_maps_write_their_data_once() {
    // Two identical UV maps share the earlier map's offset, so the data
    // buffer holds one stored map's worth, not two.
    let uvs: Vec<[f32; 2]> = vec![[0.25, 0.5], [0.75, 0.5], [0.5, 0.25]];
    let mut vertices = plain_vertices();
    vertices.uvs = vec![uvs.clone(), uvs];
    vertices.uv_high_precision = vec![false, false];
    let model = grouped_model(vec![mesh_with(vertices)], vec![vec![0]]);
    let written = model.to_file().unwrap();
    // One f16 pair per vertex (4 × 3 = 12), padded to 16; a second stored
    // map would make it 32.
    assert_eq!(written.buffer_offsets[1].length, 16);
    let again = Model::from_file(&written).unwrap();
    assert_eq!(again.meshes[0].vertices, model.meshes[0].vertices);
}

#[test]
fn a_string_used_twice_is_written_once() {
    // The string table de-duplicates: two groups with the same name store
    // it in one string record, not one per use.
    let mut model = grouped_model(
        vec![mesh_with(plain_vertices()), mesh_with(plain_vertices())],
        vec![vec![0], vec![1]],
    );
    model.mesh_groups[1].name = model.mesh_groups[0].name.clone();
    let file = model.to_file().unwrap();
    let name = &model.mesh_groups[0].name;
    let records = file
        .strings
        .iter()
        .enumerate()
        .filter(|(index, _)| file.string(*index).unwrap() == name.as_str())
        .count();
    assert_eq!(records, 1);
    // Both groups point at that one record: a duplicate lookup answering
    // the empty string's index fails here.
    let name_index = file
        .strings
        .iter()
        .enumerate()
        .find(|(index, _)| file.string(*index).unwrap() == name.as_str())
        .map(|(index, _)| index)
        .unwrap();
    assert_eq!(file.mesh_groups[0].name_string_id, name_index as u16);
    assert_eq!(file.mesh_groups[1].name_string_id, name_index as u16);
}

#[test]
fn written_layout_facts() {
    let highneck = model(HIGHNECK);
    let written = highneck.to_file().unwrap();
    assert_eq!(written.buffer_offsets.len(), 3);
    assert_eq!(written.buffer_offsets[0].eof, 0);
    assert_eq!(written.buffer_offsets[1].eof, 0);
    assert_eq!(written.buffer_offsets[2].eof, 1);
    assert_eq!(written.buffer_offsets[0].offset, 0);
    assert_eq!(
        written.buffer_offsets[1].offset,
        written.buffer_offsets[0].length
    );
    assert_eq!(
        written.buffer_offsets[2].offset,
        written.buffer_offsets[0].length + written.buffer_offsets[1].length
    );
    assert_eq!(written.buffer_offsets[2].offset % 16, 0);
    assert_eq!(written.string(0).unwrap(), "");

    let assignment =
        &written.mesh_format_assignments[usize::from(written.meshes[0].mesh_format_id)];
    // Block 9's uv fields: the community exporter writes first_uv_index 0
    // and the mesh's uv-map count.
    assert_eq!(assignment.first_uv_index, 0);
    assert_eq!(
        assignment.uv_index_count,
        highneck.meshes[0].vertices.uvs.len() as u8
    );
    let first = usize::from(assignment.first_mesh_format_id);
    let end = first + usize::from(assignment.mesh_format_entry_count);
    let formats = &written.mesh_formats[first..end];
    // Block 10's types: 0 for the position buffer, then one record per
    // nonempty attribute group — normals/tangents 1, colors 2,
    // skinning/uvs 3.
    let vertices = &highneck.meshes[0].vertices;
    let mut expected_types = vec![0u8];
    if vertices.normals.is_some() || vertices.tangents.is_some() {
        expected_types.push(1);
    }
    if vertices.colors.is_some() {
        expected_types.push(2);
    }
    if vertices.bone_indices.is_some() || !vertices.uvs.is_empty() {
        expected_types.push(3);
    }
    assert_eq!(
        formats
            .iter()
            .map(|format| format.mesh_format_type)
            .collect::<Vec<_>>(),
        expected_types
    );
    let buffer0: Vec<_> = formats
        .iter()
        .filter(|format| format.buffer_id == 0)
        .collect();
    assert_eq!(buffer0.len(), 1);
    assert_eq!(buffer0[0].buffer_offset_increment, 12);
    let data_stride = formats
        .iter()
        .find(|format| format.buffer_id == 1)
        .unwrap()
        .buffer_offset_increment;
    assert!(
        formats
            .iter()
            .filter(|format| format.buffer_id == 1)
            .all(|format| format.buffer_offset_increment == data_stride)
    );

    // A two-map mesh writes its map count — a fixed 0 or 1 fails here —
    // and its format types literally: positions, then the uv group.
    let written = write_uv_maps(vec![vec![[0.5, 0.5]; 3]; 2], vec![false, false]);
    let assignment =
        &written.mesh_format_assignments[usize::from(written.meshes[0].mesh_format_id)];
    assert_eq!(assignment.first_uv_index, 0);
    assert_eq!(assignment.uv_index_count, 2);
    let first = usize::from(assignment.first_mesh_format_id);
    let end = first + usize::from(assignment.mesh_format_entry_count);
    assert_eq!(
        written.mesh_formats[first..end]
            .iter()
            .map(|format| format.mesh_format_type)
            .collect::<Vec<_>>(),
        [0, 3]
    );
}

#[test]
fn unboxed_group_gets_a_computed_box() {
    let vertices = MeshVertices {
        positions: vec![[0.0, 0.0, 0.0], [-1.0, 2.0, 0.5], [3.0, -2.0, 1.0]],
        ..MeshVertices::default()
    };
    let mut model = Model {
        bones: Vec::new(),
        materials: vec![MaterialInstance {
            name: "mat".to_owned(),
            shader: "shader".to_owned(),
            technique: "technique".to_owned(),
            textures: Vec::new(),
            parameters: Vec::new(),
        }],
        meshes: vec![Mesh {
            vertices,
            faces: vec![[0, 1, 2]],
            bone_group: Vec::new(),
            material: 0,
            alpha_flags: 0,
            shadow_flags: 0,
            has_antiblur_meshes: false,
            is_antiblur_mesh: false,
            custom_bounding_box: None,
        }],
        mesh_groups: vec![MeshGroup {
            name: "group".to_owned(),
            parent: None,
            meshes: vec![0],
            bounding_box: None,
            visible: true,
            split_mesh_group: false,
        }],
        extensions: Extensions::default(),
        bone_matrices: None,
    };
    let written = model.to_file().unwrap();
    let again = Model::from_file(&written).unwrap();
    let bounding_box = again.mesh_groups[0].bounding_box.unwrap();
    assert_eq!(bounding_box.max, [3.0, 2.0, 1.0, 1.0]);
    assert_eq!(bounding_box.min, [-1.0, -2.0, 0.0, 1.0]);
    // The source group keeps its `None`; only the file carries the box.
    assert_eq!(model.mesh_groups[0].bounding_box, None);
    model.mesh_groups[0].bounding_box = Some(bounding_box);
    assert_eq!(again, model);
}

#[test]
fn to_file_errors() {
    let mut too_many = model(HIGHNECK);
    too_many.meshes[0].bone_group = vec![0; 33];
    assert!(matches!(
        too_many.to_file(),
        Err(FmdlError::TooManyBones(33))
    ));

    let mut bad_material = model(HIGHNECK);
    bad_material.meshes[0].material = 9;
    assert!(matches!(
        bad_material.to_file(),
        Err(FmdlError::BadReference {
            what: "material instance",
            index: 9,
        })
    ));

    // A name past the u16 string-length field overflows instead of
    // truncating.
    let mut long_name = model(HIGHNECK);
    long_name.bones[0].name = "x".repeat(70_000);
    assert!(matches!(
        long_name.to_file(),
        Err(FmdlError::TableOverflow {
            what: "string",
            count: 70_000
        })
    ));
}

// --- to_file behavior pins --------------------------------------------------

#[test]
fn vertex_and_bone_group_limits() {
    // 65535 vertices fit the u16 count; 65536 do not.
    let vertices = MeshVertices {
        positions: vec![[0.0, 0.0, 0.0]; 65_535],
        ..MeshVertices::default()
    };
    grouped_model(vec![mesh_with(vertices)], vec![vec![0]])
        .to_file()
        .unwrap();
    let vertices = MeshVertices {
        positions: vec![[0.0, 0.0, 0.0]; 65_536],
        ..MeshVertices::default()
    };
    assert!(matches!(
        grouped_model(vec![mesh_with(vertices)], vec![vec![0]]).to_file(),
        Err(FmdlError::TooManyVertices(65_536))
    ));

    // 32 bone-group entries fit the fixed array; 33 do not.
    let skinned = || MeshVertices {
        positions: vec![[0.0, 0.0, 0.0]; 3],
        bone_weights: Some(vec![[255, 0, 0, 0]; 3]),
        bone_indices: Some(vec![[0, 0, 0, 0]; 3]),
        ..MeshVertices::default()
    };
    let mut model = grouped_model(vec![mesh_with(skinned())], vec![vec![0]]);
    model.bones = vec![Bone {
        name: "sk_root".to_owned(),
        parent: None,
        bounding_box: BoundingBox {
            max: [0.0; 4],
            min: [0.0; 4],
        },
        local_position: [0.0; 4],
        world_position: [0.0; 4],
    }];
    model.meshes[0].bone_group = vec![0; 32];
    model.to_file().unwrap();
    model.meshes[0].bone_group = vec![0; 33];
    assert!(matches!(model.to_file(), Err(FmdlError::TooManyBones(33))));
}

/// The file written for one three-vertex mesh carrying these UV maps at these precisions.
fn write_uv_maps(uvs: Vec<Vec<[f32; 2]>>, precision: Vec<bool>) -> FmdlFile {
    grouped_model(
        vec![mesh_with(MeshVertices {
            positions: vec![[0.0, 0.0, 0.0]; 3],
            uvs,
            uv_high_precision: precision,
            ..MeshVertices::default()
        })],
        vec![vec![0]],
    )
    .to_file()
    .unwrap()
}

/// The vertex-format offsets of the file's UV maps (datum types 8 to 11), in map order.
fn uv_offsets(file: &FmdlFile) -> Vec<u16> {
    file.vertex_formats
        .iter()
        .filter(|record| (8..=11).contains(&record.datum_type))
        .map(|record| record.offset)
        .collect()
}

#[test]
fn identical_uv_maps_share_one_offset() {
    let map = vec![[0.5, 0.5]; 3];
    let other = vec![[0.25, 0.25]; 3];

    // (maps, precisions, expected datum offsets, expected data stride)
    for (uvs, precision, offsets, stride) in [
        // Two identical maps at the same precision share one entry in
        // the buffer.
        (
            vec![map.clone(), map.clone()],
            vec![false, false],
            vec![0, 0],
            4,
        ),
        // Identical values at different precisions are two entries.
        (
            vec![map.clone(), map.clone()],
            vec![true, false],
            vec![0, 8],
            12,
        ),
        // Different values at the same precision are two entries.
        (vec![map, other], vec![false, false], vec![0, 4], 8),
    ] {
        let file = write_uv_maps(uvs, precision);
        assert_eq!(uv_offsets(&file), offsets);
        let data = file
            .mesh_formats
            .iter()
            .find(|record| record.buffer_id == 1)
            .unwrap();
        assert_eq!(data.buffer_offset_increment, stride);
    }
}

#[test]
fn four_uv_maps_sharing_in_pairs_write_each_pair_once() {
    // A map identical to an earlier one points at the earlier map's
    // bytes; with two distinct pairs the file holds each pair's data
    // once — offsets [0, 0, 4, 4] and a stride of 8.
    let first = vec![[0.5, 0.5]; 3];
    let second = vec![[0.25, 0.25]; 3];
    let uvs = vec![first.clone(), first.clone(), second.clone(), second.clone()];
    let file = write_uv_maps(uvs.clone(), vec![false; 4]);
    assert_eq!(uv_offsets(&file), [0, 0, 4, 4]);
    let data = file
        .mesh_formats
        .iter()
        .find(|record| record.buffer_id == 1)
        .unwrap();
    assert_eq!(data.buffer_offset_increment, 8);
    let back = Model::from_file(&file).unwrap();
    assert_eq!(back.meshes[0].vertices.uvs, uvs);
}

#[test]
fn a_minus_zero_uv_does_not_alias_plus_zero() {
    // == would call the maps equal; their bytes are not.
    let mut map = vec![[0.5, 0.5]; 3];
    map[1] = [0.0, 0.0];
    let mut negated = map.clone();
    negated[1] = [-0.0, 0.0];
    let file = write_uv_maps(vec![map, negated], vec![true, true]);
    let offsets = uv_offsets(&file);
    assert_eq!(offsets.len(), 2);
    assert_ne!(offsets[0], offsets[1]);
    let back = Model::from_file(&file).unwrap();
    assert_eq!(
        back.meshes[0].vertices.uvs[1][1][0].to_bits(),
        (-0.0f32).to_bits()
    );
}

#[test]
fn a_zero_vertex_skinned_mesh_keeps_its_layout() {
    let mut model = grouped_model(
        vec![mesh_with(MeshVertices {
            positions: Vec::new(),
            normals: Some(Vec::new()),
            uvs: vec![Vec::new()],
            uv_high_precision: vec![true],
            bone_weights: Some(Vec::new()),
            bone_indices: Some(Vec::new()),
            ..MeshVertices::default()
        })],
        vec![vec![0]],
    );
    model.meshes[0].faces = Vec::new();
    model.bones = (0usize..3)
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
    model.meshes[0].bone_group = vec![0, 1, 2];
    // A group with no vertices computes no box, and an existing
    // bone-matrices block reads back as an empty one.
    model.mesh_groups[0].bounding_box = Some(BoundingBox {
        max: [0.0; 4],
        min: [0.0; 4],
    });
    model.bone_matrices = Some(Vec::new());

    let mut file = model.to_file().unwrap();
    let back = Model::from_file(&file).unwrap();
    // The declared layout survives: every attribute is Some(empty), the
    // uv precision flag and the bone group included.
    assert_eq!(back, model);
    // The decoded vertices still encode into the file.
    file.encode_vertices(0, &back.meshes[0].vertices).unwrap();
}

#[test]
fn a_groups_box_covers_its_children() {
    // Group 0 holds mesh 0 (x 0..1); its child group 1 holds mesh 1
    // (x 0..11). The parent's written box covers both.
    let mut model = grouped_model(
        vec![
            mesh_with(plain_vertices()),
            mesh_with(MeshVertices {
                positions: vec![[0.0; 3], [11.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                ..MeshVertices::default()
            }),
        ],
        vec![vec![0], vec![1]],
    );
    model.mesh_groups[1].parent = Some(0);
    let group0_box = |file: &FmdlFile| {
        let assignment = &file.mesh_group_assignments[0];
        file.bounding_boxes[usize::from(assignment.bounding_box_id)].max[0]
    };
    assert_eq!(group0_box(&model.to_file().unwrap()), 11.0);

    // A child's explicit box wins over its meshes' extent.
    model.mesh_groups[1].bounding_box = Some(BoundingBox {
        max: [20.0, 0.0, 0.0, 1.0],
        min: [0.0; 4],
    });
    assert_eq!(group0_box(&model.to_file().unwrap()), 20.0);
}

#[test]
fn a_childless_groups_box_flows_through_an_empty_middle_group() {
    // Group 0 holds mesh 0 (x 0..1); its child group 1 is empty and
    // unboxed; its grandchild group 2 holds mesh 1 (x 0..11).
    let mut model = grouped_model(
        vec![
            mesh_with(plain_vertices()),
            mesh_with(MeshVertices {
                positions: vec![[0.0; 3], [11.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
                ..MeshVertices::default()
            }),
        ],
        vec![vec![0], vec![], vec![1]],
    );
    model.mesh_groups[1].parent = Some(0);
    model.mesh_groups[2].parent = Some(1);
    let file = model.to_file().unwrap();
    // The empty middle group writes no assignment; records are in group
    // order, so [0] is group 0's and its box must reach x = 11.
    assert_eq!(file.mesh_group_assignments.len(), 2);
    let id = usize::from(file.mesh_group_assignments[0].bounding_box_id);
    assert_eq!(file.bounding_boxes[id].max[0], 11.0);
}

#[test]
fn consecutive_meshes_write_one_assignment() {
    let model = grouped_model(
        vec![
            mesh_with(plain_vertices()),
            mesh_with(plain_vertices()),
            mesh_with(plain_vertices()),
        ],
        vec![vec![0, 1, 2]],
    );
    let file = model.to_file().unwrap();
    assert_eq!(file.mesh_group_assignments.len(), 1);
    let record = &file.mesh_group_assignments[0];
    assert_eq!(record.first_mesh_id, 0);
    assert_eq!(record.mesh_count, 3);
}

#[test]
fn a_flat_extreme_is_not_the_zero_box() {
    // Every vertex sits at x = 5: max == min, but that is a real extent,
    // not "nothing to measure".
    let model = grouped_model(
        vec![mesh_with(MeshVertices {
            positions: vec![[5.0; 3]; 3],
            ..MeshVertices::default()
        })],
        vec![vec![0]],
    );
    let file = model.to_file().unwrap();
    let id = usize::from(file.mesh_group_assignments[0].bounding_box_id);
    assert_eq!(file.bounding_boxes[id].max[0], 5.0);
    assert_eq!(file.bounding_boxes[id].min[0], 5.0);
}

#[test]
fn an_empty_mesh_format_group_writes_no_record() {
    // An unskinned mesh with normals only: positions plus one data entry.
    let file = grouped_model(
        vec![mesh_with(MeshVertices {
            positions: vec![[0.0, 0.0, 0.0]; 3],
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
            ..MeshVertices::default()
        })],
        vec![vec![0]],
    )
    .to_file()
    .unwrap();
    assert_eq!(file.mesh_formats.len(), 2);
}

#[test]
fn written_record_details() {
    let file = model(HIGHNECK).to_file().unwrap();
    assert_eq!(file.meshes[0].face_vertex_count, 320 * 3);
    for record in &file.mesh_groups {
        assert_eq!(record.unknown_0x06, -1);
    }
    assert_eq!(&file.block_20[0].bytes[28..32], &(-1i32).to_le_bytes());
    assert_eq!(file.levels_of_detail.len(), 1);
    assert_eq!(file.levels_of_detail[0].lod_count, 1);
    assert_eq!(file.block_18.len(), 1);
    assert_eq!(file.block_18[0].bytes, [0; 8]);
    assert_eq!(file.block_20.len(), 1);
    let ones = [
        1.0f32.to_le_bytes(),
        1.0f32.to_le_bytes(),
        1.0f32.to_le_bytes(),
    ]
    .concat();
    assert_eq!(&file.block_20[0].bytes[4..16], ones.as_slice());
}

#[test]
fn non_adjacent_meshes_write_one_assignment_each() {
    // Group 0 lists meshes 0 and 2, group 1 lists mesh 1: two runs.
    let file = grouped_model(
        vec![
            mesh_with(plain_vertices()),
            mesh_with(plain_vertices()),
            mesh_with(plain_vertices()),
        ],
        vec![vec![0, 2], vec![1]],
    )
    .to_file()
    .unwrap();
    let group0: Vec<_> = file
        .mesh_group_assignments
        .iter()
        .filter(|record| record.mesh_group_id == 0)
        .collect();
    assert_eq!(group0.len(), 2);
    assert_eq!(group0[0].first_mesh_id, 0);
    assert_eq!(group0[0].mesh_count, 1);
    assert_eq!(group0[1].first_mesh_id, 2);
    assert_eq!(group0[1].mesh_count, 1);
}

#[test]
fn the_extension_tail_tracks_the_headers() {
    // No flags and no per-object headers: nothing after the last string.
    let file = plain_model().to_file().unwrap();
    assert!(file.extension_tail().is_empty());

    // One per-object header with no flags: the tail is the header text
    // and its NUL terminator, byte for byte — without the terminator a
    // reader runs the text on into whatever follows the table.
    let mut model = plain_model();
    model.meshes[0].has_antiblur_meshes = true;
    let file = model.to_file().unwrap();
    assert_eq!(
        file.extension_tail(),
        b"X-FMDL-Extensions: \nHas-Antiblur-Meshes: 0\n\0"
    );
}

#[test]
fn unknown_extension_flags_survive_a_write() {
    // Flags the reader does not know are kept verbatim beside the known
    // ones, case included, so a rewrite does not silently drop or fold
    // them into the header's other entries.
    let mut model = plain_model();
    model.extensions.antiblur = true;
    model.extensions.other = vec!["Custom-Flag".to_owned(), "ANOTHER_flag".to_owned()];
    let file = model.to_file().unwrap();
    let again = Model::from_file(&file).unwrap();
    assert_eq!(
        again.extensions,
        Extensions {
            antiblur: true,
            other: vec!["Custom-Flag".to_owned(), "ANOTHER_flag".to_owned()],
            ..Extensions::default()
        }
    );
}

#[test]
fn the_bone_matrix_block_tracks_the_bone_list() {
    // Bones present and no matrices: the writer emits an empty block.
    let mut model = model(HIGHNECK);
    model.bone_matrices = None;
    let file = model.to_file().unwrap();
    assert_eq!(file.bone_matrices, Some(Vec::new()));

    // No bones and no matrices: no block at all.
    let file = plain_model().to_file().unwrap();
    assert_eq!(file.bone_matrices, None);
}

#[test]
fn a_group_with_nonconsecutive_meshes_reloads() {
    // A group's non-consecutive mesh list is written as one assignment
    // record per run, all naming the group's one bounding box; reading it
    // back must accept the repeated assignment.
    let boxed = BoundingBox {
        max: [10.0, 10.0, 10.0, 1.0],
        min: [-10.0, -10.0, -10.0, 1.0],
    };
    let mut model = grouped_model(
        vec![
            mesh_with(plain_vertices()),
            mesh_with(plain_vertices()),
            mesh_with(plain_vertices()),
        ],
        vec![vec![0, 2], vec![1]],
    );
    for group in &mut model.mesh_groups {
        group.bounding_box = Some(boxed);
    }
    let file = model.to_file().unwrap();
    // Three records: group 0's runs [0] and [2], group 1's [1].
    assert_eq!(file.mesh_group_assignments.len(), 3);
    let again = Model::from_file(&file).unwrap();
    assert_eq!(again, model);

    // A second assignment naming a *different* bounding box is refused.
    let mut file = model.to_file().unwrap();
    let other = file.mesh_group_assignments[2].bounding_box_id;
    file.mesh_group_assignments[1].bounding_box_id = other;
    assert!(matches!(
        Model::from_file(&file),
        Err(FmdlError::BadMeshGroupAssignment(
            "mesh group assigned two bounding boxes"
        ))
    ));
}

#[test]
fn a_split_mesh_among_siblings_reloads() {
    // [small, skinned-over-the-limit, small] in one group: the split's
    // components move to a child split group, leaving the group's own
    // meshes non-consecutive.
    let boxed = BoundingBox {
        max: [10.0, 10.0, 10.0, 1.0],
        min: [-10.0, -10.0, -10.0, 1.0],
    };
    let mut big = mesh_with(MeshVertices {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        bone_weights: Some(vec![[255, 0, 0, 0]; 3]),
        bone_indices: Some(vec![[0; 4]; 3]),
        ..MeshVertices::default()
    });
    big.bone_group = (0..40).collect();
    let mut model = grouped_model(
        vec![
            mesh_with(plain_vertices()),
            big,
            mesh_with(plain_vertices()),
        ],
        vec![vec![0, 1, 2]],
    );
    model.bones = (0usize..40)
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
    model.bone_matrices = Some(Vec::new());
    for group in &mut model.mesh_groups {
        group.bounding_box = Some(boxed);
    }
    crate::ops::split::encode(&mut model, None).unwrap();
    // The group now names its siblings apart: [0, 2].
    assert_eq!(model.mesh_groups[0].meshes, [0, 2]);
    let file = model.to_file().unwrap();
    let again = Model::from_file(&file).unwrap();
    assert_eq!(again, model);
}

#[test]
fn a_group_with_no_vertices_gets_a_zero_box() {
    // Nothing to measure: the written box is zero, not an infinite one.
    let empty = MeshVertices::default();
    let mut mesh = mesh_with(empty);
    mesh.faces.clear();
    let file = grouped_model(vec![mesh], vec![vec![0]]).to_file().unwrap();
    let assignment = &file.mesh_group_assignments[0];
    let written = &file.bounding_boxes[usize::from(assignment.bounding_box_id)];
    assert_eq!(written.max, [0.0, 0.0, 0.0, 1.0]);
    assert_eq!(written.min, [0.0, 0.0, 0.0, 1.0]);
}
