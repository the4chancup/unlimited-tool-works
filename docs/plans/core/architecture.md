# Unlimited Tool Works: Core plan: Architecture

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Architecture

### Crate structure

What exists of this is in `spec/core/architecture.md` "Crate structure".

These planned crates extend the spec's workspace tree:

```
4cc-studio/
├── crates/
│   ├── tools/
│   │   ├── save_editor/              # Save editor (player/team editing, AATF checks, comparator)
│   │   ├── stadium_compiler/         # Stadium compiler (stadium pipeline, billboards)
│   │   ├── export_upgrader/          # Converts old-format exports to the Studio format
│   │   ├── music_player/             # Match-day soundboard (Rigdio successor)
│   │   ├── music_export_editor/      # .4ccm music export editor (RigDJ successor)
│   │   ├── match_tracker/            # Live match stat/event tracker (SEN:P-AI successor)
│   │   ├── kit_config_editor/        # Kit config editor (Kit Manager successor)
│   │   ├── refs_arranger/            # Referee slot allocation → players.txt (compiles via the
│   │   │                             #   Compiler, which owns referee processing)
│   │   ├── balls_compiler/           # Balls export → ball selection CPK (own bins, own paths;
│   │   │                             #   the format knowledge lives here, single consumer)
│   │   ├── player_aesthetics_editor/ # Player-folder browser → Blender launch (manifest for the
│   │   │                             #   pes-models extension's loader), settings.toml and
│   │   │                             #   ingame_face.toml editing, in-place glTF conversion,
│   │   │                             #   base-model extraction
│   │   ├── team_creator/             # New-team wizard: roster file → legal Team TOML + export with
│   │   │                             #   embedded starter heads; owns no format, hands off
│   │   ├── ruleset_editor/           # AATF ruleset forms → rules file (libs/aatf's format)
│   │   ├── db_generator/             # The game's database tables from the teams list (libs/pesdb's formats)
│   │   └── ...                       # Future tools (CPK tools, ...)
│   └── libs/
│       ├── export_grid/              # (Phase 8) The export grid: rows of cells at fixed positions, their
│       │                             #   states, the legend, the detail window (Compiler + Export upgrader)
│       ├── team_widgets/             # (Phase 8) Shared egui widgets over the pes_savefile team model: tactics
│       │                             #   pitch/instructions, card pickers, AATF violations list
│       │                             #   (Save editor + Team creator)
│       ├── epaint_raster/            # Fills epaint's triangles into an RGBA image (the Save editor's
│       │                             #   formation pictures); a crate so test builds optimize it
│       ├── model_convert/            # glTF+PES_bone/PES_mesh extension import/export + materials.toml
│       │                             #   read/write lives here, via the external `gltf` crate
│       ├── model_viewport/           # (future) shared wgpu model-preview widget — created with the
│       │                             #   Compiler's 3D-preview feature; consumers: team_compiler
│       │                             #   and player_aesthetics_editor (labeled approximate preview)
│       ├── music_export/             # (Phase 10) .4ccm music export format: parse/write + condition model
│       ├── audio_engine/             # (Phase 10) Audio playback (kira/symphonia) + loudness analysis (ebur128)
│       └── match_feed/               # (Phase 11) Live match event feed (match tracker → music player)
```

**`studio_core`** also contains:
- The app shell: sidebar (logo, PES version selector, tool list, an icon rail opening on hover, report, help and
  settings buttons) and the status bar (see `gui.md` "Status bar" under GUI Design)
- The help framework: the help window, its search, and the core chapters (see `gui.md` "Help window")
- Common widgets: the progress grid, the log panel, the run strip

These planned modules extend the spec's `studio_core` module tree:

```
crates/studio_core/src/
├── help/
│   ├── search.rs     #   substring search over every topic's paragraphs and catalog rows
│   ├── export.rs     #   `UTW help` printing and `--export` to Markdown files
│   └── core/         #   the core chapters' Markdown (setting up, data location, updates, reporting) + the repository's CHANGELOG.md (What's new)
├── shell/
│   ├── title.rs      #   window title from activities / held notice / idle; ViewportCommand::Title on change
│   ├── sidebar.rs    #   logo, version selector (live exe check, running-PES auto-switch), tool list
│   ├── settings_menu.rs  # common section + injected per-tool sections
│   ├── help_window.rs    # chapter tree + rendered topic (egui_commonmark) + search box; opens on the active tool
│   ├── status_bar.rs #   conditions / background activity / latest notice; empty state = the version
│   └── about.rs      #   About popup from the logo: detailed version block with Copy, links
└── widgets/
    ├── grid.rs       #   progress grid (rows × cells, FolderStatus colors, fades)
    ├── log_panel.rs  #   capped log, auto-scroll, filters, cross-linking
    └── run_strip.rs
```

The running-PES probe (`pes_process.rs`, `spec/core/architecture.md` "Crate structure") is
built; the version selector's timer poll over it is Phase 8's (`gui.md` "Sidebar").

#### Launch modes

What exists of this is in `spec/core/architecture.md` "Launch modes".

| Invocation | Behavior |
|---|---|
| `UTW --gui <tool-id> <command> [args]` | **GUI autorun**: the GUI opens with `<tool-id>` active and the tool performs `<command>` inside the GUI, exactly as if the user had pressed the corresponding button |

Besides the tools' subcommands, the shell owns `UTW help`, `UTW update` and `UTW
--version` (see `gui.md` "Help window", `distribution.md` "Distribution and updates", `distribution.md` "Changelog and version display").

The `--gui` form exists for the release bundle's **`quick_compile.bat`**, the successor to Red's
`0_all_in_one.bat`, the one script almost every user runs: copy an export into `exports/`,
double-click, done. The launcher is two lines (`start "" "%~dp0UTW.exe" --gui compiler
compile`) so its console window closes immediately and only the GUI remains; the Linux bundle ships
no launcher (`distribution.md`, the bundle's list). Red's other staged bats (`1_`–`3_`) have no successor: the
unified pipeline has no stages to run separately. Users who want the plain GUI double-click the exe.

Until the Compiler's view exists, the 0.0.2 bundle's `quick_compile.bat` runs the plain CLI
compile in its console instead, beside an interim `quick_upgrade.bat` (`development_plan.md`
"The /vg/ League 27 (VGL)").

The shell reuses the tool's own CLI parser for the arguments (one grammar for both
modes) and hands the parsed `ArgMatches` to the tool's `gui_run` hook (see the trait below) once
its view exists. Commands a tool does not implement in `gui_run` fail at startup with a clear
message rather than silently opening the GUI, and so does every command of a tool the build shows
only as a planned entry (`cli_only`), whose view never opens. A refusal comes before the log, the
crash monitor and the session's recording start, so a refused launch leaves none of them behind.

A tool decides its own readiness. The Compiler queues the autorun until the initial
exports check has completed, then fires it: the same precondition as a manual Compile click,
so the grid never compiles unchecked state.

**A run's log file.** `--log-file <FILE>` is a global option, accepted before or after the
tool's id as `-v` is. With it, a CLI run appends everything it prints to FILE, between a first
line `$ <the program's name> <the arguments>` (`UTW` on Windows, `utw` on Linux) and a last
line `exit <code>`, and its stdout leaves the Info
findings out. A compile prints hundreds of them around the few Warnings and Errors a member
has to act on, and the file is where the rest is read.

The file takes:

- every line stdout prints without the option: the findings and the run's own lines (an
  export's `Upgrading <name>`, the closing tally, a command's result);
- what the run writes to stderr (a notice, the run's summary whether or not a terminal draws
  it, the `error:` line);
- a panic's message and its stack frames, written as the window's log writes them: the file
  is what a member posts when a launcher fails, and a crash is the failure that most needs
  it. No `exit` line follows them.

The progress line, redrawn in place, is not in it, nor are the diagnostics `-v` raises, which
stay on stderr. A command line that does not parse (an unknown flag, a missing value) starts
no run: its `error:` line is clap's, on stderr alone, and the file is neither created nor
written.

The option is the exe's, not the launchers', because a bat can neither keep nor filter what
the exe prints: started from a bat, this exe's output cannot be redirected or piped.
`UTW.exe ... > file` and `UTW.exe ... | findstr` both received nothing when measured. That is
the "Windows subsystem" arrangement below: a GUI-subsystem exe that attaches to its parent's
console writes to that console, whatever `cmd` redirected.

The file is appended to: each run adds its own block, from its `$` line to its `exit` line. A
launcher deletes the file before its run, so its log holds that run alone.

A FILE that cannot be opened refuses the run before it starts (exit 2), and a write to it that
fails ends the run as a failed console write does (exit 3): a log that silently stops is worse
than none.

**Windows subsystem.** A Rust exe is either a console or a GUI application, and this binary is both.
It is built as a GUI-subsystem exe (`#![windows_subsystem = "windows"]`) so double-clicking it, or
`quick_compile.bat`, never flashes a console window. When CLI arguments are present it calls
`AttachConsole(ATTACH_PARENT_PROCESS)` so console output reaches the terminal it was started from.

Known caveat of this standard arrangement: an *interactive* `cmd.exe` prompt does not wait for
GUI-subsystem processes, so output can interleave with the returned prompt (batch files,
`start /wait`, and PowerShell pipelines are unaffected). The caveat is accepted rather than
fixed with a console-subsystem shim exe beside the main one, because a second exe in the
bundle would confuse the members who only double-click, and the command line is second-class
to the window. So no command reads the keyboard; a command that would need an answer takes it
as a flag (`--yes`, `--edit-mode-closed`). Linux has no subsystem split.

Debug builds are GUI-subsystem too, not only releases: the gates' CLI tests then run the
binary's piped commands with the subsystem the bundle ships, so a redirected run losing its
output fails a test. The binary's unit-test harness, built from the same `main.rs`, keeps the
console subsystem (`cfg_attr(not(test), …)`), because a GUI-subsystem test binary's output
never reaches the test runner, so its failing assertions would print nothing.

Running the window with no arguments attaches to no console. So what the window mode would
print (a settings file that does not load, a window that cannot open) shows in a message
dialog instead, with the same text and exit code: printed, nobody would see it.

### Tool plugin interface

What exists of this is in `spec/core/architecture.md` "Tool plugin interface".

```rust
// studio (binary)
fn tools(ctx: &egui::Context) -> Vec<Box<dyn StudioTool>> {
    // The match feed is owned by the binary and passed to the tools that need it
    // via constructor injection — studio_core does not depend on match_feed.
    // The wake callback lets the feed request a GUI repaint on publish, so
    // events are processed promptly even while the app sits idle without input.
    // It is GUI-neutral (Arc<dyn Fn() + Send + Sync>) so match_feed does not
    // depend on egui; the shell installs it after an egui::Context is available.
    let wake: Arc<dyn Fn() + Send + Sync> = Arc::new({
        let ctx = ctx.clone();
        move || ctx.request_repaint()
    });
    let match_feed = Arc::new(MatchFeed::new(wake));
    vec![
        Box::new(team_compiler::Tool::new()),
        Box::new(save_editor::Tool::new()),
        Box::new(stadium_compiler::Tool::new()),
        Box::new(export_upgrader::Tool::new()),
        Box::new(music_player::Tool::new(match_feed.subscribe())),
        Box::new(music_export_editor::Tool::new()),
        Box::new(match_tracker::Tool::new(match_feed.publisher())),
        Box::new(kit_config_editor::Tool::new()),
        Box::new(refs_arranger::Tool::new()),
        Box::new(balls_compiler::Tool::new()),
        Box::new(player_aesthetics_editor::Tool::new()),
        Box::new(team_creator::Tool::new()),
        Box::new(ruleset_editor::Tool::new()),
        Box::new(db_generator::Tool::new()),
    ]
}
```

That is the full registry; the tools registered today are listed in `spec/core/architecture.md`
"Tool plugin interface".

**The PES folder's check and setting.** `ctx.pes_exe_check_for(version)` says whether the
folder the settings resolve for `version` (`CommonSettings::pes_folder_for`) holds that
version's game (`ExeCheck`: `Found`, `OtherVersion(version)`, `NoExe`, `NoFolder`; `gui.md`
"Live exe check"). It is one listing (`pes_process::check_pes_folder`) kept per version, and
listed again when that folder changes, when `ctx.set_pes_folder_for` stores a folder for the
version, and when the window regains focus. The sidebar colours its selector from the same
check, which it runs and keeps on its own, and only under a tool that targets a PES version. A tool never lists the folder
itself, because a check of its own could disagree with the selector, and a per-frame one would
list the folder at every repaint.

`ctx.set_pes_folder_for(folder, version)` stores a picked folder for `version`
(`CommonSettings::fix_pes_folder`), and queues `ShellRequest::SettingsChanged`. Its callers
are the Save editor's Set PES path button, with its open save's version (`save_editor.md`
"Tactics editor"), and the running-PES notice's Fix PES path. A folder set in the Settings
menu that resolves to the one already checked is listed again at the next regained focus,
not at once: the verdict is at worst a moment old, and heals itself.

The sidebar lists the planned tools a build does not register (`gui.md` "Sidebar", item 3), so
`studio` also keeps the full registry as data: one `PlannedTool { id, label, icon }` per tool
above, in that order, handed to the shell with the registered tools. The shell lists, after the
registered ones, every entry whose `id` no registered tool has. A tool's icon on the sidebar's
rail is a trait method, `fn icon(&self) -> &'static str`, one glyph of the shell's icon font
(`README.md` "GUI framework choice: egui"), and the planned entry repeats it.

The planned tools are kept as this data, not as a second `Vec<Box<dyn StudioTool>>` of
disabled tools, because a planned tool has no crate to construct; and not as the labels alone,
because the rail draws icons.

A tool whose use calls for its own window size declares it with a provided trait method,
`fn window_size(&self) -> Option<egui::Vec2> { None }`: `None` puts the tool in the main
tools' class, which shares one size; `Some` makes it a special tool with that design size
(`gui.md` "Shell layout", "Window size classes"; today only the Music player). A method, not a
flag in the registry, because the size belongs to the tool's view, which the tool's crate
owns.

These commands extend the spec's CLI examples:

```
UTW save-editor export-toml ./EDIT00000000 --team 701 -o ./aaa.toml
UTW stadium-compiler compile ./stadium_exports
UTW export-upgrader upgrade ./old_export.zip --savefile ./EDIT00000000
UTW music-export-editor check ./team.4ccm
UTW match-tracker watch
UTW kit-config-editor convert ./config.bin ./config.toml
UTW refs-arranger chances ./exports/refs_export
UTW balls-compiler compile
```

### Event system

What exists of this is in `spec/core/architecture.md` "Event system".

The GUI rejects events whose `run_id` or `export_revision` is older than the current grid state, so
results from a stale filesystem snapshot cannot overwrite newer checks.

**The console's progress line and run summary.** When stderr is a terminal
(`std::io::IsTerminal`), the console printer draws one progress line on stderr
(`[ 37/120 exports | 1,284/4,010 parts | 0:42 ]`, the stage once `Progress` carries it). The
line is redrawn at most ten times a second, and cleared while a finding line goes to stdout,
then drawn again. On `Complete` it leaves one summary line in its place: files written, exports
skipped, folders skipped, folders with errors, elapsed time. Each is a count of distinct
exports or folders, never of findings, since one folder often has several. Exports skipped are
counted apart from folders, because an export refused whole (two exports of one team, a
disabled one) names no folder, and counting it as none would end a run that left a team out on
"0 folders skipped".

When stderr is not a terminal (piped, redirected, a script or CI) neither is drawn, and stdout
carries exactly the finding lines and result text it carries without them, so the CLI tests and
any script reading stdout see no change. No flag turns it on or off. The printer is
tool-neutral, so every tool that emits `Progress` gets the line; the Compiler is the first.

The exports counter is the printer's own count of the run's `ExportStarted` (the total: every
export starts in the validation pass, before any is compiled) and `ExportProcessed` events, so
the Compiler needs no event of its own for it and the counter draws from the first
export. A command that starts each export when its turn comes (the Export upgrader's
`upgrade`) cannot give the total that way: it announces it first with
`PipelineEvent::ExportsExpected`.

The parts counter is `Progress`, which the Compiler emits as each task of its build
manifest commits (`spec/team_compiler/pipeline.md` "3. Per-model-folder parallel steps
(rayon)", its first paragraph: a model folder, a kit, the logo, a Common directory, the
collars, the portraits, the referee marker), `total` being the manifest's task count. The
counter says "parts", not "folders", because a task is not always a folder, and a counter that
named folders would not add up to the export's folders.

The Export upgrader draws the same line:

- Its exports are the inputs the command names. Each is a run of its own, started when its
  turn comes, so the command sends `ExportsExpected` with their number before the first,
  and the total is whole from the start. An upgrade's output half is named for
  its findings' lines by `PipelineEvent::ExportNamed`, which the counter does not count, so one
  upgrade reads `0/1`, never `0/2`.
- Its input's `ExportProcessed` comes once its output is validated.
- Its parts are the files it writes into the staging folder, with `total` once steps 3 to 10
  have planned them. So the parts counter appears after the reading and planning, where the
  clock alone moves.

A run whose stream ends with no `Complete` (a `check`, an upgrade, a compile stopped before it
compiled) leaves no line. The printer cannot know a `Complete` is coming until the stream ends,
so it draws from the first export and clears the line when the stream ends without one, rather
than leaving a count that reads as unfinished.

We draw the line with `indicatif` (`default-features = false`) rather than a hand-written `\r` line
because it already handles the terminal width, the Windows console and the draw-rate cap. It adds
four small crates and about 145 KiB to a release binary (measured 2026-10-16, 0.18.6).

The progress grid has no terminal version, because its value is the GUI's per-folder colours
and click-through to the findings, a cup's grid is wider than a terminal, and a terminal grid
would need a TUI library. The finding lines already name each failing folder, and the summary
gives the counts.

**Every finding line says what was lost.** `EventLines`' finding line
(`<export>: <Severity> <code> at <path> (<context>)`) ends with `: ` and a fixed phrase per effective
disposition: `folder left out`, `file left out`, `slot skipped`, `export skipped`, `run stopped`,
and `kept anyway` for a finding passed through. A finding whose disposition drops nothing
(an Info, a kept Warning) gets none. A tool's log shows the same phrase.

A grid cell's window ends each finding with the catalog's effect ("The folder is left out."), so it
shows no phrase, which would say it twice. The exception is a finding passed through: there the effect
is untrue, and `Kept anyway.` takes its place.

Severity alone does not say it: two Warnings drop a whole folder (`player_unlisted`,
`shared_folder_orphaned`), so a manager reading only the Errors, or skimming the amber lines,
never learns the folder is gone.

There is one disposition-to-phrase mapping in `studio_core`, never a phrase in each catalog
text, so a text cannot contradict the disposition the run applied. The CLI tests that pin
whole lines change with it.

- `Disposition` gains `PassedThrough`: content a finding would have dropped, kept because `pass_through` is on.
  With `Keep` alone, such a finding would look like one that never drops anything (`logo_missing`).
- A finding that stops an export's upgrade carries `DropExport` in the Export upgrader's lines, so that each one
  ends with `export skipped`: the upgrade then writes nothing, and `file left out` would promise the rest.

These notes extend the spec's `PipelineEvent` enum, the first at `Progress`, the second at `Complete`:

```rust
    // The run strip needs stage, elapsed time, files written, and memory in
    // use — more than `Progress` carries. Extend `Progress` with these fields
    // or add separate `StageChanged`/`MetricsUpdated` events before implementing
    // the run strip view (see "Toolbar" in the Compiler's plan).

    // The Compiler needs separate compile and deployment outcomes (rollback,
    // "artifacts built but installation failed"). Replace the boolean `success`
    // with structured CompileOutcome/DeploymentOutcome/CancellationOutcome before
    // implementing the run-result semantics described in the Compiler's plan.
    // At that point the placeholder folder-only counters below become task/scoped-
    // outcome counts, so typed non-folder tasks are represented in the summary.
```

### Diagnostic logging

What exists of this is in `spec/core/architecture.md` "Diagnostic logging".

- In GUI mode `studio` installs a small `log::Log` impl writing `utw.log` in the data
  directory: the file a user attaches to a bug report. The GUI `gui.md` "Log panel" shows
  findings, not this file; an in-app diagnostic view is not planned for the first release.
- `utw.log` is a bug report's attachment, so the GUI sink also:
  - installs a panic hook that writes the panic message, its location and a backtrace to the
    log before the process ends, and tells the user (a dialog when the GUI is up) to post the
    file, since a GUI binary has no console to show the panic in;
  - renames the previous run's log to `utw.old.log` at start, replacing the older one, so a
    crash followed by a relaunch keeps the crash's log;
  - writes the Studio version as the log's first line;
  - writes the user's home directory as `~` in every line, because findings carry absolute
    paths and the file is posted on the cup's server.
- Two copies of the exe may run at once, each on its own save (the maintainer,
  2026-11-02). The first takes an exclusive lock on `utw.lock` in the data directory for its
  session (`File::try_lock`) and logs to `utw.log`. A copy that finds it held takes the next
  free of `utw.2.lock`, `utw.3.lock`... and logs to the matching `utw.2.log`, its previous
  run's renamed to `utw.2.old.log`, a crash's dump written as `utw.2.dmp`.

  Each start reads and rotates its own log alone. So a second start no longer renames the
  first copy's live log away and reports it as a session that ended without its closing line,
  and the crash monitor appends to its own window's log. A lock, not a look at the running
  processes, because the system frees it however the copy ends, a crash included, so a stale
  lock never makes the next start a second copy. The settings stay one file, written by
  whichever copy changes them last.
- The backtrace is written as each frame's module base and offset (`0x7ff6a1230000+0x59c4`,
  through the `backtrace` crate), not as names, because a release exe names its frames only
  with its `.pdb` beside it, and the bundle does not ship the `.pdb` (`distribution.md`, the
  release recipe).

  `scripts/release/symbolize_log.py <utw.log> <symbols folder>` turns a posted log's frames
  of the exe's module into function, file and line through `llvm-symbolizer` (MSVC's toolset
  ships it), against the release's kept exe and `.pdb`. Frames of other modules (the system's
  DLLs) stay as offsets.

  Off Windows the `backtrace` crate reports no module base (its `libunwind` backend's
  `module_base_address` is `None`), so a frame is an absolute address, which a
  position-independent exe loaded at a random base leaves unnamed. Before the Linux bundle
  (1.0.0) the hook also writes one known function's address, from which the script finds the
  exe's load base.

  We do not ship the `.pdb`, deflated beside or inside the exe, because either costs every
  member's download for a file only the maintainer reads. The `.pdb` without line tables is
  17 MB, about 3.8 MB deflated, and the release's own, with them, is 117 MB undeflated
  (measured at 0.0.1k2). The inside variant also has the crash write it out and point the
  backtrace at it.
- A session that ends without a word is reported at the next start. The window's normal
  close writes a closing line as the log's last, and so does a crash after its dialog. At
  start, a previous log (`utw.old.log` once renamed) that does not end with one of the two
  shows a dialog before the window opens: "The last session did not close normally. If it
  crashed, please post this file on the /aesco/ server or the divegrass thread: <path>", naming the home folder's
  `~`. This catches what the panic hook cannot see (a stack overflow, a failed allocation, a
  crash in native code), and the crash dump below, where one was written, adds its stacks.

  When the old log holds the monitor's line naming a dump, and that file is still there, the
  same dialog names it beside the old log. It asks for both files and says that the dump,
  unlike the log, may still show the member's user name (its module list holds the exe's full
  path). The monitor's line counts anywhere in the log, not only last, because the window's
  other threads may log after it while the crashed one waits for the monitor's reply. A
  closing line last still wins, since a second window's monitor may append into the log the
  second start opened.

  A log left empty, by a session that ended before its first line, counts as not closed. We
  read the monitor's line rather than compare times, because the monitor writes the dump
  before it appends that line, so the log is always the newer file.

  The wording is neutral because the dialog also follows a session Windows ended: winit 0.30
  handles neither `WM_QUERYENDSESSION` nor `WM_ENDSESSION`, so a shutdown with the window
  open ends the process with no closing line, as a kill from Task Manager or a power cut
  does. We do not tell the two apart through the boot time, because a crash followed by a
  restart before the next start would then go unreported.
- The level is `info`, with no `-v` or `RUST_LOG` (a double-click passes neither). Each line is
  flushed as it is written, so a crash keeps everything before it.
- A first run writes no log: the file lives in the data location, which does not exist until
  the first-run dialog's choice, and a log written anywhere else would leave a folder behind
  that a portable choice promised not to. The next run logs.
- The hook logs every panic, but the dialog shows only for the panic that ends the window, caught
  around the GUI run in `main`. The process then exits with 101, the code an unguarded panic
  exits with.

  A panic on another thread is logged without a dialog. The hook cannot tell a panic that will
  be recovered (the GPU encoder's, which `dds_convert` turns into a fallback to the CPU
  encoder) from one that will not, and a dialog over a recovered panic would ask a member to
  report a run that went fine.

  The dialog repeats the panic's message, so a first run's crash, which has no file, still
  leaves something to post. The message comes last, under "Details for the developers:",
  after the request to post the log, whose path stands on a line of its own. We do not put
  it first: a member who meets code words at the top stops reading there, and posts a
  screenshot of the dialog without the log it asks for.
- **A crash dump for what the hook never sees**: a stack overflow (the runtime prints one line
  to a stderr the GUI exe does not have) and an access violation in native code (a GPU driver
  under the encoder or the renderer, a shell extension under a file dialog) each leave a log
  that simply stops.

  A failed allocation stops the log too, and on Windows gets no dump. The runtime's abort is
  `__fastfail` there, which ends the process without any exception handler of its own seeing
  it, so the dump below cannot catch it. The next start's dialog still reports the session,
  and a dump for it waits for a capture route proven by a test. On Linux the abort raises
  `SIGABRT`, which the handler does see, so a dump is written and named as any other.

  **The monitor.** The window's process is watched by a monitor, the same exe started again
  with a hidden argument (no second exe in the bundle), because a crashed process cannot
  reliably write its own dump. Task Manager names a process without a visible window from its
  exe's description (a hidden or off-screen window of its own does not change that), so the
  monitor shows there as a second "Unlimited Tool Works" row under the window's. Giving it its
  own name would take an exe of its own, and a single file to copy matters more than that
  name. On a crash the monitor:

  1. writes `utw.dmp` beside the log (every thread's stack, a few MB), replacing the previous
     one;
  2. appends a line naming it to the log (the crashed thread waits in the hook for the
     monitor's reply, sent after the line, so no closing line follows it);
  3. exits with the window's process.

  A monitor that cannot bind its socket or serve appends its error to the log instead, since
  the window sees only its exit code. On a normal close the monitor writes nothing, so the
  closing line stays the log's last.

  This works through Embark's `crash-handler` (the hook in the window's process) and
  `minidumper` (the link to the monitor), and `minidump-writer` (the dump, under
  `minidumper`). The maintainer reads a dump with `minidump-stackwalk` against the release's
  kept `.pdb`, the exe's symbols the log's offsets are named from too. The `.pdb` is converted
  first, because `minidump-stackwalk` reads Breakpad symbol files, not a `.pdb`:
  `dump_syms <pdb> --store <dir>` writes them and
  `minidump-stackwalk --symbols-path <dir> utw.dmp` reads them (both `cargo install`).

  The window's log is opened for appending, as the monitor's line is, because a window thread
  still writing at its own offset would overwrite the monitor's line.

  **The link** is a socket file named after the window's process id in the system's temp
  folder, its path passed in the hidden argument after the data location's
  (`--crash-monitor <data location> <socket>`).

  - It is not in the data location, because a Windows socket path holds at most 107 bytes,
    which a data location deep in folders can pass.
  - It is not one fixed name, because a second window's monitor removes the socket file and
    binds the name again, so one of the two windows would go unwatched.

  The window waits at most ten seconds for the monitor to answer, not two: on a machine
  busy with builds or a game, the monitor, a second start of the whole exe, took longer.

  **A failed start is tried once more** when it fails at once: the monitor did not start, or
  exited before its socket connected. Those cost nothing to retry, and a cause that passes
  (an antivirus scanning the exe as it starts, say) leaves the window watched. A monitor that does
  not answer within the ten seconds is not tried again, since the window waits for it before
  opening and a second wait would double that. A start that fails twice logs its warning
  and the window runs without a monitor.

  **The size.** The three crates were accepted on a growth of at most 10 MB, and add 221 KiB
  to a probe exe built with the release profile (measured at 0.0.1k4, with and without the
  monitor, the hook and a stack overflow wired). Ours should grow less, since it already holds
  the standard library and several of their dependencies, and is measured when they land. The
  probe's overflow left a dump the `minidump` crate reads as five threads and exception
  `0xC00000FD`.

  **The one `unsafe` call.** Attaching the hook is one `unsafe` call of ours.
  `crash-handler`'s `make_crash_event` is an `unsafe fn`, because its closure runs in the
  crashed process, where it must do as little as possible (on Linux inside a signal handler,
  so nothing that allocates or locks). Ours only asks the connected monitor for the dump
  (`minidumper`'s `Client::request_dump`, which writes a stack buffer to the socket and waits
  for the reply). That call is the one `unsafe` block, in `studio`, with its `// SAFETY:`
  comment saying why the closure is sound to run in a crashed process: it allocates and locks
  nothing and only sends the request.

  We do not take `minidumper-child`, which holds the same block for us, because it:

  - marks the monitor by an environment variable rather than an argument;
  - starts only the running exe, so the start's failure cannot be tested on a program that is
    not an exe;
  - pins the crates' previous versions.

  **When there is no monitor.** A monitor that does not start leaves the window running with
  the log alone, a warning logged: the dump is a diagnostic, never a reason the window does
  not open.

  The monitor starts once the data location exists, as the log does. A first run's crash
  therefore leaves neither: a panic's dialog is its one trace, and the crashes this bullet is
  for leave none.

  A CLI command installs neither the hook nor the monitor: its crash prints to the console it
  runs in, and a script calling it in a loop would start a monitor per call.

  **The crash test.** Its trigger is a hidden argument of the exe (`--crash-test stack`, or
  `session` and `monitor` for the session link's tests), handled once the monitor runs and
  before the window is created, so the test needs no display. The monitor's failed start is
  tested on the function that starts it, given a program that is not an exe. A crash-test
  run shows no dialog, because it runs unattended and a mutant that raised one would block
  the test until its wait ran out. Two dialogs come before the triggers: a failed startup,
  which comes before the log opens and is told by the exit code alone, and the
  unclean-session notice, which goes to the log. `stack`'s trigger comes before the notice,
  so only `session` and `monitor` reach it.

### Repro bundles

`utw.log` and the crash dump are the traceback of a code fault. A usability problem has none:
the member did something, the result surprised them, and their account of the steps is all
there is. A repro bundle is that traceback: every step that changed what a tool holds since
the window opened, the files it started from and the ones it wrote, in one zip a member saves
from a button and posts.

Every tool that opens a member's files takes part: the Save editor first, then the
Compiler and the Export upgrader, then the rest as they are built.

- **The journal records model steps, not input events.** Each step is what a tool's model
  saw:

  - a file opened (path, size, SHA-256, format version);
  - an edit (the entry, the field, its value before and after);
  - an import, a patch applied, an undo or redo;
  - a file written (path, SHA-256);
  - a compile started and its findings.

  We do not record clicks and keys, because they are large, cannot be replayed on another
  machine's layout, and add nothing, since every effect passes through the model.

  The journal is taken at the one point each tool already changes its model through, so a
  step cannot reach the model unrecorded. In the Save editor the journal is taken at
  `Session::changed` (`session/mod.rs`), which every edit, undo, redo, import and patch calls
  with its field lines, and at the session's open and write. It is not taken at the undo
  stack's push, which import and patch bypass. A test per tool pins that every model change
  goes through it.
- **The inputs are kept as they were opened.** Saving over the file it came from destroys
  the bundle's most important part, so the tool keeps the bytes it read in memory for the
  session (a PES save is 7 to 11 MB), and the bytes of each file it imported.

  An aesthetics export is not kept whole (a team's runs to hundreds of MB). The bundle takes
  its TOML files and a list of every other file (path, size, SHA-256), and a tick box in the
  save dialog adds the whole export when the problem is a texture or a model.
- **The bundle** is one zip (the workspace's `zip` crate) holding:

  - `journal.toml`;
  - the kept inputs;
  - the tool's current state written as its format (the save as it would be saved now);
  - the last file each tool wrote;
  - `utw.log`;
  - the Studio version as the window shows it, the OS, the settings and the game installs
    found;
  - the member's own words from a text box in the dialog, for what happened outside Studio
    (a step in game, another tool touching the save);
  - `README.txt`, for whoever reads the bundle: what each part holds, then each tool's own
    lines on reading its files (the `StudioTool` method `repro_readme`; the Save editor's
    name `save-editor diff` and `export-toml`).

  The readme points at the tools rather than adding decoded copies of what the saves
  already hold. In the blind drill (2026-11-17) an agent found a planted bug from the
  bundle alone but read a flag that did not change by porting the save's decryption,
  where `export-toml` on the kept save would have shown it. The Team TOML of each team the
  Save editor's steps touched, before and after, joins the bundle with the whole chain's
  test, which can show it is there.

  The dialog says the bundle holds the member's whole save and paths, written as `~` as in
  the log. Nothing is ever sent: the member posts the file.
- **Always recording, written on request.** The journal and the kept inputs live in memory
  from the first open, and every session is also kept on disk (below). A bundle is written
  from "Report a problem" in the sidebar's tail, above Help, which opens the dialog that
  writes it (the draft: `docs/prototypes/index.html` `drawReport`). It sits in the tail, not
  beside the log, because the Save editor has no log panel and a member looks for it
  wherever they are.

  A journal is never cleared while the window is open: a second open adds to the first's
  record. A file that fails to open is recorded with its bytes like one that succeeds, since
  the file that failed is the one a member reports.
- **Earlier sessions are kept on disk.** A member often closes Studio before finding the
  problem in game, and a bundle written after reopening it would hold nothing of the session
  that caused it. So each window's session is also written, as it happens, to
  `<data location>/sessions/<yyyy>-<mm>-<dd>-<hhmmss>-<process id>/`:

  - `journal.toml`: the Studio version, the OS and the start time, then each step appended
    as a `[[step]]` block and each kept file as an `[[input]]` or `[[output]]` row. A last
    block cut off mid-write is dropped on reading.
  - `inputs/`: each file opened, written once, when it is opened.
  - `outputs/`: the last file written per path, replaced at each write; of a path's
    `[[output]]` rows, the last counts.
  - An `[end]` table appended last, saying how the session ended: `closed` (the window sent
    its closing message), `crashed` (the monitor handled the crash, or the window caught a
    panic of its own) or `ended` (the window went away without either, as when it is ended
    from Task Manager). A session with no `[end]` is one still open in another window, or
    one whose monitor died too (a power cut). A caught panic is a crash to the member, who
    saw the crash dialog: read as `closed`, its session would sit among those that went
    well in Report a problem's list of earlier sessions.

  The folder is made at the session's first message, so a window that records nothing, as
  when Studio is opened only to report, leaves none.

  **The crash monitor writes it; the window never does.** The window sends each step and
  each kept file to its monitor ("Diagnostic logging", the monitor) through the monitor's
  standard input, a pipe the window opens when it starts it, and the monitor writes each
  message as it arrives:

  - Not over the socket the monitor serves for crash dumps (`minidumper`'s `send_message`):
    its server reads a message in one receive, so a kept save, 5 to 11 MB, can arrive cut
    at the socket's buffer. A pipe is read whole (`read_exact`), and needs nothing beyond
    the standard library.
  - The pipe's end tells the monitor the window went away: a closing message before it
    means `closed`, one saying the window caught a panic means `crashed`, and none means
    `ended`.

  - The window does no file work for the session, so the session can never stall it.
  - A step is on disk moments after it happens, so a crash, a hang ended from Task Manager or
    the monitor's own death loses at most the messages in flight. A monitor that saved only
    at the close would lose them all.
  - The window never waits on the monitor: the recorder queues each message and a thread
    sends it. A full queue drops messages and logs one line, rather than blocking the window.
  - A window whose monitor did not start runs the same writer on a thread of its own, so its
    session is still kept.
  - A pipe that breaks mid-session (the monitor died) gets one new monitor, which keeps
    crash dumps for the rest of the session and writes on into the same folder. If that one
    does not start either, or its pipe breaks too, the window's own writer takes the folder
    over. The message the break interrupted is sent again.
  - A writer that finds its folder already made adopts it: it keeps `journal.toml`'s rows
    and takes the next input's index and each output's from them, never rewriting what
    they say. It first cuts the journal back to its last `# ok` line, because a block the
    dead monitor left half-written would otherwise sit mid-journal, where the reader parses
    it.
  - The writer is one function from a message to the folder, which tests call in-process;
    one test covers the link.
  - Each window has its own monitor, so two windows open at once keep two folders.

  **A save is kept decrypted.** An encrypted PES save does not compress: 5 to 11 MB each.
  Decrypted, its sections compress 25 to 46 times: PES 2015 5.8 MB to 156 KB, PES 2016 6.0 MB
  to 235 KB, PES 2017 5.3 MB to 183 KB, PES 2021 11.0 MB to 239 KB (measured 2026-11-17, one
  save each). With the file's 320-byte salt, the same four saves encrypt back to the file
  byte for byte. So the Save editor gives the recorder each save's decrypted sections and
  salt beside its bytes, the session keeps those, and a session takes about half a MB.

  - The folder keeps each save packed, as its decrypted sections and salt, compressed by the
    session's writer, off the window's thread. The save's own size and SHA-256 go in its
    journal row. Reading the session back rebuilds each save and checks it against them, so
    a fault in the decrypter shows as a failed rebuild, never as a wrong file read.
  - `studio_core` stays blind to saves: the decrypting and the rebuild are the Save
    editor's.
  - A bundle of the current session keeps each save as it was, which loads in the game
    without a rebuild.

  **The last five are kept.** When a session makes its folder, its monitor deletes all but
  the five newest folders besides its own. The help page's Report a problem topic says that
  the data folder keeps them, with the saves they opened and wrote; no setting turns it off.
- **The dialog** lists each tool that recorded anything: its name, its step count, the first
  file it opened with its size (", and 2 more" when it opened others), and the last file it
  wrote with the time of the write. A tool that recorded nothing is left out.

  - Save… opens the system's save dialog on `utw-report-<yyyy>-<mm>-<dd>-<hhmm>.zip`, in
    local time, so reports sort by when they were made. Once the
    bundle is written, the dialog says where and offers only Close. A failed write shows its
    error in the dialog, which keeps Save….
  - The words typed stay while the window is open, so a reopened dialog still holds them.
  - Local time comes from `jiff`. std has no time zones, and the `time` crate, already built
    for the crash dumps, reads the local offset only while the process runs a single
    thread, which a window never does: on Linux every time would be UTC.
  - "The game installs found" is `installs.txt`: one line per PES version, with its folder
    from the settings and whether its exe was found there.
  - Each tool gives its current state through `StudioTool::repro_state`, as named files.
    The Save editor's is the open save encoded as it would be saved now, under a fresh salt,
    named as its file; a tool with nothing open gives none.
  - The tick box for whole exports comes with the first tool that opens exports, the
    Compiler.
  - Under the list, an unticked box, "Include earlier sessions", lists each kept session
    but the window's own, one line each: when it started, the first file it opened, when it
    last wrote one, and how it ended: closed, crashed, stopped without closing (`ended`), or
    "ending unknown" when the journal has no `[end]`. That last one is not called stopped,
    because it may be another window's session, still open. The lines are in the regular
    colour, since the member reads them to choose whether to tick, and the closing line about
    `~` in the weak one, a side note. Ticked, each goes into the bundle as
    `sessions/<folder name>.zip`, a bundle of its own, which `replay` reads as it is. With
    no earlier session kept, the box is not shown.
- **Replay is the payoff.** `utw <tool-id> replay <bundle>` applies the journal to the kept
  inputs and compares the result with the bundle's written files, byte for byte.

  - A match puts the problem in what we write or in the game.
  - A mismatch puts it in a step the model took unrecorded or a model change the journal
    reads differently.

  A log alone cannot tell the two apart (the 0.0.2 Save editor tester's "placeholders and
  default stats", 2026-11-07: an in-game run reproduced the placeholders and not the stats,
  and only their own files and steps can say why).
- **Replay reads a typed change beside each line, never the line.** A step is a line for the
  reader (`player 70101: Height 180 → 190`) and, when it changes the model, an `op`: a table
  written beside it in `journal.toml`. The lines stay as they are, and are not read back:

  - reading them back would make their wording a wire format that a rewording breaks
    silently;
  - a name may hold ` → ` itself;
  - a roster or tactics field's name carries its slot in its own syntax;
  - an ingame-face run's unused bits are shown only as a fingerprint, which nothing can
    apply.

  **What carries an op.** In the Save editor the op of a field line is the comparator row it
  was printed from (`pes_savefile`'s `PlayerDiff` or `TeamDiff`, which derive serde for it,
  with the entry's id). The face run's row carries the two runs' unused bits beside their
  fingerprints, so it applies like the others. The session's open names the kept input it
  read by its index, and a save written names the kept output by its index. A step with no op
  (a pick, a refusal, an import's heading line, the comparator's second open) is a note
  replay skips.

  **Applying the rows.** Replay applies each row through `pes_savefile` after checking that
  the entry holds the row's old value. The first step whose old value differs is where the
  model changed unrecorded, and replay stops there, naming the step and both values.

  **Comparing the writes.** Each save write is compared at its step: the replayed save
  encrypted under the kept output's own salt (every write salts afresh, so under any other
  salt no byte could match), byte for byte. A write a later one to the same path replaced was
  not kept and is listed as not compared.

  A mismatch lists the fields that differ between the replayed save and the written one,
  entry by entry (the comparator again), or, when every entry matches, the first differing
  byte. The bundle's current state, once the dialog writes one, is compared last the same
  way.

  **The exit code.** The command exits:

  - 0 when every compared write matches;
  - 1 when one differs or a step's old value does;
  - 2 for a file it cannot read as a bundle (not a zip, no journal, a kept file whose bytes
    do not match the journal's SHA-256).

  A bundle from another Studio version replays with both versions named, and a step whose op
  this build cannot read fails, naming the step.
- **Unpacking a bundle's saves.** An earlier session's saves are packed, which neither the
  game nor the Save editor opens, so `utw save-editor unpack-session <bundle> <folder>` writes
  a bundle's kept files back as files. It reads the bundle as replay does, each packed save
  rebuilt by the Save editor and checked against its journal row's size and SHA-256. It then
  writes each input to `<folder>/inputs/` and each output to `<folder>/outputs/`, named
  `<index>-<file name>` as in the session folder, without `.packed`.

  - A bundle that does not read (not a zip, a save that does not rebuild to its SHA-256)
    writes nothing and exits 2, as replay does.
  - So does a folder that already holds a file: the command never writes into one.
  - The report's readme names the command where it says a save in `sessions/` is packed.
- **One facility in `studio_core`**: the journal's type, the bundle writer, the button and the
  dialog are the platform's. Each tool contributes its steps and its kept inputs through the
  tool interface, so the bundle and its rules are the same in every tool.
