use super::*;

#[test]
fn cap_imports_on_the_pes17_skeleton() {
    let imported = model_to_ir(&model(CAP_M), &set(CAP_T)).expect("import");
    let model = &imported.model;
    // The file order was already parent-first.
    assert_eq!(
        model
            .bones
            .iter()
            .map(|bone| bone.name.as_str())
            .collect::<Vec<_>>(),
        [
            "sk_shoulder_l",
            "sk_upperarm_l",
            "dsk_deltoid_l",
            "dsk_upperarm_long_l"
        ]
    );
    // `dsk_deltoid_l` under `sk_shoulder_l`; `dsk_upperarm_long_l`'s render parent
    // `dsk_upperarm_l` is absent, so it is a root.
    assert_eq!(model.bones[2].parent, Some(0));
    assert_eq!(model.bones[3].parent, None);
    let body = &crate::skeletons::skeletons(PesVersion::Pes17).body;
    for bone in &model.bones {
        let template = body.bone(&bone.name).expect("template bone");
        assert!(
            bone.matrix.max_component_delta(&template.matrix) < 2e-5,
            "{}",
            bone.name
        );
    }
    let material = &model.materials[0];
    assert_eq!(material.family, MaterialFamily::Shaded);
    assert_eq!(material.two_sided, None);
    assert_eq!(material.transparent, None);
    assert_eq!(
        imported.findings,
        vec![Finding {
            code: "native_field_dropped",
            subject: Subject::Mesh(0),
            detail: "tags".to_string(),
        }]
    );
}

#[test]
fn a_bone_listed_before_its_parent_moves_after_it() {
    let input = pes_model(
        vec!["dsk_forearm_l", "dsk_forearm_t_l"],
        pes_mesh(vec![0, 1]),
    );
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    let bones = &imported.model.bones;
    assert_eq!(bones[0].name, "dsk_forearm_t_l");
    assert_eq!(bones[0].parent, None);
    assert_eq!(bones[1].name, "dsk_forearm_l");
    assert_eq!(bones[1].parent, Some(0));
    assert_eq!(imported.model.meshes[0].bone_group, [1, 0]);
    assert_eq!(
        imported.model.meshes[0].vertices.bone_indices,
        Some(vec![[0, 1, 0, 0]])
    );
}

#[test]
fn a_bound_material_without_a_definition_is_an_error() {
    let mut input = pes_model(vec!["sk_belly"], pes_mesh(vec![0]));
    input.materials = vec!["nope".to_string()];
    let empty = mtl::MaterialSet {
        materials: vec![],
        style: mtl::MtlStyle::default(),
    };
    let Err(ConvertError::MaterialUndefined(name)) = model_to_ir(&input, &empty) else {
        panic!("expected MaterialUndefined")
    };
    assert_eq!(name, "nope");
}

#[test]
fn a_bone_group_past_the_bone_table_is_an_error() {
    let input = pes_model(vec!["sk_belly", "sk_chest"], pes_mesh(vec![0, 5]));
    let Err(ConvertError::PesModel(::pes_model::format::ModelError::BadReference { what, offset })) =
        model_to_ir(&input, &mtl_of("mat", "Basic_C"))
    else {
        panic!("expected BadReference")
    };
    assert_eq!(what, "bone");
    assert_eq!(offset, 5);
}

#[test]
fn dropped_fields_report_each_field() {
    let mut mesh = pes_mesh(vec![0, 1]);
    mesh.lower_lods = vec![vec![[0, 0, 0]]];
    mesh.tags = vec![(1, "part".to_string())];
    mesh.order = 3;
    let input = pes_model(vec!["sk_belly", "sk_chest"], mesh);
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert_eq!(
        imported.findings,
        vec![
            Finding {
                code: "native_field_dropped",
                subject: Subject::Mesh(0),
                detail: "lower_lods".to_string(),
            },
            Finding {
                code: "native_field_dropped",
                subject: Subject::Mesh(0),
                detail: "tags".to_string(),
            },
            Finding {
                code: "native_field_dropped",
                subject: Subject::Mesh(0),
                detail: "order".to_string(),
            },
        ]
    );
}

#[test]
fn a_nonzero_flags_field_reports_native_field_dropped() {
    // `flags` is 0 in every shipped file; a file carrying another value loses
    // it, and the loss is reported.
    let mut input = pes_model(vec!["sk_belly", "sk_chest"], pes_mesh(vec![0, 1]));
    input.flags = 1;
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert_eq!(
        imported.findings,
        vec![Finding {
            code: "native_field_dropped",
            subject: Subject::Model,
            detail: "flags".to_string(),
        }]
    );
}

#[test]
fn a_group_that_stays_split_imports_without_its_marker() {
    let component = |header: &str, offset: usize, count: usize, faces: usize| {
        let mut mesh = pes_mesh(vec![]);
        mesh.extension_headers = vec![header.to_string()];
        mesh.vertices = ::pes_model::format::MeshVertices {
            positions: (0..count)
                .map(|index| [(offset + index) as f32, 0.0, 0.0])
                .collect(),
            normals: None,
            tangents: None,
            bitangents: None,
            colors: None,
            uvs: vec![],
            bone_indices: None,
            bone_weights: None,
            bone_weight_width: 4,
        };
        mesh.faces = (0..faces)
            .map(|face| {
                [
                    (3 * face) as u16,
                    (3 * face + 1) as u16,
                    (3 * face + 2) as u16,
                ]
            })
            .collect();
        mesh.bounds = ::pes_model::format::BoundingBox::of(&mesh.vertices.positions);
        mesh
    };
    // Two components referencing 70000 distinct vertices: u16 faces cannot
    // index the combined mesh, so the decode keeps the group split. The
    // second one's marker is in another case and spacing, which name the
    // same group.
    let mut input = pes_model(vec![], component("Split-Mesh: 1", 0, 40000, 13333));
    input
        .meshes
        .push(component(" split-mesh : 1", 40000, 30000, 10000));
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert_eq!(imported.model.meshes.len(), 2);
    assert_eq!(imported.model.mesh_groups.len(), 2);
    for mesh in &imported.model.meshes {
        assert!(mesh.extension_headers.is_empty());
    }
    // Export and re-import keep working.
    let exported = ir_to_model(&imported.model).expect("export");
    model_to_ir(&exported.model, &exported.mtl).expect("reimport");
}

#[test]
fn imported_mesh_groups_are_visible() {
    // A `.model` has no group visibility field: a converted group is
    // visible, the value an FMDL export carries through.
    let input = pes_model(vec!["sk_belly"], pes_mesh(vec![0]));
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert_eq!(imported.model.mesh_groups.len(), 1);
    assert!(imported.model.mesh_groups[0].visible);
}

#[test]
fn states_reach_the_canonical_flags() {
    // `two_sided`/`transparent` come from the material's state entries.
    let mut mtl = mtl_of("mat", "Basic_C");
    mtl.materials[0].entries = vec![
        mtl::MaterialEntry::State(mtl::State {
            name: "twosided".to_string(),
            value: 1,
        }),
        mtl::MaterialEntry::State(mtl::State {
            name: "alphablend".to_string(),
            value: 1,
        }),
    ];
    let input = pes_model(vec!["sk_belly"], pes_mesh(vec![0, 0]));
    let imported = model_to_ir(&input, &mtl).expect("import");
    assert_eq!(imported.model.materials[0].two_sided, Some(true));
    assert_eq!(imported.model.materials[0].transparent, Some(true));
}

#[test]
fn a_second_sampler_for_one_role_stays_native() {
    // The first `DiffuseMap` wins the canonical Base role; a second sampler
    // mapping to the same role is a native one.
    let mut mtl = mtl_of("mat", "Basic_C");
    mtl.materials[0].entries = vec![
        sampler("DiffuseMap", "a.dds"),
        sampler("DiffuseMap", "b.dds"),
        sampler("NormalMap", "n.dds"),
    ];
    let input = pes_model(vec!["sk_belly"], pes_mesh(vec![0, 0]));
    let imported = model_to_ir(&input, &mtl).expect("import");
    let material = &imported.model.materials[0];
    assert_eq!(
        material.textures,
        vec![(TextureRole::Base, 0), (TextureRole::Normal, 2)]
    );
    assert_eq!(
        material.prefox.as_ref().expect("prefox").textures,
        vec![("DiffuseMap".to_string(), 0)]
    );
}

#[test]
fn a_texture_path_two_materials_share_is_one_texture() {
    // Both bound materials' `DiffuseMap`s name the same (directory, file):
    // one IR texture, and both canonical bindings index it.
    let mut mtl = mtl_of("mat", "Basic_C");
    mtl.materials[0].entries = vec![sampler("DiffuseMap", "./shared.dds")];
    mtl.materials.push(mtl::Material {
        name: "mat2".to_string(),
        shader: "Basic_C".to_string(),
        entries: vec![sampler("DiffuseMap", "./shared.dds")],
    });
    let mut input = pes_model(vec!["sk_belly"], pes_mesh(vec![0, 0]));
    input.materials.push("mat2".to_string());
    let mut second = pes_mesh(vec![0, 0]);
    second.material = 1;
    input.meshes.push(second);
    let imported = model_to_ir(&input, &mtl).expect("import");
    assert_eq!(
        imported
            .model
            .textures
            .iter()
            .map(|texture| (texture.directory.as_str(), texture.file_name.as_str()))
            .collect::<Vec<_>>(),
        [("./", "shared.dds")]
    );
    assert_eq!(
        imported.model.materials[0].textures,
        vec![(TextureRole::Base, 0)]
    );
    assert_eq!(
        imported.model.materials[1].textures,
        vec![(TextureRole::Base, 0)]
    );
}

#[test]
fn a_stored_weight_width_is_kept() {
    // `synthesized` is indices-without-weights only; a stored column keeps
    // its own width.
    let mut mesh = pes_mesh(vec![0, 0]);
    mesh.vertices.bone_weight_width = 2;
    mesh.vertices.bone_weights = Some(vec![[1.0, 0.0, 0.0, 0.0]]);
    mesh.vertices.bone_indices = Some(vec![[0, 0, 0, 0]]);
    let input = pes_model(vec!["sk_belly"], mesh);
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert_eq!(imported.model.meshes[0].vertices.bone_weight_width, Some(2));
}

#[test]
fn a_weighted_slot_past_the_group_drops_and_reports() {
    // The stale weighted index drops, the rest of the row renormalizes,
    // and the drop is a finding.
    let input = pes_model(vec!["sk_belly"], pes_mesh(vec![0]));
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert_eq!(
        imported.model.meshes[0].vertices.bone_weights,
        Some(vec![[1.0, 0.0, 0.0, 0.0]])
    );
    assert_eq!(
        imported
            .findings
            .iter()
            .filter(|finding| finding.code == "bone_slot_dropped")
            .map(|finding| finding.detail.as_str())
            .collect::<Vec<_>>(),
        ["1"]
    );
}

#[test]
fn an_ordinary_extension_header_survives_import() {
    // Only the vertex-loop marker and Split-Mesh headers are stripped.
    let mut mesh = pes_mesh(vec![0, 0]);
    mesh.extension_headers = vec!["Custom-Header: value".to_string()];
    let input = pes_model(vec!["sk_belly"], mesh);
    let imported = model_to_ir(&input, &mtl_of("mat", "Basic_C")).expect("import");
    assert!(
        imported.model.meshes[0]
            .extension_headers
            .contains("Custom-Header: value")
    );
}
