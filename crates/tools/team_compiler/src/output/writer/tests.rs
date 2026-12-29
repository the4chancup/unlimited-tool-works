use std::fs::File;
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use cpk::CpkArchive;
use kit_config::{KitConfig, matches_fpc};
use pes_savefile::interchange::aesthetics_patch::{PatchPlayer, PatchTeam};
use pes_savefile::settings_toml::AppearanceSettings;
use pipeline::MemoryBudget;
use studio_core::{Disposition, ExportId, Scope};
use uniparam::UniformParameter;

use super::*;
use crate::bins::{KitMenu, TeamColorBin, UniColorBin};
use crate::messages::{Code, tool_message};
use crate::plan::{EffectiveTeamKitFpc, TaskGroup, TeamKitEdits};
use crate::processing::Entry;
use crate::templates::Templates;
use crate::testing::scratch;

/// Long enough that a scheduling hiccup never outlives it; short enough that a permit that
/// never comes fails the test rather than hanging it.
const GUARD: Duration = Duration::from_secs(120);

/// The bins a PES 21 run with no installed bin builds on.
fn bundled() -> WorkingBins {
    WorkingBins::bundled(PesVersion::Pes21, &Templates::embedded())
}

/// The bundled `TeamColor.bin`'s bytes.
fn bundled_team_color() -> Vec<u8> {
    Templates::embedded().team_color().to_vec()
}

/// The bundled `UniColor.bin`'s bytes.
fn bundled_uni_color() -> Vec<u8> {
    Templates::embedded().uni_color().to_vec()
}

/// `output` finished for PES `version` on the bundled bins with no team colors, the bins
/// asserted to report nothing: whether a CPK was written.
fn finish_plain(output: CpkOutput, version: PesVersion) -> anyhow::Result<bool> {
    let (written, _entries, messages, _) = output.finish(
        version,
        WorkingBins::bundled(version, &Templates::embedded()),
        BinsEdits::empty(),
        &Templates::embedded(),
    )?;
    assert_eq!(messages, []);
    Ok(written.team)
}

/// A batch whose one message names its index.
fn batch(index: usize, paths: &[&str], uniparam: Option<&str>) -> TaskBatch {
    TaskBatch {
        index,
        entries: paths
            .iter()
            .map(|path| ((*path).to_owned(), path.as_bytes().to_vec()))
            .collect(),
        group: None,
        uniparam: uniparam.map(|name| (name.to_owned(), vec![7; 120])),
        uni_color: None,
        configless_kit: None,
        messages: vec![note(index)],
        finished: Instant::now(),
        permit: None,
        output: None,
    }
}

/// `batch`, as a member of the player folder group at `group`, which ends with textures.
fn grouped(index: usize, group: Range<usize>, paths: &[&str]) -> TaskBatch {
    TaskBatch {
        group: Some(TaskGroup {
            tasks: group,
            ends_with_textures: true,
            charge: 0,
        }),
        ..batch(index, paths, None)
    }
}

/// A folder's group at 1..5 (face, boots, gloves, textures) between a face at 0 and a kit
/// at 5, each package's entries given or empty for a failed one, the textures' likewise.
fn folder_run(packages: [&[&str]; 3], textures: &[&str]) -> Vec<TaskBatch> {
    let [face, boots, gloves] = packages;
    vec![
        batch(0, &["face/real/71403/face.fpk"], None),
        grouped(1, 1..5, face),
        grouped(2, 1..5, boots),
        grouped(3, 1..5, gloves),
        grouped(4, 1..5, textures),
        batch(5, &["kit/kit.ftex"], Some("kit")),
    ]
}

/// Writes `batches`, submitted in the given order, to `name.cpk` and returns its layout
/// and the positions `submit` reported, in order.
fn write_all(folder: &Path, name: &str, batches: Vec<TaskBatch>) -> (Vec<String>, Vec<usize>) {
    let path = folder.join(format!("{name}.cpk"));
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
    let mut reported = Vec::new();
    for batch in batches {
        for (index, _, messages, _) in output.submit(batch).unwrap() {
            assert_eq!(messages, [note(index)], "task {index}'s own message");
            reported.push(index);
        }
    }
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    (layout(&path), reported)
}

#[test]
fn a_folder_whose_textures_failed_commits_nothing_and_the_rest_of_the_run_goes_on() {
    let temp = scratch("writer_group_textures_failed");
    let batches = folder_run(
        [
            &["face/face.fpk"],
            &["boots/boots.fpk"],
            &["glove/glove.fpk"],
        ],
        &[],
    );
    let (layout, reported) = write_all(temp.path(), "textures_failed", batches);
    assert_eq!(
        layout,
        [
            "face/real/71403/face.fpk",
            "kit/kit.ftex",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
    assert_eq!(reported, [0, 1, 2, 3, 4, 5]);
}

/// A writer to `name.cpk` in `folder` that has taken a player folder's face at 0, its
/// group at 0..2, still waiting for the textures batch at 1.
fn face_waiting_for_textures(folder: &Path, name: &str) -> CpkOutput {
    let path = folder.join(format!("{name}.cpk"));
    let mut output = CpkOutput::new(OutputSink::cpk(path), BTreeMap::new(), "", None);
    let face = grouped(0, 0..2, &["face/face.fpk"]);
    assert_eq!(
        output.submit(face).unwrap(),
        [],
        "the face waits for its textures"
    );
    output
}

/// The textures batch at 1 of the group at 0..2, with no entries and `message` alone.
fn empty_textures(message: Message) -> TaskBatch {
    TaskBatch {
        messages: vec![message],
        ..grouped(1, 0..2, &[])
    }
}

#[test]
fn an_empty_textures_batch_dropping_its_folder_commits_nothing_of_the_folder() {
    let temp = scratch("writer_group_textures_dropped");
    let mut output = face_waiting_for_textures(temp.path(), "dropped");
    let dropping = tool_message(
        Code::FolderPackFailed,
        Scope::Run,
        Disposition::DropFolder,
        Vec::new(),
    );
    let decided: Vec<usize> = output
        .submit(empty_textures(dropping))
        .unwrap()
        .into_iter()
        .map(|(index, _, _, _)| index)
        .collect();
    assert_eq!(decided, [0, 1]);
    output
        .submit(batch(2, &["kit/kit.ftex"], Some("kit")))
        .unwrap();
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    assert_eq!(
        layout(&temp.path().join("dropped.cpk")),
        [
            "kit/kit.ftex",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
}

#[test]
fn an_empty_textures_batch_keeping_its_folder_commits_the_packages() {
    // The batch of a folder whose every texture a link of the player's won over a
    // combined folder's: nothing to write, its findings all `Keep`.
    let temp = scratch("writer_group_textures_overridden");
    let mut output = face_waiting_for_textures(temp.path(), "overridden");
    let kept = tool_message(
        Code::SharedTextureOverridden,
        Scope::Run,
        Disposition::Keep,
        Vec::new(),
    );
    let decided: Vec<usize> = output
        .submit(empty_textures(kept))
        .unwrap()
        .into_iter()
        .map(|(index, _, _, _)| index)
        .collect();
    assert_eq!(decided, [0, 1]);
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    assert_eq!(
        layout(&temp.path().join("overridden.cpk")),
        ["face/face.fpk", paths::TEAM_COLOR, paths::UNI_COLOR,]
    );
}

#[test]
fn a_folder_with_one_failed_package_commits_the_others_and_its_textures() {
    let temp = scratch("writer_group_package_failed");
    let batches = folder_run(
        [&["face/face.fpk"], &[], &["glove/glove.fpk"]],
        &["common/shirt.ftex"],
    );
    let (layout, reported) = write_all(temp.path(), "package_failed", batches);
    assert_eq!(
        layout,
        [
            "face/real/71403/face.fpk",
            "face/face.fpk",
            "glove/glove.fpk",
            "common/shirt.ftex",
            "kit/kit.ftex",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
    assert_eq!(reported, [0, 1, 2, 3, 4, 5]);
}

#[test]
fn a_folder_whose_every_package_failed_keeps_its_textures_out() {
    let temp = scratch("writer_group_packages_failed");
    let batches = folder_run([&[], &[], &[]], &["common/shirt.ftex"]);
    let (layout, _) = write_all(temp.path(), "packages_failed", batches);
    assert_eq!(
        layout,
        [
            "face/real/71403/face.fpk",
            "kit/kit.ftex",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
}

#[test]
fn a_folder_with_no_textures_is_written_when_one_of_its_packages_is() {
    let temp = scratch("writer_group_no_textures");
    let (face, boots) = (&["face/face.fpk"][..], &["boots/boots.fpk"][..]);
    for (name, packages, committed) in [
        ("first_failed", [&[][..], boots], boots),
        ("second_failed", [face, &[][..]], face),
        ("both_failed", [&[][..]; 2], &[][..]),
    ] {
        let path = temp.path().join(format!("{name}.cpk"));
        let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
        let mut submit = |batch: TaskBatch| -> Vec<(usize, bool)> {
            let decided = output.submit(batch).unwrap();
            decided
                .into_iter()
                .map(|(index, _, _, written)| (index, written))
                .collect()
        };
        let [first, second] = [0, 1].map(|index| TaskBatch {
            group: Some(TaskGroup {
                tasks: 0..2,
                ends_with_textures: false,
                charge: 0,
            }),
            ..batch(index, packages[index], None)
        });
        assert_eq!(submit(first), [], "{name}: the first waits for the second");
        let written = !committed.is_empty();
        assert_eq!(submit(second), [(0, written), (1, written)], "{name}");
        // A folder's one task, failed.
        assert_eq!(submit(batch(2, &[], None)), [(2, false)], "{name}");
        submit(batch(3, &["kit/kit.ftex"], Some("kit")));
        assert!(finish_plain(output, PesVersion::Pes21).unwrap());
        let rest = [
            "kit/kit.ftex",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ];
        assert_eq!(layout(&path), [committed, &rest[..]].concat(), "{name}");
    }
}

#[test]
fn a_group_arriving_out_of_order_lays_the_cpk_out_as_in_order() {
    let temp = scratch("writer_group_out_of_order");
    let folder = temp.path();
    let run = || {
        folder_run(
            [
                &["face/face.fpk"],
                &["boots/boots.fpk"],
                &["glove/glove.fpk"],
            ],
            &["common/shirt.ftex"],
        )
    };
    let (in_order, reported) = write_all(folder, "in_order", run());
    assert_eq!(reported, [0, 1, 2, 3, 4, 5]);
    // The kit first, then the textures before its packages, the packages in reverse, the
    // face at 0 last: nothing is decided before the face arrives, then everything is.
    let mut shuffled = run();
    shuffled.reverse();
    let (out_of_order, reported) = write_all(folder, "out_of_order", shuffled);
    assert_eq!(out_of_order, in_order);
    assert_eq!(reported, [0, 1, 2, 3, 4, 5]);
    assert_eq!(
        in_order,
        [
            "face/real/71403/face.fpk",
            "face/face.fpk",
            "boots/boots.fpk",
            "glove/glove.fpk",
            "common/shirt.ftex",
            "kit/kit.ftex",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
}

/// A batch's message naming its `index`, dropping its folder as a failed task's finding
/// does, so a textures batch with no entries carries what the writer requires of a failed
/// one.
fn note(index: usize) -> Message {
    tool_message(
        Code::FolderPackFailed,
        Scope::Run,
        Disposition::DropFolder,
        vec![("task", index.to_string())],
    )
}

/// Three batches, the second a kit with a config.
fn three_batches() -> [TaskBatch; 3] {
    [
        batch(0, &["m/third.bin", "b/fourth.bin"], None),
        batch(1, &["z/second.bin"], Some("kit")),
        batch(2, &["a/first.bin"], None),
    ]
}

/// The CPK's entries in the order their bytes sit in the file.
fn layout(path: &Path) -> Vec<String> {
    let archive = CpkArchive::open(File::open(path).unwrap()).unwrap();
    let mut entries = archive.entries().to_vec();
    entries.sort_by_key(|entry| entry.offset);
    entries.into_iter().map(|entry| entry.path).collect()
}

/// The bytes of the CPK at `cpk`'s entry `path`.
fn entry(cpk: &Path, path: &str) -> Vec<u8> {
    let mut archive = CpkArchive::open(File::open(cpk).unwrap()).unwrap();
    let entry = archive
        .entries()
        .iter()
        .find(|entry| entry.path == path)
        .unwrap_or_else(|| panic!("no {path} in the CPK"))
        .clone();
    archive.read(&entry).unwrap()
}

/// What the override file for the CPK path `path` holds: other bytes than a batch's entry
/// at that path (`batch` writes the path itself).
fn override_bytes(path: &str) -> Vec<u8> {
    format!("override of {path}").into_bytes()
}

/// Overrides at the CPK paths `paths`, each a file in `folder` holding
/// `override_bytes(path)`.
fn overrides(folder: &Path, paths: &[&str]) -> BTreeMap<String, PathBuf> {
    let folder = folder.join("overrides");
    fs::create_dir_all(&folder).unwrap();
    paths
        .iter()
        .enumerate()
        .map(|(index, path)| {
            let file = folder.join(format!("{index}.bin"));
            fs::write(&file, override_bytes(path)).unwrap();
            ((*path).to_owned(), file)
        })
        .collect()
}

/// The `duplicate_path` finding naming `path`.
fn duplicate(path: &str) -> Message {
    tool_message(
        Code::DuplicatePath,
        Scope::Run,
        Disposition::Keep,
        vec![("path", path.to_owned())],
    )
}

#[test]
fn the_overrides_go_first_and_replace_a_task_s_entry_at_their_path() {
    let temp = scratch("writer_overrides");
    let folder = temp.path();
    let path = folder.join("cup.cpk");
    let mut output = CpkOutput::new(
        OutputSink::cpk(path.clone()),
        overrides(folder, &["z/over.bin", "a/over.bin"]),
        "",
        None,
    );

    let committed = output
        .submit(batch(0, &["a/over.bin", "b/own.bin"], None))
        .unwrap();

    assert_eq!(committed.len(), 1);
    assert_eq!(committed[0].0, 0);
    assert_eq!(committed[0].2, [note(0), duplicate("a/over.bin")]);
    let message = &committed[0].2[1];
    assert_eq!(message.code.code, "duplicate_path");
    assert_eq!(
        (message.severity, message.disposition, &message.scope),
        (
            studio_core::Severity::Warning,
            Disposition::Keep,
            &Scope::Run
        )
    );
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    assert_eq!(
        layout(&path),
        [
            "a/over.bin",
            "z/over.bin",
            "b/own.bin",
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
    assert_eq!(entry(&path, "a/over.bin"), override_bytes("a/over.bin"));
    assert_eq!(entry(&path, "b/own.bin"), b"b/own.bin");
}

#[test]
fn an_override_at_a_bin_s_path_replaces_the_bin_and_finish_reports_it() {
    let temp = scratch("writer_override_bin");
    let folder = temp.path();
    let path = folder.join("cup.cpk");
    let mut output = CpkOutput::new(
        OutputSink::cpk(path.clone()),
        overrides(folder, &[paths::TEAM_COLOR]),
        "",
        None,
    );
    output.submit(batch(0, &["a/b.bin"], None)).unwrap();

    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes21,
            WorkingBins::bundled(PesVersion::Pes21, &Templates::embedded()),
            BinsEdits {
                team_colors: &team_714_colors(),
                ..BinsEdits::empty()
            },
            &Templates::embedded(),
        )
        .unwrap();

    assert!(written.team);
    assert_eq!(messages, [duplicate(paths::TEAM_COLOR)]);
    assert_eq!(
        layout(&path),
        [paths::TEAM_COLOR, "a/b.bin", paths::UNI_COLOR]
    );
    assert_eq!(
        entry(&path, paths::TEAM_COLOR),
        override_bytes(paths::TEAM_COLOR)
    );
}

#[test]
fn a_kit_whose_entry_is_overridden_still_gives_its_kit_config_and_colors_to_the_bins() {
    let temp = scratch("writer_override_kit");
    let folder = temp.path();
    let path = folder.join("cup.cpk");
    let mut output = CpkOutput::new(
        OutputSink::cpk(path.clone()),
        overrides(folder, &["kit/kit.ftex"]),
        "",
        None,
    );

    let committed = output.submit(kit_batch(0, &["kit/kit.ftex"])).unwrap();

    assert_eq!(committed.len(), 1);
    assert_eq!(committed[0].0, 0);
    assert_eq!(committed[0].2, [note(0), duplicate("kit/kit.ftex")]);
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    assert_eq!(entry(&path, "kit/kit.ftex"), override_bytes("kit/kit.ftex"));
    let bin = UniformParameter::read(&entry(&path, paths::UNIFORM_PARAMETER)).unwrap();
    assert_eq!(bin.get("kit"), Some(&[7; 120][..]));
    let kit_colors = entry(&path, paths::UNI_COLOR);
    let start = kit_record(792);
    assert_eq!(
        kit_colors[start + 5..start + 13],
        [0x10, 0x0b, 0xc1, 0x12, 0x00, 0x41, 0x41, 0x41],
        "the kit's entry is merged into team 792's record"
    );
}

#[test]
fn overrides_and_no_committed_batch_still_write_the_cpk_with_the_bins() {
    let temp = scratch("writer_overrides_alone");
    let folder = temp.path();
    let path = folder.join("run/cup.cpk");
    let mut output = CpkOutput::new(
        OutputSink::cpk(path.clone()),
        overrides(folder, &["a/over.bin"]),
        "",
        None,
    );
    // A failed task commits nothing.
    output.submit(batch(0, &[], None)).unwrap();

    assert!(finish_plain(output, PesVersion::Pes21).unwrap());

    assert_eq!(
        layout(&path),
        ["a/over.bin", paths::TEAM_COLOR, paths::UNI_COLOR]
    );
    assert_eq!(entry(&path, "a/over.bin"), override_bytes("a/over.bin"));
    assert!(
        entry(&path, paths::UNI_COLOR) == bundled_uni_color(),
        "no kit committed"
    );
}

/// An output into `<folder>/cup.cpk` after `overrides`, the batches of `refs_tasks` going
/// into `<folder>/refs.cpk`.
fn with_refs_cpk(
    folder: &Path,
    overrides: BTreeMap<String, PathBuf>,
    refs_tasks: Range<usize>,
) -> CpkOutput {
    CpkOutput::new(OutputSink::cpk(folder.join("cup.cpk")), overrides, "", None)
        .with_referees(Referees::cpk(folder.join("refs.cpk"), refs_tasks))
}

/// `entries`, then every game path of the embedded Fox referee template tree but those of
/// `left_out`: a refs CPK's layout.
fn then_tree(entries: &[&str], left_out: &[&str]) -> Vec<String> {
    let tree = Templates::embedded()
        .referee_tree(Engine::Fox)
        .map(|(path, _)| path)
        .filter(|path| !left_out.contains(path))
        .collect::<Vec<_>>();
    entries
        .iter()
        .chain(&tree)
        .map(|path| (*path).to_owned())
        .collect()
}

/// The game path of the Fox referee template tree's `RefereeAppearance.bin`.
const REFEREE_APPEARANCE: &str =
    "common/character0/model/character/appearance/RefereeAppearance.bin";

/// `output` finished for PES 21 on the bundled bins with no team colors.
fn finish_pes21(output: CpkOutput) -> (Written, Vec<Message>) {
    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes21,
            bundled(),
            BinsEdits::empty(),
            &Templates::embedded(),
        )
        .unwrap();
    (written, messages)
}

#[test]
fn the_refs_export_s_batches_go_into_the_refs_cpk_and_a_team_s_into_the_team_cpk() {
    let temp = scratch("writer_refs_split");
    let folder = temp.path();
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 1..3);
    for batch in [
        batch(0, &["team/a.bin"], None),
        batch(1, &["refs/a.bin"], None),
        batch(2, &["refs/b.bin"], None),
        batch(3, &["team/b.bin"], None),
    ] {
        output.submit(batch).unwrap();
    }

    let (written, messages) = finish_pes21(output);

    assert_eq!(
        written,
        Written {
            team: true,
            refs: true
        }
    );
    assert_eq!(messages, []);
    assert_eq!(
        layout(&folder.join("cup.cpk")),
        [
            "team/a.bin",
            "team/b.bin",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR
        ]
    );
    // The tree follows the refs export's entries, with its embedded bytes.
    let refs = folder.join("refs.cpk");
    assert_eq!(layout(&refs), then_tree(&["refs/a.bin", "refs/b.bin"], &[]));
    for (path, bytes) in Templates::embedded().referee_tree(Engine::Fox) {
        assert!(entry(&refs, path) == bytes, "{path}");
    }
}

#[test]
fn a_run_whose_only_commit_is_the_refs_export_s_writes_the_bins_for_the_referee_configs() {
    let temp = scratch("writer_refs_alone");
    let folder = temp.path();
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 0..1);
    output.submit(batch(0, &["refs/a.bin"], None)).unwrap();
    // A team's failed task commits nothing.
    output.submit(batch(1, &[], None)).unwrap();

    let (written, messages) = finish_pes21(output);

    assert_eq!(
        written,
        Written {
            team: true,
            refs: true
        }
    );
    assert_eq!(messages, []);
    let refs = folder.join("refs.cpk");
    assert_eq!(layout(&refs), then_tree(&["refs/a.bin"], &[]));
    // The team side holds the bins alone, the referee configs' entries among them, and
    // nothing of the failed kit's.
    assert_eq!(
        layout(&folder.join("cup.cpk")),
        [
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR
        ]
    );
    let written: Vec<(&str, Vec<u8>)> = Templates::embedded()
        .referee_tree(Engine::Fox)
        .map(|(path, _)| (path, entry(&refs, path)))
        .collect();
    let bin = team_uniform_parameter(folder);
    assert_config_entries(&bin, &written);
    assert_eq!(bin.get("kit"), None);
}

#[test]
fn on_pes_17_a_run_whose_only_commit_is_the_refs_export_s_writes_the_refs_cpk_alone() {
    let temp = scratch("writer_refs_alone_pes17");
    let folder = temp.path();
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 0..1);
    output.submit(batch(0, &["refs/a.bin"], None)).unwrap();

    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes17,
            WorkingBins::bundled(PesVersion::Pes17, &Templates::embedded()),
            BinsEdits::empty(),
            &Templates::embedded(),
        )
        .unwrap();

    // The pre-Fox referee configs are loose files alone: no bin to change.
    assert_eq!(
        written,
        Written {
            team: false,
            refs: true
        }
    );
    assert_eq!(messages, []);
    assert!(!folder.join("cup.cpk").exists(), "no team CPK");
}

#[test]
fn a_refs_export_that_commits_nothing_writes_neither_the_refs_cpk_nor_the_tree() {
    let temp = scratch("writer_refs_nothing");
    let folder = temp.path();
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 0..1);
    // The refs export's one task failed.
    output.submit(batch(0, &[], None)).unwrap();
    output.submit(batch(1, &["team/a.bin"], None)).unwrap();

    let (written, messages) = finish_pes21(output);

    assert_eq!(
        written,
        Written {
            team: true,
            refs: false
        }
    );
    assert_eq!(messages, []);
    assert!(!folder.join("refs.cpk").exists(), "no refs CPK");
    assert_eq!(
        layout(&folder.join("cup.cpk")),
        ["team/a.bin", paths::TEAM_COLOR, paths::UNI_COLOR],
        "no tree on the team side"
    );
}

#[test]
fn an_override_at_a_tree_path_leaves_that_entry_out_of_the_refs_cpk_with_duplicate_path() {
    let temp = scratch("writer_refs_tree_override");
    let folder = temp.path();
    let overrides = overrides(folder, &[REFEREE_APPEARANCE]);
    let mut output = with_refs_cpk(folder, overrides, 0..1);
    output.submit(batch(0, &["refs/a.bin"], None)).unwrap();

    let (written, messages) = finish_pes21(output);

    assert_eq!(
        written,
        Written {
            team: true,
            refs: true
        }
    );
    assert_eq!(messages, [duplicate(REFEREE_APPEARANCE)]);
    assert_eq!(
        layout(&folder.join("refs.cpk")),
        then_tree(&["refs/a.bin"], &[REFEREE_APPEARANCE])
    );
    // The override goes into the team side, as every override does.
    let team = folder.join("cup.cpk");
    assert_eq!(
        layout(&team),
        [
            REFEREE_APPEARANCE,
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR
        ]
    );
    assert_eq!(
        entry(&team, REFEREE_APPEARANCE),
        override_bytes(REFEREE_APPEARANCE)
    );
}

#[test]
fn a_refs_task_s_entry_at_a_tree_path_replaces_the_tree_s_file_with_no_finding() {
    let temp = scratch("writer_refs_tree_replaced");
    let folder = temp.path();
    let texture = "common/character1/model/character/uniform/common/999/refkit/texture.dds";
    let templates = Templates::embedded();
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 0..1);
    output
        .submit(TaskBatch {
            entries: vec![(texture.to_owned(), b"the member's refkit texture".to_vec())],
            ..batch(0, &[], None)
        })
        .unwrap();

    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes17,
            WorkingBins::bundled(PesVersion::Pes17, &templates),
            BinsEdits::empty(),
            &templates,
        )
        .unwrap();

    assert_eq!(
        written,
        Written {
            team: false,
            refs: true
        }
    );
    assert_eq!(messages, []);
    let refs = folder.join("refs.cpk");
    let layout = layout(&refs);
    assert_eq!(
        layout.len(),
        51,
        "the task's texture and the 50 other tree files"
    );
    assert_eq!(layout[0], texture, "the task's entry first");
    assert_eq!(entry(&refs, texture), b"the member's refkit texture");
    let mut others = 0;
    for (path, template) in templates.referee_tree(Engine::PreFox) {
        if path == texture {
            continue;
        }
        others += 1;
        assert!(entry(&refs, path) == template, "{path}");
    }
    assert_eq!(others, 50);
}

/// The bytes the marker task writes as each referee kit's texture.
const MARKER_TEXTURE: &[u8] = b"the member's marker texture";

/// The bytes the marker task writes as the marker model.
const MARKER_MODEL: &[u8] = b"the member's marker model";

/// The entries the marker task commits on Fox: the marker texture as each of the five
/// referee kits', then the marker model as collar 255.
fn marker_entries() -> Vec<Entry> {
    let mut entries: Vec<Entry> = (1..=5)
        .map(|kit| (paths::referee_kit_texture(kit), MARKER_TEXTURE.to_vec()))
        .collect();
    entries.push((paths::referee_marker(Engine::Fox), MARKER_MODEL.to_vec()));
    entries
}

/// The refs CPK written into `folder` for `version` with `templates` when the refs export's
/// one batch commits `entries`: each game path of the version's template tree with its
/// bytes there.
fn refs_tree(
    folder: &Path,
    version: PesVersion,
    templates: &Templates,
    entries: &[Entry],
) -> Vec<(&'static str, Vec<u8>)> {
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 0..1);
    output
        .submit(TaskBatch {
            entries: entries.to_vec(),
            ..batch(0, &[], None)
        })
        .unwrap();
    output
        .finish(
            version,
            WorkingBins::bundled(version, templates),
            BinsEdits::empty(),
            templates,
        )
        .unwrap();
    let refs = folder.join("refs.cpk");
    templates
        .referee_tree(version.engine())
        .map(|(path, _)| (path, entry(&refs, path)))
        .collect()
}

/// The offsets at which `written` differs from `template`, both 120-byte kit configs.
fn differing_offsets(written: &[u8], template: &[u8]) -> Vec<usize> {
    assert_eq!((written.len(), template.len()), (120, 120));
    (0..120)
        .filter(|at| written[*at] != template[*at])
        .collect()
}

#[test]
fn with_the_marker_every_referee_kit_config_wears_its_collar_and_nothing_else_changes() {
    let temp = scratch("writer_refs_marker");
    let templates = Templates::embedded();
    let batch = marker_entries();
    for version in [
        PesVersion::Pes18,
        PesVersion::Pes19,
        PesVersion::Pes20,
        PesVersion::Pes21,
    ] {
        let folder = temp.path().join(version.to_string());
        fs::create_dir_all(&folder).unwrap();
        let written = refs_tree(&folder, version, &templates, &batch);

        let mut configs = 0;
        for ((path, written), (_, template)) in
            written.iter().zip(templates.referee_tree(Engine::Fox))
        {
            if path.starts_with(paths::REFEREE_KIT_CONFIGS) {
                configs += 1;
                assert_eq!(template[0x14..0x16], [105, 105], "{path}");
                assert_eq!(
                    differing_offsets(written, template),
                    [0x14, 0x15],
                    "{version} {path}"
                );
                assert_eq!(written[0x14..0x16], [255, 255], "{version} {path}");
            } else if path.ends_with(".ftex") && !path.ends_with("_srm.ftex") {
                assert_eq!(written.as_slice(), MARKER_TEXTURE, "{version} {path}");
            } else {
                assert!(written == template, "{version} {path}");
            }
        }
        assert_eq!(configs, 20, "{version}");
    }
}

/// The `UniformParameter.bin` of the team CPK `cup.cpk` in `folder`.
fn team_uniform_parameter(folder: &Path) -> UniformParameter {
    UniformParameter::read(&entry(&folder.join("cup.cpk"), paths::UNIFORM_PARAMETER)).unwrap()
}

/// Asserts that `bin` holds each of the 20 referee kit configs among `written` (game path,
/// bytes) as the entry of its file name, with its bytes.
fn assert_config_entries(bin: &UniformParameter, written: &[(&str, Vec<u8>)]) {
    let mut configs = 0;
    for (path, bytes) in written {
        let Some(name) = path.strip_prefix(paths::REFEREE_KIT_CONFIGS) else {
            continue;
        };
        configs += 1;
        assert_eq!(bin.get(name), Some(bytes.as_slice()), "{path}");
    }
    assert_eq!(configs, 20);
}

#[test]
fn with_the_marker_every_referee_kit_config_is_also_its_entry_in_the_team_side_s_bin() {
    let temp = scratch("writer_refs_marker_entries");
    let templates = Templates::embedded();
    let batch = marker_entries();
    for version in [
        PesVersion::Pes18,
        PesVersion::Pes19,
        PesVersion::Pes20,
        PesVersion::Pes21,
    ] {
        let folder = temp.path().join(version.to_string());
        fs::create_dir_all(&folder).unwrap();
        let written = refs_tree(&folder, version, &templates, &batch);

        // No team batch went in: the team side is written for the bin alone.
        assert_eq!(
            layout(&folder.join("cup.cpk")),
            [
                paths::UNIFORM_PARAMETER,
                paths::TEAM_COLOR,
                paths::UNI_COLOR
            ],
            "{version}"
        );
        let bin = team_uniform_parameter(&folder);
        assert_config_entries(&bin, &written);
        for (path, bytes) in &written {
            if path.ends_with(".ftex") && !path.ends_with("_srm.ftex") {
                assert_eq!(bytes.as_slice(), MARKER_TEXTURE, "{version} {path}");
            }
        }
        assert_eq!(
            bin.get("referee_DEF_1.bin").unwrap()[0x14..0x16],
            [255, 255],
            "{version}"
        );
    }
}

#[test]
fn a_referee_kit_config_an_override_holds_gets_no_entry() {
    let temp = scratch("writer_refs_config_override");
    let folder = temp.path();
    let def_1 = "common/character0/model/character/uniform/team/referee/referee_DEF_1.bin";
    let overrides = overrides(folder, &[def_1]);
    let mut output = with_refs_cpk(folder, overrides, 0..1);
    let marker = paths::referee_marker(Engine::Fox);
    output.submit(batch(0, &[&marker], None)).unwrap();

    let (_, messages) = finish_pes21(output);

    assert_eq!(messages, [duplicate(def_1)]);
    let bin = team_uniform_parameter(folder);
    // The base's entry stays, collar 105, while the configs written wear the marker's.
    let base = bundled().uniform_parameter.unwrap();
    assert_eq!(bin.get("referee_DEF_1.bin"), base.get("referee_DEF_1.bin"));
    assert_eq!(
        bin.get("referee_DEF_1.bin").unwrap()[0x14..0x16],
        [105, 105]
    );
    assert_eq!(
        bin.get("referee_DEF_2.bin").unwrap()[0x14..0x16],
        [255, 255]
    );
}

#[test]
fn the_pre_fox_marker_replaces_the_tree_s_prop_texture_and_the_configs_keep_collar_26() {
    let temp = scratch("writer_refs_marker_pes17");
    let folder = temp.path();
    let marker = paths::referee_marker(Engine::PreFox);
    let templates = Templates::embedded();
    let mut output = with_refs_cpk(folder, BTreeMap::new(), 0..1);
    output
        .submit(TaskBatch {
            entries: vec![(marker.clone(), b"the member's marker".to_vec())],
            ..batch(0, &[], None)
        })
        .unwrap();

    output
        .finish(
            PesVersion::Pes17,
            WorkingBins::bundled(PesVersion::Pes17, &templates),
            BinsEdits::empty(),
            &templates,
        )
        .unwrap();

    let refs = folder.join("refs.cpk");
    let layout = layout(&refs);
    assert_eq!(layout.len(), 51, "the marker and the 50 other tree files");
    assert_eq!(layout[0], marker, "the marker first");
    assert_eq!(entry(&refs, &marker), b"the member's marker");
    let mut configs = 0;
    let mut others = 0;
    for (path, template) in templates.referee_tree(Engine::PreFox) {
        if path == marker {
            continue;
        }
        others += 1;
        assert!(entry(&refs, path) == template, "{path}");
        if path.starts_with(paths::REFEREE_KIT_CONFIGS) {
            configs += 1;
            // The pre-Fox templates wear collar 26, whose referee model the tree carries.
            assert_eq!(template[0x14..0x16], [26, 26], "{path}");
        }
    }
    assert_eq!((others, configs), (50, 20));
}

#[test]
fn without_the_marker_every_referee_kit_config_is_the_template_s() {
    let temp = scratch("writer_refs_no_marker");
    let templates = Templates::embedded();
    let written = refs_tree(
        temp.path(),
        PesVersion::Pes21,
        &templates,
        &[("refs/a.bin".to_owned(), b"refs/a.bin".to_vec())],
    );

    for ((path, written), (_, template)) in written.iter().zip(templates.referee_tree(Engine::Fox))
    {
        assert!(written == template, "{path}");
    }
}

#[test]
fn a_replaced_referee_kit_config_keeps_its_own_bytes_and_wears_the_marker_s_collar() {
    let temp = scratch("writer_refs_marker_replaced");
    let def_1 = "common/character0/model/character/uniform/team/referee/referee_DEF_1.bin";
    let embedded = Templates::embedded()
        .referee_tree(Engine::Fox)
        .find(|(path, _)| *path == def_1)
        .map(|(_, bytes)| bytes.to_vec())
        .unwrap();
    // A valid config other than the template: one byte of its colors changed.
    let mut replacement = embedded.clone();
    replacement[0x10] ^= 0x01;
    let data = temp.path().join("data");
    let file = data.join("templates/referees_fox").join(def_1);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, &replacement).unwrap();
    let (templates, _) = Templates::read(Some(&data)).unwrap();
    let marker = paths::referee_marker(Engine::Fox);
    let output = temp.path().join("output");
    fs::create_dir_all(&output).unwrap();

    let written = refs_tree(
        &output,
        PesVersion::Pes21,
        &templates,
        &[(marker, MARKER_MODEL.to_vec())],
    );

    let (_, written) = written.iter().find(|(path, _)| *path == def_1).unwrap();
    assert_eq!(differing_offsets(written, &replacement), [0x14, 0x15]);
    assert_eq!(written[0x14..0x16], [255, 255]);
    assert_ne!(written[0x10], embedded[0x10], "the replacement's own byte");
}

#[test]
fn a_referee_kit_config_that_does_not_decode_is_the_error_naming_it_with_the_marker() {
    let temp = scratch("writer_refs_marker_broken");
    let def_1 = "common/character0/model/character/uniform/team/referee/referee_DEF_1.bin";
    let data = temp.path().join("data");
    let file = data.join("templates/referees_fox").join(def_1);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, b"not a kit config").unwrap();
    let (templates, _) = Templates::read(Some(&data)).unwrap();
    let mut output = with_refs_cpk(temp.path(), BTreeMap::new(), 0..1);
    output
        .submit(batch(0, &[&paths::referee_marker(Engine::Fox)], None))
        .unwrap();

    let error = output
        .finish(PesVersion::Pes21, bundled(), BinsEdits::empty(), &templates)
        .expect_err("an undecodable config with the marker");

    assert!(
        format!("{error:#}").starts_with(&format!("{def_1} is not a kit config")),
        "{error:#}"
    );
}

#[test]
fn referees_without_a_refs_cpk_bring_the_tree_into_the_sink_when_one_of_theirs_committed() {
    let temp = scratch("writer_refs_in_sink");
    let folder = temp.path();
    let in_sink = |name: &str| {
        CpkOutput::new(
            OutputSink::cpk(folder.join(name)),
            BTreeMap::new(),
            "",
            None,
        )
        .with_referees(Referees::in_sink(0..1))
    };

    let mut output = in_sink("committed.cpk");
    output.submit(batch(0, &["refs/a.bin"], None)).unwrap();
    let (written, messages) = finish_pes21(output);
    assert_eq!(
        written,
        Written {
            team: true,
            refs: false
        }
    );
    assert_eq!(messages, []);
    let mut expected = then_tree(&["refs/a.bin"], &[]);
    expected.extend([
        paths::UNIFORM_PARAMETER.to_owned(),
        paths::TEAM_COLOR.to_owned(),
        paths::UNI_COLOR.to_owned(),
    ]);
    let committed = folder.join("committed.cpk");
    assert_eq!(layout(&committed), expected);
    let written: Vec<(&str, Vec<u8>)> = Templates::embedded()
        .referee_tree(Engine::Fox)
        .map(|(path, _)| (path, entry(&committed, path)))
        .collect();
    let bin = UniformParameter::read(&entry(&committed, paths::UNIFORM_PARAMETER)).unwrap();
    assert_config_entries(&bin, &written);

    // With the marker among them the tree's configs wear its collar there too.
    let mut output = in_sink("marked.cpk");
    output
        .submit(TaskBatch {
            entries: marker_entries(),
            ..batch(0, &[], None)
        })
        .unwrap();
    finish_pes21(output);
    let marked = folder.join("marked.cpk");
    let written: Vec<(&str, Vec<u8>)> = Templates::embedded()
        .referee_tree(Engine::Fox)
        .filter(|(path, _)| path.starts_with(paths::REFEREE_KIT_CONFIGS))
        .map(|(path, _)| (path, entry(&marked, path)))
        .collect();
    for (path, bytes) in &written {
        assert_eq!(bytes[0x14..0x16], [255, 255], "{path}");
    }
    let bin = UniformParameter::read(&entry(&marked, paths::UNIFORM_PARAMETER)).unwrap();
    assert_config_entries(&bin, &written);

    // The refs export's task failed: no tree, though a team's entry went in.
    let mut output = in_sink("failed.cpk");
    output.submit(batch(0, &[], None)).unwrap();
    output.submit(batch(1, &["team/a.bin"], None)).unwrap();
    let (written, _) = finish_pes21(output);
    assert!(written.team);
    assert_eq!(
        layout(&folder.join("failed.cpk")),
        ["team/a.bin", paths::TEAM_COLOR, paths::UNI_COLOR]
    );
}

#[test]
fn an_override_at_a_refs_entry_s_path_leaves_it_out_and_goes_into_the_team_cpk() {
    let temp = scratch("writer_refs_override");
    let folder = temp.path();
    let overrides = overrides(folder, &["refs/over.bin"]);
    let mut output = with_refs_cpk(folder, overrides, 0..1);

    let committed = output
        .submit(batch(0, &["refs/over.bin", "refs/own.bin"], None))
        .unwrap();

    assert_eq!(committed.len(), 1);
    assert_eq!(committed[0].0, 0);
    assert_eq!(committed[0].2, [note(0), duplicate("refs/over.bin")]);
    let (written, _) = finish_pes21(output);
    assert_eq!(
        written,
        Written {
            team: true,
            refs: true
        }
    );
    assert_eq!(
        layout(&folder.join("refs.cpk")),
        then_tree(&["refs/own.bin"], &[])
    );
    let team = folder.join("cup.cpk");
    assert_eq!(
        layout(&team),
        [
            "refs/over.bin",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR
        ]
    );
    assert_eq!(
        entry(&team, "refs/over.bin"),
        override_bytes("refs/over.bin")
    );
}

#[test]
fn an_override_that_cannot_be_read_fails_the_cpk_naming_the_file() {
    let temp = scratch("writer_override_gone");
    let folder = temp.path();
    let gone = overrides(folder, &["a/over.bin"]);
    let file = gone["a/over.bin"].clone();
    fs::remove_file(&file).unwrap();
    let expected = format!("cannot read the override {}", file.display());

    // At the first entry a task commits.
    let mut output = CpkOutput::new(
        OutputSink::cpk(folder.join("first.cpk")),
        gone.clone(),
        "",
        None,
    );
    let error = output.submit(batch(0, &["b/own.bin"], None)).unwrap_err();
    assert_eq!(error.to_string(), expected);

    // At the end, when no task committed anything.
    let output = CpkOutput::new(OutputSink::cpk(folder.join("last.cpk")), gone, "", None);
    let error = finish_plain(output, PesVersion::Pes21).unwrap_err();
    assert_eq!(error.to_string(), expected);
}

#[test]
fn batches_are_laid_out_in_manifest_order_and_the_bins_last() {
    let temp = scratch("writer_order");
    let folder = temp.path();
    let path = folder.join("run/cup.cpk");
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);

    output.submit(batch(2, &["a/first.bin"], None)).unwrap();
    output
        .submit(batch(1, &["z/second.bin"], Some("kit")))
        .unwrap();
    assert!(!path.exists(), "nothing is written before task 0 arrives");
    output
        .submit(batch(0, &["m/third.bin", "b/fourth.bin"], None))
        .unwrap();

    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    assert_eq!(
        layout(&path),
        [
            "m/third.bin",
            "b/fourth.bin",
            "z/second.bin",
            "a/first.bin",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR,
        ]
    );
    let mut archive = CpkArchive::open(File::open(&path).unwrap()).unwrap();
    let entry = archive
        .entries()
        .iter()
        .find(|entry| entry.path == paths::UNIFORM_PARAMETER)
        .unwrap()
        .clone();
    let bin = UniformParameter::read(&archive.read(&entry).unwrap()).unwrap();
    assert_eq!(bin.get("kit"), Some(&[7; 120][..]));
    let base = UniformParameter::read(
        Templates::embedded()
            .uniform_parameter_base(PesVersion::Pes21)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(bin.len(), base.len() + 1, "the base's entries are kept");
}

#[test]
fn uniform_parameter_bin_is_built_on_the_working_one() {
    let temp = scratch("writer_working_uniform_parameter");
    let path = temp.path().join("cup.cpk");
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
    output.submit(batch(0, &["a/b.bin"], Some("kit"))).unwrap();
    // PES 18's base stands in for an installed bin: it is not the one a PES 21 run bundles.
    let templates = Templates::embedded();
    let working = templates.uniform_parameter_base(PesVersion::Pes18).unwrap();
    let bins = WorkingBins {
        uniform_parameter: Some(UniformParameter::read(working).unwrap()),
        ..bundled()
    };

    let (written, _entries, _, _) = output
        .finish(
            PesVersion::Pes21,
            bins,
            BinsEdits::empty(),
            &Templates::embedded(),
        )
        .unwrap();

    assert!(written.team);
    let bin = UniformParameter::read(&entry(&path, paths::UNIFORM_PARAMETER)).unwrap();
    let mut expected = UniformParameter::read(working).unwrap();
    expected.insert("kit".to_owned(), vec![7; 120]).unwrap();
    assert!(
        bin.write() == expected.write(),
        "the working bin with the kit's config added"
    );
}

#[test]
fn the_arrival_order_changes_no_byte_of_the_cpk() {
    let temp = scratch("writer_arrival");
    let folder = temp.path();
    let mut written = Vec::new();
    for (name, reversed) in [("forward", false), ("reversed", true)] {
        let path = folder.join(format!("{name}.cpk"));
        let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
        let mut batches = three_batches();
        if reversed {
            batches.reverse();
        }
        for batch in batches {
            output.submit(batch).unwrap();
        }
        assert!(finish_plain(output, PesVersion::Pes21).unwrap());
        written.push(fs::read(&path).unwrap());
    }
    assert_eq!(written[0], written[1]);
}

#[test]
fn submit_returns_each_committed_batch_and_its_messages_in_manifest_order() {
    let temp = scratch("writer_committed");
    let folder = temp.path();
    let mut output = CpkOutput::new(
        OutputSink::cpk(folder.join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    let [first, second, mut third] = three_batches();
    // Task 2 finished before task 0's own `now` (a fast task beside a slow one), and
    // arrives first: each committed batch still carries its own `finished`.
    third.finished = first.finished - Duration::from_secs(1);
    let finished = [first.finished, second.finished, third.finished];

    assert_eq!(output.submit(third).unwrap(), [], "task 2 waits for 0");
    assert_eq!(
        output.submit(first).unwrap(),
        [(0, finished[0], vec![note(0)], false)]
    );
    assert_eq!(
        output.submit(second).unwrap(),
        [
            (1, finished[1], vec![note(1)], false),
            (2, finished[2], vec![note(2)], false)
        ]
    );
}

#[test]
fn a_failed_commit_releases_the_permits_of_the_batches_waiting_behind_it() {
    let temp = scratch("writer_failed_commit");
    let folder = temp.path();
    let mut output = CpkOutput::new(
        OutputSink::cpk(folder.join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    let budget = MemoryBudget::new(1);
    let mut waiting = batch(1, &["a/waiting.bin"], None);
    waiting.permit = Some(Arc::new(budget.acquire(1).unwrap()));
    output.submit(waiting).unwrap();

    // Two entries with one path: the CPK refuses the second.
    let error = output
        .submit(batch(0, &["a/twice.bin", "a/twice.bin"], None))
        .unwrap_err();
    assert!(
        error.to_string().contains("cannot add a/twice.bin"),
        "{error}"
    );

    let (admitted_tx, admitted) = mpsc::channel();
    thread::spawn(move || admitted_tx.send(budget.acquire(1).is_ok()).unwrap());
    assert_eq!(
        admitted.recv_timeout(GUARD),
        Ok(true),
        "the waiting batch's permit was released"
    );
}

#[test]
fn a_failed_task_contributes_nothing_not_even_its_kit_config() {
    let temp = scratch("writer_failed");
    let folder = temp.path();
    let path = folder.join("run/cup.cpk");
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);

    output.submit(batch(0, &[], None)).unwrap();

    assert!(!finish_plain(output, PesVersion::Pes21).unwrap());
    assert!(!folder.join("run").exists(), "no file and no folder");
}

#[test]
fn a_batch_that_never_arrives_is_an_error() {
    let temp = scratch("writer_gap");
    let mut output = CpkOutput::new(
        OutputSink::cpk(temp.path().join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    output.submit(batch(1, &["a/b.bin"], None)).unwrap();
    let error = finish_plain(output, PesVersion::Pes21).unwrap_err();
    assert_eq!(
        error.to_string(),
        "the writer never received task 0 of the manifest"
    );
}

#[test]
fn a_kit_config_for_a_version_without_the_bin_is_an_error() {
    let temp = scratch("writer_pre_fox");
    let mut output = CpkOutput::new(
        OutputSink::cpk(temp.path().join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    output.submit(batch(0, &["a/b.bin"], Some("kit"))).unwrap();
    let error = finish_plain(output, PesVersion::Pes17).unwrap_err();
    assert_eq!(error.to_string(), "PES 2017 has no UniformParameter.bin");
}

/// The start of team `team_id`'s `TeamColor.bin` record.
fn team_record(team_id: usize) -> usize {
    (team_id - 100) * 16
}

/// Team 714's two colors, as its root `colors.txt` gives them.
fn team_714_colors() -> Vec<(u16, Vec<Rgb>)> {
    vec![(714, vec![[0xc1, 0x12, 0x00], [0x41, 0x41, 0x41]])]
}

/// A run committing one entry, finished on `bins` with team 714's colors: the CPK's
/// `TeamColor.bin` and the findings `finish` returned.
fn team_color_run(name: &str, bins: WorkingBins) -> (Vec<u8>, Vec<Message>) {
    let temp = scratch(name);
    let path = temp.path().join("cup.cpk");
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
    output.submit(batch(0, &["a/b.bin"], None)).unwrap();
    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes21,
            bins,
            BinsEdits {
                team_colors: &team_714_colors(),
                ..BinsEdits::empty()
            },
            &Templates::embedded(),
        )
        .unwrap();
    assert!(written.team);
    let mut archive = CpkArchive::open(File::open(&path).unwrap()).unwrap();
    let entry = archive
        .entries()
        .iter()
        .find(|entry| entry.path == paths::TEAM_COLOR)
        .unwrap()
        .clone();
    (archive.read(&entry).unwrap(), messages)
}

#[test]
fn team_color_bin_is_the_working_bin_with_each_team_s_colors_set() {
    let base = bundled_team_color();
    let (bin, messages) = team_color_run("writer_team_colors", bundled());
    let mut expected = base;
    let record = team_record(714);
    expected[record + 4..record + 10].copy_from_slice(&[0xc1, 0x12, 0x00, 0x41, 0x41, 0x41]);
    assert!(bin == expected, "only team 714's first two colors differ");
    assert_eq!(messages, []);
}

#[test]
fn a_working_bin_s_broken_header_is_repaired_and_reported() {
    let mut broken = bundled_team_color();
    let record = team_record(799);
    broken[record..record + 4].copy_from_slice(&[0xc1, 0x12, 0x00, 0x41]);
    let (bin, messages) = team_color_run(
        "writer_team_color_repaired",
        WorkingBins {
            team_color: TeamColorBin::read(broken.clone()).unwrap(),
            ..bundled()
        },
    );
    assert_eq!(bin[record..record + 4], [0x1f, 0x03, 0x04, 0x00]);
    // Team 799's record keeps its colors, team 714's gets its own, and every other
    // record is the working bin's.
    let mut expected = broken;
    expected[record..record + 4].copy_from_slice(&[0x1f, 0x03, 0x04, 0x00]);
    let ours = team_record(714);
    expected[ours + 4..ours + 10].copy_from_slice(&[0xc1, 0x12, 0x00, 0x41, 0x41, 0x41]);
    assert!(bin == expected, "only 799's header and 714's colors differ");
    let [message] = messages.as_slice() else {
        panic!("{messages:?}");
    };
    assert_eq!(message.code.code, "bin_header_repaired");
    assert_eq!(
        (message.severity, message.disposition, &message.scope),
        (
            studio_core::Severity::Warning,
            Disposition::Keep,
            &Scope::Run
        )
    );
    assert_eq!(
        message.context,
        [
            ("bin".to_owned(), "TeamColor.bin".to_owned()),
            ("teams".to_owned(), "799".to_owned())
        ]
    );
}

#[test]
fn a_run_that_commits_nothing_builds_no_bin_and_reports_nothing() {
    let temp = scratch("writer_no_entry_no_colors");
    let folder = temp.path().join("run");
    let mut output = CpkOutput::new(
        OutputSink::cpk(folder.join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    output.submit(batch(0, &[], None)).unwrap();
    let mut team_color = bundled_team_color();
    team_color[..4].copy_from_slice(&[1, 2, 3, 4]);
    let broken = WorkingBins {
        team_color: TeamColorBin::read(team_color).unwrap(),
        ..bundled()
    };
    let finished = output
        .finish(
            PesVersion::Pes21,
            broken,
            BinsEdits::empty(),
            &Templates::embedded(),
        )
        .unwrap();
    let nothing = Written {
        team: false,
        refs: false,
    };
    assert_eq!(
        finished,
        (
            nothing,
            OutputCounts::default(),
            Vec::new(),
            BTreeSet::new()
        )
    );
    assert!(!folder.exists(), "no file and no folder");
}

/// The patch is the run's work too: a run that committed nothing but whose patch
/// still holds an entry once its IDs are settled still writes the CPK for it to
/// publish beside, the bins' own work as empty.
#[test]
fn a_run_that_commits_nothing_but_planned_a_patch_still_writes_the_cpk() {
    let temp = scratch("writer_no_entry_patch");
    let folder = temp.path().join("run");
    let mut output = CpkOutput::new(
        OutputSink::cpk(folder.join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    output.submit(batch(0, &[], None)).unwrap();
    // One entry holding a look: it survives the settle whatever committed.
    let patch_teams = [PlannedPatchTeam {
        team: PatchTeam {
            id: 714,
            name: "/co/".to_owned(),
            players: BTreeMap::from([(
                5,
                PatchPlayer {
                    name: None,
                    shirt_name: None,
                    boots_id: None,
                    gloves_id: None,
                    base_copy_id: None,
                    appearance: Some(AppearanceSettings::default().resolved(PesVersion::Pes17)),
                },
            )]),
        },
        rows: Vec::new(),
        own_tasks: BTreeMap::new(),
        face_tasks: BTreeMap::new(),
        fpc_on: BTreeSet::new(),
    }];
    let (written, counts, messages, committed) = output
        .finish(
            PesVersion::Pes17,
            WorkingBins::bundled(PesVersion::Pes17, &Templates::embedded()),
            BinsEdits {
                patch_teams: &patch_teams,
                ..BinsEdits::empty()
            },
            &Templates::embedded(),
        )
        .unwrap();
    assert_eq!(
        (written, counts.files, messages, committed),
        (
            Written {
                team: true,
                refs: false
            },
            2,
            Vec::new(),
            BTreeSet::new()
        )
    );
    assert!(folder.join("cup.cpk").is_file(), "the CPK is written");
}

#[test]
fn a_run_whose_only_work_is_the_root_colors_writes_the_bins() {
    let temp = scratch("writer_no_entry_colors");
    let folder = temp.path().join("run");
    let mut output = CpkOutput::new(
        OutputSink::cpk(folder.join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    output.submit(batch(0, &[], None)).unwrap();
    let mut team_color = bundled_team_color();
    team_color[..4].copy_from_slice(&[1, 2, 3, 4]);
    let broken = WorkingBins {
        team_color: TeamColorBin::read(team_color.clone()).unwrap(),
        ..bundled()
    };
    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes21,
            broken,
            BinsEdits {
                team_colors: &team_714_colors(),
                ..BinsEdits::empty()
            },
            &Templates::embedded(),
        )
        .unwrap();

    assert!(written.team);
    let emitted = entry(&folder.join("cup.cpk"), paths::TEAM_COLOR);
    let record = team_record(714);
    assert_eq!(
        emitted[record + 4..record + 10],
        [0xc1, 0x12, 0x00, 0x41, 0x41, 0x41]
    );
    // The base's record 100 kept its colors; its broken header was repaired and reported.
    assert_eq!(emitted[..4], [0x64, 0x00, 0x04, 0x00]);
    assert_eq!(emitted[4..16], team_color[4..16]);
    let [message] = messages.as_slice() else {
        panic!("{messages:?}");
    };
    assert_eq!(message.code.code, "bin_header_repaired");
}

/// The start of team `team_id`'s `UniColor.bin` record.
fn kit_record(team_id: usize) -> usize {
    (team_id - 100) * 85
}

/// The tracer's goalkeeper kit's entry: icon 11, `#c11200` and `#414141`.
fn tracer_g1() -> KitColorEntry {
    KitColorEntry {
        kit: 0x10,
        icon: 11,
        colors: [[0xc1, 0x12, 0x00], [0x41, 0x41, 0x41]],
    }
}

/// The kit batch at `index` of team 792's goalkeeper kit, its entries `paths` (empty for a
/// failed task).
fn kit_batch(index: usize, paths: &[&str]) -> TaskBatch {
    TaskBatch {
        uni_color: Some((792, tracer_g1())),
        ..batch(index, paths, Some("kit"))
    }
}

/// `batches` submitted in order and finished for PES 21 on `bins` with no team colors: the
/// CPK's `UniColor.bin` and the findings `finish` returned.
fn uni_color_run(
    name: &str,
    batches: Vec<TaskBatch>,
    bins: WorkingBins,
) -> (Vec<u8>, Vec<Message>) {
    let temp = scratch(name);
    let path = temp.path().join("cup.cpk");
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
    for batch in batches {
        output.submit(batch).unwrap();
    }
    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes21,
            bins,
            BinsEdits::empty(),
            &Templates::embedded(),
        )
        .unwrap();
    assert!(written.team);
    let mut archive = CpkArchive::open(File::open(&path).unwrap()).unwrap();
    let entry = archive
        .entries()
        .iter()
        .find(|entry| entry.path == paths::UNI_COLOR)
        .unwrap()
        .clone();
    (archive.read(&entry).unwrap(), messages)
}

#[test]
fn uni_color_bin_is_the_working_bin_with_each_committed_kit_s_entry_merged() {
    let (bin, messages) = uni_color_run(
        "writer_uni_color",
        vec![kit_batch(0, &["kit/kit.ftex"])],
        bundled(),
    );

    assert_eq!(messages, []);
    // Team 792's placeholder record now holds the one kit, then nine unused entries.
    let mut record = vec![0x18, 0x03, 0x00, 0x00, 0x01];
    record.extend([0x10, 0x0b, 0xc1, 0x12, 0x00, 0x41, 0x41, 0x41]);
    for _ in 0..9 {
        record.extend([0xff, 0, 0, 0, 0, 0, 0, 0]);
    }
    let mut expected = bundled_uni_color();
    let start = kit_record(792);
    expected[start..start + 85].copy_from_slice(&record);
    assert!(bin == expected, "only team 792's record differs");
}

#[test]
fn a_failed_kit_task_leaves_uni_color_bin_as_the_working_bin() {
    let (bin, messages) = uni_color_run(
        "writer_uni_color_failed",
        vec![batch(0, &[], None), batch(1, &["a/b.bin"], None)],
        bundled(),
    );

    assert_eq!(messages, []);
    assert!(
        bin == bundled_uni_color(),
        "the failed kit's entry is not applied"
    );
}

#[test]
fn the_menus_kept_are_what_each_team_s_record_holds_once_written() {
    let team = |export_id, team_id, coverage, slots: &[KitSlot]| TeamKits {
        export_id: ExportId(export_id),
        team_id,
        coverage,
        edits: TeamKitEdits {
            fpc: EffectiveTeamKitFpc::Unknown,
            collar: None,
        },
        slots: slots.to_vec(),
        configless: Vec::new(),
    };
    let teams = [
        team(3, 714, ExportCoverage::Full, &[KitSlot::P1, KitSlot::P2]),
        team(4, 790, ExportCoverage::Midcup, &[]),
        // Past the last record of the bin.
        team(5, 921, ExportCoverage::Midcup, &[]),
    ];
    // The bundled record of 714, whose kits' pairs all differ, cut to p1, p2 and p3; 790's, a
    // placeholder, given p3 alone.
    let mut uni_color = UniColorBin::read(bundled_uni_color()).unwrap();
    uni_color.keep_kits(714, &[0, 1, 2]).unwrap();
    let p3 = KitColorEntry {
        kit: 2,
        icon: 7,
        colors: [[1, 2, 3], [4, 5, 6]],
    };
    uni_color.set_kit(790, &p3).unwrap();

    let temp = scratch("writer_written_menus");
    let kept = Arc::new(WrittenMenus::default());
    let sink = OutputSink::cpk(temp.path().join("cup.cpk"));
    let mut output =
        CpkOutput::new(sink, BTreeMap::new(), "", None).with_written_menus(Arc::clone(&kept));
    let p1 = TaskBatch {
        uni_color: Some((
            714,
            KitColorEntry {
                kit: 0,
                ..tracer_g1()
            },
        )),
        ..batch(0, &["kit/kit.ftex"], Some("kit"))
    };
    output.submit(p1).unwrap();
    // p2's task failed.
    output.submit(batch(1, &[], None)).unwrap();
    let bins = WorkingBins {
        uni_color,
        ..bundled()
    };
    let edits = BinsEdits {
        team_kits: &teams,
        ..BinsEdits::empty()
    };
    let templates = Templates::embedded();
    let finished = output.finish(PesVersion::Pes21, bins, edits, &templates);
    assert!(finished.unwrap().0.team);

    let menu = |icon, colors| KitMenu { colors, icon };
    let full = BTreeMap::from([
        (
            KitSlot::P1,
            menu(11, [[0xc1, 0x12, 0x00], [0x41, 0x41, 0x41]]),
        ),
        (
            KitSlot::P2,
            menu(3, [[0x08, 0x2d, 0xa2], [0xec, 0x00, 0x00]]),
        ),
    ]);
    let midcup = BTreeMap::from([(KitSlot::P3, menu(7, [[1, 2, 3], [4, 5, 6]]))]);
    let expected = BTreeMap::from([(ExportId(3), full), (ExportId(4), midcup)]);
    assert_eq!(kept.take(), expected);
    assert_eq!(kept.take(), BTreeMap::new(), "taken once");
}

#[test]
fn each_working_color_bin_s_broken_header_is_reported_teamcolor_first() {
    let mut team_color = bundled_team_color();
    let team = team_record(799);
    team_color[team..team + 4].copy_from_slice(&[0xc1, 0x12, 0x00, 0x41]);
    let mut uni_color = bundled_uni_color();
    let kits = kit_record(799);
    uni_color[kits..kits + 4].copy_from_slice(&[0xc1, 0x12, 0x00, 0x41]);
    let bins = WorkingBins {
        team_color: TeamColorBin::read(team_color).unwrap(),
        uni_color: UniColorBin::read(uni_color).unwrap(),
        ..bundled()
    };

    let (bin, messages) = uni_color_run(
        "writer_uni_color_repaired",
        vec![batch(0, &["a/b.bin"], None)],
        bins,
    );

    assert_eq!(bin[kits..kits + 4], [0x1f, 0x03, 0x00, 0x00]);
    let contexts: Vec<(&str, &[(String, String)])> = messages
        .iter()
        .map(|message| (message.code.code.as_ref(), message.context.as_slice()))
        .collect();
    assert_eq!(
        contexts,
        [
            (
                "bin_header_repaired",
                &[
                    ("bin".to_owned(), "TeamColor.bin".to_owned()),
                    ("teams".to_owned(), "799".to_owned())
                ][..]
            ),
            (
                "bin_header_repaired",
                &[
                    ("bin".to_owned(), "UniColor.bin".to_owned()),
                    ("teams".to_owned(), "799".to_owned())
                ][..]
            ),
        ]
    );
    assert_eq!(
        (
            messages[1].severity,
            messages[1].disposition,
            &messages[1].scope
        ),
        (
            studio_core::Severity::Warning,
            Disposition::Keep,
            &Scope::Run
        )
    );
}

/// One kit batch committed (or not, when `commits` is unset), finished for PES 21 on the
/// bundled bins with team 714's `Midcup` export of no kit, its status `fpc`, a working
/// `UniformParameter.bin` holding only 714's p1 config, lacking the FPC values, and 714's
/// working `UniColor.bin` record holding kit 0 (p1) only: the CPK's layout, its
/// `UniformParameter.bin` when it holds one, and the findings.
fn finish_with(
    name: &str,
    commits: bool,
    fpc: EffectiveTeamKitFpc,
) -> (Vec<String>, Option<Vec<u8>>, Vec<Message>) {
    let mut config = KitConfig::template();
    config.shirt.model = 144;
    assert!(!matches_fpc(&config));
    let mut uniform_parameter = UniformParameter::new();
    uniform_parameter
        .insert(
            "714_DEF_1st_realUni.bin".to_owned(),
            config.encode(PesVersion::Pes21).to_vec(),
        )
        .unwrap();
    // Count 1, kit 0 with icon 3, then nine unused entries.
    let mut record = vec![0xca, 0x02, 0x00, 0x00, 1, 0, 3, 0, 0, 0, 0, 0, 0];
    for _ in 1..10 {
        record.extend([0xff, 0, 0, 0, 0, 0, 0, 0]);
    }
    let mut uni_color = bundled_uni_color();
    let start = kit_record(714);
    uni_color[start..start + 85].copy_from_slice(&record);
    let team = TeamKits {
        export_id: ExportId(3),
        team_id: 714,
        coverage: ExportCoverage::Midcup,
        edits: TeamKitEdits { fpc, collar: None },
        slots: Vec::new(),
        configless: Vec::new(),
    };

    let temp = scratch(name);
    let path = temp.path().join("cup.cpk");
    let mut output = CpkOutput::new(OutputSink::cpk(path.clone()), BTreeMap::new(), "", None);
    let paths: &[&str] = if commits { &["a/b.bin"] } else { &[] };
    output.submit(batch(0, paths, None)).unwrap();
    let bins = WorkingBins {
        uniform_parameter: Some(uniform_parameter),
        uni_color: UniColorBin::read(uni_color).unwrap(),
        ..bundled()
    };
    let (written, _entries, messages, _) = output
        .finish(
            PesVersion::Pes21,
            bins,
            BinsEdits {
                team_kits: &[team],
                ..BinsEdits::empty()
            },
            &Templates::embedded(),
        )
        .unwrap();
    if !written.team {
        return (Vec::new(), None, messages);
    }
    let layout = layout(&path);
    let bin = layout
        .contains(&paths::UNIFORM_PARAMETER.to_owned())
        .then(|| entry(&path, paths::UNIFORM_PARAMETER));
    (layout, bin, messages)
}

#[test]
fn a_patched_config_alone_writes_uniform_parameter_bin_first_of_the_bins() {
    let (layout, bin, messages) = finish_with("writer_fpc_patched", true, EffectiveTeamKitFpc::On);

    assert_eq!(
        layout,
        [
            "a/b.bin",
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR
        ]
    );
    let bin = UniformParameter::read(&bin.unwrap()).unwrap();
    let config = KitConfig::decode(
        bin.get("714_DEF_1st_realUni.bin").unwrap(),
        PesVersion::Pes21,
    )
    .unwrap();
    assert!(matches_fpc(&config));
    assert_eq!(
        messages,
        [tool_message(
            Code::KitConfigFpcAdjusted,
            Scope::Export {
                export_id: ExportId(3)
            },
            Disposition::Keep,
            vec![("slot", "p1".to_owned())],
        )]
    );
}

#[test]
fn a_bin_nothing_changed_is_not_written_and_a_run_that_commits_nothing_reports_nothing() {
    // Status unknown: nothing to patch, and no kit committed.
    let (layout, bin, messages) =
        finish_with("writer_fpc_unchanged", true, EffectiveTeamKitFpc::Unknown);
    assert_eq!(layout, ["a/b.bin", paths::TEAM_COLOR, paths::UNI_COLOR]);
    assert_eq!((bin, messages), (None, Vec::new()));

    // A config there is to patch, but no CPK is written.
    let (layout, bin, messages) = finish_with("writer_fpc_no_cpk", false, EffectiveTeamKitFpc::On);
    assert_eq!((layout, bin, messages), (Vec::new(), None, Vec::new()));
}

/// A multi-CPK writer in `folder/run`: the bins CPK `4cc_08_bins` as the sink after
/// `overrides`, and the parts of the slots `4cc_41_teams` to `4cc_43_teams` under `cap`,
/// each export of `ends` (last manifest position, name) a team.
fn parts_output(
    folder: &Path,
    ends: &[(usize, &str)],
    cap: u64,
    overrides: BTreeMap<String, PathBuf>,
) -> CpkOutput {
    let run = folder.join("run");
    let slots = ["4cc_41_teams", "4cc_42_teams", "4cc_43_teams"]
        .map(|slot| pipeline::CpkStem::new(slot).unwrap())
        .to_vec();
    let ends = ends
        .iter()
        .map(|(end, export)| (*end, (*export).to_owned()))
        .collect();
    let parts = TeamsParts::new(
        run.clone(),
        slots,
        "teams",
        cap,
        Templates::embedded().placeholder_cpk().to_vec(),
        ends,
    );
    CpkOutput::new(
        OutputSink::cpk(run.join("4cc_08_bins.cpk")),
        overrides,
        "",
        Some(parts),
    )
}

/// The length a part holding `paths`, each entry its own path's bytes as `batch` writes
/// it, would have.
fn part_len(folder: &Path, paths: &[&str]) -> u64 {
    crate::output::sink::create_cpk(&folder.join("probe/probe.cpk"))
        .unwrap()
        .len_with(paths.iter().map(|path| (*path, path.len() as u64)))
}

#[test]
fn with_parts_a_team_s_batches_out_of_order_land_after_the_earlier_team_s_and_the_bins_apart() {
    let temp = scratch("writer_parts_order");
    let folder = temp.path();
    let mut output = parts_output(
        folder,
        &[(0, "co Full Spring"), (2, "a Full Spring")],
        1 << 20,
        BTreeMap::new(),
    );

    output
        .submit(batch(2, &["kit/u0702p1.ftex"], None))
        .unwrap();
    output
        .submit(batch(0, &["kit/u0714p1.ftex"], None))
        .unwrap();
    output
        .submit(batch(1, &["kit/u0702g1.ftex"], Some("kit")))
        .unwrap();
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());

    let run = folder.join("run");
    assert_eq!(
        layout(&run.join("4cc_41_teams.cpk")),
        ["kit/u0714p1.ftex", "kit/u0702g1.ftex", "kit/u0702p1.ftex"]
    );
    assert_eq!(
        layout(&run.join("4cc_08_bins.cpk")),
        [
            paths::UNIFORM_PARAMETER,
            paths::TEAM_COLOR,
            paths::UNI_COLOR
        ]
    );
    for slot in ["4cc_42_teams.cpk", "4cc_43_teams.cpk"] {
        assert!(
            fs::read(run.join(slot)).unwrap() == Templates::embedded().placeholder_cpk(),
            "{slot}"
        );
    }
}

#[test]
fn with_parts_a_team_whose_last_task_failed_is_still_placed_before_the_next() {
    let temp = scratch("writer_parts_last_failed");
    let folder = temp.path();
    // One team per part: /co/'s entry and /a/'s together do not fit.
    let cap = part_len(folder, &["kit/u0714p1.ftex"]);
    let mut output = parts_output(
        folder,
        &[(1, "co Full Spring"), (2, "a Full Spring")],
        cap,
        BTreeMap::new(),
    );

    output
        .submit(batch(0, &["kit/u0714p1.ftex"], None))
        .unwrap();
    // /co/'s last task failed: it committed nothing.
    output.submit(batch(1, &[], None)).unwrap();
    output
        .submit(batch(2, &["kit/u0702p1.ftex"], None))
        .unwrap();
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());

    let run = folder.join("run");
    assert_eq!(layout(&run.join("4cc_41_teams.cpk")), ["kit/u0714p1.ftex"]);
    assert_eq!(layout(&run.join("4cc_42_teams.cpk")), ["kit/u0702p1.ftex"]);
}

#[test]
fn with_parts_a_held_batch_releases_its_permit_when_it_is_held() {
    let temp = scratch("writer_parts_permit");
    let folder = temp.path();
    let mut output = parts_output(folder, &[(1, "co Full Spring")], 1 << 20, BTreeMap::new());
    let budget = MemoryBudget::new(1);
    let mut held = batch(0, &["kit/u0714p1.ftex"], None);
    held.permit = Some(Arc::new(budget.acquire(1).unwrap()));

    // Committed, and held: the team's last task, 1, is still to come. `commit` itself,
    // as below: `submit` drops the batch before it returns, releasing the permit anyway.
    output.commit(&mut held).unwrap();

    assert!(drained(budget), "the held batch's permit was released");
    drop(held);
    drop(output);
}

/// Whether `budget`, of cap 1, admits a request of 1 byte within the guard: whether
/// everything charged to it was released.
fn drained(budget: Arc<MemoryBudget>) -> bool {
    let (admitted_tx, admitted) = mpsc::channel();
    thread::spawn(move || admitted_tx.send(budget.acquire(1).is_ok()).unwrap());
    admitted.recv_timeout(GUARD) == Ok(true)
}

// `commit` itself, not `submit`: `submit` drops every batch it decided before it returns,
// which would release the charge whether or not `commit` does. The batch is still alive
// when the budget is checked.
#[test]
fn with_parts_a_held_batch_releases_its_output_charge_when_it_is_held() {
    let temp = scratch("writer_parts_output");
    let folder = temp.path();
    let mut output = parts_output(folder, &[(1, "co Full Spring")], 1 << 20, BTreeMap::new());
    let budget = MemoryBudget::new(1);
    let mut held = batch(0, &["kit/u0714p1.ftex"], None);
    held.output = Some(budget.charge(1));

    // Committed, and held: the team's last task, 1, is still to come.
    output.commit(&mut held).unwrap();

    assert!(
        drained(budget),
        "the held batch's output charge was released"
    );
    drop(held);
    drop(output);
}

#[test]
fn a_written_batch_releases_its_output_charge() {
    let temp = scratch("writer_output");
    let mut output = CpkOutput::new(
        OutputSink::cpk(temp.path().join("cup.cpk")),
        BTreeMap::new(),
        "",
        None,
    );
    let budget = MemoryBudget::new(1);
    let mut written = batch(0, &["a/written.bin"], None);
    written.output = Some(budget.charge(1));

    output.commit(&mut written).unwrap();

    assert!(
        drained(budget),
        "the written batch's output charge was released"
    );
    drop(written);
    drop(output);
}

#[test]
fn with_parts_an_override_s_path_is_left_out_of_the_parts_and_reported() {
    let temp = scratch("writer_parts_override");
    let folder = temp.path();
    let mut output = parts_output(
        folder,
        &[(0, "co Full Spring")],
        1 << 20,
        overrides(folder, &["a/over.bin"]),
    );

    let committed = output
        .submit(batch(0, &["a/over.bin", "b/own.bin"], None))
        .unwrap();

    assert_eq!(committed.len(), 1);
    assert_eq!(committed[0].0, 0);
    assert_eq!(committed[0].2, [note(0), duplicate("a/over.bin")]);
    assert!(finish_plain(output, PesVersion::Pes21).unwrap());
    let run = folder.join("run");
    assert_eq!(layout(&run.join("4cc_41_teams.cpk")), ["b/own.bin"]);
    let bins = run.join("4cc_08_bins.cpk");
    assert_eq!(
        layout(&bins),
        ["a/over.bin", paths::TEAM_COLOR, paths::UNI_COLOR]
    );
    assert_eq!(entry(&bins, "a/over.bin"), override_bytes("a/over.bin"));
}

#[test]
fn with_parts_a_run_that_commits_nothing_writes_no_part_and_no_placeholder() {
    let temp = scratch("writer_parts_nothing");
    let folder = temp.path();
    let mut output = parts_output(folder, &[(0, "co Full Spring")], 1 << 20, BTreeMap::new());
    output.submit(batch(0, &[], None)).unwrap();

    assert!(!finish_plain(output, PesVersion::Pes21).unwrap());
    assert!(!folder.join("run").exists());
}
