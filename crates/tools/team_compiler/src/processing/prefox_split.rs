//! The hand auto-split of a pre-Fox face model
//! (`spec/model_conversion/hand_split.md` "Pipeline integration"): a model whose vertices
//! weigh on hand-skeleton bones is split at the wrists and each part converted for the
//! target through `model_convert`'s `convert_hand_split`, which conforms the body to the
//! body tables and each glove to its hand table — converting the whole model first would
//! leave the body's shared wrist/forearm bones on the hand pose. The face packs the
//! body in the model's place and the hands as two more models of its own; all three name
//! the material set the parts carry, each keeping a subset of the source's materials
//! under their names.

use model_convert::NativeModelBundle;
use model_convert::convert_hand_split;
use pes_model::format::mtl::{MaterialSet, MtlStyle};

use super::conversion::{failed, pre_fox_model_written, reported};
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
    /// member's own `.mtl`, which the face packs as it does for any model.
    pub(super) materials: MaterialSet,
}

/// The face model `name` (as its task's findings name it, `deep::named_on_folder`), as
/// `read` parses it (the `.model` with its `.mtl`, or the FMDL with its `.skl`), split at
/// the wrists and converted for `ctx.version` (`convert_hand_split`). The parsed forms are
/// charged to the run's memory budget at `source_len`, the source's size, while they live.
/// What the conversion reports that the member is told is noted in `findings` naming the
/// model (`reported`); `model_hand_split` naming the model and the gloves made (`glove_l`,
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
        (
            SplitModel {
                body: written.0,
                glove_l: written.1,
                glove_r: written.2,
                materials,
            },
            split.findings,
        )
    };
    findings.extend(losses.iter().filter_map(|loss| reported(name, loss)));
    Ok(split)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use pes_version::PesVersion;
    use pipeline::MemoryBudget;

    use super::*;
    use crate::bins::installed::InstalledPaths;
    use crate::messages::Code;
    use crate::processing::EntryTarget;
    use crate::processing::conversion::pre_fox_bundle;
    use crate::templates::Templates;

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
        CompileContext::new(
            PesVersion::Pes17,
            1,
            Templates::embedded(),
            InstalledPaths::Unknown,
            EntryTarget::GamePaths {
                engine: PesVersion::Pes17.engine(),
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
        let read = || pre_fox_bundle(&source, &mtl);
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
    fn a_model_that_does_not_read_fails_the_task_naming_it() {
        let ctx = context();
        let mtl = fixture("body.mtl");
        let mut findings = Vec::new();
        let read = || pre_fox_bundle(b"not a model", &mtl);
        let Err(failure) = split_face_model("body.model", read, 1, &ctx, &mut findings) else {
            panic!("a model that does not read cannot be split");
        };
        let error = pes_model::format::PreFoxModel::read(b"not a model")
            .unwrap_err()
            .to_string();
        assert_eq!(failure.code, Code::ModelConversionFailed);
        assert_eq!(
            failure.context,
            [("model", "body.model".to_owned()), ("error", error)]
        );
        assert_eq!(findings, []);
    }

    #[test]
    fn a_model_the_split_cannot_convert_fails_the_task_naming_it() {
        let ctx = context();
        // The `.mtl` parses but defines no material the model binds: the bundle builds,
        // `convert_hand_split`'s import fails, and the task fails naming the model.
        let mut set = MaterialSet::read(&fixture("body.mtl")).unwrap();
        set.materials[0].name = "not_body_mat".to_owned();
        let mtl = set.write();
        let mut findings = Vec::new();
        let read = || pre_fox_bundle(&fixture("body.model"), &mtl);
        let Err(failure) = split_face_model("body.model", read, 1, &ctx, &mut findings) else {
            panic!("a model binding an undefined material cannot be split");
        };
        assert_eq!(failure.code, Code::ModelConversionFailed);
        assert_eq!(failure.context[0], ("model", "body.model".to_owned()));
        assert!(findings.is_empty());
    }
}
