use super::super::combine;
use super::*;

// S16: a combined mesh can name more bones than the u8 slot field holds.
#[test]
fn combine_past_256_bones_overflows() {
    let skinned_vertex = |slot: u8| {
        let mut vertices = MeshVertices::default();
        vertices.positions.push([0.0; 3]);
        vertices.bone_weights = Some(vec![[255, 0, 0, 0]]);
        vertices.bone_indices = Some(vec![[slot, 0, 0, 0]]);
        vertices
    };
    let component = |bones: std::ops::Range<usize>, vertices| Mesh {
        vertices,
        faces: Vec::new(),
        bone_group: bones.collect(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    // Component A uses model bones 0..256; B uses bone 256. Their union
    // needs 257 slots — one past the u8 bone index.
    let a = component(
        0..256,
        (0..256).fold(MeshVertices::default(), |mut vertices, slot| {
            vertices.positions.push([slot as f32, 0.0, 0.0]);
            vertices
                .bone_weights
                .get_or_insert_with(Vec::new)
                .push([255, 0, 0, 0]);
            vertices
                .bone_indices
                .get_or_insert_with(Vec::new)
                .push([slot as u8, 0, 0, 0]);
            vertices
        }),
    );
    let b = component(256..257, skinned_vertex(0));
    let group = MeshGroup {
        name: "split-mesh".to_owned(),
        parent: Some(0),
        meshes: vec![0, 1],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    // Not one mesh: `decode` keeps such a group split.
    assert!(matches!(
        combine::combine(&[a, b], &group),
        Err(FmdlError::SplitIncompatible(_))
    ));
}

// S17: components with different attribute sets cannot combine.
#[test]
fn combine_rejects_mismatched_layouts() {
    let group = MeshGroup {
        name: "split-mesh".to_owned(),
        parent: Some(0),
        meshes: vec![0, 1],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    for mutate in [
        (|mesh: &mut Mesh| mesh.vertices.normals = None) as fn(&mut Mesh),
        |mesh| mesh.vertices.tangents = None,
        |mesh| mesh.vertices.colors = None,
        |mesh| mesh.vertices.uv_high_precision = vec![true],
    ] {
        let with_normals = grid(4, 4, 0);
        let mut without = grid(4, 4, 0);
        mutate(&mut without);
        assert!(matches!(
            combine::combine(&[with_normals, without], &group),
            Err(FmdlError::SplitIncompatible("vertex layouts disagree"))
        ));
    }
}

// A combined mesh keeps the emission order when every referenced index
// fits u16: a loose loop stays right after its owner.
#[test]
fn combine_keeps_loose_loops_next_to_their_owners() {
    // [A0, A1, B, C] where A1 is an unreferenced loop of A0 (same position,
    // later uv); the face references A0, B, C.
    let component = Mesh {
        vertices: MeshVertices {
            positions: vec![[0.0; 3], [0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; 4]),
            tangents: None,
            colors: None,
            uvs: vec![vec![[0.0, 0.0], [1.0, 0.0], [0.0, 0.0], [0.0, 0.0]]],
            uv_high_precision: vec![true],
            bone_weights: None,
            bone_indices: None,
        },
        faces: vec![[0, 2, 3]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let group = MeshGroup {
        name: SPLIT_GROUP_NAME.to_owned(),
        parent: Some(0),
        meshes: vec![0],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    let combined = combine::combine(&[component], &group).unwrap();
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
        vertices: MeshVertices {
            positions: (0..count).map(|index| [index as f32, 0.0, 0.0]).collect(),
            normals: Some(vec![[0.0, 0.0, 1.0, 0.0]; count]),
            tangents: None,
            colors: None,
            uvs: vec![vec![[0.0, 0.0]; count]],
            uv_high_precision: vec![true],
            bone_weights: None,
            bone_indices: None,
        },
        // Vertices 1 and 3..=65534 are loose; 65535 is the largest
        // referenced index and still fits u16.
        faces: vec![[0, 2, 65535]],
        bone_group: Vec::new(),
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let group = MeshGroup {
        name: SPLIT_GROUP_NAME.to_owned(),
        parent: Some(0),
        meshes: vec![0],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    let combined = combine::combine(std::slice::from_ref(&component), &group).unwrap();
    assert_eq!(combined.vertices.positions, component.vertices.positions);
    assert_eq!(combined.faces, vec![[0, 2, 65535]]);
}

// Two components of one split group can each hold a vertex at the same
// position with the same bone mapping but different uvs — the group
// need not come from this crate's own split — and combine must keep
// them as two vertices, not weld the seam shut.
#[test]
fn combine_keeps_coincident_vertices_with_different_uvs_apart() {
    let component = |uv: [f32; 2]| Mesh {
        vertices: MeshVertices {
            positions: vec![[0.0; 3]],
            uvs: vec![vec![uv]],
            uv_high_precision: vec![true],
            bone_weights: Some(vec![[255, 0, 0, 0]]),
            bone_indices: Some(vec![[0, 0, 0, 0]]),
            ..MeshVertices::default()
        },
        faces: Vec::new(),
        bone_group: vec![0],
        material: 0,
        alpha_flags: 0,
        shadow_flags: 0,
        has_antiblur_meshes: false,
        is_antiblur_mesh: false,
        custom_bounding_box: None,
    };
    let group = MeshGroup {
        name: SPLIT_GROUP_NAME.to_owned(),
        parent: Some(0),
        meshes: vec![0, 1],
        bounding_box: None,
        visible: true,
        split_mesh_group: true,
    };
    let combined =
        combine::combine(&[component([0.0, 0.0]), component([1.0, 0.0])], &group).unwrap();
    assert_eq!(combined.vertices.positions, vec![[0.0; 3], [0.0; 3]]);
    assert_eq!(combined.vertices.uvs[0], vec![[0.0, 0.0], [1.0, 0.0]]);
}
