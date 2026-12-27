//! The Windows bundle's two launchers run against the real binary named as the bundle names
//! it, in a sandbox shaped like the extracted bundle after the program's first start:
//! `exports/` and `old_exports/` beside `UTW.exe`, and the `data/settings.toml` that start
//! writes, which makes the data location portable.
#![cfg(windows)] // the bats are the Windows bundle's; the Linux bundle ships no launchers

use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use pes_version::PesVersion;

/// The releases list's address every run reads: no connection can be made to port 0, so
/// the update check a tool command starts fails at once and never reaches GitHub.
const NO_RELEASES_URL: &str = "http://127.0.0.1:0/";

/// A fresh folder standing in for the extracted bundle after the first start: the binary
/// as `UTW.exe`, the two launchers, `data/` making the data location portable,
/// and `exports/`/`old_exports/` beside them.
struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    /// The sandbox's root, a fresh folder under `CARGO_TARGET_TMPDIR`
    /// (`target/tmp/launchers (the) & real/<name>`). [`test_scratch::fresh`] says when
    /// the folder is removed and what `name` must be.
    fn new(name: &str) -> Sandbox {
        // The parent folder's name holds a space, a parenthesis pair and an
        // `&`, so the `%~dp0` paths a bat passes carry them: an unquoted
        // path in a launcher fails here.
        let root = test_scratch::fresh(
            &Path::new(env!("CARGO_TARGET_TMPDIR")).join("launchers (the) & real"),
            name,
        );
        fs::create_dir_all(root.join("data")).unwrap();
        fs::create_dir_all(root.join("exports")).unwrap();
        fs::create_dir_all(root.join("old_exports")).unwrap();
        fs::copy(
            env!("CARGO_BIN_EXE_utw"),
            root.join(format!("{}.exe", studio_core::EXE_NAME)),
        )
        .unwrap();
        let bundle = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/bundle");
        for bat in ["quick_compile.bat", "quick_upgrade.bat"] {
            fs::copy(bundle.join(bat), root.join(bat)).unwrap();
        }
        // Every path a run can touch stays inside the sandbox: the game folder is the
        // sandbox's `PES/`, `savefile_path` names a path inside it too, never `auto`,
        // which reads the real Documents folder.
        fs::write(
            root.join("data/settings.toml"),
            format!(
                "[common]\npes_version = 21\npes_folder_path = '{}'\n\
                 [compiler]\nsavefile_path = '{}'\n",
                root.join("PES").display(),
                root.join("save").join("EDIT00000000").display()
            ),
        )
        .unwrap();
        fs::write(root.join("data/teams_list.txt"), "ID\tName\n714\t/co/\n").unwrap();
        Sandbox { root }
    }

    /// Writes the PES 21 fixture save (a real encrypted `EDIT00000000`) at `relative` and
    /// returns its path.
    fn save(&self, relative: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
        path
    }

    /// Writes `bytes` at `relative`, parent folders created.
    fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
    }

    /// Runs `cmd /c <bat> [args]` with the bundle as the current directory and stdin null:
    /// the bat's `pause` reads end of input and returns at once. The binary the bat starts
    /// inherits `NO_RELEASES_URL` for its update check.
    fn run_bat(&self, bat: &str, args: &[&Path]) -> Output {
        // Explorer-style quoting: with /s, cmd strips the outer pair of
        // quotes and runs the rest literally, so each quoted path survives a
        // folder name holding spaces or an `&`. `raw_arg` keeps Rust from
        // escaping the inner quotes cmd must see.
        let mut command = format!("\"{}\"", self.root.join(bat).display());
        for arg in args {
            command.push_str(&format!(" \"{}\"", arg.display()));
        }
        Command::new("cmd")
            .arg("/d")
            .arg("/s")
            .arg("/c")
            .raw_arg(format!("\"{command}\""))
            .env("UTW_RELEASES_URL", NO_RELEASES_URL)
            .current_dir(&self.root)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    }
}

/// The Export upgrader's fixture old export `name` (`co Spring`, `co Spring.zip`).
fn upgrader_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../tools/export_upgrader/tests/fixtures")
        .join(name)
}

/// Copies the folder `from` to `to`, recursively.
fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// With no file dropped the launcher prints how to drop the savefile, writes nothing and
/// exits 2.
#[test]
fn upgrade_without_a_dropped_file_says_how_to_drop_and_writes_nothing() {
    let sandbox = Sandbox::new("upgrade_no_drop");

    let output = sandbox.run_bat("quick_upgrade.bat", &[]);

    let stdout = stdout(&output);
    for line in [
        "To upgrade the exports in old_exports, drag your PES savefile onto quick_upgrade.bat.",
        "The savefile is the file named EDIT00000000 (EDIT.bin on PES 2015), in the game's save folder under Documents\\KONAMI.",
        "Nothing was upgraded.",
    ] {
        assert!(stdout.contains(line), "{line}: {stdout}");
    }
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert_eq!(
        fs::read_dir(sandbox.root.join("exports")).unwrap().count(),
        0,
        "exports/ stays empty: {stdout}"
    );
}

/// The run's `upgrade_log.txt`, empty when the run wrote none. The exe's lines never reach
/// the bat's piped stdout, so its naming lines and tally are read here.
fn upgrade_log(sandbox: &Sandbox) -> String {
    fs::read_to_string(sandbox.root.join("upgrade_log.txt")).unwrap_or_default()
}

/// Every folder and archive in `old_exports/` is upgraded into `exports/` under the name
/// the upgrader gives it, by one start of the exe; the tally line counts both. One input's
/// name holds spaces and parentheses, as a real `co - Spring (VGL26)` does, so the
/// launcher's quoting is tested.
#[test]
fn upgrade_upgrades_every_old_export_and_tallies() {
    let sandbox = Sandbox::new("upgrade_two");
    copy_dir(
        &upgrader_fixture("co Spring"),
        &sandbox.root.join("old_exports/co - Spring (VGL26)"),
    );
    fs::copy(
        upgrader_fixture("co Spring.zip"),
        sandbox.root.join("old_exports/co Spring.zip"),
    )
    .unwrap();
    let save = sandbox.save("save/EDIT00000000");

    let output = sandbox.run_bat("quick_upgrade.bat", &[save.as_path()]);

    let stdout = stdout(&output);
    let log = upgrade_log(&sandbox);
    let lines: Vec<&str> = log.lines().collect();
    for name in ["co - Spring (VGL26)", "co Spring.zip"] {
        assert!(
            lines.contains(&format!("Upgrading {name}").as_str()),
            "{log}"
        );
    }
    let commands: Vec<&&str> = lines
        .iter()
        .filter(|line| line.starts_with("$ UTW "))
        .collect();
    assert_eq!(
        commands.len(),
        1,
        "the exe is started once for both exports: {log}"
    );
    assert!(
        sandbox
            .root
            .join("exports/co Full - Spring (VGL26)")
            .is_dir(),
        "{stdout}"
    );
    assert!(
        sandbox.root.join("exports/co Full Spring").is_dir(),
        "{stdout}"
    );
    assert!(lines.contains(&"Upgraded: 2. Not upgraded: 0."), "{log}");
    assert_eq!(output.status.code(), Some(0), "{stdout}");
}

/// An export whose output folder is already in `exports/` is refused and counted as not
/// upgraded; the rest still upgrade and the existing folder keeps its contents.
#[test]
fn upgrade_counts_a_refused_export_and_leaves_the_existing_folder() {
    let sandbox = Sandbox::new("upgrade_refused");
    copy_dir(
        &upgrader_fixture("co Spring"),
        &sandbox.root.join("old_exports/co Spring"),
    );
    fs::copy(
        upgrader_fixture("co Spring.zip"),
        sandbox.root.join("old_exports/day5.zip"),
    )
    .unwrap();
    let existing = sandbox.root.join("exports/co Full Spring");
    fs::create_dir_all(&existing).unwrap();
    fs::write(existing.join("mine.txt"), b"edited since").unwrap();
    let save = sandbox.save("save/EDIT00000000");

    let output = sandbox.run_bat("quick_upgrade.bat", &[save.as_path()]);

    let stdout = stdout(&output);
    let log = upgrade_log(&sandbox);
    assert!(
        log.lines()
            .any(|line| line == "Upgraded: 1. Not upgraded: 1."),
        "{log}"
    );
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert!(
        sandbox.root.join("exports/co Full day5").is_dir(),
        "{stdout}"
    );
    assert_eq!(
        fs::read(existing.join("mine.txt")).unwrap(),
        b"edited since"
    );
}

/// With nothing in `old_exports/` the launcher says there is no export and exits 1, and the
/// last run's `upgrade_log.txt` stays as it was, since no run replaces it.
#[test]
fn upgrade_over_an_empty_old_exports_says_there_is_no_export() {
    let sandbox = Sandbox::new("upgrade_empty");
    sandbox.write("upgrade_log.txt", b"the run before\n");
    let save = sandbox.save("save/EDIT00000000");

    let output = sandbox.run_bat("quick_upgrade.bat", &[save.as_path()]);

    let stdout = stdout(&output);
    assert!(
        stdout.contains(
            "There is no export in old_exports. Put the old exports there (folders, .zip \
             or .7z files), then drag the savefile onto quick_upgrade.bat again."
        ),
        "{stdout}"
    );
    assert_eq!(output.status.code(), Some(1), "{stdout}");
    assert_eq!(upgrade_log(&sandbox), "the run before\n", "{stdout}");
}

/// `quick_upgrade.bat` passes `upgrade_log.txt` to its run: the log holds every finding
/// line of this run, Info ones included, and the tally, and nothing of the run before.
#[test]
fn upgrade_logs_every_line_of_its_run_in_upgrade_log_txt() {
    let sandbox = Sandbox::new("upgrade_log");
    fs::copy(
        upgrader_fixture("co Spring.zip"),
        sandbox.root.join("old_exports/day5.zip"),
    )
    .unwrap();
    sandbox.write("upgrade_log.txt", b"the run before\n");
    let save = sandbox.save("save/EDIT00000000");

    let output = sandbox.run_bat("quick_upgrade.bat", &[save.as_path()]);

    let stdout = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("Info messages are left out above. The full report is in upgrade_log.txt."),
        "{stdout}"
    );
    let log = upgrade_log(&sandbox);
    let lines: Vec<&str> = log.lines().collect();
    for line in [
        "- day5: Info coverage_tag_chosen (tag=Full, source=default)",
        "- day5: Warning kit_without_config at co Note.txt (slot=p1)",
        "- co Full day5: Info notes_found at notes.txt",
        "- Info migration_clean",
        "exit 0",
        "Upgraded: 1. Not upgraded: 0.",
    ] {
        assert!(lines.contains(&line), "{line}: {log}");
    }
    assert!(lines.iter().any(|line| line.starts_with("$ UTW ")), "{log}");
    assert!(!log.contains("the run before"), "{log}");
}

/// `quick_upgrade.bat` passes no option the program refuses: a refused command line ends
/// before the run opens its log, so the log holds the command and the run's own exit code.
#[test]
fn upgrade_passes_no_option_the_program_refuses() {
    let sandbox = Sandbox::new("upgrade_options");
    fs::copy(
        upgrader_fixture("co Spring.zip"),
        sandbox.root.join("old_exports/co Spring.zip"),
    )
    .unwrap();
    let save = sandbox.save("save/EDIT00000000");

    sandbox.run_bat("quick_upgrade.bat", &[save.as_path()]);

    let log = upgrade_log(&sandbox);
    assert!(
        log.starts_with("$ UTW "),
        "the command line was refused, so its log is missing: {log:?}"
    );
    assert!(log.lines().any(|line| line == "exit 0"), "{log}");
}

/// A sandbox ready to compile: a fake PES 21 install, and one minimal team export in
/// `exports/`.
fn compile_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name);
    // The fake PES 21 install: the exe and an `download/` as `upgrade-dpfl` leaves it, the
    // official list with a placeholder CPK for every name but the run's own.
    let templates = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/templates");
    sandbox.write("PES/PES2021.exe", b"the game");
    sandbox.write(
        "PES/download/DpFileList.bin",
        &fs::read(templates.join("DpFileList.bin")).unwrap(),
    );
    let placeholder = fs::read(templates.join("placeholder.cpk")).unwrap();
    for name in fs::read_to_string(templates.join("DpFileList.txt"))
        .unwrap()
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter(|name| *name != "4cc_99_test.cpk")
    {
        sandbox.write(&format!("PES/download/{name}"), &placeholder);
    }
    // A minimal team export, as `team_compiler_cli.rs`'s tests build one: one kit of the
    // tracer bullet's export under a name resolving to /co/ (714).
    copy_dir(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tools/team_compiler/tests/fixtures/tracer/studio/egg Midcup Tracer/Kits/g1"),
        &sandbox.root.join("exports/co Midcup Kit/Kits/p1"),
    );
    sandbox
}

/// `quick_compile.bat` compiles what `exports/` holds and deploys into the PES folder the
/// settings name: the CPK lands in the fake install's `download/`.
#[test]
fn compile_compiles_the_exports_and_deploys_into_the_pes_folder() {
    let sandbox = compile_sandbox("compile");

    let output = sandbox.run_bat("quick_compile.bat", &[]);

    let stdout = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    let installed = sandbox.root.join("PES/download/4cc_99_test.cpk");
    assert!(installed.is_file(), "{stdout}");
    let placeholder =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../resources/templates/placeholder.cpk");
    assert_ne!(
        fs::read(&installed).unwrap(),
        fs::read(placeholder).unwrap(),
        "the installed CPK is the run's own, not a placeholder"
    );
}

/// `quick_compile.bat` passes `compile_log.txt` to its run: the log holds the run's Warning
/// and Info lines, and nothing of the run before.
#[test]
fn compile_logs_every_line_of_its_run_in_compile_log_txt() {
    let sandbox = compile_sandbox("compile_log");
    // A file the export's root does not expect: the run's one Warning.
    sandbox.write("exports/co Midcup Kit/stray.txt", b"stray");
    sandbox.write("compile_log.txt", b"the run before\n");

    let output = sandbox.run_bat("quick_compile.bat", &[]);

    let stdout = stdout(&output);
    assert_eq!(output.status.code(), Some(0), "{stdout}");
    assert!(
        stdout.contains("Info messages are left out above. The full report is in compile_log.txt."),
        "{stdout}"
    );
    let log = fs::read_to_string(sandbox.root.join("compile_log.txt")).unwrap_or_default();
    let lines: Vec<&str> = log.lines().collect();
    for line in [
        "- co Midcup Kit: Warning root_file_unexpected at stray.txt: file left out",
        "- co Midcup Kit: Info export_identified (team=/co/, id=714)",
    ] {
        assert!(lines.contains(&line), "{line}: {log}");
    }
    assert!(!log.contains("the run before"), "{log}");
}
