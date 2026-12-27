use super::*;
use crate::model::{Extensions, MaterialInstance, Mesh, MeshGroup, Model};

const HIGHNECK: &[u8] = include_bytes!("../../../tests/fixtures/konami_highneck.fmdl");
const MOUTH: &[u8] = include_bytes!("../../../tests/fixtures/konami_mouth.fmdl");
const AU_LOW: &[u8] = include_bytes!("../../../tests/fixtures/konami_au_Low_parts.fmdl");
const ORAL: &[u8] = include_bytes!("../../../tests/fixtures/addon_oral.fmdl");
const PLACEHOLDER: &[u8] = include_bytes!("../../../tests/fixtures/addon_placeholder.fmdl");

const FIXTURES: [&[u8]; 5] = [HIGHNECK, MOUTH, AU_LOW, ORAL, PLACEHOLDER];

#[test]
fn vertex_and_face_round_trips_are_byte_identical() {
    for bytes in FIXTURES {
        let file = FmdlFile::read(bytes).unwrap();
        let mut edited = file.clone();
        for mesh in 0..file.meshes.len() {
            // Zero every span the encoders own first: an encoder that
            // returns Ok without writing cannot pass.
            let buffer = edited.buffer.as_mut().unwrap();
            for attribute in file.vertex_attributes(mesh).unwrap() {
                for vertex in 0..usize::from(file.meshes[mesh].vertex_count) {
                    buffer[span(&attribute, vertex)].fill(0);
                }
            }
            let face_id = usize::try_from(file.meshes[mesh].first_face_index_id).unwrap();
            let face_record = &file.face_indices[face_id];
            let first = file.meshes[mesh].first_face_vertex_index as usize
                + face_record.first_face_vertex_index as usize;
            let start = file.buffer_offsets[2].offset as usize + first * 2;
            let end = start + face_record.face_vertex_count as usize * 2;
            buffer[start..end].fill(0);

            let vertices = file.decode_vertices(mesh).unwrap();
            edited.encode_vertices(mesh, &vertices).unwrap();
            let faces = file.decode_faces(mesh).unwrap();
            edited.encode_faces(mesh, &faces).unwrap();
        }
        assert_eq!(edited.buffer, file.buffer);
    }
}

/// A one-mesh `Model` over `vertices` for encode/write testing.
fn one_mesh_model(vertices: MeshVertices) -> Model {
    Model {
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
    }
}

#[test]
fn datum_ids_round_trip() {
    for datum_type in [
        DatumType::Position,
        DatumType::BoneWeights,
        DatumType::Normal,
        DatumType::Color,
        DatumType::BoneIndices,
        DatumType::Uv0,
        DatumType::Uv1,
        DatumType::Uv2,
        DatumType::Uv3,
        DatumType::Tangent,
    ] {
        assert_eq!(DatumType::from_id(datum_type.id()), Some(datum_type));
    }
    for format in [
        DatumFormat::TripleFloat32,
        DatumFormat::DoubleFloat32,
        DatumFormat::QuadFloat16,
        DatumFormat::DoubleFloat16,
        DatumFormat::QuadFloat8,
        DatumFormat::QuadInt8,
    ] {
        assert_eq!(DatumFormat::from_id(format.id()), Some(format));
    }
    assert_eq!(
        (0..=255u8)
            .filter(|id| DatumType::from_id(*id).is_some())
            .count(),
        10
    );
    assert_eq!(
        (0..=255u8)
            .filter(|id| DatumFormat::from_id(*id).is_some())
            .count(),
        6
    );
}

#[test]
fn a_mismatched_format_is_rejected() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    // Position must be TripleFloat32; storing it as QuadFloat16 is
    // a pairing the format rejects.
    file.vertex_formats[0].datum_format = DatumFormat::QuadFloat16.id();
    assert!(matches!(
        file.vertex_attributes(0),
        Err(FmdlError::UnsupportedVertexFormat {
            datum_type: 0,
            datum_format: 6
        })
    ));
}

#[test]
fn a_uv_map_without_the_lower_ones_is_rejected() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    // Mesh 0's format ends with Uv0; renaming it Uv1 leaves a gap.
    file.vertex_formats[5].datum_type = DatumType::Uv1.id();
    assert!(matches!(
        file.vertex_attributes(0),
        Err(FmdlError::InvalidVertexFormat(_))
    ));
}

#[test]
fn a_datum_type_twice_in_one_vertex_format_is_rejected() {
    // Two entries naming the same attribute leave the decoder no way to
    // tell which entry's bytes are the attribute's, so the format
    // refuses the combination.
    let vertices = MeshVertices {
        positions: vec![[0.0, 0.0, 0.0]; 3],
        normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
        tangents: Some(vec![[1.0, 0.0, 0.0, 1.0]; 3]),
        ..MeshVertices::default()
    };
    let mut file = one_mesh_model(vertices).to_file().unwrap();
    // The tangent entry takes the normal's datum type: both store as
    // QuadFloat16, a pairing the format table allows.
    file.vertex_formats[2].datum_type = DatumType::Normal.id();
    assert!(matches!(
        file.decode_vertices(0),
        Err(FmdlError::InvalidVertexFormat(
            "a datum type appears twice in one vertex format"
        ))
    ));
}

#[test]
fn a_vertex_format_past_the_table_is_a_bad_reference() {
    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    // Entry 0 resolves (the last record); entry 1 is off the end.
    let first = file.vertex_formats.len() - 1;
    file.mesh_format_assignments[0].first_vertex_format_id = first as u16;
    assert!(matches!(
        file.vertex_attributes(0),
        Err(FmdlError::BadReference {
            what: "vertex format",
            index
        }) if index == first + 1
    ));
}

#[test]
fn encode_vertices_rewrites_the_buffer() {
    let file = FmdlFile::read(HIGHNECK).unwrap();
    let mut vertices = file.decode_vertices(0).unwrap();
    for position in &mut vertices.positions {
        position[0] += 1.0;
    }
    // Negation is exact in a half, so these round-trip bit for bit.
    for quad in vertices.normals.iter_mut().flatten() {
        *quad = quad.map(|value| -value);
    }
    for quad in vertices.tangents.iter_mut().flatten() {
        *quad = quad.map(|value| -value);
    }
    for uv in vertices.uvs.iter_mut().flatten() {
        *uv = uv.map(|value| -value);
    }
    for quad in vertices.colors.iter_mut().flatten() {
        quad.reverse();
    }
    for quad in vertices.bone_weights.iter_mut().flatten() {
        quad.reverse();
    }
    for quad in vertices.bone_indices.iter_mut().flatten() {
        quad.reverse();
    }
    let mut edited = file.clone();
    edited.encode_vertices(0, &vertices).unwrap();
    assert_eq!(edited.decode_vertices(0).unwrap(), vertices);

    // A buffer too short for the attribute spans errors, no panic.
    let mut truncated = file;
    let length = truncated.buffer.as_deref().unwrap().len() / 2;
    truncated.buffer.as_mut().unwrap().truncate(length);
    assert!(matches!(
        truncated.encode_vertices(0, &vertices),
        Err(FmdlError::Truncated)
    ));
}

#[test]
fn encode_vertices_reports_the_mismatch() {
    // A format without normals rejects vertices that carry them.
    let mut bare = one_mesh_model(MeshVertices {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        ..MeshVertices::default()
    })
    .to_file()
    .unwrap();
    let vertices = MeshVertices {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        normals: Some(vec![[0.0; 4]; 3]),
        ..MeshVertices::default()
    };
    assert!(matches!(
        bare.encode_vertices(0, &vertices),
        Err(FmdlError::VertexMismatch(
            "attribute not in the mesh format"
        ))
    ));

    let mut file = FmdlFile::read(HIGHNECK).unwrap();
    let mut vertices = file.decode_vertices(0).unwrap();
    vertices.normals = None;
    assert!(matches!(
        file.encode_vertices(0, &vertices),
        Err(FmdlError::VertexMismatch("attribute missing"))
    ));
    let mut vertices = file.decode_vertices(0).unwrap();
    vertices.normals.as_mut().unwrap().pop();
    assert!(matches!(
        file.encode_vertices(0, &vertices),
        Err(FmdlError::VertexMismatch("wrong vertex count"))
    ));
    let mut vertices = file.decode_vertices(0).unwrap();
    let extra = vertices.uvs[0].clone();
    vertices.uvs.push(extra);
    vertices.uv_high_precision.push(false);
    assert!(matches!(
        file.encode_vertices(0, &vertices),
        Err(FmdlError::VertexMismatch(
            "uv maps do not match the mesh format"
        ))
    ));
    let mut vertices = file.decode_vertices(0).unwrap();
    vertices.uv_high_precision.pop();
    assert!(matches!(
        file.encode_vertices(0, &vertices),
        Err(FmdlError::VertexMismatch(
            "uv maps do not match the mesh format"
        ))
    ));
}

#[test]
fn four_uv_maps_survive_a_write_and_decode() {
    // Two high-precision and two half maps, every value exact in half.
    let vertices = MeshVertices {
        positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        uvs: vec![
            vec![[0.5, 0.25], [0.75, -0.5], [1.5, -1.0]],
            vec![[0.25, -0.25], [-0.5, 0.75], [-1.0, 1.5]],
            vec![[0.125, -0.125], [0.375, 0.5], [-0.75, -1.5]],
            vec![[2.0, 0.5], [-0.25, 0.125], [1.0, -2.0]],
        ],
        uv_high_precision: vec![true, true, false, false],
        ..MeshVertices::default()
    };
    let model = one_mesh_model(vertices.clone());
    let file = FmdlFile::read(&model.to_file().unwrap().write()).unwrap();
    assert_eq!(file.decode_vertices(0).unwrap(), vertices);
}

#[test]
fn decoded_content_is_sane() {
    let file = FmdlFile::read(HIGHNECK).unwrap();
    let mesh = &file.meshes[0];
    let vertices = file.decode_vertices(0).unwrap();
    let count = usize::from(mesh.vertex_count);
    assert_eq!(vertices.positions.len(), count);
    assert_eq!(vertices.normals.as_ref().unwrap().len(), count);
    assert!(!vertices.uvs.is_empty());
    let weights = vertices.bone_weights.as_ref().unwrap();
    let indices = vertices.bone_indices.as_ref().unwrap();
    assert_eq!(weights.len(), count);
    assert_eq!(indices.len(), count);
    let mut bad_weight_sums = 0;
    for quad in weights {
        let sum: u32 = quad.iter().map(|w| u32::from(*w)).sum();
        if sum != 255 && quad.iter().any(|w| *w != 0) {
            bad_weight_sums += 1;
        }
    }
    assert_eq!(bad_weight_sums, 0, "weight quads summing off 255");

    let placeholder = FmdlFile::read(PLACEHOLDER).unwrap();
    assert!(
        placeholder
            .decode_vertices(0)
            .unwrap()
            .bone_weights
            .is_none()
    );

    for bytes in FIXTURES {
        let file = FmdlFile::read(bytes).unwrap();
        for mesh_index in 0..file.meshes.len() {
            let mesh = &file.meshes[mesh_index];
            let face_record = &file.face_indices[mesh.first_face_index_id as usize];
            let faces = file.decode_faces(mesh_index).unwrap();
            assert_eq!(faces.len() * 3, face_record.face_vertex_count as usize);
            for face in &faces {
                for index in face {
                    assert!((*index) < mesh.vertex_count);
                }
            }
        }
    }
}

#[test]
fn decode_faces_truncates_a_face_count_past_the_buffer() {
    // Byte 0x557 is the top byte of mesh 0's face record's
    // `face_vertex_count` (960 becomes 0xff0003c0): the count alone must
    // not size the face list.
    let mut bytes = HIGHNECK.to_vec();
    bytes[0x557] = 0xff;
    let file = FmdlFile::read(&bytes).unwrap();
    assert!(matches!(file.decode_faces(0), Err(FmdlError::Truncated)));
}

#[test]
fn decode_faces_refuses_a_face_count_that_is_not_whole_triangles() {
    // Byte 0x554 is the low byte of mesh 0's face-index record's
    // `face_vertex_count` (960 = c0 03 00 00); 0xc1 makes it 961, which
    // no whole number of triangles can hold. 0xbd makes it 957, a triangle
    // fewer than the mesh record says, and is read: real files disagree so.
    let file = FmdlFile::read(HIGHNECK).unwrap();
    assert_eq!(file.decode_faces(0).unwrap().len(), 320);
    let mut bytes = HIGHNECK.to_vec();
    bytes[0x554] = 0xbd;
    let file = FmdlFile::read(&bytes).unwrap();
    assert_eq!(file.decode_faces(0).unwrap().len(), 319);
    bytes[0x554] = 0xc1;
    let file = FmdlFile::read(&bytes).unwrap();
    assert!(matches!(
        file.decode_faces(0),
        Err(FmdlError::FaceCount { mesh: 0 })
    ));
}

#[test]
fn out_of_range_and_mismatch_errors() {
    let file = FmdlFile::read(HIGHNECK).unwrap();
    assert!(matches!(
        file.decode_vertices(99),
        Err(FmdlError::BadReference {
            what: "mesh",
            index: 99
        })
    ));
    let mut edited = file.clone();
    assert!(matches!(
        edited.encode_faces(0, &[]),
        Err(FmdlError::VertexMismatch(_))
    ));

    let mut broken = file.clone();
    // Corrupt the datum type of the first vertex-format entry mesh 0's
    // assignment covers.
    let first = broken.mesh_format_assignments[broken.meshes[0].mesh_format_id as usize]
        .first_vertex_format_id as usize;
    broken.vertex_formats[first].datum_type = 5;
    assert!(matches!(
        broken.vertex_attributes(0),
        Err(FmdlError::UnsupportedVertexFormat { datum_type: 5, .. })
    ));
}

#[test]
fn aliased_uv_maps_must_agree() {
    // A model whose two identical uv maps share one span when written.
    let vertices = MeshVertices {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        uvs: vec![vec![[0.5, 0.5]; 3], vec![[0.5, 0.5]; 3]],
        uv_high_precision: vec![false, false],
        ..MeshVertices::default()
    };
    let mesh = Mesh {
        vertices,
        faces: vec![[0, 1, 2]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let model = Model {
        bones: Vec::new(),
        materials: vec![MaterialInstance {
            name: "mat".to_owned(),
            shader: "shader".to_owned(),
            technique: "technique".to_owned(),
            textures: Vec::new(),
            parameters: Vec::new(),
        }],
        meshes: vec![mesh],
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
    let mut file = model.to_file().unwrap();
    let attributes = file.vertex_attributes(0).unwrap();
    let uvs: Vec<&VertexAttribute> = attributes
        .iter()
        .filter(|attribute| uv_index(attribute.datum_type).is_some())
        .collect();
    assert_eq!(uvs.len(), 2);
    assert_ne!(uvs[0].datum_type, uvs[1].datum_type);
    assert_eq!(uvs[0].offset, uvs[1].offset);

    // Changing only the first map cannot be stored: both share a span.
    let mut changed = model.meshes[0].vertices.clone();
    changed.uvs[0][0] = [9.0, 9.0];
    let before = file.buffer.clone().unwrap();
    assert!(matches!(
        file.encode_vertices(0, &changed),
        Err(FmdlError::VertexMismatch(
            "uv maps that share storage differ"
        ))
    ));
    assert_eq!(file.buffer.as_deref(), Some(before.as_slice()));

    // Changing both identically writes through; decode shows it.
    let mut changed = model.meshes[0].vertices.clone();
    changed.uvs[0][0] = [9.0, 9.0];
    changed.uvs[1][0] = [9.0, 9.0];
    file.encode_vertices(0, &changed).unwrap();
    let decoded = file.decode_vertices(0).unwrap();
    assert_eq!(decoded.uvs[0][0], [9.0, 9.0]);
    assert_eq!(decoded.uvs[1][0], [9.0, 9.0]);
}

// -0.0 and +0.0 compare equal but store different bytes: editing one
// of two shared maps to -0.0 is a difference, so the aliased-map
// guard refuses it.
#[test]
fn a_minus_zero_edit_breaks_the_alias() {
    let vertices = MeshVertices {
        positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        uvs: vec![vec![[0.0, 0.0]; 3], vec![[0.0, 0.0]; 3]],
        uv_high_precision: vec![true, true],
        ..MeshVertices::default()
    };
    let mesh = Mesh {
        vertices,
        faces: vec![[0, 1, 2]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let model = Model {
        bones: Vec::new(),
        materials: vec![MaterialInstance {
            name: "mat".to_owned(),
            shader: "shader".to_owned(),
            technique: "technique".to_owned(),
            textures: Vec::new(),
            parameters: Vec::new(),
        }],
        meshes: vec![mesh],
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
    let mut file = model.to_file().unwrap();
    let mut changed = model.meshes[0].vertices.clone();
    changed.uvs[1][0] = [-0.0, 0.0];
    assert!(matches!(
        file.encode_vertices(0, &changed),
        Err(FmdlError::VertexMismatch(
            "uv maps that share storage differ"
        ))
    ));
}

#[test]
fn encode_vertices_and_faces_write_every_attribute() {
    // Every attribute the format carries — normals, tangents, colors,
    // weights, indices and uv maps at both precisions — changed, plus
    // new faces: an encoder that skips an arm or swaps face lanes fails
    // the decode below. Half-stored values stay exact in half.
    let mut vertices = MeshVertices {
        positions: vec![
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [1.0, 1.0, 0.0],
            [0.0, 1.0, 0.0],
        ],
        normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 4]),
        tangents: Some(vec![[1.0, 0.0, 0.0, 1.0]; 4]),
        colors: Some(vec![[255, 128, 64, 255]; 4]),
        uvs: vec![
            vec![[0.0, 0.0], [0.5, 0.0], [1.0, 0.0], [0.0, 1.0]],
            vec![[0.25, 0.75], [0.5, 0.75], [0.75, 0.75], [0.25, 1.0]],
        ],
        uv_high_precision: vec![true, false],
        bone_weights: Some(vec![[255, 0, 0, 0]; 4]),
        bone_indices: Some(vec![[0, 0, 0, 0]; 4]),
    };
    let mut model = one_mesh_model(vertices.clone());
    model.meshes[0].faces = vec![[0, 1, 2], [0, 2, 3], [1, 3, 2]];
    let mut file = FmdlFile::read(&model.to_file().unwrap().write()).unwrap();
    assert_eq!(file.decode_vertices(0).unwrap(), vertices);

    vertices.positions = vec![
        [1.0, 0.0, 0.0],
        [1.0, 1.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
    ];
    vertices.normals = Some(vec![[0.0, 1.0, 0.0, 1.0]; 4]);
    vertices.tangents = Some(vec![[0.0, 1.0, 0.0, -1.0]; 4]);
    vertices.colors = Some(vec![[0, 255, 128, 64]; 4]);
    vertices.uvs[0] = vec![[0.1, 0.2], [0.3, 0.4], [0.5, 0.6], [0.7, 0.8]];
    vertices.uvs[1] = vec![[0.5, 0.25], [0.75, 0.5], [1.0, 0.75], [0.25, 1.0]];
    vertices.bone_weights = Some(vec![[128, 127, 0, 0]; 4]);
    vertices.bone_indices = Some(vec![[1, 0, 0, 0]; 4]);
    let faces = vec![[0, 1, 3], [2, 3, 1], [0, 2, 1]];

    file.encode_vertices(0, &vertices).unwrap();
    file.encode_faces(0, &faces).unwrap();
    assert_eq!(file.decode_vertices(0).unwrap(), vertices);
    assert_eq!(file.decode_faces(0).unwrap(), faces);
}
