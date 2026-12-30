//! The unit tests' scratch folders, under the test binary's own build folder
//! rather than the system Temp.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use pes_savefile::EditFile;

pub(crate) mod cup_save;
pub(crate) mod sent_texport;

/// A fresh, empty scratch folder for `test` under the test binary's build folder
/// (`target/<profile>/save_editor_tests/<test>`): per checkout, so a mutation run's copy
/// has its own. [`test_scratch::fresh`] says when the folder is removed and what `test`
/// must be.
pub(crate) fn scratch(test: &str) -> PathBuf {
    test_scratch::fresh(
        &test_scratch::build_folder().join("save_editor_tests"),
        test,
    )
}

/// A `ToolContext` for a `tool.view`/`settings_view`/CLI test, with the
/// receivers its sends land on: `settings` is the context's own except
/// `pes_folder_path`, set to a folder under `dir` (the test's scratch).
/// Its default names the machine's real `Pro Evolution Soccer 20**`
/// install, which `Tool::view` points the portraits worker at every frame
/// (CONTRIBUTING.md "Testing": a test never reaches the developer's own
/// files; `studio_core`'s `test_settings` does the same). `exe_dir` and
/// `data_dir` sit under `dir` too.
pub(crate) fn tool_context(
    dir: &Path,
    settings: studio_core::Settings,
) -> (
    studio_core::ToolContext,
    crossbeam_channel::Receiver<studio_core::PipelineEventEnvelope>,
    crossbeam_channel::Receiver<studio_core::ShellRequest>,
) {
    let (ctx, _settings, events_rx, requests_rx) = shared_tool_context(dir, settings);
    (ctx, events_rx, requests_rx)
}

/// `tool_context` with a handle on the context's settings, which the test writes between
/// calls as the shell does (the sidebar's selector writes `common.pes_version`).
pub(crate) fn shared_tool_context(
    dir: &Path,
    mut settings: studio_core::Settings,
) -> (
    studio_core::ToolContext,
    std::sync::Arc<std::sync::Mutex<studio_core::Settings>>,
    crossbeam_channel::Receiver<studio_core::PipelineEventEnvelope>,
    crossbeam_channel::Receiver<studio_core::ShellRequest>,
) {
    settings.common.pes_folder_path = dir.join("pes").display().to_string();
    let settings = std::sync::Arc::new(std::sync::Mutex::new(settings));
    let (events_tx, events_rx) = crossbeam_channel::unbounded();
    let (requests_tx, requests_rx) = crossbeam_channel::unbounded();
    let ctx = studio_core::ToolContext::new(
        std::sync::Arc::clone(&settings),
        studio_core::AppPaths {
            exe_dir: dir.join("exe"),
            data_dir: Some(dir.to_path_buf()),
        },
        events_tx,
        requests_tx,
    );
    (ctx, settings, events_rx, requests_rx)
}

/// `recorder`'s bundle written to `dir`'s `journal.zip`, its path
/// returned, for the tests of what a bundle keeps: its kept files and
/// `journal.toml`'s lists (the steps' ops, the inputs, the outputs). The
/// step lines are read from the recorder, not from it.
pub(crate) fn journal_bundle(recorder: &studio_core::Recorder, dir: &Path) -> PathBuf {
    let bundle = dir.join("journal.zip");
    recorder.write_bundle(&bundle, "", &[], &[], None).unwrap();
    bundle
}

/// The lines starting `prefix` in `lines` (`step_lines`' output read
/// for one step kind: `refused `, `could not read `, …).
pub(crate) fn steps_with<'a>(lines: &'a [String], prefix: &str) -> Vec<&'a String> {
    lines
        .iter()
        .filter(|line| line.starts_with(prefix))
        .collect()
}

/// Asserts `path`'s write is the journal's one `wrote` step and that the
/// bundle keeps `entry` byte-equal to the file written. The bundle's
/// path: a caller with more of it to read takes it.
pub(crate) fn assert_wrote_and_kept(
    recorder: &studio_core::Recorder,
    dir: &Path,
    path: &Path,
    entry: &str,
) -> PathBuf {
    let wrote = format!("wrote {}", path.display());
    let lines = recorder.step_lines();
    assert_eq!(
        lines.iter().filter(|line| **line == wrote).count(),
        1,
        "one wrote step: {lines:?}"
    );
    let bundle = journal_bundle(recorder, dir);
    assert_eq!(
        zip_entry(&bundle, entry),
        fs::read(path).unwrap(),
        "the kept output is the file as written"
    );
    bundle
}

/// Asserts `destination`'s refused write is the journal's one `could not
/// write` step and that the bundle keeps no output: a failed write's
/// bytes are not an output.
pub(crate) fn assert_write_refused(
    recorder: &studio_core::Recorder,
    dir: &Path,
    destination: &Path,
) {
    let lines = recorder.step_lines();
    let step = format!("could not write {}: ", destination.display());
    let failed = steps_with(&lines, &step);
    assert_eq!(failed.len(), 1, "the refused write records once: {lines:?}");
    let bundle = journal_bundle(recorder, dir);
    let doc: toml::Table =
        toml::from_str(&String::from_utf8(zip_entry(&bundle, "journal.toml")).unwrap()).unwrap();
    assert!(
        doc["output"]
            .as_array()
            .expect("the journal's output list")
            .is_empty(),
        "no output kept: {doc:?}"
    );
}

/// `version`'s fixture save at the game's own layout under `root`
/// (`<root>/KONAMI/<game folder>[/<account>]/save/<file>`): `account` the
/// account folder's name where the version keeps them, `None` the tests'
/// `444444444444444444`; returns its path. For the tests of the
/// running-game check, which asks only about that file.
pub(crate) fn game_save_at(
    root: &Path,
    version: pes_version::PesVersion,
    account: Option<&str>,
) -> PathBuf {
    let layout = pes_savefile::discovery::save_layout(version);
    let mut path = root.join("KONAMI").join(layout.game_folder);
    if layout.account_folders {
        path.push(account.unwrap_or("444444444444444444"));
    }
    path.push("save");
    path.push(layout.file_name);
    std::fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    std::fs::write(&path, pes_savefile::fixture_save(version)).expect("seed");
    path
}

/// `version`'s fixture save at the path discovery finds the game's own save at
/// under `test`'s scratch folder, for the tests of the running-game check.
pub(crate) fn game_save(version: pes_version::PesVersion, test: &str) -> PathBuf {
    game_save_at(&scratch(test), version, None)
}

/// The game's own write of the save at `path`: the file read again,
/// `change` applied to it through `pes_savefile` as the game leaving
/// Edit mode would, written back.
pub(crate) fn game_writes(path: &Path, change: impl FnOnce(&mut EditFile)) {
    let mut file = EditFile::load(path).expect("the save reads");
    change(&mut file);
    file.save(path).expect("the game writes its save");
}

/// `name`'s bytes inside the zip at `path`.
pub(crate) fn zip_entry(path: &Path, name: &str) -> Vec<u8> {
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut bytes = Vec::new();
    archive
        .by_name(name)
        .unwrap()
        .read_to_end(&mut bytes)
        .unwrap();
    bytes
}

/// The salt the written saves encrypt with (the CLI tests' own).
pub(crate) const TEST_SALT: [u8; 320] = [7; 320];

/// `save-editor <args>` parsed and run in-process over `dir` with the tool's default settings:
/// the command's exit code or its refusal, and the run's events. The context is
/// `tool_context`'s, and it is dropped before this returns, so the events end.
pub(crate) fn cli_run(
    dir: &Path,
    args: &[&str],
) -> (
    Result<u8, studio_core::CliError>,
    crossbeam_channel::Receiver<studio_core::PipelineEventEnvelope>,
) {
    let mut settings = studio_core::Settings::default();
    settings.merge_defaults(crate::messages::TOOL_ID, &crate::settings::default_table());
    let (ctx, events_rx, _requests_rx) = tool_context(dir, settings);
    let matches = crate::cli::command()
        .try_get_matches_from(std::iter::once("save-editor").chain(args.iter().copied()))
        .expect("the arguments parse");
    let result = crate::cli::run(&matches, &ctx, crate::running_probe());
    (result, events_rx)
}

/// `save-editor <args>`'s stdout run in-process over `dir`: the run's
/// events as `EventLines` writes them, newline-separated. The context is
/// `tool_context`'s, so nothing reaches the developer's files.
pub(crate) fn cli_stdout(dir: &Path, args: &[&str]) -> String {
    let (result, events_rx) = cli_run(dir, args);
    result.expect("the command runs");
    let mut lines = studio_core::EventLines::new();
    let mut out = String::new();
    for envelope in events_rx.iter() {
        if let Some(line) = lines.line(&envelope.event) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    out
}

/// A `DpFileList.bin` listing `names` in load order: a 16-byte header whose second word is the
/// count, then one 48-byte NUL-padded record per CPK.
pub(crate) fn dp_file_list(names: &[&str]) -> Vec<u8> {
    let mut bytes = vec![0; 4];
    bytes.extend(u32::try_from(names.len()).unwrap().to_le_bytes());
    bytes.extend([0; 8]);
    for name in names {
        let mut record = [0; 48];
        record[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend(record);
    }
    bytes
}

/// A CPK's entries as the tests give them (`(entry path, bytes)`).
pub(crate) type CpkEntries<'a> = &'a [(&'a str, &'a [u8])];

/// `path` written as a CPK holding `entries` (`(entry path, bytes)`).
pub(crate) fn write_cpk(path: &Path, entries: CpkEntries<'_>) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut cpk = cpk::CpkWriter::new(fs::File::create(path).unwrap(), "test").unwrap();
    for (entry, bytes) in entries {
        cpk.add(entry, bytes, None).unwrap();
    }
    cpk.finish().unwrap();
}

/// `name` written as a base CPK under `<pes>/Data/` holding `entries`, as the
/// install ships its `Data` CPKs.
pub(crate) fn base_cpk(pes: &Path, name: &str, entries: CpkEntries<'_>) {
    write_cpk(&pes.join("Data").join(name), entries);
}

/// PES 2021's menu pack holding the Game Plan screen's pitch.
pub(crate) const GAME_PLAN: &[u8] =
    include_bytes!("../../../libs/apk/tests/fixtures/pes21_gamePlan.bin");

/// `GAME_PLAN` written where PES 2021's install `pes` keeps it.
pub(crate) fn game_pitch(pes: &Path) {
    let entries: CpkEntries<'_> = &[("common/menu/general/gamePlan.bin", GAME_PLAN)];
    base_cpk(pes, "dt11_x64.cpk", entries);
}

/// A `player-dummy.png` as a CPK holds it: a 128 x 128 PNG encoded by
/// `dds_convert`, every pixel `colour`.
pub(crate) fn dummy_png(colour: [u8; 4]) -> Vec<u8> {
    let pixels = colour.repeat(128 * 128);
    dds_convert::encode_png(&pixels, 128, 128).expect("a PNG encodes")
}

/// A PES folder under `test`'s scratch holding `download/DpFileList.bin`, listing `cpks`' names
/// in load order, each written with its `entries` (`(entry path, bytes)`).
pub(crate) fn pes_folder(test: &str, cpks: &[(&str, CpkEntries<'_>)]) -> PathBuf {
    let download = scratch(test).join("PES/download");
    fs::create_dir_all(&download).unwrap();
    let names: Vec<&str> = cpks.iter().map(|(name, _)| *name).collect();
    fs::write(download.join("DpFileList.bin"), dp_file_list(&names)).unwrap();
    for (name, entries) in cpks {
        write_cpk(&download.join(name), entries);
    }
    download.parent().unwrap().to_path_buf()
}
