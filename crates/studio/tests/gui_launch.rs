//! `UTW --gui <tool> <command>` refused, run through the real binary: the exit code, the
//! line on stderr, and nothing left in the data folder, since a refusal comes before the
//! log, the crash monitor and the session start. A launch that is not refused opens the
//! window, which needs a display: the shell's own tests open it on the launch's tool.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use studio_core::EXE_NAME;

mod common;
use common::await_exit;

/// A fresh folder holding a hard link to the binary and an empty `data/settings.toml`,
/// so the portable data location is found beside the executable and no settings file
/// elsewhere on the machine is read (`team_compiler_cli.rs`'s shape).
struct Sandbox {
    root: PathBuf,
    exe: PathBuf,
}

impl Sandbox {
    /// The sandbox's root, a fresh folder under `CARGO_TARGET_TMPDIR`
    /// (`target/tmp/gui_launch/<name>`). [`test_scratch::fresh`] says when the folder is
    /// removed and what `name` must be.
    fn new(name: &str) -> Sandbox {
        let root = test_scratch::fresh(
            &Path::new(env!("CARGO_TARGET_TMPDIR")).join("gui_launch"),
            name,
        );
        fs::create_dir_all(root.join("data")).unwrap();
        let built = Path::new(env!("CARGO_BIN_EXE_utw"));
        let exe = root.join(built.file_name().unwrap());
        // A hard link, not a copy: a copy holds the file open for writing, and on Linux a
        // child another test thread forks in that instant inherits the handle, so running
        // the copy fails with "Text file busy".
        fs::hard_link(built, &exe).unwrap();
        fs::write(root.join("data/settings.toml"), "").unwrap();
        Sandbox { root, exe }
    }

    /// Runs the binary with `args`, in the sandbox. A launch that is not refused opens the
    /// window and never exits by itself, so the wait is bounded.
    fn run(&self, args: &[&str]) -> Output {
        let mut child = Command::new(&self.exe)
            .args(args)
            .current_dir(&self.root)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        await_exit(&mut child, "the launch was still running, its window open");
        child.wait_with_output().unwrap()
    }

    /// The names of the files and folders in the data folder.
    fn data_folder(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(self.root.join("data"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

// ST-RUN-03, ST-SIDE-13
#[test]
fn a_refused_gui_launch_exits_2_with_its_line_and_leaves_the_data_folder_as_it_was() {
    let compiler_launch = if env!("CARGO_PKG_VERSION").ends_with("-dev") {
        // `compile` would open the window: `check` parses, and the Compiler's `gui_run`
        // refuses it.
        (
            "compiler",
            &["--gui", "compiler", "check", "exports"][..],
            "error: With --gui, the Compiler runs compile alone, with --mode as its only \
             option. Run anything else without --gui.\n"
                .to_owned(),
        )
    } else {
        // The Compiler is CLI-only in any other build.
        (
            "compiler",
            &["--gui", "compiler", "compile"][..],
            format!(
                "`--gui` comes in a later version. Run the command without it, or run \
                 `{EXE_NAME}` alone to open the window.\n"
            ),
        )
    };
    for (name, args, line) in [
        compiler_launch,
        // A command the Save editor parses, so the refusal is its `gui_run`'s and not the
        // parser's own exit 2 for an unknown command; the saves are never read.
        (
            "save_editor",
            &["--gui", "save-editor", "diff", "first.bin", "second.bin"],
            "error: save-editor has no GUI-runnable commands\n".to_owned(),
        ),
    ] {
        let sandbox = Sandbox::new(name);
        let output = sandbox.run(args);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(2), "{name}: {stderr}");
        assert_eq!(stderr, line, "{name}");
        assert!(output.stdout.is_empty(), "{name}");
        assert_eq!(
            sandbox.data_folder(),
            ["settings.toml"],
            "{name}: no log file and no session folder"
        );
    }
}
