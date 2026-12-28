//! The hand auto-split of a pre-Fox face model
//! (`spec/model_conversion/hand_split.md` "Pipeline integration"): a model whose vertices
//! weigh on hand-skeleton bones is split at the wrists and each part converted for the
//! target through `model_convert`'s `convert_hand_split`, which conforms the body to the
//! body tables and each glove to its hand table — converting the whole model first would
//! leave the body's shared wrist/forearm bones on the hand pose. The face packs the
//! body in the model's place and each hand as a model of its own; the parts name
//! the material set they carry, each keeping a subset of the source's materials
//! under their names.

use model_convert::NativeModelBundle;
use model_convert::convert_hand_split;
use pes_model::format::mtl::{MaterialSet, MtlStyle};

use super::conversion::{about_material, failed, pre_fox_model_written, reported};
use super::{CompileContext, Finding, TaskFailure};

/// A model after the hand auto-split, each part written as a `.model` for `ctx.version`.
pub(super) struct SplitModel {
    /// The model without its hands; `None` when no face is left.
    pub(super) body: Option<Vec<u8>>,
    /// The left hand, when the model weighs vertices on an `skh_*_l` bone.
    pub(super) glove_l: Option<Vec<u8>>,
    /// The right hand, when the model weighs vertices on an `skh_*_r` bone.
    pub(super) glove_r: Option<Vec<u8>>,
    /// The union of the parts' material sets, each material once by name, first seen
    /// (body, then `glove_l`, then `glove_r`): what an FMDL source's parts are packed
    /// under, as a whole conversion's set would be. A `.model` source's parts keep the
    /// export's `.mtl`.
    pub(super) materials: MaterialSet,
}

/// The face model `name` (as its task's findings name it, `deep::named_on_folder`), as
/// `read` parses it (the `.model` with its `.mtl`, or the FMDL with its `.skl`), split at
/// the wrists and converted for `ctx.version` (`convert_hand_split`). The parsed forms are
/// charged to the run's memory budget at `source_len`, the source's size, while they live.
/// What the conversion reports that the member is told is noted in `findings` naming the
/// model (`reported`), but for the losses about a material of a `.model`, whose parts keep the
/// export's `.mtl`; `model_hand_split` naming the model and the gloves made (`glove_l`,
/// `glove_r` or both) is the caller's, pushed where the split's parts are packed. A model or
/// `.mtl` the split cannot read, convert or write fails the task with
/// `model_conversion_failed`, naming the model.
pub(super) fn split_face_model(
    name: &str,
    read: impl FnOnce() -> anyhow::Result<NativeModelBundle>,
    source_len: usize,
    ctx: &CompileContext,
    findings: &mut Vec<Finding>,
) -> Result<SplitModel, TaskFailure> {
    let (split, losses) = {
        // The split's model, its IR and its written parts, charged at the source's size, an
        // estimate of each form, while they are built.
        let _split_charge = ctx.budget.charge(source_len);
        let bundle = read().map_err(|error| failed(name, error))?;
        let keeps_own_mtl = match &bundle {
            NativeModelBundle::PreFox { .. } => true,
            NativeModelBundle::Fox { .. } => false,
        };
        let split =
            convert_hand_split(bundle, ctx.version).map_err(|error| failed(name, error.into()))?;
        let mut materials: Option<MaterialSet> = None;
        let mut write = |part: Option<NativeModelBundle>| -> Result<Option<Vec<u8>>, TaskFailure> {
            let Some(bundle) = part else {
                return Ok(None);
            };
            let NativeModelBundle::PreFox { model, mtl } = bundle else {
                unreachable!("the face task converts for PES 15-17, whose parts are `.model`s")
            };
            match &mut materials {
                None => materials = Some(mtl),
                Some(union) => {
                    for material in mtl.materials {
                        if !union.materials.iter().any(|m| m.name == material.name) {
                            union.materials.push(material);
                        }
                    }
                }
            }
            pre_fox_model_written(name, &model).map(Some)
        };
        let written = (
            write(split.body)?,
            write(split.glove_l)?,
            write(split.glove_r)?,
        );
        let materials = materials.unwrap_or(MaterialSet {
            materials: Vec::new(),
            style: MtlStyle::default(),
        });
        let mut losses = split.findings;
        if keeps_own_mtl {
            losses.retain(|loss| !about_material(loss));
        }
        (
            SplitModel {
                body: written.0,
                glove_l: written.1,
                glove_r: written.2,
                materials,
            },
            losses,
        )
    };
    findings.extend(losses.iter().filter_map(|loss| reported(name, loss)));
    Ok(split)
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::Arc;

    use pes_version::PesVersion;
    use pipeline::MemoryBudget;

    use super::*;
    use crate::bins::installed::InstalledPaths;
    use crate::face_xml::UndefinedLook;
    use crate::messages::Code;
    use crate::processing::EntryTarget;
    use crate::processing::conversion::{fox_bundle, pre_fox_bundle};
    use crate::templates::Templates;
    use model_convert::formats::fmdl::ir_to_fmdl;
    use model_convert::ir::{
        Bone, CanonicalModel, Material, MaterialFamily, Mesh, MeshGroup, SourceFormat, Vertices,
    };
    use model_convert::skeletons::{Skeleton, skeletons};

    /// The bytes of `tests/fixtures/hand_split/<name>`: the full-body strip as a pre-Fox pair
    /// (`tests/fixtures/hand_split/README.md`).
    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fixtures/hand_split")
                .join(name),
        )
        .unwrap()
    }

    fn parsed(bytes: &[u8]) -> pes_model::model::Model {
        pes_model::model::Model::from_file(&pes_model::format::PreFoxModel::read(bytes).unwrap())
            .unwrap()
    }

    /// Every face of `model` as its three corner positions, rotated so the smallest comes
    /// first (the winding kept), the whole list sorted.
    fn faces(model: &pes_model::model::Model) -> Vec<[[f32; 3]; 3]> {
        let mut out: Vec<[[f32; 3]; 3]> = model
            .meshes
            .iter()
            .flat_map(|mesh| {
                mesh.faces.iter().map(|face| {
                    let corners = face.map(|i| mesh.vertices.positions[usize::from(i)]);
                    let start = (0..3)
                        .min_by(|&a, &b| corners[a].partial_cmp(&corners[b]).unwrap())
                        .unwrap();
                    [
                        corners[start],
                        corners[(start + 1) % 3],
                        corners[(start + 2) % 3],
                    ]
                })
            })
            .collect();
        out.sort_by(|a, b| a.partial_cmp(b).unwrap());
        out
    }

    fn vertex_count(model: &pes_model::model::Model) -> usize {
        model
            .meshes
            .iter()
            .map(|mesh| mesh.vertices.positions.len())
            .sum()
    }

    fn context() -> CompileContext {
        context_for(PesVersion::Pes17)
    }

    fn context_for(version: PesVersion) -> CompileContext {
        CompileContext::new(
            version,
            1,
            Templates::embedded(),
            InstalledPaths::Unknown,
            EntryTarget::GamePaths {
                engine: version.engine(),
            },
            MemoryBudget::new(usize::MAX),
            false,
        )
    }

    #[test]
    fn the_fixture_splits_into_a_body_and_two_gloves_naming_the_source_s_materials() {
        let ctx = context();
        let source = fixture("body.model");
        let mtl = fixture("body.mtl");
        let mut findings = Vec::new();
        let read = || pre_fox_bundle(&source, &mtl, UndefinedLook::White);
        let split = split_face_model("body.model", read, source.len(), &ctx, &mut findings)
            .map_err(|failure| failure.context)
            .unwrap();
        let body = parsed(&split.body.unwrap());
        let glove_l = parsed(&split.glove_l.unwrap());
        let glove_r = parsed(&split.glove_r.unwrap());

        let counts = |model: &pes_model::model::Model| (vertex_count(model), faces(model).len());
        assert_eq!(counts(&body), (21, 24));
        assert_eq!(counts(&glove_l), (9, 8));
        assert_eq!(counts(&glove_r), (9, 8));
        // Every face of the source is in exactly one part.
        let mut parts: Vec<[[f32; 3]; 3]> = [&body, &glove_l, &glove_r]
            .into_iter()
            .flat_map(faces)
            .collect();
        parts.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert_eq!(parts, faces(&parsed(&source)));
        // The union material set holds each material once, `body_mat` the fixture's one.
        let names: Vec<&str> = split
            .materials
            .materials
            .iter()
            .map(|material| material.name.as_str())
            .collect();
        assert_eq!(names, ["body_mat"]);
        // The source `.mtl` defines every material a part names.
        let source_materials = parsed(&source).materials;
        for part in [&body, &glove_l, &glove_r] {
            assert!(!part.materials.is_empty());
            for material in &part.materials {
                assert!(source_materials.contains(material), "{material}");
            }
        }
    }

    #[test]
    fn a_split_model_reports_no_material_loss_and_a_split_fmdl_its_own() {
        // A shader no family rule names is a loss about a material. A `.model`'s own `.mtl` is
        // packed, whatever the conversion made of it; an FMDL's materials are the conversion's.
        // PES 15 has no `dsk_deltoid_l`, so a body weighing on it is converted.
        let ctx = context_for(PesVersion::Pes15);
        let mut model = parsed(&fixture("body.model"));
        let bone = model
            .bones
            .iter_mut()
            .find(|bone| bone.name == "sk_chest")
            .unwrap();
        "dsk_deltoid_l".clone_into(&mut bone.name);
        let source = model.to_file().unwrap().write().unwrap();
        let mut set = MaterialSet::read(&fixture("body.mtl")).unwrap();
        set.materials[0].shader = "Unknown_Shader".to_owned();
        let mtl = set.write();
        let file = fmdl::FmdlFile::read(&fixture("body.fmdl")).unwrap();
        let mut model = fmdl::Model::from_file(&file).unwrap();
        model.materials[0].shader = "unknown_shader".to_owned();
        let fmdl = model.to_file().unwrap().write();
        let codes = |name: &str, bundle: NativeModelBundle| {
            let mut findings = Vec::new();
            let Ok(_) = split_face_model(name, || Ok(bundle), 1, &ctx, &mut findings) else {
                panic!("{name} splits");
            };
            findings
                .into_iter()
                .map(|(code, _)| code)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            codes(
                "body.model",
                pre_fox_bundle(&source, &mtl, UndefinedLook::White).unwrap()
            ),
            [Code::BoneFoldedForVersion, Code::SkeletonRetargeted]
        );
        assert_eq!(
            codes("body.fmdl", fox_bundle(&fmdl, None).unwrap()),
            [Code::MaterialFamilyApproximated, Code::SkeletonRetargeted]
        );
    }

    #[test]
    fn a_model_that_does_not_read_fails_the_task_naming_it() {
        let ctx = context();
        let mtl = fixture("body.mtl");
        let mut findings = Vec::new();
        let read = || pre_fox_bundle(b"not a model", &mtl, UndefinedLook::White);
        let Err(failure) = split_face_model("body.model", read, 1, &ctx, &mut findings) else {
            panic!("a model that does not read cannot be split");
        };
        let error = pes_model::format::PreFoxModel::read(b"not a model")
            .unwrap_err()
            .to_string();
        assert_eq!(failure.code, Code::ModelConversionFailed);
        assert_eq!(
            failure.context,
            [
                ("model", "body.model".to_owned()),
                ("error", error),
                ("stage", "conversion".to_owned())
            ]
        );
        assert_eq!(findings, []);
    }

    #[test]
    fn a_model_the_split_cannot_convert_fails_the_task_naming_it() {
        let ctx = context();
        // Both files parse, so the bundle builds; the import then cannot invert the matrix of
        // the model's first bone.
        let mut model = parsed(&fixture("body.model"));
        model.bones[0].matrix = [0.0; 12];
        let source = model.to_file().unwrap().write().unwrap();
        let mut findings = Vec::new();
        let read = || pre_fox_bundle(&source, &fixture("body.mtl"), UndefinedLook::White);
        let Err(failure) = split_face_model("body.model", read, 1, &ctx, &mut findings) else {
            panic!("a model with a singular bone matrix cannot be split");
        };
        assert_eq!(failure.code, Code::ModelConversionFailed);
        assert_eq!(
            failure.context[..2],
            [
                ("model", "body.model".to_owned()),
                ("error", "bone 0's stored matrix is singular".to_owned())
            ]
        );
        assert!(findings.is_empty());
    }

    /// The four bones the hand-split test model is authored on: the left arm chain at
    /// PES 15's `body` poses and `skh_index_mcp_l` at `hand_l`'s.
    fn test_bones() -> Vec<Bone> {
        let tables = skeletons(PesVersion::Pes15);
        let pose = |table: &Skeleton, name: &str| table.bone(name).unwrap().matrix;
        [
            ("sk_upperarm_l", &tables.body),
            ("sk_forearm_l", &tables.body),
            ("sk_hand_l", &tables.body),
            ("skh_index_mcp_l", &tables.hand_l),
        ]
        .into_iter()
        .map(|(name, table)| Bone {
            name: name.to_owned(),
            parent: None,
            matrix: pose(table, name),
            global_position: None,
            local_position: None,
            bounding_box: None,
        })
        .collect()
    }

    /// A mesh on the four test bones (`bone_group` their indices), `material` its index.
    fn test_mesh(
        positions: Vec<[f32; 3]>,
        indices: Vec<[u8; 4]>,
        weights: Vec<[f32; 4]>,
        faces: Vec<[u16; 3]>,
        material: usize,
    ) -> Mesh {
        Mesh {
            vertices: Vertices {
                positions,
                bone_indices: Some(indices),
                bone_weights: Some(weights),
                bone_weight_width: Some(4),
                ..Vertices::default()
            },
            faces,
            bone_group: vec![0, 1, 2, 3],
            material,
            extension_headers: Default::default(),
            custom_bounding_box: None,
        }
    }

    /// A material with no engine tables and no parameters.
    fn material(name: &str) -> Material {
        Material {
            name: name.to_owned(),
            family: MaterialFamily::Shaded,
            two_sided: None,
            transparent: None,
            textures: vec![],
            parameters: vec![],
            fox: None,
            prefox: None,
        }
    }

    /// The three-material hand-split model as IR, `body_mat` on a body-only mesh,
    /// `glove_mat` on a glove-only one and `shared_mat` on a mesh whose faces land in
    /// both parts.
    fn three_material_model() -> CanonicalModel {
        // The shared mesh: `s`, `a`, `b` weigh on `skh_index_mcp_l` (seeds), `m` on the
        // forearm alone but adjacent to them (grown into the glove), `f`, `g` on the
        // forearm two edges out (stay the body's): `(s,a,b)` and `(s,m,a)` are glove
        // faces, `(m,f,g)` a body one.
        let shared = test_mesh(
            vec![
                [10.0, 0.0, 0.0],
                [11.0, 0.0, 0.0],
                [12.0, 0.0, 0.0],
                [13.0, 0.0, 0.0],
                [14.0, 0.0, 0.0],
                [15.0, 0.0, 0.0],
            ],
            vec![
                [3, 0, 0, 0],
                [3, 0, 0, 0],
                [2, 3, 0, 0],
                [1, 0, 0, 0],
                [1, 0, 0, 0],
                [1, 0, 0, 0],
            ],
            vec![
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ],
            vec![[0, 1, 2], [0, 3, 1], [3, 4, 5]],
            2,
        );
        // A body-only triangle on the upper arm and forearm.
        let body_only = test_mesh(
            vec![[20.0, 0.0, 0.0], [21.0, 0.0, 0.0], [20.0, 1.0, 0.0]],
            vec![[0, 1, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0]],
            vec![
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
            ],
            vec![[0, 1, 2]],
            0,
        );
        // A glove-only triangle on the finger bone.
        let glove_only = test_mesh(
            vec![[30.0, 0.0, 0.0], [31.0, 0.0, 0.0], [30.0, 1.0, 0.0]],
            vec![[3, 0, 0, 0], [3, 0, 0, 0], [3, 0, 0, 0]],
            vec![
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ],
            vec![[0, 1, 2]],
            1,
        );
        CanonicalModel {
            bones: test_bones(),
            meshes: vec![body_only, glove_only, shared],
            mesh_groups: vec![MeshGroup {
                name: "strip".to_owned(),
                parent: None,
                meshes: vec![0, 1, 2],
                visible: true,
            }],
            materials: vec![
                material("body_mat"),
                material("glove_mat"),
                material("shared_mat"),
            ],
            textures: vec![],
            extension_headers: Default::default(),
            source_format: SourceFormat::Fox,
        }
    }

    #[test]
    fn an_fmdl_source_s_union_material_set_holds_each_material_once_in_first_seen_order() {
        let ctx = context();
        // The three-material model exported as an FMDL, its `.skl` the export's.
        let exported = ir_to_fmdl(&three_material_model()).unwrap();
        let model = exported.model.to_file().unwrap().write();
        let skl = exported
            .skl
            .expect("the PES 15 poses write an `.skl`")
            .write();
        let mut findings = Vec::new();
        // The source's size is charged while the split runs: read inside the charge.
        let budget = Arc::clone(&ctx.budget);
        let mut charged = 0;
        let read = || {
            charged = budget.peak();
            fox_bundle(&model, Some(skl.as_slice()))
        };
        let split = split_face_model("body.fmdl", read, model.len(), &ctx, &mut findings)
            .map_err(|failure| failure.context)
            .unwrap();
        assert_eq!(charged, model.len());

        // The union holds each material once: the body's set (`body_mat`, `shared_mat`),
        // then `glove_l`'s new one (`glove_mat`).
        let names: Vec<&str> = split
            .materials
            .materials
            .iter()
            .map(|material| material.name.as_str())
            .collect();
        assert_eq!(names, ["body_mat", "shared_mat", "glove_mat"]);
        // Every material a written part names is in the union.
        for part in [&split.body, &split.glove_l, &split.glove_r]
            .into_iter()
            .flatten()
        {
            for name in &parsed(part).materials {
                assert!(
                    names.contains(&name.as_str()),
                    "{name} is not in the union ({})",
                    names.join(", ")
                );
            }
        }
    }
}
