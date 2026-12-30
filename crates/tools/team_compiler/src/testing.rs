//! What the crate's unit tests share.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use aesthetics_export::test_exports::TestExport;
use aesthetics_export::{ResolvedAestheticsExport, ValidationContext, parse_listing};
use crossbeam_channel::{Receiver, unbounded};
use pes_version::PesVersion;
use studio_core::{AppPaths, ExportId, PipelineEventEnvelope, Settings, ShellRequest, ToolContext};
use teams_list::TeamsList;

use crate::bins::Rgb;
use crate::events::RunEvents;
use crate::messages::TOOL_ID;
use crate::plan::ExportToPlan;
use crate::settings::default_table;
use crate::templates::Templates;

/// A test's scratch folder, made by `scratch`.
pub(crate) struct ScratchFolder {
    path: PathBuf,
}

impl ScratchFolder {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

/// The names of the files and folders in `folder`, sorted.
pub(crate) fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// A fresh, empty scratch folder for `name` under the test binary's build folder
/// (`target/<profile>/team_compiler_tests/<name>`): per checkout, so a mutation run's copy
/// has its own. [`test_scratch::fresh`] says when the folder is removed and what `name`
/// must be.
pub(crate) fn scratch(name: &str) -> ScratchFolder {
    let path = test_scratch::fresh(
        &test_scratch::build_folder().join("team_compiler_tests"),
        name,
    );
    ScratchFolder { path }
}

/// Shrinks `mesh` to a hundred-thousandth of its size, too small for anybody to see.
pub(crate) fn shrink(mesh: &mut pes_model::model::Mesh) {
    for position in &mut mesh.vertices.positions {
        *position = position.map(|coordinate| coordinate * 1e-5);
    }
}

/// Copies every file under `source` into `target`, folders created as needed.
pub(crate) fn copy_tree(source: &Path, target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(source).unwrap() {
        let entry = entry.unwrap();
        let into = target.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &into);
        } else {
            fs::copy(entry.path(), into).unwrap();
        }
    }
}

/// A fresh `scratch` folder standing in for the executable's: a teams list holding `792 /egg/`
/// under `data/` and the tracer bullet's export under `exports/egg Midcup Tracer`, so a `compile` with
/// no arguments compiles it to `output/4cc_99_test.cpk`. The copy is completed for PES 2021,
/// `tool_context`'s version, so a new requirement's file reaches it as it reaches every
/// other export a test compiles.
pub(crate) fn sandbox(name: &str) -> ScratchFolder {
    let temp = scratch(name);
    let root = temp.path();
    fs::create_dir_all(root.join("data")).unwrap();
    fs::write(root.join("data/teams_list.txt"), "ID\tName\n792\t/egg/\n").unwrap();
    let tracer = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/tracer/studio/egg Midcup Tracer");
    let copy = root.join("exports/egg Midcup Tracer");
    copy_tree(&tracer, &copy);
    crate::test_files::complete(&copy, PesVersion::Pes21, &[]);
    temp
}

/// A `DpFileList.bin` listing `names`, in the measured layout.
pub(crate) fn dpfilelist(names: &[&str]) -> Vec<u8> {
    let count = u32::try_from(names.len()).unwrap();
    let mut bytes = vec![0; 4];
    bytes.extend(count.to_le_bytes());
    bytes.extend([0; 8]);
    for name in names {
        let mut record = [0; 48];
        record[..name.len()].copy_from_slice(name.as_bytes());
        bytes.extend(record);
    }
    bytes
}

/// Makes `root/PES`, `tool_context`'s PES folder, a PES 2021 install a compile can deploy into,
/// as `upgrade-dpfl` leaves it: `PES2021.exe`, a `download/DpFileList.bin` listing the official
/// list's entries, and the placeholder CPK for each of them but the run's `4cc_99_test.cpk`. A
/// compile then reports nothing about the list, and its bins are still the bundled ones, since
/// the placeholders hold none.
pub(crate) fn install_pes(root: &Path) {
    let download = root.join("PES/download");
    fs::create_dir_all(&download).unwrap();
    fs::write(root.join("PES/PES2021.exe"), "the game").unwrap();
    let official = Templates::embedded().official_list();
    let names: Vec<&str> = official.iter().map(String::as_str).collect();
    fs::write(download.join("DpFileList.bin"), dpfilelist(&names)).unwrap();
    let placeholder = fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../resources/templates/placeholder.cpk"),
    )
    .unwrap();
    for name in names {
        if name != "4cc_99_test.cpk" {
            fs::write(download.join(name), &placeholder).unwrap();
        }
    }
}

/// Installs `4cc_08_bins.cpk` into the game `install_pes` made under `root`, holding the file
/// `bytes` at the game path `path` and nothing else.
pub(crate) fn install_file(root: &Path, path: &str, bytes: &[u8]) {
    let installed = fs::File::create(root.join("PES/download/4cc_08_bins.cpk")).unwrap();
    let mut cpk = cpk::CpkWriter::new(installed, "test").unwrap();
    cpk.add(path, bytes, None).unwrap();
    cpk.finish().unwrap();
}

/// A context whose executable folder is `root` (data directory `root/data`), over PES 21
/// settings with the PES folder at `root/PES` plus `extra` settings lines, the tool's defaults
/// merged in. Its shell channels have no consumer. `savefile_path` names a file under `root`
/// rather than the `auto` default, whose discovery would find the developer's own save.
pub(crate) fn tool_context(root: &Path, extra: &str) -> ToolContext {
    tool_context_with_requests(root, extra).0
}

/// `tool_context`'s context, and the receiving end of its shell requests, so a test reads
/// what the tool asked of the shell (a close).
pub(crate) fn tool_context_with_requests(
    root: &Path,
    extra: &str,
) -> (ToolContext, Receiver<ShellRequest>) {
    tool_context_for(PesVersion::Pes21, root, extra)
}

/// [`tool_context_with_requests`] over `version`'s settings.
pub(crate) fn tool_context_for(
    version: PesVersion,
    root: &Path,
    extra: &str,
) -> (ToolContext, Receiver<ShellRequest>) {
    let text = format!(
        "[common]\npes_version = {}\npes_folder_path = '{}'\n{extra}",
        version.number(),
        root.join("PES").display()
    );
    let mut settings = Settings::parse(&text).unwrap();
    // Before `merge_defaults` fills `savefile_path` with `auto`: an existing key is kept.
    let mut tool = settings.tool(TOOL_ID).cloned().unwrap_or_default();
    tool.entry("savefile_path").or_insert_with(|| {
        toml::Value::String(root.join("save").join("EDIT00000000").display().to_string())
    });
    settings.set_tool(TOOL_ID, tool);
    settings.merge_defaults(TOOL_ID, &default_table());
    let (events_tx, _events_rx) = unbounded();
    let (requests_tx, requests_rx) = unbounded();
    let ctx = ToolContext::new(
        Arc::new(Mutex::new(settings)),
        AppPaths {
            exe_dir: root.to_path_buf(),
            data_dir: Some(root.join("data")),
        },
        events_tx,
        requests_tx,
    );
    (ctx, requests_rx)
}

/// Run events over a context of their own, timed as a `--timestamps` run's when `timestamps`,
/// and the receiver that reads every event they send.
pub(crate) fn run_events(timestamps: bool) -> (RunEvents, Receiver<PipelineEventEnvelope>) {
    let (events_tx, events_rx) = unbounded();
    let (requests_tx, _requests_rx) = unbounded();
    let ctx = ToolContext::new(
        Arc::new(Mutex::new(Settings::parse("").unwrap())),
        AppPaths {
            exe_dir: PathBuf::new(),
            data_dir: None,
        },
        events_tx,
        requests_tx,
    );
    (RunEvents::new(&ctx, timestamps), events_rx)
}

/// Calls `poll`, which polls a run and says whether it is still running, every 10 ms until it
/// says no; panics after 120 s, a bound only a hang reaches.
pub(crate) fn poll_until_done(mut poll: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(120);
    while poll() {
        assert!(
            Instant::now() < deadline,
            "the run did not end within 120 s"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// The colors of a root `colors.txt` giving two, for a planning test about other findings:
/// an export planned with them reports no `team_colors_missing`.
pub(crate) fn two_team_colors() -> Option<Vec<Rgb>> {
    Some(vec![[0xc1, 0x12, 0x00], [0x41, 0x41, 0x41]])
}

/// `export`, numbered `export_id`, as planning takes it with the root `colors.txt` colors
/// `team_colors` and the note `notes`, the deep pass having found no model with hand weights,
/// none with a metal material, no folder showing the kit, and no `settings.toml`.
pub(crate) fn to_plan(
    export_id: ExportId,
    export: ResolvedAestheticsExport,
    team_colors: Option<Vec<Rgb>>,
    notes: Option<String>,
) -> ExportToPlan {
    ExportToPlan {
        export_id,
        export,
        team_colors,
        notes,
        shared_ids: None,
        hand_weighted: BTreeSet::new(),
        metal_models: BTreeSet::new(),
        xml_materials: BTreeMap::new(),
        shows_kit: BTreeSet::new(),
        settings: BTreeMap::new(),
        settings_refused: BTreeSet::new(),
        collar: None,
    }
}

/// The export `name` with these files (path, size), folders and `players.txt`, completed by
/// `TestExport` with what a clean export lacks, validated for PES 21 and resolved against a
/// teams list holding `702 /a/`, `714 /co/` and `790 /dbg/`; the export must validate with no
/// issue.
pub(crate) fn resolved(
    name: &str,
    files: &[(&str, u64)],
    folders: &[&str],
    players_txt: Option<&[u8]>,
) -> ResolvedAestheticsExport {
    let (resolved, issues) = resolved_with_issues(name, files, folders, players_txt);
    assert_eq!(issues, Vec::<&str>::new(), "a clean export");
    resolved
}

/// `resolved`'s export, with the codes of the issues validation reported on it.
pub(crate) fn resolved_with_issues(
    name: &str,
    files: &[(&str, u64)],
    folders: &[&str],
    players_txt: Option<&[u8]>,
) -> (ResolvedAestheticsExport, Vec<&'static str>) {
    resolved_with_check(name, files, folders, players_txt, true)
}

/// `resolved_with_issues`, the file-type check strict or lenient as `strict_file_type_check`
/// says: lenient, a disallowed file keeps its item and stays in its folder's files.
pub(crate) fn resolved_with_check(
    name: &str,
    files: &[(&str, u64)],
    folders: &[&str],
    players_txt: Option<&[u8]>,
    strict_file_type_check: bool,
) -> (ResolvedAestheticsExport, Vec<&'static str>) {
    let mut export = TestExport::new(name, PesVersion::Pes21);
    for (path, size) in files {
        export = export.sized(path, *size);
    }
    for path in folders {
        export = export.folder(path);
    }
    if let Some(bytes) = players_txt {
        export = export.file("players.txt", bytes);
    }
    resolved_export(&export, strict_file_type_check)
}

/// `export`, completed with what a clean export lacks, validated for its version (the
/// file-type check strict or lenient as `strict_file_type_check` says) and resolved against
/// `resolved`'s teams list, with the codes of the issues validation reported on it.
pub(crate) fn resolved_export(
    export: &TestExport,
    strict_file_type_check: bool,
) -> (ResolvedAestheticsExport, Vec<&'static str>) {
    let (listing, metadata) = export.listing();
    let report = parse_listing(listing, metadata)
        .unwrap()
        .validate(&ValidationContext {
            version: export.version(),
            strict_file_type_check,
            pass_through: false,
            installed_common_textures: BTreeSet::new(),
            installed_portrait_slots: None,
            team_id: None,
        });
    let issues = report.issues.iter().map(|issue| issue.code).collect();
    let teams = TeamsList::parse("ID\tName\n702\t/a/\n714\t/co/\n790\t/dbg/\n").unwrap();
    let resolved = report.validated.unwrap().resolve_identity(&teams).unwrap();
    (resolved, issues)
}
