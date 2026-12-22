use super::*;

#[test]
fn a_name_the_mtl_cannot_carry_is_an_error() {
    // The `.mtl` is XML: a NUL-holding material name is an error, not a file
    // no reader accepts (the corrupted FMDL name tables' case).
    let mut ir = ir_over(Vertices::default(), vec![]);
    ir.materials[0].name = "bad\0name".to_string();
    assert!(matches!(
        ir_to_model(&ir),
        Err(ConvertError::MtlName(name)) if name == "bad\0name"
    ));
    // A texture path is checked the same way.
    let mut ir = ir_over(Vertices::default(), vec![]);
    ir.materials[0].textures = vec![(TextureRole::Base, 0)];
    ir.textures = vec![Texture {
        directory: "./".to_string(),
        file_name: "t\0.dds".to_string(),
    }];
    assert!(matches!(
        ir_to_model(&ir),
        Err(ConvertError::MtlName(path)) if path == "./t\0.dds"
    ));
    // And a stored sampler name.
    let mut ir = ir_over(Vertices::default(), vec![]);
    ir.materials[0].prefox = Some(PreFoxMaterial {
        shader: "Basic_C".to_string(),
        states: vec![],
        samplers: vec![("sa\0m".to_string(), Default::default())],
        textures: vec![("sa\0m".to_string(), 0)],
        parameters: vec![],
    });
    ir.textures = vec![Texture {
        directory: "./".to_string(),
        file_name: "t.dds".to_string(),
    }];
    assert!(matches!(
        ir_to_model(&ir),
        Err(ConvertError::MtlName(name)) if name == "sa\0m"
    ));
}

#[test]
fn only_the_characters_xml_cannot_hold_are_refused_in_a_name() {
    // The ends of each range XML 1.0 leaves out, then their neighbours it takes.
    for (refused, characters) in [
        (true, "\0\u{8}\u{b}\u{c}\u{e}\u{1f}\u{fffe}\u{ffff}"),
        (false, "\t\n\r \u{fffd}\u{10000}"),
    ] {
        for character in characters.chars() {
            let mut ir = ir_over(Vertices::default(), vec![]);
            let name = format!("a{character}b");
            ir.materials[0].name.clone_from(&name);
            match ir_to_model(&ir) {
                Err(ConvertError::MtlName(found)) if refused => assert_eq!(found, name),
                Ok(_) if !refused => {}
                other => panic!("{character:?}: {:?}", other.map(|exported| exported.mtl)),
            }
        }
    }
}

#[test]
fn fox_ir_exports_to_pre_fox() {
    let highneck = fmdl::fmdl_to_ir(
        &::fmdl::Model::from_file(&::fmdl::FmdlFile::read(HIGHNECK).expect("parse"))
            .expect("model"),
        None,
    )
    .expect("import");
    let exported = ir_to_model(&highneck.model).expect("export");
    assert_eq!(exported.mtl.materials.len(), 1);
    let material = &highneck.model.materials[0];
    let roles: Vec<TextureRole> = material.textures.iter().map(|(role, _)| *role).collect();
    assert_eq!(
        exported.mtl.materials[0].shader,
        to_prefox::default_shader(material.family, &roles)
    );
    // The pre-Fox resolver carries nothing of the `fox` table: the native
    // sampler and parameters it held are findings.
    assert_eq!(
        exported.findings,
        [
            Finding {
                code: "material_texture_unused",
                subject: Subject::Material(0),
                detail: "Translucent_Tex_LIN".to_string(),
            },
            Finding {
                code: "material_parameter_dropped",
                subject: Subject::Material(0),
                detail: "MatParamIndex_0".to_string(),
            },
            Finding {
                code: "material_parameter_dropped",
                subject: Subject::Material(0),
                detail: "SelfColor".to_string(),
            },
        ]
    );
}

#[test]
fn cast_shadow_and_invisible_override_the_raw_flag_bits() {
    let ir_for = |cast_shadow: Option<bool>, invisible: Option<bool>, shadow_flags| {
        let mut ir = ir_over(
            Vertices {
                positions: vec![[0.0; 3]],
                ..Vertices::default()
            },
            vec![[0, 0, 0]],
        );
        ir.materials[0].fox = Some(FoxMaterial {
            shader: "fox3ddf_blin".to_string(),
            technique: "fox3DDF_Blin".to_string(),
            alpha_flags: 0,
            shadow_flags,
            cast_shadow,
            invisible,
            base_linear: false,
            textures: vec![],
            parameters: vec![],
        });
        ir
    };
    let dropped_details = |ir: &CanonicalModel| {
        ir_to_model(ir)
            .expect("export")
            .findings
            .into_iter()
            .filter(|f| f.code == "native_field_dropped")
            .map(|f| f.detail)
            .collect::<Vec<_>>()
    };
    // The one mesh hidden leaves the export with no mesh.
    let hidden =
        |ir: &CanonicalModel| matches!(ir_to_model(ir), Err(ConvertError::EveryMeshHidden));
    // `cast_shadow = false` sets the no-shadow bit even when the raw flags
    // don't carry it; `invisible = true` sets the invisible bit.
    assert_eq!(
        dropped_details(&ir_for(Some(false), Some(false), 0)),
        ["no_shadow_cast".to_string()],
    );
    assert!(hidden(&ir_for(None, Some(true), 0)));
    assert!(hidden(&ir_for(Some(false), Some(true), 0)));
    // A set raw bit stays set when the boolean agrees with it, or says nothing.
    assert_eq!(
        dropped_details(&ir_for(Some(false), None, to_fox::NO_SHADOW_CAST_BIT)),
        ["no_shadow_cast".to_string()],
    );
    assert!(hidden(&ir_for(None, Some(true), to_fox::INVISIBLE_BIT)));
    assert!(hidden(&ir_for(None, None, to_fox::INVISIBLE_BIT)));
    // `cast_shadow = true` clears a set raw bit — the material casts shadows.
    assert_eq!(
        dropped_details(&ir_for(Some(true), None, to_fox::NO_SHADOW_CAST_BIT)),
        Vec::<String>::new(),
    );
    // `invisible = false` clears a set raw bit — the material is visible, its
    // mesh written.
    assert_eq!(
        dropped_details(&ir_for(None, Some(false), to_fox::INVISIBLE_BIT)),
        Vec::<String>::new(),
    );
    // Clearing one bit must not clobber the other.
    assert!(hidden(&ir_for(
        Some(true),
        None,
        to_fox::NO_SHADOW_CAST_BIT | to_fox::INVISIBLE_BIT
    )));
    assert_eq!(
        dropped_details(&ir_for(
            None,
            Some(false),
            to_fox::NO_SHADOW_CAST_BIT | to_fox::INVISIBLE_BIT
        )),
        ["no_shadow_cast".to_string()],
    );
}

#[test]
fn a_hidden_fox_oral_exports_nothing_and_its_shadow_bit_is_a_finding() {
    // `addon_oral`'s `shadow_flags = 131` carries both engine-only bits: its
    // one mesh is hidden, so the export has nothing to write.
    let mut oral = fmdl::fmdl_to_ir(
        &::fmdl::Model::from_file(&::fmdl::FmdlFile::read(ORAL).expect("parse")).expect("model"),
        None,
    )
    .expect("import")
    .model;
    assert!(matches!(
        ir_to_model(&oral),
        Err(ConvertError::EveryMeshHidden)
    ));
    // Unhidden, the mesh is written and the no-shadow bit, which the `.mtl`
    // has no home for, is the one flag finding.
    for material in &mut oral.materials {
        material.fox.as_mut().expect("a Fox material").invisible = Some(false);
    }
    let exported = ir_to_model(&oral).expect("export");
    let flag_details: Vec<String> = exported
        .findings
        .into_iter()
        .filter(|f| f.code == "native_field_dropped" && matches!(f.subject, Subject::Material(_)))
        .map(|f| f.detail)
        .collect();
    assert_eq!(flag_details, ["no_shadow_cast".to_string()]);
}

#[test]
fn a_hidden_mesh_is_left_out_of_the_export() {
    let mut ir = ir_over(
        Vertices {
            positions: vec![[0.0; 3]],
            ..Vertices::default()
        },
        vec![[0, 0, 0]],
    );
    // Mesh 1, on material 1 whose raw flags hide it, carries a normal `w` the
    // `.model` could not keep and a vertex far outside mesh 0's box.
    ir.meshes.push(Mesh {
        vertices: Vertices {
            positions: vec![[10.0, 10.0, 10.0]],
            normals: Some(vec![[0.0, 0.0, 1.0, 0.5]]),
            ..Vertices::default()
        },
        faces: vec![[0, 0, 0]],
        bone_group: vec![0],
        material: 1,
        extension_headers: Default::default(),
        custom_bounding_box: None,
    });
    ir.mesh_groups[0].meshes.push(1);
    ir.textures = vec![Texture {
        directory: "./".to_string(),
        file_name: "t.dds".to_string(),
    }];
    let mut hidden = ir.materials[0].clone();
    hidden.name = "hidden".to_string();
    hidden.textures = vec![(TextureRole::Metalness, 0)];
    hidden.prefox = Some(PreFoxMaterial {
        shader: "Basic_C".to_string(),
        states: vec![],
        samplers: vec![],
        textures: vec![("ExtraMap".to_string(), 0)],
        parameters: vec![],
    });
    hidden.fox = Some(FoxMaterial {
        shader: "fox3ddf_blin".to_string(),
        technique: "fox3DDF_Blin".to_string(),
        alpha_flags: 0,
        shadow_flags: to_fox::INVISIBLE_BIT | to_fox::NO_SHADOW_CAST_BIT,
        cast_shadow: None,
        invisible: None,
        base_linear: false,
        textures: vec![("FoxOnlyMap".to_string(), 0)],
        parameters: vec![("DroppedParam".to_string(), [1.0, 0.0, 0.0, 0.0])],
    });
    ir.materials.push(hidden);

    let exported = ir_to_model(&ir).expect("export");
    assert_eq!(exported.model.meshes.len(), 1);
    assert_eq!(exported.model.meshes[0].material, 0);
    // The model's box is mesh 0's alone.
    assert_eq!(exported.model.bounds.max, [0.0; 4]);
    // The hidden mesh's material stays in the model and the `.mtl`.
    assert_eq!(exported.model.materials, ["mat", "hidden"]);
    assert_eq!(exported.mtl.materials.len(), 2);
    // Nothing of the hidden mesh is reported — not its `normal_w`, and not its
    // material's no-shadow bit, dropped parameter, unused texture role, unused
    // Fox texture or defaulted sampler either: the material's meshes are all
    // left out.
    assert!(
        !exported
            .findings
            .iter()
            .any(|f| f.subject == Subject::Mesh(1) || f.subject == Subject::Material(1)),
        "{:?}",
        exported.findings
    );
}

#[test]
fn a_dropped_fox_parameter_is_a_finding() {
    // A canonical parameter is carried while a `fox`-only name drops next to
    // it: the finding names only the dropped one.
    let mut ir = ir_over(
        Vertices {
            positions: vec![[0.0; 3]],
            ..Vertices::default()
        },
        vec![[0, 0, 0]],
    );
    ir.materials[0].parameters = vec![("Shininess".to_string(), [0.5, 0.0, 0.0, 0.0])];
    ir.materials[0].fox = Some(FoxMaterial {
        shader: "fox3ddf_blin".to_string(),
        technique: "fox3DDF_Blin".to_string(),
        alpha_flags: 0,
        shadow_flags: 0,
        cast_shadow: None,
        invisible: None,
        base_linear: false,
        textures: vec![],
        parameters: vec![("SelfColor".to_string(), [1.0, 1.0, 1.0, 1.0])],
    });
    let exported = ir_to_model(&ir).expect("export");
    assert_eq!(
        exported.findings,
        [Finding {
            code: "material_parameter_dropped",
            subject: Subject::Material(0),
            detail: "SelfColor".to_string(),
        }]
    );
    // The canonical parameter rode along in the `.mtl`.
    let vectors: Vec<String> = exported.mtl.materials[0]
        .entries
        .iter()
        .filter_map(|entry| match entry {
            mtl::MaterialEntry::Vector(vector) => Some(vector.name.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(vectors, ["Shininess".to_string()]);
}

#[test]
fn a_default_valued_fox_parameter_is_not_a_finding() {
    // `MatParamIndex_0 = [0,0,0,0]` is the family's Fox default: converting
    // back to FMDL regenerates it verbatim, so its loss is silent. A
    // non-default `SelfColor` is still reported.
    let mut ir = ir_over(
        Vertices {
            positions: vec![[0.0; 3]],
            ..Vertices::default()
        },
        vec![[0, 0, 0]],
    );
    ir.materials[0].family = MaterialFamily::Shaded;
    ir.materials[0].fox = Some(FoxMaterial {
        shader: "fox3ddf_blin".to_string(),
        technique: "fox3DDF_Blin".to_string(),
        alpha_flags: 0,
        shadow_flags: 0,
        cast_shadow: None,
        invisible: None,
        base_linear: false,
        textures: vec![],
        parameters: vec![
            ("MatParamIndex_0".to_string(), [0.0, 0.0, 0.0, 0.0]),
            ("SelfColor".to_string(), [1.0, 1.0, 1.0, 1.0]),
        ],
    });
    let exported = ir_to_model(&ir).expect("export");
    assert_eq!(
        exported.findings,
        [Finding {
            code: "material_parameter_dropped",
            subject: Subject::Material(0),
            detail: "SelfColor".to_string(),
        }]
    );
}

#[test]
fn vertex_owners_come_from_the_ir_order() {
    // Vertices 1 and 2 share position and skinning, differ only in UV: one
    // topological vertex encoded as two loops.
    let ir = ir_over(
        Vertices {
            positions: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
            ],
            uvs: vec![vec![[0.0, 0.0], [0.0, 0.0], [0.5, 0.0], [0.0, 1.0]]],
            uv_high_precision: vec![false],
            bone_indices: Some(vec![[0, 0, 0, 0]; 4]),
            bone_weights: Some(vec![[1.0, 0.0, 0.0, 0.0]; 4]),
            ..Vertices::default()
        },
        vec![[0, 1, 3], [1, 2, 3]],
    );
    let exported = ir_to_model(&ir).expect("export");
    assert_eq!(exported.model.meshes.len(), 1);
    let owner =
        ::pes_model::ops::vertex_enc::decode(&exported.model.meshes[0]).expect("vertex decode");
    // The flag-gated `decode_model` returned identity owners [0, 1, 2, 3]; here
    // vertex 2 is the second loop of vertex 1.
    assert_eq!(owner, vec![0, 1, 1, 3]);
}

#[test]
fn a_non_unit_normal_or_tangent_w_reports() {
    let vertices = |normals, tangents| Vertices {
        positions: vec![[0.0; 3]; 3],
        normals,
        tangents,
        uvs: vec![vec![[0.0, 0.0]; 3]],
        uv_high_precision: vec![false],
        bone_indices: Some(vec![[0, 0, 0, 0]; 3]),
        bone_weights: Some(vec![[1.0, 0.0, 0.0, 0.0]; 3]),
        ..Vertices::default()
    };
    let finding = |detail: &str| Finding {
        code: "native_field_dropped",
        subject: Subject::Mesh(0),
        detail: detail.to_string(),
    };
    let normals = vertices(
        Some(vec![[0.0, 0.0, 1.0, 0.0]; 3]),
        Some(vec![[1.0, 0.0, 0.0, 1.0]; 3]),
    );
    assert_eq!(
        ir_to_model(&ir_over(normals, vec![[0, 1, 2]]))
            .expect("export")
            .findings,
        vec![finding("normal_w")]
    );
    let tangents = vertices(
        Some(vec![[0.0, 0.0, 1.0, 1.0]; 3]),
        Some(vec![[1.0, 0.0, 0.0, -1.0]; 3]),
    );
    assert_eq!(
        ir_to_model(&ir_over(tangents, vec![[0, 1, 2]]))
            .expect("export")
            .findings,
        vec![finding("tangent_w")]
    );
}

#[test]
fn a_stored_sampler_name_without_settings_reports() {
    // `prefox.textures` carries a sampler the `prefox.samplers` table never
    // defined: it exports with the default settings, and that is a finding.
    let mut ir = ir_over(
        Vertices {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            ..Vertices::default()
        },
        vec![[0, 1, 2]],
    );
    ir.textures = vec![Texture {
        directory: "./".to_string(),
        file_name: "t.dds".to_string(),
    }];
    ir.materials[0].prefox = Some(PreFoxMaterial {
        shader: "Basic_C".to_string(),
        states: vec![],
        samplers: vec![],
        textures: vec![("ExtraMap".to_string(), 0)],
        parameters: vec![],
    });
    let exported = ir_to_model(&ir).expect("export");
    assert_eq!(
        exported.mtl.materials[0]
            .entries
            .iter()
            .filter_map(|entry| match entry {
                mtl::MaterialEntry::Sampler(sampler) => Some(sampler.name.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>(),
        ["ExtraMap"]
    );
    assert_eq!(
        exported.findings,
        vec![Finding {
            code: "sampler_settings_defaulted",
            subject: Subject::Material(0),
            detail: "ExtraMap".to_string(),
        }]
    );
}

#[test]
fn a_canonical_role_without_a_prefox_sampler_is_reported_unused() {
    // Metalness is a canonical role pre-Fox has no sampler for: the binding
    // drops and is reported, like a `fox`-only native name but under the
    // role's own spelling.
    let mut ir = ir_over(
        Vertices {
            positions: vec![[0.0; 3]],
            ..Vertices::default()
        },
        vec![[0, 0, 0]],
    );
    ir.textures = vec![Texture {
        directory: "./".to_string(),
        file_name: "t.dds".to_string(),
    }];
    ir.materials[0].textures = vec![(TextureRole::Metalness, 0)];
    let exported = ir_to_model(&ir).expect("export");
    assert_eq!(
        exported.findings,
        vec![Finding {
            code: "material_texture_unused",
            subject: Subject::Material(0),
            detail: "Metalness".to_string(),
        }]
    );
}
