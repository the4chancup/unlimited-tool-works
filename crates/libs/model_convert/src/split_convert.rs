//! `convert_hand_split`: a model carrying hand-skeleton (`skh_`) weights split at the
//! wrists *before* conversion, so each part conforms to its own skeleton tables — the body
//! to `body`, each glove to its `hand_*` table. Converting the whole model first would
//! conform every bone to the hand tables (`version_bone_hand_first`), leaving the body's
//! shared wrist/forearm bones on the hand pose, which on PES 15 sits far off `body.skl`.

use pes_version::{Engine, PesVersion};

use crate::convert::{NativeModelBundle, convert, import, retarget_export};
use crate::formats::ConvertError;
use crate::ir::CanonicalModel;
use crate::loss::{Finding, Subject};
use crate::ops::hand_split::split_by_skeleton_group;

/// `convert_hand_split`'s result: the body's and each glove's bundle in `target`'s format,
/// `None` for a part the split did not make or whose export found every mesh hidden, and
/// the losses of the whole run as one model's.
pub struct SplitConverted {
    /// The model without its hands; `None` when the split leaves it no mesh.
    pub body: Option<NativeModelBundle>,
    /// The left hand, when the model weighs vertices on an `skh_*_l` bone.
    pub glove_l: Option<NativeModelBundle>,
    /// The right hand, when the model weighs vertices on an `skh_*_r` bone.
    pub glove_r: Option<NativeModelBundle>,
    /// What the parts could not keep, in the source model's terms (see
    /// [`convert_hand_split`]).
    pub findings: Vec<Finding>,
}

/// `bundle` split at the wrists (`split_by_skeleton_group`) and each part converted for
/// `target`, the whole run's findings returned in the source model's terms: a part's
/// `Subject::Material`/`Subject::Bone` index becomes the source IR's index of the same name
/// (the split keeps names), a name the source lacks and every `Subject::Mesh` become
/// `Subject::Model`, and an exact duplicate is dropped keeping the first. On `target`'s own
/// engine each part is first exported in the source's format — the round trip the splits
/// always made — and goes through `convert`, staying as it is when `needs_conversion` finds
/// it native; on another engine the part IR is retargeted and exported directly. A part
/// whose export fails `EveryMeshHidden` is left out; when every part is, the call fails
/// with it, as a whole conversion does when all its meshes are hidden. The parts'
/// `skeleton_retargeted` findings merge into one whose count is their sum: a bone two
/// parts hold, such as `sk_hand_l`, counts once per part that moved it.
pub fn convert_hand_split(
    bundle: NativeModelBundle,
    target: PesVersion,
) -> Result<SplitConverted, ConvertError> {
    let source_engine = match &bundle {
        NativeModelBundle::Fox { .. } => Engine::Fox,
        NativeModelBundle::PreFox { .. } => Engine::PreFox,
    };
    let cross_engine = source_engine != target.engine();
    let imported = import(&bundle)?;
    let mut findings = Vec::new();
    if cross_engine {
        findings.extend(imported.findings);
    }
    let source = imported.model;
    let split = split_by_skeleton_group(&source);
    let parts = [
        (!split.body.meshes.is_empty()).then_some(split.body),
        split.glove_l.filter(|part| !part.meshes.is_empty()),
        split.glove_r.filter(|part| !part.meshes.is_empty()),
    ];
    let mut out: [Option<NativeModelBundle>; 3] = [None, None, None];
    let mut existed = false;
    let mut any_kept = false;
    for (part, slot) in parts.into_iter().zip(out.iter_mut()) {
        let Some(part) = part else {
            continue;
        };
        existed = true;
        // The names a part finding's index resolves through, taken before the part IR is
        // consumed by the retarget.
        let material_names: Vec<String> = part
            .materials
            .iter()
            .map(|material| material.name.clone())
            .collect();
        let bone_names: Vec<String> = part.bones.iter().map(|bone| bone.name.clone()).collect();
        let result = if cross_engine {
            retarget_export(part, target)
        } else {
            export_source_part(&part, source_engine).and_then(|part_bundle| {
                convert(part_bundle, target).map(|converted| (converted.bundle, converted.findings))
            })
        };
        match result {
            Ok((bundle, part_findings)) => {
                findings.extend(source_terms(
                    part_findings,
                    &material_names,
                    &bone_names,
                    &source,
                ));
                any_kept = true;
                *slot = Some(bundle);
            }
            Err(ConvertError::EveryMeshHidden) => {}
            Err(error) => return Err(error),
        }
    }
    if existed && !any_kept {
        return Err(ConvertError::EveryMeshHidden);
    }
    // Each part reports its own `skeleton_retargeted`, but the caller reads the run's
    // findings as one model's: merge them into the first one's place.
    let retargeted_total: usize = findings
        .iter()
        .filter(|finding| finding.code == "skeleton_retargeted")
        .map(|finding| {
            finding
                .detail
                .parse::<usize>()
                .expect("retarget writes skeleton_retargeted's detail as its moved-bone count")
        })
        .sum();
    let mut retargeted_kept = false;
    findings.retain(|finding| {
        if finding.code != "skeleton_retargeted" {
            return true;
        }
        let keep = !retargeted_kept;
        retargeted_kept = true;
        keep
    });
    if let Some(first) = findings
        .iter_mut()
        .find(|finding| finding.code == "skeleton_retargeted")
    {
        first.detail = retargeted_total.to_string();
    }
    // Exact duplicates (same code, subject and detail) keep the first.
    let mut deduped: Vec<Finding> = Vec::with_capacity(findings.len());
    for finding in findings {
        if !deduped.contains(&finding) {
            deduped.push(finding);
        }
    }
    let [body, glove_l, glove_r] = out;
    Ok(SplitConverted {
        body,
        glove_l,
        glove_r,
        findings: deduped,
    })
}

/// `part` exported in `engine`'s format: the round trip the splits always made. The
/// export's own findings are dropped, as they are there.
fn export_source_part(
    part: &CanonicalModel,
    engine: Engine,
) -> Result<NativeModelBundle, ConvertError> {
    match engine {
        Engine::Fox => {
            let exported = crate::formats::fmdl::ir_to_fmdl(part)?;
            Ok(NativeModelBundle::Fox {
                model: exported.model,
                skl: exported.skl,
            })
        }
        Engine::PreFox => {
            let exported = crate::formats::pes_model::ir_to_model(part)?;
            Ok(NativeModelBundle::PreFox {
                model: exported.model,
                mtl: exported.mtl,
            })
        }
    }
}

/// `findings` put in the source model's terms: a `Material`/`Bone` index becomes the source
/// IR's index of the same name (`material_names`/`bone_names` are the part IR's), a name
/// the source lacks and every `Mesh` subject become `Model`.
fn source_terms(
    findings: Vec<Finding>,
    material_names: &[String],
    bone_names: &[String],
    source: &CanonicalModel,
) -> Vec<Finding> {
    findings
        .into_iter()
        .map(|finding| {
            let subject = match finding.subject {
                Subject::Material(index) => material_names
                    .get(index)
                    .and_then(|name| {
                        source
                            .materials
                            .iter()
                            .position(|material| &material.name == name)
                    })
                    .map_or(Subject::Model, Subject::Material),
                Subject::Bone(index) => bone_names
                    .get(index)
                    .and_then(|name| source.bones.iter().position(|bone| &bone.name == name))
                    .map_or(Subject::Model, Subject::Bone),
                Subject::Mesh(_) | Subject::Model => Subject::Model,
            };
            Finding { subject, ..finding }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;

    use super::*;
    use crate::affine::Affine;
    use crate::formats::{fmdl::ir_to_fmdl, pes_model::ir_to_model};
    use crate::ir::{
        Bone, CanonicalModel, Material, MaterialFamily, Mesh, MeshGroup, SourceFormat, Vertices,
    };
    use crate::materials::FoxMaterial;
    use crate::skeletons::{Skeleton, retarget::bone_moved, skeletons};

    /// The arm `test_bones` builds: the `_l`/`_r` suffix and the `hand_l`/`hand_r`
    /// table the finger bone takes its pose from.
    #[derive(Clone, Copy)]
    enum Arm {
        Left,
        Right,
    }

    /// The four bones the hand-split model is authored on for `arm`: the arm chain at
    /// `version`'s `body` poses and `skh_index_mcp_*` at that hand's.
    fn test_bones(version: PesVersion, arm: Arm) -> Vec<Bone> {
        let tables = skeletons(version);
        let (suffix, hand) = match arm {
            Arm::Left => ("_l", &tables.hand_l),
            Arm::Right => ("_r", &tables.hand_r),
        };
        [
            ("sk_upperarm", &tables.body),
            ("sk_forearm", &tables.body),
            ("sk_hand", &tables.body),
            ("skh_index_mcp", hand),
        ]
        .into_iter()
        .map(|(name, table)| {
            let name = format!("{name}{suffix}");
            Bone {
                name: name.clone(),
                parent: None,
                matrix: pose_of(table, &name),
                global_position: None,
                local_position: None,
                bounding_box: None,
            }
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

    /// The hand-split test mesh: an elbow vertex blending upper arm and forearm, a wrist
    /// vertex on the forearm alone, a hand vertex blending `sk_hand_l` and
    /// `skh_index_mcp_l`, and a finger vertex on `skh_index_mcp_l` alone; the faces give a
    /// body (no `skh_` weight) and a `glove_l`.
    fn split_mesh(material: usize) -> Mesh {
        test_mesh(
            vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [2.0, 0.0, 0.0],
                [3.0, 0.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            vec![
                [0, 1, 0, 0],
                [1, 0, 0, 0],
                [2, 3, 0, 0],
                [3, 0, 0, 0],
                [1, 0, 0, 0],
            ],
            vec![
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ],
            vec![[0, 1, 4], [1, 2, 3]],
            material,
        )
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

    /// A Fox-native material: `parameters` are native FMDL parameters a `.mtl` cannot
    /// express, `invisible` the shadow flag bit 2.
    fn fox_material(name: &str, parameters: Vec<(&str, [f32; 4])>, invisible: bool) -> Material {
        Material {
            fox: Some(FoxMaterial {
                shader: "fox3ddf_blin".to_owned(),
                technique: "fox3DDF_Blin".to_owned(),
                alpha_flags: 0,
                shadow_flags: 0,
                cast_shadow: None,
                invisible: Some(invisible),
                base_linear: false,
                textures: vec![],
                parameters: parameters
                    .into_iter()
                    .map(|(name, value)| (name.to_owned(), value))
                    .collect(),
            }),
            ..material(name)
        }
    }

    /// The test model: `meshes` on `materials`, one group over them all, `bones` its bone
    /// list, `format` its source engine.
    fn model(
        bones: Vec<Bone>,
        meshes: Vec<Mesh>,
        materials: Vec<Material>,
        format: SourceFormat,
    ) -> CanonicalModel {
        CanonicalModel {
            bones,
            mesh_groups: vec![MeshGroup {
                name: "strip".to_owned(),
                parent: None,
                meshes: (0..meshes.len()).collect(),
                visible: true,
            }],
            meshes,
            materials,
            textures: vec![],
            extension_headers: Default::default(),
            source_format: format,
        }
    }

    /// The one-mesh, one-material hand-split model as a pre-Fox source (T1) or, exported
    /// through FMDL, a Fox one (T2).
    fn authored(format: SourceFormat) -> CanonicalModel {
        model(
            test_bones(PesVersion::Pes15, Arm::Left),
            vec![split_mesh(0)],
            vec![material("body_mat")],
            format,
        )
    }

    /// The pose `bone` of `tables`' `table` holds.
    fn pose_of(table: &Skeleton, bone: &str) -> Affine {
        table.bone(bone).unwrap().matrix
    }

    /// The bind pose `bone` of a written `.model` part carries: its stored inverse bind
    /// inverted.
    fn written_pose(model: &::pes_model::model::Model, bone: &str) -> Affine {
        let stored = model
            .bones
            .iter()
            .find(|b| b.name == bone)
            .unwrap_or_else(|| panic!("no bone {bone}"));
        Affine(stored.matrix)
            .inverse()
            .expect("a bind matrix inverts")
    }

    /// `part` as the `.model` `convert_hand_split` wrote for PES 15.
    fn part_model(bundle: &Option<NativeModelBundle>) -> ::pes_model::model::Model {
        let Some(NativeModelBundle::PreFox { model, .. }) = bundle else {
            panic!("a PES 15 part is a `.model`")
        };
        model.clone()
    }

    /// The premise every test stands on: PES 15's `body` and `hand_l` poses of
    /// `sk_forearm_l` and `sk_hand_l` differ past the moved tolerance.
    fn premise() {
        let tables = skeletons(PesVersion::Pes15);
        for bone in ["sk_forearm_l", "sk_hand_l"] {
            assert_eq!(
                bone_moved(&pose_of(&tables.body, bone), &pose_of(&tables.hand_l, bone)),
                Some(true),
                "{bone}: the test cannot tell the right version from the wrong one"
            );
        }
    }

    /// The assertions T1 and T2 share: the body's `sk_forearm_l` carries PES 15's body
    /// pose and `glove_l`'s `sk_hand_l` `hand_l`'s.
    fn assert_split_poses(split: &SplitConverted) {
        let tables = skeletons(PesVersion::Pes15);
        let body = part_model(&split.body);
        let glove = part_model(&split.glove_l);
        assert!(
            split.glove_r.is_none(),
            "the model weighs no right-hand bone"
        );
        assert!(
            written_pose(&body, "sk_forearm_l")
                .max_component_delta(&pose_of(&tables.body, "sk_forearm_l"))
                < 1e-5,
            "the body keeps the body pose"
        );
        assert!(
            written_pose(&glove, "sk_hand_l")
                .max_component_delta(&pose_of(&tables.hand_l, "sk_hand_l"))
                < 1e-5,
            "the glove keeps the hand pose"
        );
    }

    #[test]
    fn t1_a_prefox_model_splits_before_it_is_conformed() {
        premise();
        let ir = authored(SourceFormat::PreFox);
        let exported = ir_to_model(&ir).unwrap();
        let bundle = NativeModelBundle::PreFox {
            model: exported.model,
            mtl: exported.mtl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
        assert_split_poses(&split);
    }

    #[test]
    fn t2_a_fox_model_splits_before_it_is_conformed() {
        premise();
        let ir = authored(SourceFormat::Fox);
        let exported = ir_to_fmdl(&ir).unwrap();
        assert!(
            exported.skl.is_some(),
            "the PES 15 poses are off PES 21's tables, so the export writes an `.skl`"
        );
        let bundle = NativeModelBundle::Fox {
            model: exported.model,
            skl: exported.skl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
        assert_split_poses(&split);
    }

    /// The three-material model T3 splits: `body_mat` on a body-only mesh,
    /// `glove_mat` on a glove-only one, `shared_mat` on a mesh whose faces land in both
    /// parts; the glove and shared materials carry a native parameter the `.mtl` drops.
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
        model(
            test_bones(PesVersion::Pes15, Arm::Left),
            vec![body_only, glove_only, shared],
            vec![
                material("body_mat"),
                fox_material(
                    "glove_mat",
                    vec![("GloveParam", [1.0, 0.0, 0.0, 0.0])],
                    false,
                ),
                fox_material(
                    "shared_mat",
                    vec![("SharedParam", [2.0, 0.0, 0.0, 0.0])],
                    false,
                ),
            ],
            SourceFormat::Fox,
        )
    }

    #[test]
    fn t3_part_findings_name_the_source_model_s_materials() {
        premise();
        let ir = three_material_model();
        let exported = ir_to_fmdl(&ir).unwrap();
        let bundle = NativeModelBundle::Fox {
            model: exported.model,
            skl: exported.skl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
        // `glove_mat` is the source's material 1; `shared_mat`'s drop is reported by both
        // parts that use it and deduplicated to one.
        let glove = split
            .findings
            .iter()
            .filter(|finding| {
                finding.code == "material_parameter_dropped" && finding.detail == "GloveParam"
            })
            .collect::<Vec<_>>();
        assert_eq!(glove.len(), 1, "glove_mat's drop is reported once");
        assert_eq!(
            glove[0].subject,
            Subject::Material(1),
            "the glove's material 0 is the source's material 1"
        );
        let shared = split
            .findings
            .iter()
            .filter(|finding| {
                finding.code == "material_parameter_dropped" && finding.detail == "SharedParam"
            })
            .collect::<Vec<_>>();
        assert_eq!(
            shared.len(),
            1,
            "shared_mat's drop is reported once, not per part"
        );
        assert_eq!(shared[0].subject, Subject::Material(2));
    }

    /// The folded-bone model: the hand-split mesh plus `dsk_pos_1_wrist_l`, a bone PES
    /// 15's tables lack, weighted on the finger vertex (glove only). The split's prune
    /// drops the bones no part weights, so the glove's list renumbers it: part index 3
    /// for the source's 4.
    fn folded_bone_model() -> CanonicalModel {
        let mut bones = test_bones(PesVersion::Pes15, Arm::Left);
        bones.push(Bone {
            name: "dsk_pos_1_wrist_l".to_owned(),
            parent: None,
            matrix: pose_of(&skeletons(PesVersion::Pes19).body, "dsk_pos_1_wrist_l"),
            global_position: None,
            local_position: None,
            bounding_box: None,
        });
        let mut mesh = split_mesh(0);
        mesh.bone_group.push(4);
        mesh.vertices.bone_indices.as_mut().unwrap()[3] = [3, 4, 0, 0];
        mesh.vertices.bone_weights.as_mut().unwrap()[3] = [0.5, 0.5, 0.0, 0.0];
        model(
            bones,
            vec![mesh],
            vec![material("body_mat")],
            SourceFormat::Fox,
        )
    }

    #[test]
    fn part_bone_findings_name_the_source_model_s_bones() {
        premise();
        let ir = folded_bone_model();
        let exported = ir_to_fmdl(&ir).unwrap();
        let bundle = NativeModelBundle::Fox {
            model: exported.model,
            skl: exported.skl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
        let folded: Vec<&Finding> = split
            .findings
            .iter()
            .filter(|finding| finding.code == "bone_folded_for_version")
            .collect();
        assert_eq!(folded.len(), 1, "only the glove weights the folded bone");
        assert_eq!(
            folded[0].subject,
            Subject::Bone(4),
            "the source's index of `dsk_pos_1_wrist_l`, not the glove's 3"
        );
        assert_eq!(folded[0].detail, "dsk_pos_1_wrist_l -> sk_hand_l");
    }

    /// The two-mesh model T4 splits: a body-only mesh on a visible material and a
    /// glove-only one on an invisible material alone, so the glove's export finds every
    /// mesh hidden.
    fn hidden_material_model() -> CanonicalModel {
        let body = test_mesh(
            vec![[50.0, 0.0, 0.0], [51.0, 0.0, 0.0], [50.0, 1.0, 0.0]],
            vec![[0, 1, 0, 0], [1, 0, 0, 0], [0, 1, 0, 0]],
            vec![
                [0.5, 0.5, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.5, 0.5, 0.0, 0.0],
            ],
            vec![[0, 1, 2]],
            0,
        );
        // Two finger-bone seeds and a forearm vertex they touch: grown in, the face is
        // the glove's, on the invisible material alone.
        let glove = test_mesh(
            vec![[60.0, 0.0, 0.0], [61.0, 0.0, 0.0], [62.0, 0.0, 0.0]],
            vec![[3, 0, 0, 0], [3, 0, 0, 0], [1, 0, 0, 0]],
            vec![
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
            ],
            vec![[0, 1, 2]],
            1,
        );
        model(
            test_bones(PesVersion::Pes15, Arm::Left),
            vec![body, glove],
            vec![
                material("body_mat"),
                fox_material("glove_mat", vec![], true),
            ],
            SourceFormat::Fox,
        )
    }

    #[test]
    fn t4_a_part_whose_meshes_are_all_hidden_is_left_out() {
        premise();
        let ir = hidden_material_model();
        let exported = ir_to_fmdl(&ir).unwrap();
        let bundle = NativeModelBundle::Fox {
            model: exported.model,
            skl: exported.skl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
        assert!(split.body.is_some(), "the body's material is visible");
        assert!(
            split.glove_l.is_none(),
            "the glove's only material is invisible: it is left out"
        );
    }

    #[test]
    fn t4_every_part_hidden_fails_as_a_whole_conversion_does() {
        premise();
        let mut ir = hidden_material_model();
        // Make the body's material invisible too, so every part's export is empty.
        ir.materials[0] = fox_material("body_mat", vec![], true);
        let exported = ir_to_fmdl(&ir).unwrap();
        let bundle = NativeModelBundle::Fox {
            model: exported.model,
            skl: exported.skl,
        };
        let Err(error) = convert_hand_split(bundle, PesVersion::Pes15) else {
            panic!("every part hidden fails the call")
        };
        assert!(
            matches!(error, ConvertError::EveryMeshHidden),
            "the failure is a whole conversion's: {error:?}"
        );
    }

    #[test]
    fn a_model_already_native_to_its_engine_and_skeleton_reports_nothing() {
        // Authored on PES 17's tables, whose body and hand poses agree, so neither part
        // needs converting; its `.mtl` shader `Skin` makes the import report
        // `material_family_approximated`, which a part kept as it is never reported.
        let mut ir = authored(SourceFormat::PreFox);
        ir.bones = test_bones(PesVersion::Pes17, Arm::Left);
        let mut exported = ir_to_model(&ir).unwrap();
        exported.mtl.materials[0].shader = "Skin".to_owned();
        let bundle = NativeModelBundle::PreFox {
            model: exported.model,
            mtl: exported.mtl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes17).unwrap();
        assert!(split.body.is_some() && split.glove_l.is_some());
        assert_eq!(split.findings, []);
    }

    /// The merge test's model: `test_bones` on `version`, plus `dsk_elbow_l` at that
    /// version's body pose; the wrist vertex also weighs `sk_hand_l` and the finger
    /// vertex also `dsk_elbow_l`, so the body moves two bones and `glove_l` one.
    fn moved_parts_model(version: PesVersion) -> CanonicalModel {
        let tables = skeletons(version);
        let mut bones = test_bones(version, Arm::Left);
        bones.push(Bone {
            name: "dsk_elbow_l".to_owned(),
            parent: None,
            matrix: pose_of(&tables.body, "dsk_elbow_l"),
            global_position: None,
            local_position: None,
            bounding_box: None,
        });
        let mut mesh = split_mesh(0);
        mesh.bone_group.push(4);
        // The wrist vertex (body face only) blends forearm and hand.
        mesh.vertices.bone_indices.as_mut().unwrap()[4] = [1, 2, 0, 0];
        mesh.vertices.bone_weights.as_mut().unwrap()[4] = [0.5, 0.5, 0.0, 0.0];
        // The finger vertex (glove face only) blends the finger bone and `dsk_elbow_l`.
        mesh.vertices.bone_indices.as_mut().unwrap()[3] = [3, 4, 0, 0];
        mesh.vertices.bone_weights.as_mut().unwrap()[3] = [0.5, 0.5, 0.0, 0.0];
        model(
            bones,
            vec![mesh],
            vec![material("body_mat")],
            SourceFormat::Fox,
        )
    }

    /// The hand-split model on PES 21's tables as a Fox source, converted for PES 15:
    /// the body moves 2 bones (`sk_forearm_l`, `sk_hand_l`) and `glove_l` 1
    /// (`dsk_elbow_l`), so the run reports one `skeleton_retargeted` whose detail is
    /// their sum, 3 — a bone two parts hold counts once per part that moved it.
    /// Without `dsk_elbow_l` only the body moves a bone, and the detail is 1.
    #[test]
    fn one_skeleton_retargeted_per_model_summing_the_parts() {
        premise();
        let mut body_moves = authored(SourceFormat::Fox);
        body_moves.bones = test_bones(PesVersion::Pes21, Arm::Left);
        for (ir, moved) in [
            (moved_parts_model(PesVersion::Pes21), "3"),
            (body_moves, "1"),
        ] {
            let exported = ir_to_fmdl(&ir).unwrap();
            let bundle = NativeModelBundle::Fox {
                model: exported.model,
                skl: exported.skl,
            };
            let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
            let retargeted: Vec<&str> = split
                .findings
                .iter()
                .filter(|finding| finding.code == "skeleton_retargeted")
                .map(|finding| finding.detail.as_str())
                .collect();
            assert_eq!(retargeted, [moved]);
        }
    }

    /// The split model on the right arm: `split_mesh`'s weights land on the `_r`
    /// bones, so the split makes a `glove_r` with meshes — the part the right
    /// glove's `!meshes.is_empty()` filter must keep.
    #[test]
    fn a_right_glove_with_meshes_is_kept() {
        premise();
        let ir = model(
            test_bones(PesVersion::Pes15, Arm::Right),
            vec![split_mesh(0)],
            vec![material("body_mat")],
            SourceFormat::PreFox,
        );
        let exported = ir_to_model(&ir).unwrap();
        let bundle = NativeModelBundle::PreFox {
            model: exported.model,
            mtl: exported.mtl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes15).unwrap();
        assert!(split.body.is_some());
        assert!(
            split.glove_r.is_some(),
            "the right glove's meshes must not be filtered out"
        );
        assert!(split.glove_l.is_none());
    }

    /// A cross-engine split keeps the import's own findings: the `.mtl`'s `Skin`
    /// shader makes the import report `material_family_approximated`, and a
    /// PreFox source converted for a Fox target must not drop it.
    #[test]
    fn a_cross_engine_split_keeps_the_import_findings() {
        premise();
        let ir = authored(SourceFormat::PreFox);
        let mut exported = ir_to_model(&ir).unwrap();
        exported.mtl.materials[0].shader = "Skin".to_owned();
        let bundle = NativeModelBundle::PreFox {
            model: exported.model,
            mtl: exported.mtl,
        };
        let split = convert_hand_split(bundle, PesVersion::Pes18).unwrap();
        assert!(
            split
                .findings
                .iter()
                .any(|finding| finding.code == "material_family_approximated"),
            "{:?}",
            split.findings
        );
    }
}
