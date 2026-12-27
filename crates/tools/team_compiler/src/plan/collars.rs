//! Which team export keeps which collar (`spec/team_compiler/pipeline.md` "Collars", "Resolved
//! decisions", "Collar contract"): a stock collar is replaced by one export of the run, and an
//! export holds one collar, since its kit configs take one ID.

use std::collections::BTreeMap;

use aesthetics_export::FileDescriptor;
use pes_version::Engine;
use studio_core::{Disposition, ExportId, Message, Scope};

use super::roles::{CollarFile, collar_file, file_stem, is_direct_root_folder_file};
use crate::deep::collar::named_id;
use crate::messages::{Code, tool_message};

/// The collar the export `export_id`, named `export_name`, keeps of its `Collars/` files
/// `collars` for a target of `engine`, with the stock collar it replaces, claimed in `claimed`
/// (each claimed collar's ID and its claimant's name, run-wide). Its models the target's
/// collar task writes (`collar_file`: FMDLs and `.model` files on both engines),
/// directly in `Collars/` (a file below a subfolder is no collar, and claims and reports
/// nothing), are taken in path order: the first whose ID no earlier export claimed claims it;
/// every other, its ID claimed already or the export holding a collar already (its own same ID
/// included),
/// reports `collar_id_conflict` on its file, naming the claimant, and is left out. A glTF
/// reports `model_gltf_unsupported` on its file, dropping it, and claims nothing; a file of
/// another kind claims nothing and reports nothing. `claimed` starts empty: the suite's own
/// collar, 105, never gets here, the deep pass having dropped a file named for it as a
/// conflict.
pub(crate) fn export_collar(
    export_id: ExportId,
    export_name: &str,
    collars: &[FileDescriptor],
    engine: Engine,
    claimed: &mut BTreeMap<u8, String>,
    messages: &mut Vec<Message>,
) -> Option<(FileDescriptor, u8)> {
    let mut kept: Option<(FileDescriptor, u8)> = None;
    // The structure pass lists a folder's files in path order.
    for file in collars {
        if !is_direct_root_folder_file(&file.path) {
            continue;
        }
        let name = file.path.name();
        match collar_file(file, engine) {
            CollarFile::Compiled => {}
            CollarFile::Unsupported => {
                messages.push(tool_message(
                    Code::ModelGltfUnsupported,
                    Scope::File {
                        export_id,
                        path: file.path.clone(),
                    },
                    Disposition::DropFile,
                    vec![("file", name.to_owned())],
                ));
                continue;
            }
            CollarFile::PassedOver => continue,
        }
        let id = named_id(file_stem(name))
            .expect("the deep pass drops a collar file whose name gives no collar ID");
        let claimant = match claimed.get(&id) {
            Some(claimant) => claimant.clone(),
            None if kept.is_some() => export_name.to_owned(),
            None => {
                claimed.insert(id, export_name.to_owned());
                kept = Some((file.clone(), id));
                continue;
            }
        };
        messages.push(tool_message(
            Code::CollarIdConflict,
            Scope::File {
                export_id,
                path: file.path.clone(),
            },
            Disposition::DropFile,
            vec![("file", name.to_owned()), ("claimant", claimant)],
        ));
    }
    kept
}

#[cfg(test)]
mod tests {
    use aesthetics_export::ExportIdentity;
    use pes_version::PesVersion;
    use studio_core::Severity;
    use vtree::ScopePath;

    use super::*;
    use crate::plan::{ExportToPlan, PlanReport, TaskKind, plan_run};
    use crate::testing::{resolved, to_plan, two_team_colors};

    /// `exports` planned for `version`, their collars claimed first, as validation does. The
    /// claims' messages come before planning's own.
    fn claimed_and_planned(mut exports: Vec<ExportToPlan>, version: PesVersion) -> PlanReport {
        let mut claimed = BTreeMap::new();
        let mut messages = Vec::new();
        for export in &mut exports {
            if !matches!(export.export.identity, ExportIdentity::Team { .. }) {
                continue;
            }
            let validated = &export.export.export;
            export.collar = export_collar(
                export.export_id,
                &validated.export_display_name,
                &validated.collars,
                version.engine(),
                &mut claimed,
                &mut messages,
            );
        }
        let mut report = plan_run(exports, version, fpc::HideIds::CONVENTION);
        messages.append(&mut report.messages);
        report.messages = messages;
        report
    }

    /// The run planned for `version` over the exports `exports` (name, files), in that order,
    /// each with two team colors, every file one byte.
    fn planned(version: PesVersion, exports: &[(&str, &[&str])]) -> PlanReport {
        let exports = exports
            .iter()
            .zip(0..)
            .map(|((name, files), index)| {
                let files: Vec<(&str, u64)> = files.iter().map(|path| (*path, 1)).collect();
                to_plan(
                    ExportId(index),
                    resolved(name, &files, &[], None),
                    two_team_colors(),
                    None,
                )
            })
            .collect();
        claimed_and_planned(exports, version)
    }

    /// Each collar task of `report` as (export, file path, ID).
    fn collar_tasks(report: &PlanReport) -> Vec<(u64, &str, u8)> {
        report
            .manifest
            .tasks
            .iter()
            .filter_map(|task| match &task.kind {
                TaskKind::Collar { file, id } => Some((task.export_id.0, file.path.as_str(), *id)),
                TaskKind::Models { .. }
                | TaskKind::Textures { .. }
                | TaskKind::CommonTextures { .. }
                | TaskKind::CommonModels { .. }
                | TaskKind::Portrait { .. }
                | TaskKind::Kit { .. }
                | TaskKind::Logo { .. }
                | TaskKind::RefereeMarker { .. } => None,
            })
            .collect()
    }

    /// The collar each kit task of `report` gives its config, as (export, slot, collar).
    fn kit_collars(report: &PlanReport) -> Vec<(u64, &str, Option<u8>)> {
        report
            .manifest
            .tasks
            .iter()
            .filter_map(|task| match &task.kind {
                TaskKind::Kit { slot, edits, .. } => {
                    Some((task.export_id.0, slot.as_str(), edits.collar))
                }
                TaskKind::Models { .. }
                | TaskKind::Textures { .. }
                | TaskKind::CommonTextures { .. }
                | TaskKind::CommonModels { .. }
                | TaskKind::Portrait { .. }
                | TaskKind::Logo { .. }
                | TaskKind::RefereeMarker { .. }
                | TaskKind::Collar { .. } => None,
            })
            .collect()
    }

    /// `report`'s findings of the code `code`, each an Error dropping its file, as one line: the
    /// export, the file's path and the context (`0 Collars/x.fmdl file=x.fmdl claimant=y`).
    fn dropped_files(report: &PlanReport, code: &str) -> Vec<String> {
        report
            .messages
            .iter()
            .filter(|message| message.code.code == code)
            .map(|message| {
                assert_eq!(
                    (message.severity, message.disposition),
                    (Severity::Error, Disposition::DropFile)
                );
                let Scope::File { export_id, path } = &message.scope else {
                    panic!("{:?}", message.scope);
                };
                let context: Vec<String> = message
                    .context
                    .iter()
                    .map(|(key, value)| format!("{key}={value}"))
                    .collect();
                format!("{} {} {}", export_id.0, path.as_str(), context.join(" "))
            })
            .collect()
    }

    #[test]
    fn of_two_exports_claiming_one_collar_the_first_keeps_it_and_the_second_s_kits_lose_it() {
        let report = planned(
            PesVersion::Pes21,
            &[
                (
                    "a Midcup Collars",
                    &["Collars/collar_12.fmdl", "Kits/p1/kit.dds"],
                ),
                (
                    "co Midcup Collars",
                    &["Collars/collar_12.fmdl", "Kits/p1/kit.dds"],
                ),
            ],
        );

        assert_eq!(collar_tasks(&report), [(0, "Collars/collar_12.fmdl", 12)]);
        assert_eq!(
            dropped_files(&report, "collar_id_conflict"),
            ["1 Collars/collar_12.fmdl file=collar_12.fmdl claimant=a Midcup Collars"]
        );
        assert_eq!(kit_collars(&report), [(0, "p1", Some(12)), (1, "p1", None)]);
        // The absent slots of each team get what its kits get.
        let collars: Vec<Option<u8>> = report
            .manifest
            .team_kits
            .iter()
            .map(|team| team.edits.collar)
            .collect();
        assert_eq!(collars, [Some(12), None]);
    }

    #[test]
    fn an_export_whose_first_collar_is_taken_keeps_its_next_one() {
        let report = planned(
            PesVersion::Pes21,
            &[
                (
                    "a Midcup Collars",
                    &["Collars/collar_12.fmdl", "Kits/p1/kit.dds"],
                ),
                (
                    "co Midcup Collars",
                    &[
                        "Collars/collar_12.fmdl",
                        "Collars/collar_13.fmdl",
                        "Kits/p1/kit.dds",
                    ],
                ),
            ],
        );

        assert_eq!(
            collar_tasks(&report),
            [
                (0, "Collars/collar_12.fmdl", 12),
                (1, "Collars/collar_13.fmdl", 13),
            ]
        );
        assert_eq!(
            dropped_files(&report, "collar_id_conflict"),
            ["1 Collars/collar_12.fmdl file=collar_12.fmdl claimant=a Midcup Collars"]
        );
        assert_eq!(
            kit_collars(&report),
            [(0, "p1", Some(12)), (1, "p1", Some(13))]
        );
    }

    #[test]
    fn on_pes_17_a_model_collar_is_claimed_and_a_second_claimant_s_is_a_conflict() {
        let report = planned(
            PesVersion::Pes17,
            &[
                (
                    "a Midcup Collars",
                    &["Collars/collar_12.model", "Kits/p1/kit.dds"],
                ),
                (
                    "co Midcup Collars",
                    &["Collars/collar_12.model", "Kits/p1/kit.dds"],
                ),
            ],
        );

        assert_eq!(collar_tasks(&report), [(0, "Collars/collar_12.model", 12)]);
        assert_eq!(
            dropped_files(&report, "collar_id_conflict"),
            ["1 Collars/collar_12.model file=collar_12.model claimant=a Midcup Collars"]
        );
        assert_eq!(kit_collars(&report), [(0, "p1", Some(12)), (1, "p1", None)]);
    }

    #[test]
    fn an_export_holds_one_collar_and_its_second_is_a_conflict_naming_itself() {
        // Path order puts `collar_012` first: it claims 12, and `collar_12` names the same
        // collar. `collar_13`, unclaimed, is still the export's second.
        let report = planned(
            PesVersion::Pes21,
            &[(
                "co Midcup Collars",
                &[
                    "Collars/collar_12.fmdl",
                    "Collars/collar_012.fmdl",
                    "Collars/collar_13.fmdl",
                    "Kits/p1/kit.dds",
                ],
            )],
        );

        assert_eq!(collar_tasks(&report), [(0, "Collars/collar_012.fmdl", 12)]);
        assert_eq!(
            dropped_files(&report, "collar_id_conflict"),
            [
                "0 Collars/collar_12.fmdl file=collar_12.fmdl claimant=co Midcup Collars",
                "0 Collars/collar_13.fmdl file=collar_13.fmdl claimant=co Midcup Collars",
            ]
        );
        assert_eq!(kit_collars(&report), [(0, "p1", Some(12))]);
    }

    #[test]
    fn a_collar_task_comes_last_in_its_export_s_range_after_the_logo() {
        let report = planned(
            PesVersion::Pes21,
            &[(
                "co Midcup Collars",
                &["Collars/collar_12.fmdl", "Kits/p1/kit.dds", "logo.png"],
            )],
        );

        let kinds: Vec<&str> = report
            .manifest
            .tasks
            .iter()
            .map(|task| match &task.kind {
                TaskKind::Kit { .. } => "kit",
                TaskKind::Logo { .. } => "logo",
                TaskKind::Collar { .. } => "collar",
                TaskKind::Models { .. }
                | TaskKind::Textures { .. }
                | TaskKind::CommonTextures { .. }
                | TaskKind::CommonModels { .. }
                | TaskKind::Portrait { .. }
                | TaskKind::RefereeMarker { .. } => "other",
            })
            .collect();
        assert_eq!(kinds, ["kit", "logo", "collar"]);
    }

    #[test]
    fn a_gltf_collar_is_dropped_claiming_nothing_and_the_next_file_claims_its_collar() {
        // Path order puts each glTF first; the model after it names the same collar, and
        // claims it as the export's one collar, so the glTF claimed nothing.
        for (version, gltf, model) in [
            (
                PesVersion::Pes21,
                "Collars/collar_012.glb",
                "Collars/collar_12.fmdl",
            ),
            (
                PesVersion::Pes17,
                "Collars/collar_12.gltf",
                "Collars/collar_12.model",
            ),
        ] {
            let report = planned(
                version,
                &[("co Midcup Collars", &[gltf, model, "Kits/p1/kit.dds"])],
            );

            let name = gltf.strip_prefix("Collars/").unwrap();
            assert_eq!(
                dropped_files(&report, "model_gltf_unsupported"),
                [format!("0 {gltf} file={name}")],
                "{version}"
            );
            assert_eq!(collar_tasks(&report), [(0, model, 12)], "{version}");
            assert_eq!(
                dropped_files(&report, "collar_id_conflict"),
                Vec::<String>::new(),
                "{version}"
            );
            assert_eq!(kit_collars(&report), [(0, "p1", Some(12))], "{version}");
        }
    }

    #[test]
    fn a_file_of_another_kind_in_collars_claims_nothing_and_reports_nothing() {
        // Kept by the structure pass only with the strict file-type check off, which the
        // planning tests' validation has on: added as that pass would keep it.
        let mut export = resolved("co Midcup Collars", &[("Kits/p1/kit.dds", 1)], &[], None);
        let path = ScopePath::new("Collars/collar_12.dds").unwrap();
        export.export.collars.push(FileDescriptor {
            size: 1,
            kind: aesthetics_export::classify(path.name()),
            source: path.clone(),
            path,
        });

        let report = claimed_and_planned(
            vec![to_plan(ExportId(0), export, two_team_colors(), None)],
            PesVersion::Pes21,
        );

        assert_eq!(collar_tasks(&report), []);
        assert_eq!(
            dropped_files(&report, "collar_id_conflict"),
            Vec::<String>::new()
        );
        assert!(
            report.messages.iter().all(|message| !matches!(
                &message.scope,
                Scope::File { path, .. } if path.as_str() == "Collars/collar_12.dds"
            )),
            "{:?}",
            report.messages
        );
        assert_eq!(kit_collars(&report), [(0, "p1", None)]);
    }

    #[test]
    fn a_pes_21_model_collar_claims_its_collar_as_an_fmdl_does() {
        // Path order puts the `.model` first; the FMDL after it names the same collar.
        let report = planned(
            PesVersion::Pes21,
            &[(
                "co Midcup Collars",
                &[
                    "Collars/collar_012.model",
                    "Collars/collar_12.fmdl",
                    "Kits/p1/kit.dds",
                ],
            )],
        );

        assert_eq!(
            dropped_files(&report, "model_conversion_failed"),
            Vec::<String>::new()
        );
        assert_eq!(collar_tasks(&report), [(0, "Collars/collar_012.model", 12)]);
        assert_eq!(
            dropped_files(&report, "collar_id_conflict"),
            ["0 Collars/collar_12.fmdl file=collar_12.fmdl claimant=co Midcup Collars"]
        );
        assert_eq!(kit_collars(&report), [(0, "p1", Some(12))]);
    }
}
