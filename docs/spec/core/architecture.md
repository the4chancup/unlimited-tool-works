# Unlimited Tool Works: Core spec: Architecture

Part of the [Core spec](README.md).

## Architecture

### Crate structure

The suite follows a **platform + plugins** model with strict modularity rules:

1. **`studio_core` is minimal**: only what is needed to run the program with zero tools installed,
   the app shell (sidebar; the settings menu and common widgets are Phase 8's), the tool plugin
   trait, the settings framework, and the common settings (PES version, paths, threads, memory cap).
2. **Every tool is a separate crate**, no matter how small.
3. **Every shared set of functionality is a separate library crate.** Example: savefile
   loading/saving is a lib crate used by both the save editor tool and the Compiler tool. A
   future "CPK explorer" tool and a "CPK packer" tool would both import the shared `cpk` lib crate.
4. **Each tool crate owns its own GUI view, its own settings section, and its own CLI commands**
   (see "Tool plugin interface" below).

(Rust has no enforced directory convention for workspace members; grouping crates under
`crates/tools/` and `crates/libs/` is a common, readable pattern and what we use here.)

```
4cc-studio/
├── Cargo.toml                        (workspace)
├── crates/
│   ├── dev/
│   │   ├── extra_mutants/            # The mutants cargo-mutants lacks (the mutation runs'
│   │   │                             #   lister); a dev tool, linked into no release binary
│   │   └── test_scratch/             # Tests' scratch folders, each removed when the thread
│   │                                 #   that made it ends without a panic, kept when that
│   │                                 #   thread panics; a dev-dependency only
│   ├── studio/                       # The binary: registers tools, launches GUI or dispatches CLI
│   ├── studio_core/                  # Platform: app shell, tool trait, settings framework,
│   │                                 #   common widgets (grid, log panel), PipelineEvent types
│   ├── tools/
│   │   ├── team_compiler/            # Compiler (pipeline, loaded processing model, packing, GUI)
│   │   ├── save_editor/              # Save editor: settings, the CLI and the session its commands drive
│   │   └── export_upgrader/          # Export upgrader: old-format exports and model folders to the Studio format
│   └── libs/
│       ├── pes_savefile/             # EDIT file codec: crypto, schema tables, player/team/
│       │                             #   tactics model, interchange formats (Team TOML, Texport,
│       │                             #   .4ccs/.4cct readers), save-to-save ops, settings.toml and
│       │                             #   ingame_face.toml, save discovery
│       ├── cpk/                      # CPK read/write (includes CRILAYLA, used only here)
│       ├── fpk/                      # FPK/FPKD read/write
│       ├── fmdl/                     # FMDL (Fox model) read/write + FMDL mesh splitting,
│       │                             #   split vertex encoding, anti-blur decode/encode,
│       │                             #   multi-FMDL mesh merging, path-table editing
│       ├── pes_model/                # .model (PreFox model) + sibling .mtl XML read/write
│       │                             #   + .model mesh splitting, split vertex encoding,
│       │                             #   merging, texture-stem rewriting
│       ├── ftex/                     # FTEX read/write
│       ├── dds_convert/              # In-process DDS conversion (block_compression + image crate,
│       │                             #   DXT5nm normal-map layout, in-memory conversion cache used
│       │                             #   only by runs of two exports or fewer)
│       ├── color_tools/              # Dominant kit-color extraction (the color-picker widget and
│       │                             #   kit icon routines join in Phase 8)
│       ├── fox2/                     # Fox Engine entity files (+ CityHash64)
│       ├── uniparam/                 # UniformParameter container
│       ├── wezlib/                   # WESYS zlib wrapper (WE = Winning Eleven, PES's Japanese name)
│       ├── apk/                      # Menu packs (Konami's apk): textures and their named regions, read
│       ├── vtree/                    # VirtualTree + canonical ScopePath shared by events/exports
│       ├── pes_version/              # PesVersion (15–21) + Engine (pre-Fox/Fox): the one closed set every
│       │                             #   version-aware crate shares (settings, savefile schemas, skeletons)
│       ├── teams_list/               # teams_list.txt + TeamName/TeamId: parse/write/reconcile
│       │                             #   with the embedded upstream list
│       ├── archives/                 # .zip/.7z loading
│       ├── aesthetics_export/        # The aesthetics export format: object model, folder conventions,
│       │                             #   validation (shared by compiler, upgrader, kit config
│       │                             #   editor, refs arranger, team creator)
│       ├── pipeline/                 # Shared pipeline scaffolding: memory budget, thread count,
│       │                             #   CpkStem, the watch over a folder of exports and the
│       │                             #   copy of one into it
│       ├── elevation/                 # Admin elevation: detect + elevated relaunch (UAC),
│       │                             #   access-denied recognition
│       ├── model_convert/            # IR + importers/exporters + skeleton data, material
│       │                             #   conversion, hand auto-split (calls fmdl/pes_model crates
│       │                             #   for native mesh ops)
│       ├── python_bindings/          # PyO3 bindings exposing fmdl + pes_model crates to Blender's
│       │                             #   Python; the wheel is built separately via maturin, `studio`
│       │                             #   never links it
│       ├── kit_config/               # Kit config codec: binary ↔ TOML, validation (applies fpc values)
│       ├── aatf/                     # AATF rules: the ruleset schema as data, the Rhai engine
│       │                             #   and interpreter, the TeamView/PlayerView host, apply_tier
│       └── fpc/                      # Full Player Customization as data: kit values, player presets,
│                                     #   interference rules — leaf crate shared by kit_config,
│                                     #   pes_savefile, and the tools that surface FPC
```

**Naming convention.** Directory names equal package names, exactly. Package names use underscores
(Bevy style: `pes_savefile`, not `pes-savefile`), so the directory name, the `Cargo.toml` entry, and
every `use` statement in Rust code share one identical spelling: no hyphen↔underscore mapping to
remember or grep around. Names are chosen by these rules (the workspace is not published to
crates.io, so no blanket prefix is needed):

- **Specific format names stay plain**: `cpk`, `fpk`, `fmdl`, `ftex`, `fox2`, `uniparam`, `wezlib`.
  These are the formats' actual names, unambiguous as-is (`wezlib`: the WESYS header's "WE" is
  Winning Eleven, PES's Japanese name, so the crate is WE + zlib and cannot be mistaken for a
  general zlib crate).
- **Generic names get a disambiguating prefix**: `pes_savefile` (not `savefile`), `pes_model` (not
  `model`: even FMDL files are "models"; the name also matches the existing `pes-model` Blender
  addon, which the community already knows the format by).
- **Community terms win over internal shorthand**: `aesthetics_export` (not `team_export`). Each
  team submits three exports: tactics (PES's own team export, the Texport the save editor reads and
  writes), aesthetics, and music; so "team export" is ambiguous, and it collides inside this very
  codebase with `pes_savefile`'s Texport support. "Aesthetics export" is what the community calls
  the thing; the internal "team export" only ever existed to distinguish it from referee exports
  for a referee compiler that was never built (referee exports are aesthetics exports with the
  `/refs/` team name). The same logic named `music_export`.
- **Role-descriptive names for non-format crates**: `model_convert`, `dds_convert` (it's a
  conversion pipeline, not a DDS codec: avoids confusion with format-codec crates like crates.io's
  `ddsfile`), `python_bindings`, `archives`, `pipeline`, `vtree`, `music_export` (the format is
  ".4ccm", which can't start a crate name; "music export" is the community's term), `audio_engine`,
  `match_feed`, `color_tools`.
- **The `studio` prefix is reserved for the platform itself**: `studio` (the crate that builds
  the executable) and `studio_core`, where it is meaningful rather than a lazy namespace.
- **The executable is `utw`**, set by the `studio` crate's `[[bin]] name`, and the release
  recipe names it `UTW.exe` in the Windows bundle (`plans/core/development_plan.md` "The
  project's name: Unlimited Tool Works"). It ships standalone and lands in download folders,
  where a bare `studio.exe` would say nothing about what it is. The crates keep
  `studio`/`studio_core`: no user sees crate names, and renaming them needs no migration.
- **CLI subcommands and tool ids keep hyphens** (`UTW save-editor ...`, id `"save-editor"`):
  that's CLI convention, independent of package names.

**`studio_core`** (the platform, containing only what runs with zero tools):
- The `StudioTool` plugin trait (see below)
- The settings framework: common settings + per-tool settings sections, TOML persistence
- The `PipelineEvent` types its common widgets consume, using `vtree::ScopePath` for canonical
  tool-neutral event paths

Its module tree is closed; "minimal" is enforced by there being no natural place to put anything
else:

```
crates/studio_core/src/
├── lib.rs            # re-exports only
├── tool.rs           # StudioTool trait, ToolContext (settings access, event sink, tool switch,
│                     #   notify), CliError, AppPaths, ShellRequest
├── events.rs         # PipelineEvent, PipelineEventEnvelope, FolderStatus, Message + Severity/Disposition, EventLines (an event's one-line text)
├── status.rs         # ShellCondition, ToolActivity, Notice — the status bar's typed items
├── files.rs          # a write that never leaves a half-written file, and a written-to folder
│                     #   opened in the system's file manager
├── pes_process.rs    # the running-PES probe (below): which PES games run now, and from where
├── redact.rs         # the home folder written `~` in the log's lines and a repro bundle's text
├── repro.rs          # the repro journal: the steps that changed a tool's model and the files it
│                     #   read and wrote, for "Report a problem" to bundle
├── repro/
│   └── read.rs       #   reading a bundle back for `replay`: each kept file checked against its
│                     #   row's size and SHA-256
├── icons.rs          # the icon font's glyphs the shell and the tools draw
├── theme.rs          # the shared look: the fonts, the style, the `theme` setting applied
├── help/
│   └── mod.rs        #   HelpSection/HelpTopic, HelpTarget (tool, topic, anchor)
├── settings/
│   ├── mod.rs        #   settings framework: load/merge defaults/save, per-tool sections keyed by id
│   ├── common.rs     #   CommonSettings (PES version, paths, threads, memory cap, theme, update
│   │                 #   state, last tool)
│   └── location.rs   #   data-location resolution (portable data/ vs config dir)
├── shell/
│   ├── mod.rs        #   StudioApp: eframe::App, panel layout, logic/ui split, tool registry
│   ├── launch.rs     #   argument parsing for the four launch modes
│   ├── first_run.rs  #   the first-run dialog: where settings and data live
│   ├── taskbar.rs    #   on Windows, what a Shift+click or middle click on the taskbar starts
│   ├── update_dialog.rs  # the update offer, Update now's progress and the restart
│   └── report.rs     #   the Report a problem dialog: the bundle's summary, words and Save
├── updater/
│   ├── mod.rs        #   the update check: the newest release, whether it is offered, the notices
│   ├── install.rs    #   Update now: download, checksum, unpack
│   └── swap.rs       #   the unpacked release put in place of the running one, with its undo
└── widgets/
    └── mod.rs        #   the widgets several tools' views share: bottom dock, log panel,
                      #   settings rows, checkbox and radio button, text box, toolbar, modal
```

Anything not on this list belongs in a lib crate or a tool crate. The two tempting misplacements:

- format knowledge (team IDs, teams-list parsing → `teams_list`; export conventions →
  `aesthetics_export`);
- widgets used by one tool (→ that tool's `view/`).

**The running-PES probe.** `pes_process::running_pes() -> Vec<RunningPes>` lists the PES games
running now, each a `RunningPes { version: PesVersion, exe: Option<PathBuf> }`, matched by
executable name: `PES2015.exe` to `PES2021.exe`, in any letter case (the names the games ship
with; a renamed exe is not seen, and neither is the short `pes21.exe`). How it finds them
depends on the OS:

- On Windows it walks a Toolhelp process snapshot and asks each match for its image path (the
  `unsafe` the code style allows here). The path is `None` when the process refuses (another
  user's or a protected process; the limited query right is granted on an elevated game too).
- On Linux it reads each `/proc/<pid>/cmdline`, whose first argument under Wine or Proton is the
  exe's Windows path, and matches its last segment after a `\` or `/`.
- Elsewhere it returns none.

A process whose list entry cannot be read is skipped (on Linux, one whose `cmdline` cannot be
read). A Windows match whose path cannot be read is kept with `exe: None`.

Its callers today are the steps that must not write a game's own save while that game runs:
the compiler's savefile step and the Save editor's writing commands (a game never writes
another version's save, or any other file). The GUI's version-selector poll calls it on a
timer (Phase 8, `plans/core/gui.md` "Sidebar").

We match process names, not a lock file or a window title, because the game takes no lock on its
save and its window title changes with its language. The module is split by `cfg` per OS, so a
mutation run reports the other OS's arms as missed (`WORKLOG.md` "Current-state gotchas").

**Tool crates** (`crates/tools/`). Each implements the `StudioTool` trait and owns:
- Its processing logic (or orchestration over lib crates)
- Its GUI view (rendered into the panel right of the tool selector)
- Its settings struct + settings UI section
- Its CLI subcommands

Every tool crate has the **same top-level skeleton**, so any session opening any tool finds the
same six things in the same places:

```
crates/tools/<tool>/
├── help/           # the tool's help chapter: numbered Markdown topics (01_overview.md, …), embedded by lib.rs
└── src/
    ├── lib.rs      # `Tool`: the StudioTool impl — wiring only, no logic
    ├── settings.rs # the tool's settings struct, defaults, settings_view
    ├── cli.rs      # clap Command; cli_run (and gui_run where the tool supports autorun)
    ├── messages.rs # the tool's message catalog (IDs, severity, disposition, templates)
    └── view/       # egui — render-only; reads tool state, emits user intents
        └── mod.rs
```

The small tools (Kit config editor, Refs arranger, Balls compiler, Export upgrader, Player
aesthetics editor, Music player, Music export editor) add their logic as flat modules next to these
(`compile.rs`, `arrange.rs`, …) and need no further prescription. The two flagship tools and the
Match tracker elaborate below the skeleton; their trees are in their own documents ("Crate layout"
in the [Compiler](../team_compiler/README.md) and [Save editor](../save_editor/README.md) specs and
the [Match tracker](../../plans/match_tracker/README.md) plan).

Lib crates with a mandated layout are `pes_savefile`, `model_convert`, and `aesthetics_export` (in
their specs) plus the `format/`–`ops/` split of `fmdl` and `pes_model` (in
[libs](../libs/README.md)); the remaining libs are single-concern and get no prescription.

**Lib crates** (`crates/libs/`): shared functionality with no tool identity.

- Format and processing libs stay GUI-neutral; explicitly shared widget libs (`color_tools`,
  future `model_viewport`) may use egui/wgpu.
- Formats exclusive to one consumer still get their own crate when they are conceptually
  standalone formats (e.g. `uniparam`); single-consumer helpers stay with their owner (e.g.
  CRILAYLA lives inside `cpk`), unless test builds must compile them optimized while their
  owner stays unoptimized (guardrail 3's exception, `epaint_raster`).

**No per-tool companion libs**, beyond guardrail 3's exception. Even the largest tool, the Compiler, at an estimated 15–25k
lines, stays a single crate, organized by internal modules mirroring its pipeline stages
(`reader/`, `check/`, `plan/`, `processing/`, `bins/`, `output/`, `view/`; the full tree and
placement rules are the "Crate layout" section of the [Compiler
spec](../team_compiler/README.md)). A `team_compiler_lib` next to it would have exactly one
consumer, which rule 3 below calls out, and it would buy nothing for navigation that the module
tree doesn't already give.

What *is* extracted is the part with real multiple consumers: `aesthetics_export` (the export
format's object model, folder conventions, and validation). It is shared by the Compiler, the
Export upgrader that writes the format, the Kit config editor that edits kit folders inside
exports, the Refs arranger that edits referee slot allocations inside refs exports, and the Team
creator, so all of them agree on what a valid export is.

Should the Compiler ever need splitting for compile times or a headless build, the
principled seam is logic vs. egui view (see the trade-off note under "Workspace guardrails"), not
a catch-all lib.

This rule has already survived its first pressure test. The [Refs
arranger](../../plans/refs_arranger.md) was initially conceived as a "refs compiler" owning its own
compile step, which would have forced the engine extraction for one thin extra consumer. Instead it
only prepares the refs export's `players.txt` and hands compilation off to the Compiler (see
"Why an arranger, not a compiler" in its plan).

`fmdl` and `pes_model` have a second consumer outside this workspace: the Blender addons (see
"Blender integration" in the [Model conversion spec](../model_conversion/gltf.md)). Their mesh splitting,
split vertex encoding, and anti-blur logic lives inside the format crate, not in `model_convert`, so
that a same-format FMDL or .model round-trip in Blender is lossless and never routes through the IR.
`model_convert` calls these format-native algorithms during cross-format conversion; the format
crates do not depend on `model_convert`.

`python_bindings` is a PyO3 shim crate that exposes `fmdl` and `pes_model` to Blender's bundled
Python as a native extension (`.pyd`/`.so`). It is not imported by `studio` or any tool crate.

Its wheel is built separately via `maturin`. The crate is a workspace member, so `cargo clippy
--workspace` and a bare `cargo build` at the root compile it too, but `cargo build -p studio` does
not, and `cargo test` never links it.

It exists in the workspace to enforce the PyO3-buildability guardrail below: if a change to `fmdl`
or `pes_model` introduces a dependency that breaks the `cdylib` build, CI catches it at the PR
rather than at a Blender user's runtime. It is a leaf crate: nothing depends on it, and it can be
deleted in one commit when legacy FMDL/.model Blender support is retired.

**`studio`**: the single binary. With no arguments it launches the egui GUI; with arguments it
dispatches to the named tool's CLI. The browser WASM build is Studio Web (`gui.md` "Browser
deployment: Studio Web"), whose phase is after the first release; `studio_core` and the lib crates
stay `wasm32`-checkable under guardrail 6 meanwhile.

#### Launch modes

The binary has four launch modes, distinguished by its arguments:

| Invocation | Behavior |
|---|---|
| `UTW` | GUI, the tool the `last_tool` setting names active (the first tool when it names none, or one the build lacks) |
| `UTW <tool-id> <command> [args]` | Headless CLI: the tool's `cli_run`, console output, exit code |
| `UTW help [<chapter> [<topic>]]`, `UTW help --export <folder>` | The help's Markdown: the chapter list, a chapter or a topic printed, or every chapter written under the folder |
| `UTW --gui <tool-id> <command> [args]` | GUI autorun: the window opens on the tool, which runs the command as if its button were pressed |

`--gui` is a global flag parsed by `UTW` before tool dispatch, so no tool's `clap::Command`
knows about it.

The autorun's arguments go through the tool's own command-line parser (one grammar for both
modes), and the shell hands the parsed command to the tool's `gui_run` (the trait below) before
the window opens. A command the tool's `gui_run` does not take is refused with its message and
exit code 2. A refusal comes before the log, the crash monitor and the session's recording
start, so a refused launch leaves none of them behind. A launch that goes on opens the window on the tool and records it as
the last tool, as a click on its sidebar entry does.

A tool decides when the command runs. The Compiler keeps it until the first check of the exports
has ended, then runs it as a Compile click would, with the command's mode picked in the button's
dropdown. When that click would be disabled (the button's tip says why: a DpFileList missing a
CPK the cup's official list holds, or no sideloading for the selected version), nothing runs and the window
stays open. A Compile clicked before the check has ended takes the command's place, which then
does not run. The Compiler's `compile` is the one command it takes
(`team_compiler/settings.md` "CLI").

### Tool plugin interface

Tools are compile-time plugins: each tool crate implements a trait defined in `studio_core`, and the
`studio` binary registers them in a static list. This gives the modularity of plugins without
dynamic loading complexity.

```rust
// studio_core
pub trait StudioTool {
    /// Stable identifier, used for CLI dispatch and settings keys ("compiler")
    fn id(&self) -> &'static str;
    /// Sidebar label ("The Compiler")
    fn label(&self) -> &'static str;

    /// The tool's main view, rendered in the panel right of the tool selector
    fn view(&mut self, ui: &mut egui::Ui, ctx: &ToolContext);

    /// Per-frame background work, called for EVERY registered tool each frame —
    /// active view or not. Default no-op. This is where tools drain event
    /// channels and check timer deadlines (e.g. the music player's autopilot
    /// consuming the match feed while the tracker's view is on screen).
    /// The blanket pass stays cheap at any tool count: a no-op dyn call is
    /// nanoseconds, and frames only happen on input or requested repaints.
    fn tick(&mut self, ctx: &ToolContext) {}

    /// Whether `settings_view` draws a form: the settings menu draws the tool's section only
    /// when this is true. A non-empty `default_settings()` is not the test, because the table
    /// also holds state the tool writes for itself (a last folder, recent files), and a
    /// header over nothing is a dead end. Default: false.
    fn has_settings_view(&self) -> bool { false }

    /// The tool's settings section, injected into the settings menu, which draws it only
    /// for a tool whose `has_settings_view()` is true; the tool writes its table through
    /// `ctx.set_tool_settings`. The settings menu shows the current tool's section
    /// expanded, others collapsed. Default: nothing drawn.
    fn settings_view(&mut self, ui: &mut egui::Ui, ctx: &ToolContext) {}
    /// Defaults merged into the settings file on first run / new versions
    fn default_settings(&self) -> toml::Table;

    /// The tool's chapter of the help window: its Markdown topics, embedded from
    /// the crate's `help/` folder with `include_str!`. The window appends the
    /// tool's message catalog as a generated topic, so `help()` carries prose
    /// only. See `gui.md` "Help window".
    fn help(&self) -> HelpSection;

    /// The tool's CLI subcommand definition and executor. `Ok` carries the process exit code
    /// of a command that reached a verdict (its findings went out as events); `Err` is a
    /// command refused or failed before one, printed by the binary as `error: …`.
    fn cli_command(&self) -> clap::Command;
    fn cli_run(&self, matches: &clap::ArgMatches, ctx: &ToolContext) -> Result<u8, CliError>;

    /// GUI autorun for `UTW --gui <tool-id> <command>` (see "Launch modes"): performs the parsed
    /// command inside the GUI as if the user had pressed the corresponding button. Called once,
    /// before the window opens and so before the tool's first `view`: the tool keeps the command
    /// and runs it once its own readiness condition holds. An `Err` refuses the launch: its text
    /// is printed as `error: <text>`, and the process exits with code 2, no window opened.
    /// Default: no command is GUI-runnable, so every launch is refused.
    fn gui_run(&mut self, matches: &clap::ArgMatches, ctx: &ToolContext) -> anyhow::Result<()> {
        anyhow::bail!("{} has no GUI-runnable commands", self.id())
    }

    /// If the tool is in a state that blocks changing the global PES version
    /// (e.g. the match tracker holding live memory addresses), returns a short
    /// human-readable reason shown as the selector's disabled-state tooltip.
    /// Default: always changeable. The shell calls this before applying a
    /// version change; a non-`None` result blocks the change.
    fn version_change_blocker(&self) -> Option<&str> { None }

    /// Opens a file another tool handed over with `ctx.open_in_tool`, this tool being
    /// the active view by then. Default no-op.
    fn open_file(&mut self, path: &Path, ctx: &ToolContext) {}

    /// What this tool is doing in the background. Shown in the status bar's
    /// activity slot only while a *different* tool's view is on screen (the active
    /// tool's own run strip already shows it), and in the window title for every
    /// tool, active or not. Default: nothing. See `gui.md` "Status bar", `plans/core/gui.md` "Window title".
    fn activity(&self) -> Option<ToolActivity> { None }
}
```

`ToolContext` is the tool's one handle on the platform, cheap to clone. It exposes:

- **Settings**, behind one lock shared with the shell (`Arc<Mutex<Settings>>`, one lock per
  concept). `ctx.common()` copies the common settings, `ctx.tool_settings(id)` copies the tool's
  own table, and `ctx.set_tool_settings(id, table)` replaces it and queues a
  `ShellRequest::SettingsChanged` so the shell saves best-effort at the end of the frame. Tools
  never see the file or its path.
- **Events**, through `ctx.emit(envelope)`, the one place a gone receiver is handled (logged at
  debug, dropped).
- A **tool-switch request**: `ctx.switch_to_tool("compiler")` asks the shell to make the
  named tool the active view at the end of the frame. It is id-string based, so tools can link to
  each other (the Refs arranger's handoff to the Compiler) without depending on each other's
  crates. `ctx.open_in_tool("save-editor", path)` does the same and hands the tool a file, through
  its `StudioTool::open_file`: the Compiler's patch to the Save editor.
- `ctx.notify(Notice)`, the one way a tool puts something in the status bar (see `gui.md` "Status
  bar"). `Notice` is a typed item, not a string, so the bar cannot become a free-text dumping
  ground.
- `ctx.paths()`, the two base folders a tool resolves its relative path settings against: the
  executable's folder (`exports/`, `output/`) and the data directory (`teams_list.txt`), the
  latter `None` when no settings file exists yet (a CLI run before the first GUI start;
  `distribution.md` "Data location"). Tools still never see the settings file itself.

```rust
// studio_core
/// A CLI command refused or failed before it reached a verdict.
#[derive(Debug, thiserror::Error)]
#[error("{error:#}")]
pub struct CliError {
    /// The process exit code: the tool's own mapping (the Compiler's 2 or 3).
    pub exit_code: u8,
    /// What went wrong, printed as `error: …`.
    pub error: anyhow::Error,
}

/// The base folders relative path settings resolve against (`team_compiler/settings.md`
/// "Path resolution").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppPaths {
    /// The folder holding the executable.
    pub exe_dir: PathBuf,
    /// The selected data directory; `None` when no settings file exists yet.
    pub data_dir: Option<PathBuf>,
}
```

The exit code is a `u8` returned by the tool, not an `anyhow` error the binary maps, because
the meaning of each code is the tool's contract (the Compiler's 0/1/2/3,
`spec/team_compiler/settings.md` "CLI"). The binary prints an `Err` as `error: …` before exiting
with its code, and adds only the codes no tool can see, in the same meanings:

- clap's own 2 for an argument error (and `run_cli`'s 2 for a subcommand no registered tool owns);
- 2 when the settings file cannot be loaded (a configuration error: nothing ran);
- 3 when the executable's folder cannot be found or the console printer stops (an environment
  failure; a lost printer may have lost findings, so the tool's own verdict cannot stand).

Today the `studio` binary's `tools()` registers the Compiler, the Save editor, the Ruleset
editor and the Export upgrader, in that order, and takes no context. The `egui::Context` parameter
arrives with the match feed (Phase 11), its first user. The full registry is the plan's
(`plans/core/architecture.md` "Tool plugin interface").

CLI dispatch uses standard clap subcommands (each tool contributes one), which is the conventional
CLI shape:

```
UTW compiler compile ./exports_folder
UTW compiler check ./exports_folder
```

(An argument-flag style like `UTW --compiler compile ...` would work too, but subcommands
are what clap and CLI conventions are built around: better help output, completion support, and
per-subcommand argument validation.)

### Workspace guardrails

The crate arrangement matches established Rust monorepo practice (Bevy's `Plugin` model,
rust-analyzer's crate graph). The following rules keep it healthy:

1. **Tool crates never depend on tool crates.** If two tools need the same logic, it moves down into
   a lib crate. This is the arrangement's main failure mode: a tool importing another tool drags in
   its whole pipeline and GUI, and creates hidden coupling.
2. **All shared dependencies are declared once** in the root `Cargo.toml` via
   `[workspace.dependencies]`; crates inherit with `dep.workspace = true`. This prevents version
   drift (egui especially, which every tool crate uses and which must be in lock-step
   workspace-wide).
3. **Don't split finer than this.** Warning signs of over-splitting: crates with one function, lib
   crates with a single permanent consumer, changes that routinely touch four crates at once. A lib
   crate earns its existence through multiple consumers or the standalone-format exception above,
   or as code that test builds must compile optimized while its one consumer stays unoptimized,
   quick to rebuild for each mutant (`epaint_raster`, the Save editor's picture rasterizer).
4. **`fmdl` and `pes_model` must stay PyO3-buildable.** These two crates have a second consumer
   outside this workspace (the Blender addons, via `python_bindings`). They may not depend on
   `studio_core`, `studio` (the binary), any tool crate, `model_convert`, or any crate from this
   denylist: `egui`, `eframe`, `wgpu`, `tokio`, `smol`, `async-std`, `pyo3`. Pure-logic dependencies
   (`binrw`, `rayon`, `serde`, `nalgebra`, `anyhow`, etc.) are permitted.

   Enforce these exclusions with a dependency-graph CI check; a successful `cdylib` build does not
   enforce architectural boundaries. Separately build and smoke-test `python_bindings` to catch
   actual linking/Python compatibility failures. Runtime exclusions are deliberate dependency
   policy, not a claim that every async runtime necessarily fails in a Python extension.

   This rule and the `python_bindings` crate retire together when legacy FMDL/.model Blender
   support is dropped. `model_convert` is not subject to this rule: it is Studio-side and has no
   direct Blender consumer.
5. **`cargo clippy` is clean from the first commit.** Run clippy with `-D warnings` (warnings
   denied) on every change from the start of Phase 1, not as a pre-release cleanup. Clippy catches
   the Rust-specific footguns that are expensive to retrofit across a workspace this size:
   needless borrows, `clone`-on-Copy, manual `map`/`filter` chains that have idiomatic
   replacements, `to_string()` in hot loops, holds kept across `.await`/locks. Enforcing it early
   means the codebase never accumulates a backlog of suppressions that hide real issues.

   Workspace-wide lints live in the root `Cargo.toml` `[workspace.lints.clippy]` table (inherited
   by every crate via `[lints] workspace = true`), so the policy is declared once and applies
   uniformly. Per-crate `#[allow(...)]` opt-outs are exceptions that get called out in review, not
   the default. This pairs with `rustfmt` for formatting: both run in CI on every PR.

   The toolchain is pinned in a root `rust-toolchain.toml` (an exact stable version plus the
   `wasm32-unknown-unknown` target) and bumped deliberately, not tracked as floating `stable`.
   Every Rust release ships new clippy lints, so with `-D warnings` a floating toolchain turns a
   `rustup update` into a red gate on code nobody touched (EGG-Translator's gate broke this way on
   a single new 1.98 lint).
6. **Every lib crate must stay `wasm32`-checkable.** CI runs
   `cargo check --target wasm32-unknown-unknown` over `crates/libs/` (and `studio_core`) on every
   PR from Phase 1. Studio Web (see `gui.md` "Browser deployment") is a post-release deliverable,
   and the cheapest way to keep it cheap is never letting a lib crate pick up a dependency that
   only builds natively.

   Lib crates with legitimately native-only parts (`archives` on disk paths, `match_feed`'s Win32
   source, `audio_engine`'s cpal output) gate those behind `#[cfg(not(target_arch = "wasm32"))]`
   or a cargo feature so the check still passes. The check is compile-only: no test execution in
   WASM is required. Tool crates are exempt until the web tier is scheduled, since their views may
   legitimately depend on native-only libs before adapters exist.

Accepted trade-off: the `StudioTool` trait references egui types, so every tool crate compiles egui
even in CLI use (dead code is stripped from the binary). If a truly headless build is ever needed
(CI, server-side compilation), the escape hatch is splitting the trait into `StudioTool` (id,
settings, CLI) and `StudioToolUi` (views) behind a `gui` cargo feature, deferred until that need is
real.

A cheap addition the registry enables: one cargo feature per tool in `studio`, allowing stripped
single-tool builds.

### Event system

The pipeline emits structured events instead of printing to stdout. The CLI and GUI layers each
present these differently. Every event is wrapped in an envelope carrying stale-result protection:

```rust
pub struct PipelineEventEnvelope {
    pub run_id: RunId,
    pub export_id: Option<ExportId>,
    pub export_revision: Option<ExportRevision>,
    pub event: PipelineEvent,
}
```

```rust
pub enum PipelineEvent {
    ExportStarted { export_id: ExportId, display_name: String },
    // Every export of the run has been validated: the findings on exports sent before it are
    // those that a check of the same exports makes too.
    ExportsValidated,
    ExportProcessed { export_id: ExportId },
    FolderStatus { export_id: ExportId, path: vtree::ScopePath, status: FolderStatus },
    // Warnings/errors are structured messages (stable code + severity +
    // disposition + scope + context fields), not prebaked strings; each tool
    // defines its message catalog (see "Message catalog" in the Compiler's
    // plan). Display text is rendered from a per-catalog template table.
    Message(Message),
    // A command's result text (a JSON report, a document), printed as it is: see
    // "A command's result text" below.
    Output(String),
    // A run's stage, as a view's run strip names it (the Compiler's `Packing the CPKs`).
    StageChanged { stage: String },
    // The run's totals so far: the files and their bytes written to the output, and the
    // bytes its memory budget holds, the amount the memory cap limits.
    MetricsUpdated { files_written: usize, bytes_written: u64, memory_in_use: usize },
    Progress { processed: usize, total: usize },
    Complete { success: bool, files_written: usize, bytes_written: u64, skipped_exports: usize, skipped_folders: usize, duplicates: usize, folders_with_errors: usize },
    UnmigratedContentFound,   // e.g. files the upgrader could not place
}
// ExportStarted stays tool-neutral. Team names, resolved team IDs, ball identities,
// and other tool-specific identity belong in tool state or Message context.

pub enum FolderStatus {
    // FolderStatus is retained as the widget/event status type for typed BuildTasks.
    // A compile sends three per task, naming the task's folder or file: when a worker
    // starts it, when the worker is done with it, and its outcome once its files are
    // decided. The view places each in a cell as it places a finding.
    // Check phase (folder watcher)
    Unchecked,       // not yet validated
    Checking,        // validation in progress
    PartialOk,       // shallow-checked, no issues found (archive not extracted)
    FullOk,          // deep-checked, no issues
    Warning,         // checked with warnings (does not block compilation)
    PartialError,    // shallow check found errors (list may be incomplete)
    Error,           // deep check found errors (authoritative list); as a run's outcome,
                     // the task failed and nothing of its folder or file was written
    // Compile phase (Compile pressed). Every checked cell is implicitly
    // pending once compilation starts, so there is no pending state;
    // Processing and AwaitingWrite keep the check-phase color, and the view
    // adds a bar sweeping the cell's bottom edge during Processing alone.
    // Processing eligibility depends on effective disposition, not severity
    // alone: DropSlot removes one roster assignment, DropFolder/DropExport scopes
    // skip, and DropFile/DropPart scopes process remaining content, ending as DoneWithErrors
    // when any of it was written.
    Processing,      // being processed by the pipeline
    AwaitingWrite,   // processed, waiting its turn at the writer
    Done,            // processed successfully
    DoneWithWarning, // processed with warnings
    DoneWithErrors,  // written despite Error-level findings (pass_through, or DropFile/DropPart where remaining content was processed)
}
```

**CLI** translates events to the current `-` prefixed console format for familiarity: the
binary drains the event channel on a thread of its own while the command runs and prints one
self-contained line per `Message` to stdout, so lines from exports processed in parallel never
need a header to be read:

```text
- co - Spring.zip: Warning player_unlisted at Players/15 - B: folder left out
- co - Spring: Error players_txt_line_invalid at players.txt line 1 (line=x3 A): slot skipped
- Warning no_exports_found (folder=C:\4cc\exports)
```

The source name comes from the export's `ExportStarted` or `ExportNamed` event. The scope is
the folder or file path, `<file> line <n>` for a roster entry, and nothing for the export itself
or a run-wide finding. The context fields, when the finding has any, follow in parentheses, in
template order. A finding that dropped its file, part, roster line, folder or export, that stopped the
run, or whose content `pass_through` kept, ends with a phrase saying so, since a Warning can drop a whole folder. Other events print nothing,
`Output` aside; an export a run of several exports refused or aborted prints as `error: <reason>`
(`ExportRefused`).

**A command's result text.** `PipelineEvent::Output(String)` carries text a CLI command prints
as its result, a JSON report or a document, or a line that frames its findings: `EventLines`
gives it back as it is, so the console
printer writes it to stdout with no prefix or folding, and a tool's log shows it as one entry,
an empty line (a run's separator) none. A
command whose result is such text reports nothing else on success (its findings go in the text),
so stdout parses (`save-editor diff --json`). We do this, not return the text from `cli_run`,
because the printer thread owns stdout while a command runs: a second writer would interleave with
its lines.

**GUI** receives events via channels and renders them as egui UI updates (the active tool's log
lines today; grid cell colors and the run strip are Phase 8's). The line above is `studio_core`'s
`EventLines` (in `events.rs`). A tool's log line for a finding and the console's share
everything after the head (`message_body`): the finding's code, the file, folder or roster
line it is about when it names one, its context fields when it has any, and the phrase. Only the head
differs. The console
names the export as its `ExportStarted` or `ExportNamed` event did, which for the Compiler
is the export's file name. Any other event the log shows reads as the console's line after
an `Info - ` head, an empty `Output` none; an `ExportRefused` is an `Error` line naming the
export, `Error - <name> - <reason>`. The
Compiler's log heads a line with its row's label, as the grid shows it: the team (a Warning
on `/co/` reads `Warning - /co/ - `), or the export's display name when it has no team. An
export the grid has no row for yet is headed by its file name. A finding about no export has
no source, in the console or in the log.

A tool whose view shows a run's events gives the run its own sink: `ctx.with_events(sender)` is
the same handle (settings, paths, shell requests) with its events sent to `sender`, and the tool
drains the receiver in `tick`. We do this, not route every event through the shell's receiver,
because an envelope names no tool: the shell would have to guess whose log a finding belongs to.

### Diagnostic logging

Events and findings are for the *user*. Developer diagnostics ("opened cache at X", "FPK had 12
entries, 34 ms", "watcher event dropped as stale") go through the `log` facade, and nowhere else:
no `println!`/`eprintln!` outside `studio`'s CLI result output and `main` before the logger is
installed. Where output goes is the binary's decision, not a lib's: a `windows_subsystem =
"windows"` GUI has no stderr, `wasm32` has no stderr, `python_bindings` would print into Blender's
console, and a lib printing to stdout corrupts piped CLI output.

- Lib and tool crates depend on `log` only. `studio` installs the sink: `env_logger` (default
  features off) in CLI mode, level set by `-v`/`-vv` or `RUST_LOG`. `python_bindings` installs
  `pyo3-log`, which forwards the libs' lines into Python's `logging` (Blender's console) with no
  lib changes.
- The split: if a user should see it, it is a finding (`Message`); if a developer should see it, it
  is a log line. Never both for one fact. Libs never `error!`: a lib returns the error and the
  caller decides what it means. Libs use `debug!`/`trace!`, and `warn!` only for a recovered
  anomaly that is not a finding.
- Levels: `info` is one line per stage per run; `debug` is per export or per file; `trace` is per
  item, and never inside per-vertex or per-pixel loops (the arguments are not formatted when the
  level is off, but the call still sits in the hot path a reviewer reads). No `[module]` prefixes
  in messages: the target carries the module path.
- `log`, not `tracing`. The structured, timed data Studio needs (stage, elapsed, per-export
  outcome) already flows through `PipelineEvent`, so what remains is flat diagnostics, which is
  `log`'s job. `tracing`'s subscriber layers are the type-level complexity the code style excludes.
  The choice is no-regret: should spans become worth having, `tracing` can be adopted in the binary
  only, consuming the libs' `log` lines through `tracing-log`, whereas the reverse migration is not
  clean.
  Profiling is a separate question (`puffin` integrates with egui) and is not what logging is for.

---
