use super::*;

#[test]
fn maxfilter_round_trips() {
    // `community_maxfilter.mtl`'s `fox_eyeOcclusion_mat` is the one sampler in
    // the fixture carrying `maxfilter`; it survives `.model -> IR -> .model`.
    let mut model = pes_model(vec!["sk_belly"], pes_mesh(vec![0]));
    model.materials[0] = "fox_eyeOcclusion_mat".to_string();
    let ir = model_to_ir(&model, &set(MAXFILTER_T))
        .expect("import")
        .model;
    let exported = ir_to_model(&ir).expect("export");
    let material = &exported.mtl.materials[0];
    let sampler = material
        .entries
        .iter()
        .find_map(|entry| match entry {
            mtl::MaterialEntry::Sampler(sampler) if sampler.name == "DiffuseMap" => Some(sampler),
            _ => None,
        })
        .expect("DiffuseMap");
    assert_eq!(sampler.maxfilter, Some(mtl::Filter::Linear));
}

#[test]
fn pes_model_round_trip() {
    for (model_bytes, mtl_bytes, konami) in [
        (CAP_M, CAP_T, true),
        (CARD_M, CARD_T, true),
        (GLASSES_M, GLASSES_T, true),
        (CARDHEAD_M, CARDHEAD_T, false),
    ] {
        let input = model(model_bytes);
        let input_mtl = set(mtl_bytes);
        let imported = model_to_ir(&input, &input_mtl).expect("import");
        let exported = ir_to_model(&imported.model).expect("export");
        let expected = expected(&input);

        assert_eq!(
            exported
                .model
                .bones
                .iter()
                .map(|bone| bone.name.as_str())
                .collect::<Vec<_>>(),
            expected
                .bones
                .iter()
                .map(|bone| bone.name.as_str())
                .collect::<Vec<_>>()
        );
        for (got, want) in exported.model.bones.iter().zip(&expected.bones) {
            assert!(
                Affine(got.matrix).max_component_delta(&Affine(want.matrix)) < 1e-5,
                "{}",
                got.name
            );
        }
        assert_eq!(exported.model.materials, expected.materials);
        assert_eq!(exported.model.meshes.len(), expected.meshes.len());
        for (index, (got, want)) in exported
            .model
            .meshes
            .iter()
            .zip(&expected.meshes)
            .enumerate()
        {
            assert_eq!(got.vertices, want.vertices, "mesh {index}");
            assert_eq!(got.faces, want.faces, "mesh {index}");
            assert!(got.lower_lods.is_empty(), "mesh {index}");
            assert_eq!(got.bone_group, want.bone_group, "mesh {index}");
            assert_eq!(got.material, want.material, "mesh {index}");
            assert!(got.tags.is_empty(), "mesh {index}");
            assert_eq!(got.order, 0, "mesh {index}");
            assert!(got.editor_data.is_empty(), "mesh {index}");
            assert_eq!(
                got.extension_headers, want.extension_headers,
                "mesh {index}"
            );
            if konami {
                assert_eq!(got.name, Some(format!("mesh_{index}")), "mesh {index}");
            } else {
                assert_eq!(got.name, want.name, "mesh {index}");
            }
            assert_eq!(got.bounds, want.bounds, "mesh {index}");
        }
        assert_eq!(exported.model.extension_headers, expected.extension_headers);
        assert_eq!(exported.model.flags, 0);
        assert_eq!(
            exported.model.lod,
            ::pes_model::format::LodRecord::for_levels(0)
        );
        assert_eq!(exported.model.bounds, expected.bounds);

        // The `.mtl`: the input's definitions filtered to the bound names in model
        // order, compared per entry kind (the export regroups to samplers, states,
        // vectors — Konami's majority order).
        let want: Vec<&mtl::Material> = input
            .materials
            .iter()
            .map(|name| {
                input_mtl
                    .materials
                    .iter()
                    .find(|material| material.name == *name)
                    .expect("bound material")
            })
            .collect();
        assert_eq!(exported.mtl.materials.len(), want.len());
        for (got, want) in exported.mtl.materials.iter().zip(want) {
            assert_eq!(got.name, want.name);
            assert_eq!(got.shader, want.shader);
            for kind in 0..3 {
                assert_eq!(
                    of_kind(&got.entries, kind),
                    of_kind(&want.entries, kind),
                    "{} kind {kind}",
                    got.name
                );
            }
        }
        assert_eq!(exported.mtl.style, mtl::MtlStyle::default());
    }
}

#[test]
fn pes_model_round_trip_findings() {
    // cap: one Konami tag dropped.
    let imported = model_to_ir(&model(CAP_M), &set(CAP_T)).expect("import");
    assert_eq!(
        imported.findings,
        vec![Finding {
            code: "native_field_dropped",
            subject: Subject::Mesh(0),
            detail: "tags".to_string(),
        }]
    );
    assert_eq!(
        ir_to_model(&imported.model).expect("export").findings,
        Vec::<Finding>::new()
    );
    // card: nothing to report.
    let imported = model_to_ir(&model(CARD_M), &set(CARD_T)).expect("import");
    assert_eq!(imported.findings, Vec::<Finding>::new());
    assert_eq!(
        ir_to_model(&imported.model).expect("export").findings,
        Vec::<Finding>::new()
    );
    // glasses: `Accessory` is no shader rule's name; both meshes carry Konami tags.
    let imported = model_to_ir(&model(GLASSES_M), &set(GLASSES_T)).expect("import");
    assert_eq!(
        imported.findings,
        vec![
            Finding {
                code: "material_family_approximated",
                subject: Subject::Material(1),
                detail: "glasses_02C".to_string(),
            },
            Finding {
                code: "native_field_dropped",
                subject: Subject::Mesh(0),
                detail: "tags".to_string(),
            },
            Finding {
                code: "native_field_dropped",
                subject: Subject::Mesh(1),
                detail: "tags".to_string(),
            },
        ]
    );
    assert_eq!(
        ir_to_model(&imported.model).expect("export").findings,
        Vec::<Finding>::new()
    );
    // card head: nothing to report.
    let imported = model_to_ir(&model(CARDHEAD_M), &set(CARDHEAD_T)).expect("import");
    assert_eq!(imported.findings, Vec::<Finding>::new());
    assert_eq!(
        ir_to_model(&imported.model).expect("export").findings,
        Vec::<Finding>::new()
    );
}
