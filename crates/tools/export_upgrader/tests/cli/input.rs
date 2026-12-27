//! `upgrade`'s input forms (the `spec/export_upgrader.md` "Input" scenarios): a folder, a `.zip`
//! or a `.7z`, the AET page's one-main-folder packing, and the refusals of an
//! input that holds no old export or is already in the UTW format.

use std::fs;
use std::io::Write;

use pes_version::PesVersion;
use studio_core::PipelineEvent;

use crate::common::{Run, Sandbox, snapshot};
use crate::kits::kit_config;

/// `upgrade <input> --savefile <save> [-o <dir>]`.
fn upgrade(sandbox: &Sandbox, input: &str, save: &str, output: Option<&str>) -> crate::common::Run {
    let input = sandbox.arg(input);
    let save = sandbox.arg(save);
    let mut args = vec!["upgrade", &input, "--savefile", &save];
    let dir;
    if let Some(output) = output {
        dir = sandbox.arg(output);
        args.extend(["-o", &dir]);
    }
    sandbox.run(&args)
}

// EU-IN-01
#[test]
fn the_three_input_forms_upgrade_the_same() {
    let sandbox = Sandbox::new("in_forms");
    sandbox.copy_fixture_dir("co Spring", "folder/co Spring");
    sandbox.copy_fixture("co Spring.zip", "zip/co Spring.zip");
    sandbox.copy_fixture("co Spring.7z", "7z/co Spring.7z");
    let before: Vec<Vec<u8>> = [
        sandbox.path("folder/co Spring/co Note.txt"),
        sandbox.path("folder/co Spring/Other/readme.txt"),
        sandbox.path("folder/co Spring/Thumbs.db"),
        sandbox.path("zip/co Spring.zip"),
        sandbox.path("7z/co Spring.7z"),
    ]
    .iter()
    .map(|path| fs::read(path).unwrap())
    .collect();
    sandbox.save("EDIT");

    let mut runs = Vec::new();
    for (input, output) in [
        ("folder/co Spring", "folder-out"),
        ("zip/co Spring.zip", "zip-out"),
        ("7z/co Spring.7z", "7z-out"),
    ] {
        runs.push(upgrade(&sandbox, input, "EDIT", Some(output)));
    }

    for run in &runs {
        assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    }
    let stdout: Vec<String> = runs.iter().map(|run| run.stdout()).collect();
    assert_eq!(stdout[0], stdout[1], "{stdout:?}");
    assert_eq!(stdout[1], stdout[2], "{stdout:?}");
    assert!(
        stdout[0].contains("- co Spring: Warning leftover_dropped at Other/readme.txt"),
        "{}",
        stdout[0]
    );
    // The Note's kit entries give kits without configs.
    assert!(
        stdout[0].contains("- co Spring: Warning kit_without_config at co Note.txt (slot=p1)"),
        "{}",
        stdout[0]
    );
    assert!(
        stdout[0].trim_end().ends_with("- Info migration_clean"),
        "{}",
        stdout[0]
    );
    assert!(!stdout[0].contains("Thumbs.db"), "{}", stdout[0]);
    for run in &runs {
        let found = run
            .events
            .iter()
            .filter(|envelope| matches!(envelope.event, PipelineEvent::UnmigratedContentFound))
            .count();
        assert_eq!(found, 0, "a leftover is no unmigrated content");
    }

    // The three outputs hold the same files with the same contents.
    let mut contents: Vec<Vec<(String, Vec<u8>)>> = Vec::new();
    for output in [
        "folder-out/co Full Spring",
        "zip-out/co Full Spring",
        "7z-out/co Full Spring",
    ] {
        let mut files = Vec::new();
        for path in sandbox.listing(output) {
            let full = sandbox.path(output).join(&path);
            if full.is_file() {
                files.push((path, fs::read(&full).unwrap()));
            }
        }
        contents.push(files);
    }
    assert_eq!(contents[0], contents[1], "{contents:?}");
    assert_eq!(contents[1], contents[2], "{contents:?}");

    // Every input file is unchanged.
    let after: Vec<Vec<u8>> = [
        sandbox.path("folder/co Spring/co Note.txt"),
        sandbox.path("folder/co Spring/Other/readme.txt"),
        sandbox.path("folder/co Spring/Thumbs.db"),
        sandbox.path("zip/co Spring.zip"),
        sandbox.path("7z/co Spring.7z"),
    ]
    .iter()
    .map(|path| fs::read(path).unwrap())
    .collect();
    assert_eq!(before, after);
}

// EU-IN-02
#[test]
fn an_archives_name_is_its_files_stem() {
    let sandbox = Sandbox::new("in_stem");
    // day5.zip holds the folder "co Spring", whose Note's Team: line names /co/.
    sandbox.copy_fixture("co Spring.zip", "day5.zip");
    sandbox.save("EDIT");

    let run = upgrade(&sandbox, "day5.zip", "EDIT", None);
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert!(sandbox.path("co Full day5").is_dir(), "{}", run.stdout());
}

// EU-IN-04
#[test]
fn fpk_xml_files_are_left_out_of_the_output_and_the_report() {
    let sandbox = Sandbox::new("in_fpk_xml");
    sandbox.write("co Spring/Faces/XXX05 - Bob/face.fmdl", b"face");
    sandbox.write("co Spring/Faces/XXX05 - Bob/face.fpk.xml", b"<fpk/>");
    sandbox.write("co Spring/Boots/k2180 - Bob/boots.fmdl", b"boots");
    sandbox.write("co Spring/Boots/k2180 - Bob/boots.fpk.xml", b"<fpk/>");

    // `k2180` alone infers the 2176 block: slot 05, Bob's own (`--loose`,
    // `tests/cli/loose.rs`).
    let input = sandbox.arg("co Spring");
    sandbox.complete_old("co Spring");
    let run = sandbox.run(&["upgrade", &input, "--loose"]);
    let stdout = run.stdout();
    assert!(
        sandbox
            .path("co Full Spring/Players/05 - Bob/face.fmdl")
            .exists(),
        "{stdout}"
    );
    assert!(
        sandbox
            .path("co Full Spring/Players/05 - Bob/boots.fmdl")
            .exists(),
        "{stdout}"
    );
    for entry in sandbox.listing("co Full Spring") {
        assert!(!entry.to_ascii_lowercase().ends_with(".fpk.xml"), "{entry}");
    }
    assert!(
        !stdout.to_ascii_lowercase().contains(".fpk.xml"),
        "{stdout}"
    );
}

// EU-IN-05
#[test]
fn an_archives_names_that_windows_cannot_hold_are_cleaned() {
    let sandbox = Sandbox::new("in_unholdable_names");
    // The files a clean export needs stand in a folder; the two face folders,
    // whose names the disk may refuse, go into the archive alone.
    sandbox.copy_fixture_dir("co Spring", "co Spring");
    sandbox.complete_old("co Spring");
    zip_with(
        &sandbox,
        "co Spring",
        &[
            ("Faces/XXX05 - What is this?/face_diff.bin", b"what"),
            ("Faces/XXX06 - Bob /face_diff.bin", b"bob"),
        ],
    );
    sandbox.save("EDIT");

    let run = upgrade(&sandbox, "co Spring.zip", "EDIT", None);
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    for (folder, bytes) in [("05 - What is this", &b"what"[..]), ("06 - Bob", b"bob")] {
        let file = format!("co Full Spring/Players/{folder}/face_diff.bin");
        assert_eq!(fs::read(sandbox.path(&file)).unwrap(), bytes, "{folder}");
    }
}

// EU-IN-03
#[test]
fn an_input_holding_no_old_export_is_reported() {
    let sandbox = Sandbox::new("in_no_export");
    fs::create_dir_all(sandbox.path("co Spring")).unwrap();
    fs::write(sandbox.path("co Spring/readme.pdf"), b"not an export").unwrap();
    sandbox.save("EDIT");
    let before = sandbox.listing("");

    let run = upgrade(&sandbox, "co Spring", "EDIT", None);
    assert_eq!(run.exit_code(), 1);
    assert!(
        run.stdout().contains("- co Spring: Error no_old_export"),
        "{}",
        run.stdout()
    );
    assert_eq!(sandbox.listing(""), before, "nothing is written");
}

/// The code of each finding `run` reported, in order.
fn codes(run: &Run) -> Vec<&str> {
    let events = run.events.iter();
    events
        .filter_map(|envelope| match &envelope.event {
            PipelineEvent::Message(message) => Some(message.code.code.as_ref()),
            _ => None,
        })
        .collect()
}

/// Zips the export folder at `relative` as `<relative>.zip`, inside one main folder of its name.
fn zip_beside(sandbox: &Sandbox, relative: &str) {
    zip_with(sandbox, relative, &[]);
}

/// [`zip_beside`], with the files `extra` (their paths below the export's root, and their
/// bytes) in the archive too.
fn zip_with(sandbox: &Sandbox, relative: &str, extra: &[(&str, &[u8])]) {
    let name = relative.rsplit('/').next().unwrap();
    let archive = fs::File::create(sandbox.path(&format!("{relative}.zip"))).unwrap();
    let mut writer = zip::ZipWriter::new(archive);
    let mut add = |path: &str, bytes: &[u8]| {
        let options = zip::write::SimpleFileOptions::default();
        writer
            .start_file(format!("{name}/{path}"), options)
            .unwrap();
        writer.write_all(bytes).unwrap();
    };
    for path in sandbox.listing(relative) {
        let file = sandbox.path(relative).join(&path);
        if file.is_file() {
            add(&path, &fs::read(file).unwrap());
        }
    }
    for (path, bytes) in extra {
        add(path, bytes);
    }
    writer.finish().unwrap();
}

/// Upgrades the upgraded export at `folder`, as it is and as a `.zip`: `already_upgraded` is
/// the one finding, nothing is written and the exit code is 1.
fn refused_as_upgraded(sandbox: &Sandbox, folder: &str, flags: &[&str]) {
    zip_beside(sandbox, folder);
    let name = folder.rsplit('/').next().unwrap();
    for input in [folder.to_owned(), format!("{folder}.zip")] {
        let before = snapshot(sandbox);
        let (path, output) = (sandbox.arg(&input), sandbox.arg("again"));
        let run = sandbox.run(&[&["upgrade", &path, "-o", &output], flags].concat());
        assert_eq!(codes(&run), ["already_upgraded"], "{input}");
        let line = format!("- {name}: Error already_upgraded");
        assert!(run.stdout().starts_with(&line), "{}", run.stdout());
        assert_eq!(run.exit_code(), 1, "{input}");
        assert!(snapshot(sandbox) == before, "{input}: nothing is written");
    }
}

// EU-CLI-17
#[test]
fn an_export_already_upgraded_is_refused_by_one_finding() {
    let sandbox = Sandbox::new("in_already_upgraded");
    sandbox.copy_fixture_dir("co Spring", "co Spring");
    sandbox.write("co Spring/Faces/XXX05 - A/face_diff.bin", b"diff");
    sandbox.write("co Spring/Collars/collar_120.fmdl", b"collar");
    sandbox.write("refs Spring/refs.txt", b"01 arbiter\n");
    sandbox.write("refs Spring/Players/arbiter/boots.fmdl", b"boots");
    sandbox.save("EDIT");
    let (save, upgraded) = (sandbox.arg("EDIT"), sandbox.arg("upgraded"));
    let team: &[&str] = &["--savefile", &save];
    let referees: &[&str] = &[];
    let upgrade = |input: &str, flags: &[&str], output: &str| {
        let input = sandbox.arg(input);
        sandbox.run(&[&["upgrade", &input, "-o", output], flags].concat())
    };
    for (old, flags) in [("co Spring", team), ("refs Spring", referees)] {
        let run = upgrade(old, flags, &upgraded);
        assert_eq!(run.exit_code(), 0, "premise: {}", run.stdout());
    }
    for premise in [
        "co Full Spring/notes.txt",
        "co Full Spring/Players",
        "co Full Spring/Collars",
    ] {
        let path = sandbox.path("upgraded").join(premise);
        assert!(path.exists(), "premise: the upgrade writes {premise}");
    }
    // The save the team is then read with does not hold it, which would refuse an old export.
    sandbox.save_edited("OTHER", PesVersion::Pes21, |file| {
        file.team_mut(714).unwrap().name = "/trg/".to_owned();
    });
    let other = sandbox.arg("OTHER");
    let team: &[&str] = &["--savefile", &other];

    for (name, flags) in [("co Full Spring", team), ("refs Spring upgraded", referees)] {
        refused_as_upgraded(&sandbox, &format!("upgraded/{name}"), flags);
    }
}

// EU-CLI-17
#[test]
fn an_upgraded_export_of_kits_alone_is_refused_the_same() {
    let sandbox = Sandbox::new("in_upgraded_kits_alone");
    let config = "co Midcup Autumn/Kit Configs/XXX_DEF_1st_realUni.bin";
    sandbox.copy_fixture(&kit_config("1st"), config);
    let (old, upgraded) = (sandbox.arg("co Midcup Autumn"), sandbox.arg("upgraded"));
    let run = sandbox.run(&["upgrade", &old, "--loose", "-o", &upgraded]);
    assert_eq!(run.exit_code(), 0, "premise: {}", run.stdout());
    let folder = "upgraded/co Midcup Autumn upgraded";
    assert_eq!(
        sandbox.listing(folder),
        ["Kits", "Kits/p1", "Kits/p1/config.toml"],
        "premise"
    );
    refused_as_upgraded(&sandbox, folder, &["--loose"]);
}

// The old referee export with its folders in `Players` is EU-REF-01's own test.
// EU-CLI-17
#[test]
fn an_old_export_with_a_folder_of_the_new_format_is_upgraded() {
    let sandbox = Sandbox::new("in_old_with_new_folders");
    sandbox.copy_fixture_dir("co Spring", "co Spring");
    fs::create_dir(sandbox.path("co Spring/Players")).unwrap();
    sandbox.write("co Spring/Kits/readme.txt", b"kits");
    sandbox.save("EDIT");
    let run = upgrade(&sandbox, "co Spring", "EDIT", None);
    assert_eq!(run.exit_code(), 0, "{}", run.stdout());
    assert!(sandbox.path("co Full Spring/notes.txt").is_file());
}
