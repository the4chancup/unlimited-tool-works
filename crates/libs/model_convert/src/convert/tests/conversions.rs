use super::*;

#[test]
fn a_converted_face_carries_its_own_skf_pose_in_the_skl_it_writes() {
    // The tracer's face sits up to 0.041 off the face table on its `skf_*` bones. Converted
    // for PES 21 they are not re-bound, and the export writes an SKL for them, since a
    // bone off the template's pose needs one for a reimport not to assume the template
    // (`formats/fmdl/export.rs`): the eyelid's SKL pose is the face's own.
    let NativeModelBundle::PreFox { model: source, .. } = prefox(TRACER_FACE_M, TRACER_FACE_T)
    else {
        unreachable!()
    };
    let source_pose = Affine(
        source
            .bones
            .iter()
            .find(|bone| bone.name == "skf_eyelid_b_l")
            .expect("skf_eyelid_b_l")
            .matrix,
    )
    .inverse()
    .expect("invertible");
    let Converted { bundle, .. } =
        convert(prefox(TRACER_FACE_M, TRACER_FACE_T), PesVersion::Pes21).expect("convert");
    // The bundle it wrote is already native to PES21: the `skf_*` bones' own
    // poses take no part in the pre-check, and nothing else differs.
    assert!(!needs_conversion(&bundle, PesVersion::Pes21));
    let NativeModelBundle::Fox { skl, .. } = bundle else {
        unreachable!()
    };
    let skl = skl.expect("a face off the template's skf_* pose writes an SKL");
    let eyelid = skl
        .bones
        .iter()
        .find(|bone| bone.name == "skf_eyelid_b_l")
        .expect("skf_eyelid_b_l in the SKL");
    let written = Affine::from_rotation_translation(eyelid.rotation, eyelid.translation);
    assert_eq!(bone_moved(&source_pose, &written), Some(false));
    let table = skeletons(PesVersion::Pes21)
        .face
        .bone("skf_eyelid_b_l")
        .expect("table")
        .matrix;
    assert_eq!(bone_moved(&table, &written), Some(true));
}

#[test]
fn prefox_to_fox_goes_through_the_ir() {
    let converted = convert(prefox(CAP_M, CAP_T), PesVersion::Pes21).expect("convert");
    let NativeModelBundle::Fox { model, skl } = converted.bundle else {
        panic!("expected a Fox bundle");
    };
    assert_eq!(
        model
            .bones
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        [
            "sk_shoulder_l",
            "sk_upperarm_l",
            "dsk_deltoid_l",
            "dsk_upperarm_long_l",
        ]
    );
    assert!(skl.is_none(), "every bone is in PES21's tables");
    assert_eq!(
        codes(&converted.findings),
        [
            ("native_field_dropped", Subject::Mesh(0), "tags"),
            ("skeleton_retargeted", Subject::Model, "1"),
            (
                "material_parameter_dropped",
                Subject::Material(0),
                "SpecularColor"
            ),
            (
                "material_parameter_dropped",
                Subject::Material(0),
                "Shininess"
            ),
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
            ("vertex_bitangents_dropped", Subject::Mesh(0), ""),
        ]
    );
}

#[test]
fn a_bone_moved_off_the_template_pose_writes_an_skl() {
    // PES18's `dsk_deltoid_l` pose differs from PES21's; the Fox export
    // carries it in an SKL, and the converted bundle is already native
    // to PES18 (a second conversion is a no-op).
    let converted = convert(prefox(CAP_M, CAP_T), PesVersion::Pes18).expect("convert");
    let NativeModelBundle::Fox { model, skl } = converted.bundle else {
        panic!("expected a Fox bundle");
    };
    let skl = skl.expect("a moved bone's pose must be recorded");
    assert!(skl.bones.iter().any(|bone| bone.name == "dsk_deltoid_l"));
    assert!(!needs_conversion(
        &NativeModelBundle::Fox {
            model,
            skl: Some(skl)
        },
        PesVersion::Pes18
    ));
}

#[test]
fn fox_oral_to_pes16_matches_the_legacy_reference() {
    // The fixture's one mesh is hidden, so as it is it converts to nothing; the legacy
    // converter ignored the flag, so the parity runs on the mesh unhidden.
    assert!(matches!(
        convert(fox(ORAL), PesVersion::Pes16),
        Err(ConvertError::EveryMeshHidden)
    ));
    let NativeModelBundle::Fox { mut model, skl } = fox(ORAL) else {
        unreachable!()
    };
    for mesh in &mut model.meshes {
        mesh.shadow_flags &= !crate::materials::to_fox::INVISIBLE_BIT;
    }
    let converted =
        convert(NativeModelBundle::Fox { model, skl }, PesVersion::Pes16).expect("convert");
    // The game's dummy normal and specular maps the FMDL names stand for no map, so
    // leaving them out of the `.mtl` loses nothing (no `material_texture_unused`).
    // The file's `bone_matrices` block is empty, so it is no finding.
    assert_eq!(
        codes(&converted.findings),
        vec![(
            "native_field_dropped",
            Subject::Material(0),
            "no_shadow_cast"
        )]
    );
    let NativeModelBundle::PreFox { model, mtl } = converted.bundle else {
        panic!("expected a pre-Fox bundle");
    };
    let legacy = ::pes_model::model::Model::from_file(
        &::pes_model::format::PreFoxModel::read(LEGACY_M).expect("legacy model"),
    )
    .expect("legacy from_file");
    let legacy_mtl = ::pes_model::format::mtl::MaterialSet::read(LEGACY_T).expect("legacy mtl");

    assert_eq!(
        model
            .bones
            .iter()
            .map(|b| b.name.as_str())
            .collect::<Vec<_>>(),
        ["sk_head"]
    );
    let delta = Affine(model.bones[0].matrix).max_component_delta(&Affine(legacy.bones[0].matrix));
    assert!(delta < 1e-5, "sk_head matrix delta {delta}");

    assert_eq!(model.meshes.len(), 1);
    let (ours, theirs) = (&model.meshes[0], &legacy.meshes[0]);
    assert_eq!(
        ours.vertices.positions.len(),
        theirs.vertices.positions.len()
    );
    assert_eq!(
        face_set(&ours.vertices.positions, &ours.faces),
        face_set(&theirs.vertices.positions, &theirs.faces)
    );
    let our_normals: Vec<[f32; 3]> = ours
        .vertices
        .normals
        .as_ref()
        .expect("normals")
        .iter()
        .map(|n| [n[0], n[1], n[2]])
        .collect();
    let a = vertex_multiset(
        &ours.vertices.positions,
        &our_normals,
        &ours.vertices.uvs[0],
    );
    let b = vertex_multiset(
        &theirs.vertices.positions,
        theirs.vertices.normals.as_ref().expect("normals"),
        &theirs.vertices.uvs[0],
    );
    assert_eq!(a.len(), b.len());
    for ((pa, na, ua), (pb, nb, ub)) in a.iter().zip(&b) {
        for (x, y) in pa
            .iter()
            .chain(na)
            .chain(ua)
            .zip(pb.iter().chain(nb).chain(ub))
        {
            assert!((x - y).abs() < 1e-6, "{x} vs {y}");
        }
    }

    // The material: the FMDL's Normal/Specular maps are the game's dummies, which
    // stand for no map, so the `Basic_*` ladder gives `Basic_C` with the diffuse
    // sampler alone, as the legacy wrote. The shader, the sampler names, the seven
    // states and DiffuseMap's three attributes equal the legacy's; the path is
    // excluded by design.
    let mat = mtl.materials.first().expect("a material");
    let legacy_mat = legacy_mtl.materials.first().expect("a legacy material");
    assert_eq!(mat.shader, legacy_mat.shader);
    assert_eq!(mat.shader, "Basic_C");
    fn sampler<'a>(
        m: &'a ::pes_model::format::mtl::Material,
        name: &str,
    ) -> Option<&'a ::pes_model::format::mtl::Sampler> {
        m.entries.iter().find_map(|e| match e {
            ::pes_model::format::mtl::MaterialEntry::Sampler(s) if s.name == name => Some(s),
            _ => None,
        })
    }
    let sampler_names = |m: &::pes_model::format::mtl::Material| -> Vec<String> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                ::pes_model::format::mtl::MaterialEntry::Sampler(s) => Some(s.name.clone()),
                _ => None,
            })
            .collect()
    };
    assert_eq!(sampler_names(mat), sampler_names(legacy_mat));
    let diffuse = sampler(mat, "DiffuseMap").expect("DiffuseMap");
    assert!(
        diffuse.path.ends_with("dummy_bsm.dds"),
        "DiffuseMap: {}",
        diffuse.path
    );
    let states = |m: &::pes_model::format::mtl::Material| -> BTreeSet<(String, u32)> {
        m.entries
            .iter()
            .filter_map(|e| match e {
                ::pes_model::format::mtl::MaterialEntry::State(s) => {
                    Some((s.name.clone(), s.value))
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(states(mat), states(legacy_mat));
    let (s, ls) = (
        sampler(mat, "DiffuseMap").expect("DiffuseMap"),
        sampler(legacy_mat, "DiffuseMap").expect("DiffuseMap"),
    );
    assert_eq!(s.srgb, ls.srgb);
    assert_eq!(s.minfilter, ls.minfilter);
    assert_eq!(s.magfilter, ls.magfilter);
}

#[test]
fn an_undefined_material_is_an_error_not_a_bundle() {
    let NativeModelBundle::PreFox { mut model, mtl } = prefox(CAP_M, CAP_T) else {
        unreachable!()
    };
    model.materials = vec!["nope".to_string()];
    assert!(matches!(
        convert(
            NativeModelBundle::PreFox { model, mtl },
            PesVersion::Pes15
        ),
        Err(ConvertError::MaterialUndefined(name)) if name == "nope"
    ));
}
