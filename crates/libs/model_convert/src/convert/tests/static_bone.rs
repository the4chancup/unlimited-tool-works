use super::*;

#[test]
fn unskinned_mesh_gets_the_static_bone() {
    let ir = unskinned_ir();
    let exported = crate::formats::fmdl::ir_to_fmdl(&ir).expect("export");
    assert_eq!(
        exported
            .model
            .bones
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        ["static"]
    );
    assert_eq!(exported.model.bones[0].world_position, [0.2, 0.0, 0.0, 1.0]);
    assert_eq!(exported.model.bones[0].local_position, [0.0; 4]);
    assert_eq!(exported.model.meshes[0].bone_group, vec![0]);
    assert_eq!(
        exported.model.meshes[0].vertices.bone_weights,
        Some(vec![[255, 0, 0, 0]; 3])
    );
    let skl = exported.skl.expect("an SKL for the unknown bone");
    assert_eq!(skl.bones.len(), 1);
    assert_eq!(skl.bones[0].name, "static");
    assert_eq!(
        skl.bones[0].rotation,
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]
    );
    assert_eq!(skl.bones[0].translation, [0.0; 3]);
    assert_eq!(
        codes(&exported.findings),
        vec![
            (
                "dummy_texture_added",
                Subject::Material(0),
                "NormalMap_Tex_NRM"
            ),
            (
                "dummy_texture_added",
                Subject::Material(0),
                "SpecularMap_Tex_LIN"
            ),
            ("static_bone_added", Subject::Mesh(0), ""),
        ]
    );

    // The SKL passed back gives the bind pose; nothing is unknown.
    let Imported { model, findings } =
        crate::formats::fmdl::fmdl_to_ir(&exported.model, Some(&skl)).expect("import");
    assert_eq!(findings, vec![]);
    let mesh = &model.meshes[0];
    assert_eq!(model.bones[0].name, "static");
    assert_eq!(mesh.bone_group, vec![0]);
    assert_eq!(
        mesh.vertices.bone_weights,
        Some(vec![[1.0, 0.0, 0.0, 0.0]; 3])
    );
}

#[test]
fn an_existing_static_bone_is_reused() {
    // The same IR plus a bone already named `static`: the unskinned mesh
    // binds to it rather than gaining a second `static` bone.
    let mut ir = unskinned_ir();
    ir.bones.push(crate::ir::Bone {
        name: "static".to_string(),
        parent: None,
        matrix: Affine::IDENTITY,
        global_position: None,
        local_position: None,
        bounding_box: None,
    });
    let exported = crate::formats::fmdl::ir_to_fmdl(&ir).expect("export");
    assert_eq!(
        exported
            .model
            .bones
            .iter()
            .filter(|b| b.name == "static")
            .count(),
        1
    );
    assert_eq!(exported.model.meshes[0].bone_group, vec![0]);
    assert_eq!(
        exported.model.meshes[0].vertices.bone_weights,
        Some(vec![[255, 0, 0, 0]; 3])
    );
}
