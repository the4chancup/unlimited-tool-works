# Unlimited Tool Works: Compiler plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Crate layout

What exists of this is in `spec/team_compiler/README.md` "Crate layout".

These entries extend the spec's tree of `crates/tools/team_compiler/src/`; `check/` takes the place
of the spec's `check.rs`:

```
├── check/            # the `check` command, and the live grid's checks (the lib validates;
│   ├── mod.rs        #   this schedules): which export to check when, shallow or deep
│   └── live.rs       #   the watches and the kept results mapped to rows
└── view/
    ├── grid.rs       #   team grid on studio_core's grid widget; ID cell editing
    └── toolbar.rs    #   split Compile button, writability badge, run strip
```

Placement rules:

- `check/` only schedules the export validations of `libs/aesthetics_export` for the live grid.
  The folder watch is `libs/pipeline`'s (`spec/libs/pipeline.md`), not this crate's. The Export
  upgrader's list and the Balls compiler's watch their folders the same way
  (`plans/export_upgrader.md` "GUI", `plans/balls_compiler.md` "GUI"), and since tool crates never
  depend on tool crates, a watch in this crate would be copied there. The kept results are this
  crate's: what they hold is its rows.

  The design of both is `gui.md` "Live validation", since the grid is what they exist for.
- The view is drafted first (`core/gui.md` "Prototypes before implementation"):
  `docs/prototypes/tools/team_compiler.js` shows the grid with sample rows in every cell state, the
  toolbar with its split button, badge and run strip, and the log panel, and is refined with the
  maintainer before `view/grid.rs` is written.

---

## Desktop GPU BC7

Desktop GPU BC7 for PES 19–21 uses `block_compression`'s library backend once Phase 16 builds it.
Auto is the default, with CPU fallback and an explicit CPU mode for reproducible builds.

The [library crates plan](../libs/README.md) owns backend selection, startup, batching, memory,
and fallback requirements. The reproducibility paragraph in `spec/team_compiler/testing.md`
"Testing: parity against Red (adapted from Blue)" records the accepted texture-byte exception.

Phase 4 builds the texture step CPU-only and Release 0.1.0 ships that way. The GPU backend is
integrated into the texture step in Phase 16, rather than waiting for 3D preview.

## Future Features

Custom GPU kernels and browser GPU acceleration remain deferred until justified by measurements;
the shared library backend does not have to be replaced merely because it shipped first.

### 3D model preview viewport

A future enhancement to the GUI: when the user clicks a player on the progress grid, a 3D viewport
shows a preview of the model.

Scope note: this stays a quick *glance* ("is this the right model"). For actually inspecting a
player folder there is the [Player aesthetics editor](../player_aesthetics_editor.md), which
launches Blender instead of rendering in-app.

When this feature is built, the viewport widget goes into a shared **`libs/model_viewport`**
crate (created then, not before: until this feature lands, no viewport code exists anywhere).
The Player aesthetics editor embeds the same widget as a quick approximate preview beside its
launcher, labeled as a preview with Blender as the accurate view, which gives the crate its
second consumer per the core spec's workspace guardrails.

**Feasibility:** High. egui renders via `wgpu`, which supports custom rendering alongside the
immediate-mode UI. The selected folder's structure descriptor can lazily load and parse its model
under the normal memory budget. The resulting vertex/face data is uploaded as GPU buffers and
drawn in the egui painter's render pass.

**Architecture:**

```
User clicks a player on the grid
        │
        ▼
GUI: submit the folder descriptor + source provider to a cancellable background load
  ─ Acquire a memory permit and materialize the selected FmdlFile/ModelFile off the UI thread
  ─ Read vertices (positions, normals, UVs) from the materialized model
  ─ Read faces (index buffer)
  ─ Read bone data (for optional skeleton overlay)
  ─ Convert texture (DDS/FTEX → raw RGBA via dds_convert)
        │
        ▼
GUI: render with wgpu alongside egui
  ─ Upload vertex/index buffers to GPU
  ─ Create texture from raw RGBA
  ─ Draw mesh in an egui custom painter callback
  ─ Camera: orbit/zoom/pan via egui input
  ─ Optional: skeleton wireframe overlay
```

**Implementation:**

```rust
pub struct ModelPreview {
    pub vertices: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
    pub bones: Vec<BonePreview>,
    pub texture: Option<TexturePreview>,  // raw RGBA
}
// Loaded on a cancellable background worker under a normal memory permit,
// never on the UI thread; the result is tagged with the export revision so
// a stale preview is discarded.

// Conceptual egui_wgpu pseudocode: the exact constructor/API shape depends on
// the egui version pinned when this future feature is implemented.
let (rect, response) = ui.allocate_exact_size(
    egui::vec2(400.0, 300.0),
    egui::Sense::drag(),
);
let callback_state: Arc<dyn egui_wgpu::CallbackTrait> = Arc::new(ModelPreviewCallback {
    gpu_resources,
    camera,
});
// Wrap callback_state in the pinned version's PaintCallback helper and add it
// to the painter; CallbackTrait owns prepare/finish/render-pass integration.
ui.painter().add(make_paint_callback(rect, callback_state));
```

**Performance:** A 20K-vertex model is ~640KB of vertex data, uploaded to GPU once, rendered at
negligible cost. `wgpu` handles millions of vertices trivially. Texture conversion (one 2K DDS → raw
RGBA via `dds_convert`) takes ~10ms. Only one model is previewed at a time, so memory is not a
concern.

**Limitations:**
- **Bind pose only:** The model is shown in its T-pose. PES applies bone transforms at runtime via
  the skeleton and `face_diff.bin`. Showing a posed model would require implementing the PES
  skinning pipeline. Bind pose is sufficient for "is this the right model, does it look right."
- **Not a perfect PES render:** `wgpu` rendering uses standard shading. PES uses custom shaders
  (fox3ddf_blin, fox3dfw_constant, etc.) with specific alpha/blending behavior. The preview shows
  geometry and base texture accurately, but advanced material effects (anti-blur, UV scrolling,
  transparency) won't match the in-game appearance exactly.
- **One texture at a time:** A face model may have multiple materials (face, hair, oral). The
  preview shows the base texture of the selected material, or cycles through them.
- **WASM compatibility:** `wgpu` works in browsers via WebGPU. The 3D preview is available in both
  the desktop and web builds.

**When to implement:** After the GUI is functional (post-Phase 8). The core architecture doesn't
need to change; it's a `wgpu` rendering pass alongside egui. The object model already has all the
data needed.

The first step, before `libs/model_viewport` is planned in detail, is a short spike (one model,
the orbit camera, one texture) that shows whether a maintained Rust crate keeps the renderer
small. The renderer is the part to keep small because three.js would have given the loader and
camera for free.

---

## Acceptance

What exists of this is in `spec/team_compiler/README.md` "Acceptance", whose rules (format, the
default export, the default version) these scenarios follow; IDs continue the spec's numbering.

**0.0.1 scope.** The preview's discovery skip (`pipeline.md` "1. Reader"):

```
TC-SRC-11  GIVEN an exports root holding "co Full Spring.upgrading", a folder an interrupted
                 upgrade left, beside a finished export of another team; and the same folder
                 spelled "co Full Spring.UPGRADING"
           WHEN the root is compiled or checked
           THEN export_upgrade_unfinished (Warning) names the folder, nothing else is reported
                about it, and only the finished export is processed; several staging folders'
                warnings are reported in name order; GIVEN --export naming such
                a folder THEN it is compiled as any export
```

**Phase 8 scope, the discovery.** The folder the grid's Move to unused fills (`gui.md` "Row
actions"):

```
TC-SRC-12  GIVEN an exports root holding a folder "Unused" with an archive in it, beside an export
           WHEN the root is compiled or checked
           THEN only the export is processed and nothing is reported about the folder; GIVEN no
                export beside it THEN no_exports_found is reported; GIVEN --export naming the
                archive inside it THEN that archive is compiled as any export
```

**Phase 8 scope.** Phase 8 delivers the view: the live-validating grid (`gui.md`), the toolbar
with its split Compile button, the run strip, the log panel's cross-links, cancellation
(`spec/core/gui.md` "Cancellation") and the tool's settings section.

What a scenario observes is:

- what a frame draws, through the headless harness (the frame's AccessKit nodes and the
  painted cells' colors, read back from the tool's row state the view paints from; a click as
  press and release frames);
- the files written;
- the events the run emits.

`manual` marks only what needs a display or a running game. "The exports folder" is one under
the test's own folder, named by the test's settings. The shell's own behavior (sidebar,
settings menu, status bar, help) is `ST`'s (`plans/core/gui.md` "Acceptance").

```
TC-GUI-04  GIVEN an exports folder holding a plain-folder export with players 01, 03 and kits p1,
                 g1, the same export as a .zip, and one as a .7z
           WHEN the view opens
           THEN each export is at once a row with its team label and ID cell in the Checking
                colours; the plain-folder row's cells come once its team's exports are checked,
                at the fixed positions 01 and 03 (02 empty, no cell) and GK and K1, each full-ok,
                warning or error, and the .zip row's cells the same; the .7z's cells are partial-ok (blue),
                with a red outline for an error, from its entry table alone, nothing decompressed, until the folder
                and the .zip are checked, then end as their deep check ends, the .7z's buffer
                released after it; GIVEN the .7z holds a players.txt THEN its row stays in the
                Checking colours until its deep check; WHEN every export is checked again THEN
                the cells the .7z's deep check gave stay, in the Checking colours, until the next
                one ends; GIVEN the .7z's team is not on the teams list THEN its label shows
                team_name_unknown and its other cells are blocked before its deep check; GIVEN a
                disabled .7z beside another THEN its row does not wait for the other's deep
                check; GIVEN Threads at 1 and a .7z whose name comes before a folder export's THEN
                the folder export is still checked first; GIVEN a Midcup export with a full-body
                player, whose team has
                a kit that the installed CPKs hold no config for THEN its row shows the Warning
                kit_config_fpc_unpatched
TC-GUI-05  GIVEN the view open on an exports folder
           WHEN an export folder is copied in and the exports folder has then been quiet for a
                second
           THEN a row for it appears and is checked; WHEN an export is deleted or renamed THEN
                a second later its row goes, or carries the new name; WHEN a file inside a
                checked export is edited (its players.txt given an unparseable line) THEN a
                second later its row is checked again and shows the new finding; WHEN the folder
                changes again while that check runs THEN another check follows it, and the row
                ends with what the last one found; WHEN a row's own button changes the folder THEN
                the check it starts is the only one; GIVEN a run in flight, or one waiting for the
                check to end, WHEN the folder changes THEN the check waits for that run's end;
                GIVEN the check after a change is refused THEN it is not started again by itself; WHEN
                the folder changes again THEN another check follows; WHEN the teams list's file is made, or
                changed in another program, THEN a second later the exports of the teams whose ID changed are
                checked again, the other rows staying; GIVEN a check refused for a list that cannot be read
                THEN correcting the list starts the check again
TC-GUI-06  GIVEN the view open on two checked exports
           WHEN a file of one is edited
           THEN only that one is checked again, the other's row keeping its statuses, and an ID
                being typed into it, with no check of it running; WHEN an export of the same team
                as one of them is copied in or deleted THEN that one is checked again too; WHEN
                an export holding a collar is copied in, changed or deleted THEN the others
                holding one are checked again too; WHEN the first referee export that is not
                disabled comes or the last one goes, a setting the check reads
                changes, or a compile ends THEN every export is checked again; WHEN that check is
                refused, or another is asked for before it has listed the folder, THEN the next
                one checks every export too; WHEN a check has some exports left to check THEN the
                rows it has checked show their results, the others staying in the Checking
                colours, or a .7z in the blue of its shallow check (TC-GUI-04); WHEN a file of an
                export changes at that point THEN the next check reads it and the ones left, the
                other rows staying; WHEN a check finds no export changed THEN every row stays as
                it is
TC-GUI-07  GIVEN an export whose team is not on the teams list
           WHEN the view draws its row
           THEN the ID cell is red and editable; typing an ID in 701-920 and Enter writes it to
                the data directory's teams_list.txt, and the exports of the team that gained the
                ID and of the team that lost it are checked again, with every export holding a
                collar when one of theirs does; while the
                re-check that write starts runs the cell offers no field; an entry out of
                range keeps the cell red with the reason in its tooltip; an ID another team
                holds asks "in use by {team}; reassign?" and writes only on yes; GIVEN the
                Teams list file setting changed while the question is open THEN the question
                goes, the field keeps the typed ID and the list is unchanged; GIVEN the
                setting changed while a run holds the grid THEN an ID entered is written to the
                list the grid's check read, the file the setting now names untouched; GIVEN an ID entered
                during a run, or just before it started, THEN its row alone is drawn as being checked until the
                run's end, and the check then shows its team listed; GIVEN the data
                directory not writable, or a Teams list file that is not a teams list, THEN the cell reverts,
                red, teams_list_read_only in its
                tooltip, for an ID another team holds too, before any question; GIVEN a
                listed team, a referee export and an unlisted team WHEN the pointer rests on
                their ID cells THEN a listed team's cell tooltip reads "From the teams list";
                a referee export's blank cell's tooltip says it has no team ID; an unlisted
                team's cell tooltip reads team_name_unknown and says to type the ID (701-920)
                and press Enter
TC-GUI-08  GIVEN a team export whose name carries neither Full nor Midcup
           WHEN the view draws its row
           THEN the row holds a Full and a Midcup button where its cells would be; clicking one
                renames the folder or archive with the tag after the team name and the row
                revalidates under the new name; resting the pointer on a button shows the new
                name; while the row is being checked, or a compile runs, both are greyed; GIVEN
                that name taken in the exports folder THEN a click renames nothing, the log
                names it and an error notice gives the same text, as for every refused click, the log
                staying collapsed if it was
TC-GUI-40  GIVEN a folder export disabled by NO_USE.txt and an archive holding NO_USE
           WHEN the view draws their rows
           THEN each is grey, its cells at their positions, and stays grey while a check runs and
                in the Sizes colouring, and its detail window's state reads "Off: not compiled";
                the folder's row holds an Enable button, which removes the marker, and the row
                comes back checked; the archive's row holds none
TC-GUI-41  GIVEN two exports of one team, a folder and a .zip; and two folder exports of the
                referees
           WHEN the view draws their rows
           THEN their cells are blocked; each folder's row holds a Disable button, which writes
                NO_USE at its root, and the .zip's a Move to unused button, which moves it into
                the exports folder's unused/, created when missing; after either click the other
                export of the pair is checked and no longer blocked, a compile's own findings on
                the clash gone from it too; GIVEN a third export of the team THEN disabling one
                leaves the other two blocked; GIVEN a referees' .7z that clashes and holds a
                players.txt THEN the file is not read and the row shows no player; GIVEN unused/
                already holding an archive of that name
                THEN nothing is moved and the log names it; GIVEN a click the system refuses (the
                export gone since the check, a file where unused/ goes) THEN the log gives the
                path and the system's reason, and no check starts; while a row is being checked,
                or a compile runs, its button is greyed
TC-GUI-44  GIVEN the view open on two checked exports, Test output picked
           WHEN the label of one is right-clicked and Compile only this export clicked
           THEN the output holds that export's files and none of the other's, whose cells keep
                their check's colours; the menu's Open folder opens the export's folder, or the
                folder holding its archive; no detail window opens on the label while its menu is
                open; Compile only this export is greyed on an untagged, old, disabled or clashing
                export's row, while a run is in flight, and while the Compile button is disabled,
                its tooltip then the button's; GIVEN a game folder that needs administrator
                rights and the Compile mode picked THEN the window the restart opens compiles that
                export alone, and so does this one when the prompt is declined
TC-GUI-47  GIVEN an exports folder with no export
           WHEN the check has listed it
           THEN the grid's place shows "No exports found", the folder's path, the drop's invitation and Open
                exports folder, which opens it; WHEN a folder export and a .7z are dropped on the view THEN each
                is copied into the exports folder, its files the same, the strip naming the one being copied, a
                notice saying it was, and its row appears and is checked; the exports dropped are still where they
                were; GIVEN exports in the grid THEN a drop does the same; WHEN a name the folder already holds is
                dropped THEN nothing is copied and a notice and a line in the log name it, and the same for
                a .txt; WHEN the copy fails THEN both say why and nothing of it is left; WHEN another export is
                then copied and checked THEN those lines stay; WHEN a compile runs or a check is made
                while an export is being copied THEN neither takes it; WHILE files are dragged over the
                window the grid's place is outlined; GIVEN the exports folder is missing THEN the grid holds no
                row; WHEN it is there again, with an export in it THEN the export's row appears
TC-GUI-48  GIVEN a folder export with a player folder 15_Snuffy, a Portraits/player_05.dds, a player
                folder holding settings.toml.txt, and a players.txt.txt beside Players
           WHEN the detail windows of its label, its portraits and that player are shown
           THEN each of the four findings has a button under it that names the file or folder and its
                new name (15 - Snuffy, 05.dds, settings.toml, players.txt), a name longer than the
                window wrapping inside it, and a finding with no such fix has none; a click renames it on
                disk, even if the exports folder setting names another folder since the row was read, and the row
                comes back checked under the new name; GIVEN two such findings in one window THEN each
                has its own button;
                GIVEN the new name already taken THEN a click renames nothing and the log names it;
                GIVEN the file deleted since the check THEN the log says that it is no longer there, and
                gives the system's reason; while the row is being checked, or a compile runs, the buttons
                are greyed; GIVEN the same export as an archive THEN no finding has a button; GIVEN a
                window not pinned, opened with a button under the pointer, THEN a click pins its cell
                and renames nothing
TC-GUI-49  GIVEN PES 2021 running, its own save found, and an export with a player
           WHEN Compile for sideloading reaches the savefile step
           THEN "Update PES 2021's save?" opens over the grid and the run waits, the save untouched, the
                window's title "The Compiler · waiting for you - <app>" until the answer; WHEN
                Update save is clicked THEN the save holds the compiled look and the log names savefile_written;
                WHEN Skip is clicked, Esc is pressed or the click falls outside THEN the save is as it was and the
                log names savefile_skipped_pes_running with no flag; either way the run then ends as any other;
                GIVEN the game changing the save while the question is open THEN Update save keeps that change;
                GIVEN another tool shown when the step is reached THEN a notice asks in its place, its Show
                opens the Compiler with the question, and the notice is gone, as it is when the sidebar is
                used instead; GIVEN the window closed while the question is open THEN the save is as it was;
                GIVEN the close prompt open when the step is reached THEN the question opens once Keep
                compiling has answered it;
                GIVEN the game not running, or a savefile_path that is not the game's own save, THEN nothing
                is asked and the save is written
TC-GUI-50  GIVEN no save configured or found, and an export with a player
           WHEN a compile the game loads has ended
           THEN the log's savefile_missing line ends in the link Apply in Save editor; WHEN it is clicked
                with a save of the patch's version open in the Save editor THEN that tool is shown, its patch
                panel listing the run's changes, nothing applied yet; GIVEN no save open there THEN the
                welcome panel's first line reads "Open the save to apply aesthetics_patch.toml to", and the
                panel opens with the save opened next; GIVEN a save of another version open THEN the panel
                shows its refusal; no other line of the log has the link
TC-GUI-51  GIVEN two exports that compile and one skipped whole
           WHEN a compile started in the window ends
           THEN the status bar's notice reads "Compiled 2 exports", its Open output opening the folder that the
                compile wrote into, whatever the setting names by then
                ("Compiled 1 export" for one); GIVEN every export skipped, or nothing written, THEN it reads
                "No export compiled: check the log"; GIVEN the compile refused, or stopped before its end, THEN
                "The compile failed: check the log", either with no action; GIVEN the exports compiled
                but the CPK not installed (pes_folder_not_found, dpfilelist_missing as an Error,
                deploy_target_unwritable or old_cpk_locked) THEN "Compiled 2 exports, but not into the
                game: check the log", an error, with Open output; GIVEN a Cancel the run stopped
                for, or the DpFileList upgrade, THEN no notice
TC-GUI-46  GIVEN an export in the old layout, a folder or a .zip, and no old_exports folder beside the app
           WHEN Upgrade on its row is clicked
           THEN the export is in old_exports, created for it, its row leaves the grid and the Export
                upgrader is the tool shown; GIVEN old_exports already holding an export of that
                name THEN nothing is moved, the log names it and the Compiler stays the tool shown;
                GIVEN a referee export whose player folders hold face/ or boots/ folders, or
                whose referees are at its root beside a Refs list.txt THEN its row offers Upgrade
                too; while the row is being checked, or a compile runs, the button is greyed
TC-GUI-45  GIVEN three checked exports, one of them disabled
           WHEN Show the compile column is picked in the Compile button's menu
           THEN the two others' rows start with a ticked box and the disabled one's with none, as
                any row whose export a compile would skip whole;
                WHEN one is unticked THEN its row is greyed as the disabled one's is, the strip
                counts it among the skipped, and the next compile leaves it out and takes the
                others, an archive not checked yet among them; so does the compile
                quick_compile.bat starts, while one carried through a restart as administrator
                takes the exports it was asked for; WHEN both are unticked THEN Compile is
                disabled, its tooltip "No export is ticked"; WHEN the column is hidden THEN the
                next compile takes both, and shown again its boxes are all ticked; GIVEN one unticked WHEN a
                second export of its team is copied in THEN neither has a box, and neither is
                greyed; WHEN that one is taken away THEN the first is unticked again
TC-GUI-09  GIVEN a cell with findings and no cell pinned
           WHEN the pointer rests on it
           THEN the detail window opens on it, titled by the team and the cell (by the
                group for a cell alone in its group: `/co/ portraits`), showing the folder
                name, the cell's state (a blocked cell's, with the codes of the findings that
                skip its export) and each finding's code, file and catalog text (its
                backticked words in the monospace font), worst severity first, then by
                code, each finding's line starting with its severity left of its code;
                GIVEN its row being checked THEN the state reads `Checking`, unless the
                cell holds a compile's outcome; findings too many for the screen scroll inside
                a window kept on screen, its buttons in view; WHEN the
                pointer leaves the cell for empty grid THEN the window closes; WHEN it moves
                onto another cell instead, one under the window included, THEN the window
                shows that cell at once
TC-GUI-24  GIVEN the pointer on a cell with findings
           WHEN the cell is clicked
           THEN the window stays open on it, a pin on the cell and in the window's title bar,
                and hovering another cell leaves the window as it is; WHEN its title bar is
                dragged THEN the window moves, and the next window opens where it was left;
                WHEN another cell is
                clicked THEN that one is pinned instead; WHEN the pinned cell, the window's
                pin or the grid's empty space is clicked THEN nothing is pinned and the
                window closes, and resting the pointer on that cell opens nothing until it
                has left the cell; WHEN a row's greyed button or choice is clicked THEN the
                window stays; WHEN Esc is pressed with the window open, pinned or not,
                THEN it closes the same way, unless a dialog or a menu is open, or a text
                box (Help's search) has the keyboard: Esc goes to that, and the window
                stays; GIVEN Help opened from a finding's
                code in the pinned window THEN Help sits above it, and a click on Help
                reaches Help, not the window; GIVEN a double-click on a cell THEN its folder opens in the
                file manager and the pin is as it was before the double-click; GIVEN a folder
                export with no Portraits folder THEN a double-click on its portraits cell
                opens nothing; GIVEN the pinned cell scrolled under the title row THEN the title row
                covers its pin
TC-GUI-25  GIVEN an export with a Warning or an Error in the log, on its label or on its
                players
           WHEN its label's window shows Copy messages and that button is clicked
           THEN the clipboard holds the export's log lines, its Info export_identified
                included, as the log prints them, one per line, and the button reads Copied
                for a moment; GIVEN an export with no Warning and no Error, or the window of
                a player, kit or portraits cell THEN the window has no Copy messages
TC-GUI-10  GIVEN a kit folder whose colors.txt parses and whose icon_<N> marker names pattern N
           WHEN its cell is drawn
           THEN the cell shows pattern N's two-color swatch in the kit's two menu colors under
                its label; GIVEN the check drops the kit from an export that still compiles THEN
                the swatch shows the icon and colors of the kit's entry in the UniColor.bin a
                compile would build on, else of the one the last compile wrote for it, and none
                without either; GIVEN a Full export's kit without colors.txt, compiled
                THEN the swatch shows the icon and the pair the compile took from its texture,
                until the next compile starts or its colors.txt lists two colors; GIVEN a kit
                whose colors.txt lists two colors and whose compile failed THEN the swatch shows
                the entry the UniColor.bin written still holds for it, and none without one
TC-GUI-11  GIVEN the toolbar at rest
           WHEN the Compile button's arrow is clicked
           THEN the list opens above the arrow, its right edge at the arrow's, and offers
                Compile, Compile for sideloading (disabled on PES 15 and 16), Test output,
                Show the compile column, Open output folder and Copy report; picking a mode
                relabels the main part and the next main-part click runs that mode; the mode is normal again at the next
                launch; GIVEN Compile for sideloading picked on PES 2017 WHEN the version
                switches to PES 2016 THEN the pick stays, its main part disabled with its
                tooltip, and a switch back enables it; WHEN Open output folder cannot create
                the folder THEN the log gains a line saying so; WHEN Copy report is clicked
                with the log filtered THEN the clipboard holds every line of the log; WHEN the pointer
                rests on the arrow THEN its tooltip reads Compile options
TC-GUI-12  GIVEN a run in flight
           WHEN frames are drawn
           THEN each cell being processed keeps its check color and label, a light bar
                sweeping its bottom edge above any Warning or Error ring; the bar stops when the
                work on the cell ends, and the cell turns done, done-with-warning or
                done-with-errors once the writer has settled its tasks; the run strip
                shows the stage, the elapsed time, the files written with their total size
                so far and the memory in use; the Compile button reads Cancel; once the run
                ends the strip reads `Compile finished in mm:ss · N files written (S MB)`, S
                the written files' total size; GIVEN Compile clicked before the grid's first
                check ends, or an export copied into the exports folder after the last check, or
                a player folder added to an export or given another slot since,
                THEN its outcomes show once the next check delivers rows; a finding the run
                reports joins its cell's messages after the check's, or the label's for a
                finding about the whole export, and a finding the check and the run both
                report is listed once, and goes once its file is mended and checked; no row is drawn as being
                checked during the run, even one whose check was still going when it started, unless its team
                was just given its ID (TC-GUI-07); a run's finding
                raises a cell's or the label's ring and
                never lowers one; GIVEN an ID cell's "in use by" note THEN the note and the
                run's outcomes are both drawn, whichever came first; GIVEN a compiled export
                that a later check drops (a second export of its team, a NO_USE marker) THEN its
                row is that check's and counts as skipped, and shows the outcomes again once
                that is settled
TC-GUI-26  GIVEN no run in flight, the log showing All, and the grid with errors on two exports
                and warnings on one
           WHEN the strip is drawn
           THEN after the last run's line, if any, it reads the export count, the skipped
                count, `2 with errors` and `1 with warnings`, the two counts in the strip's
                grey while the log is open and in the link blue while it is collapsed; WHEN
                `2 with errors` is clicked THEN the log is open and shows Errors; WHEN
                `1 with warnings` is clicked THEN it shows Warnings
TC-GUI-27  GIVEN more export rows than fit above the open log at the window's size
           WHEN the app starts on the Compiler's view
           THEN the log starts collapsed; GIVEN rows that all fit above it THEN the log starts
                open; GIVEN it started open and a later check adds rows that no longer fit
                THEN it stays open
TC-GUI-28  GIVEN a player folder of 9 MB, one of 40 MB, and a player of 25 MB whose own folder
                is 10 MB and who links a 15 MB shared Boots folder
           WHEN Sizes is picked
           THEN the Status | Sizes toggle stays under the pointer, their cells are green, red
                and between amber and red, a cell not read yet keeps
                the unchecked colour, no cell shows a warning or error ring, a kit's cell shows its menu icon
                as long as it has a size, and the legend
                shows each kind's three thresholds; GIVEN the 25 MB player's window THEN it gives
                25 MB on disk and names the Boots folder it takes in
TC-GUI-29  GIVEN an export holding a 1024 × 1024 PNG with an alpha channel and a DDS of 2 MB
           WHEN VRAM is picked before a compile
           THEN the PNG counts as DXT5 with its mips (about 1.3 MB) and the DDS as its payload,
                and the window says the PNG is counted as DXT5 until a compile; GIVEN the PNG's
                pixels all opaque and a compile run from the window THEN it counts as DXT1
                (about 0.7 MB) and the note is gone, as with a kit's picture that the compile
                re-lays for the other engine; GIVEN another PNG put in its place after that
                compile THEN it counts as DXT5 until the next one; GIVEN the export or a
                player's folder renamed after that compile THEN its pictures keep their sizes; GIVEN a .7z
                export before its deep check THEN its cells are not measured;
                GIVEN Status picked WHEN VRAM is clicked THEN nothing changes, the unit
                staying Disk; GIVEN Sizes picked WHEN VRAM is picked THEN the cells recolour
                by the VRAM sizes
TC-GUI-30  GIVEN three exports of 120, 480 and 300 MB, the 120 MB one holding the heaviest
                player and the 300 MB one an Error
           WHEN Largest export, Largest player and Errors first are picked in turn
           THEN the rows read 480, 300, 120; then 120 first; then 300 first, the others in the
                folder's order; and the same sorts work in Status; GIVEN a second check THEN
                the picked sort still orders the rows; GIVEN Sizes and VRAM picked THEN Largest
                export and Largest player compare the VRAM sizes, in Status too; GIVEN Largest
                player picked and an unlisted team's row drawn first WHEN an ID another team
                holds is typed in it THEN the row that asks stays first
TC-GUI-42  GIVEN a player's folder holding a face texture of 12 MB, five other files of 3, 2, 1 and
                0.5 MB and of 2 KB, and a link to a shared Boots folder with a texture of 15 MB
           WHEN Sizes is picked and the window opens on him
           THEN it lists five files, largest first: the Boots texture by its path in the export,
                then the face texture and the next three by their paths in his folder; WHEN it
                opens on the team's label THEN it lists the five heaviest player folders in
                their place, a folder that serves two players once; WHEN Status is picked THEN
                the window shows no size; GIVEN a cell of 2 KB THEN its size reads under 0.1 MB
TC-GUI-43  GIVEN exports of 120 and 480 MB, and one of 300 MB that is off
           WHEN Sizes is picked
           THEN the strip ends with `600 MB on disk`; WHEN VRAM is picked and the check could not
                measure one of the first two in VRAM THEN the total is the other's alone, with
                `at least` before it; GIVEN no export measured yet, or Status picked, THEN the
                strip shows no size
TC-GUI-31  GIVEN an export with a logo, a kit whose main texture is kit.dds, and 22 of its 23
                players with a portrait (player 20 without)
           WHEN the window opens on the kit, on the portraits cell, on the label and on
                player 05, whose folder holds his portrait
           THEN its top box shows kit.dds; then a 6 × 4 grid holding the 22 portraits in the
                players' order, player 20's tile empty and the logo in the bottom-right tile;
                then the logo; then player 05's portrait in its bottom-left corner and the
                logo in its bottom-right one; and the text under the box starts at the same
                height each time; GIVEN a logo smaller than the box THEN it stands at its own
                size; GIVEN a Portraits/ file for a slot no player folder backs THEN the
                portraits box shows it in that slot's tile, and the cell's count leaves it
                out; GIVEN player 05's folder portrait and a Portraits/05 file THEN his tile
                shows the folder's; GIVEN an export the check dropped whole THEN its boxes
                show its logo, kit texture and portraits from its listing, the Portraits/
                file of a slot no folder backs among them; GIVEN the export as a .zip THEN the
                boxes show the same pictures, read from the zip; GIVEN it as a .7z THEN every
                box is empty until its deep check ends, and then shows the same pictures, the
                archive not opened again for them; GIVEN a disabled .7z THEN every box stays
                empty
TC-GUI-32  GIVEN a referee export holding ref_marker.dds and a logo.png, one holding
                 logo.png alone, and one holding neither; a referee's folder holding a
                 portrait.dds, and a kit folder of the export holding kit.dds
           WHEN the window opens on each one's label, and on that referee's and that kit's
                cells
           THEN the first's top box shows ref_marker.dds, not the logo; the second's and
                the third's read "No logo"; the referee's cell shows no portrait and the
                kit's cell no texture; GIVEN any of the three dropped whole by the check
                THEN its label and its cells show the same
TC-GUI-33  GIVEN a PES 2017 install whose DpFileList.bin is the old faces/uniform list, every
                CPK it names in download/, none of them the empty placeholder
           WHEN the Compiler's view opens, then Upgrade DpFileList is clicked, then Upgrade in
                its dialog
           THEN before any Compile the log has dpfilelist_outdated, the button stands beside
                Compile in the selection blue, and Compile is disabled in the installing mode
                while Compile for sideloading is enabled; the dialog lists 4cc_40_faces.cpk →
                4cc_41_teams.cpk among its renames and 4cc_60_midcup.cpk (6.1 KiB) among the
                CPKs no longer loaded, each with its own delete box, unticked; after the
                upgrade download/ holds what upgrade-dpfl --yes leaves, the log has its lines,
                the button is gone, Compile is enabled and the next Compile passes the
                preflight; GIVEN the list another layout (dpfilelist_not_official) THEN the
                button shows and Compile stays enabled; GIVEN a delete box ticked THEN that
                file alone is deleted and its line is dpfilelist_cpk_deleted; GIVEN Cancel
                THEN nothing in download/ changes; GIVEN the list made the official one after
                the check THEN the click opens no dialog, the upgrade runs, deleting nothing,
                and the button is gone; GIVEN the official list with a CPK it names missing
                from download/ THEN the check reports dpfilelist_cpk_missing, the button
                shows and Compile stays enabled, and after an upgrade that only writes that
                CPK's placeholder the button is gone; GIVEN a PES 2021 list that is the
                official one but for 4cc_18_referees.cpk, an active team export and the refs
                export disabled by NO_USE THEN the check reports no dpfilelist_outdated and Compile is enabled,
                and once NO_USE is removed the next check reports it and Compile is disabled
TC-GUI-13  GIVEN a run in flight over two exports
           WHEN Cancel is clicked
           THEN the run ends after the task or texture in progress, no CPK is written or
                replaced and the previous outputs are as they were, every cell returns to its
                check colors, and the log's last line says the run was cancelled, no line of the
                log saying that it finished; GIVEN the CPKs
                already put in place, as while the question about the save waits, THEN the
                run ends as it would have, a save not yet written left as it was; GIVEN the
                DpFileList upgrade in flight WHEN the toolbar is drawn THEN there is no
                Cancel and Compile is disabled; GIVEN a run ends having written nothing THEN
                every cell and the label return to their check states, as a cancelled run's
                do; WHEN Cancel is pressed and the run ends on its own before the release THEN
                the release, on the button now reading Compile, starts no compile
TC-GUI-14  GIVEN an export holding a finding whose effective disposition is DropExport
           WHEN Compile is pressed
           THEN every player and kit cell of its row shows the blocked state, each one's
                detail window naming the export-level cause, and no task of that export runs; GIVEN a folder
                with a DropFile finding THEN its cell ends done-with-errors (red)
TC-GUI-15  GIVEN a warning line in the log panel and no cell pinned
           WHEN the pointer rests on it
           THEN the detail window opens on the cell of its scope (the row label for a line
                whose scope is the export); WHEN it is clicked THEN that cell is outlined in
                the grid and its window pinned; WHEN it is clicked again THEN the window
                closes and the outline stays; GIVEN an error line THEN its click does the
                same; GIVEN an info line THEN resting on it opens its cell's window, and a
                click on it leaves the outline and the pin as they were
TC-GUI-34  GIVEN a check that finds a Warning on a player of a /co/ export, and a run over an
                export the grid has no row for yet
           WHEN the log is drawn
           THEN the check's line reads `Warning - /co/ - <code> at <path>`, and the run's
                lines are headed by their export's file name (`Info - <file name> - <code>`)
TC-GUI-35  GIVEN a check's Warning line about a player of a folder export, the Info line of an
                export packed in an archive, and a run's line
           WHEN each is right-clicked
           THEN the first opens a menu holding Open folder, which opens the player's folder,
                and the player's detail window does not open while the menu is up; the
                second's Open folder opens the folder holding the archive with the archive
                selected, and its tooltip says so; the run's line, acting for no cell, opens
                no menu
TC-GUI-16  GIVEN the destination not writable (the game running, or elevation needed)
           WHEN the toolbar is drawn
           THEN the Compile button carries the writability badge, its tooltip naming the reason
                and the remedy; the button stays enabled, the run degrading as TC-DEP's
                scenarios say; GIVEN the sideload mode THEN the badge shows for elevation
                needed and not for the game running; GIVEN the test mode THEN no badge shows
TC-GUI-38  GIVEN a game folder that needs administrator rights, and the app running without them
           WHEN Compile or Compile for sideloading is clicked
           THEN Windows' permission prompt opens before the compile starts, and only TC-GUI-54's
                question may come before it; WHEN it is accepted
                THEN the window closes and a new one, running as administrator, starts that
                compile by itself, its Compile button in that compile's mode from the first
                frame, and stays open when it ends, even with
                quick_compile_close_on_success set; WHEN it is declined THEN Compile compiles
                to the output folder and Compile for sideloading starts nothing; WHEN Upgrade
                DpFileList is clicked THEN the same prompt opens, and the upgrade's dialog
                opens in the new window once it is accepted, or not at all; GIVEN the Save
                editor holding unsaved work THEN no prompt opens, nothing starts, and the log's
                last line is an Error naming the Save editor
TC-GUI-39  GIVEN a PES exe that Windows starts only as administrator, and the app running
                without those rights
           WHEN Launch PES is clicked, or a compile ends with `run_pes` on
           THEN the permission prompt opens for the app; WHEN it is accepted THEN the window
                closes and a new one, running as administrator, starts the game, and a later
                start from it prompts for nothing; WHEN another PES version was selected
                meanwhile THEN the game started is still the one asked for, and none when that
                version already runs; GIVEN a tool holding unsaved work or a run in flight, a
                quick compile about to close its window, or a compile that reported
                savefile_edits_overwritten THEN the prompt is for the game alone
                and the app is not restarted; WHEN any of these prompts is declined THEN
                nothing starts, the window stays open and the log's last line is an Error; WHEN
                the start fails for any reason but the missing rights THEN no prompt opens and
                the log's last line is that Error
TC-GUI-17  manual  GIVEN the sideload mode selected and PES 21 installed in pes_folder_path
                   WHEN Launch PES is clicked
                   THEN PES2021.exe starts from that folder, not through Steam, and the button
                        is disabled while it runs
TC-GUI-36  GIVEN PES 2021 installed in the game folder
           WHEN the sideload mode is picked
           THEN a Launch PES button shows, on every PES version and while a compile runs too,
                and none in the normal or the test mode; WHEN it is clicked THEN PES2021.exe
                starts from the game folder; GIVEN PES 2021 running WHEN the toolbar is drawn
                THEN the button is disabled, its tooltip naming the running version, a click on
                it starting nothing; WHEN that game closes THEN the button is enabled again;
                GIVEN PES 2019 running THEN the button stays enabled and a click starts
                PES2021.exe; GIVEN the start fails THEN the log gains an Error line naming the
                exe; GIVEN a start made THEN the button stays disabled and a second click
                launches nothing
TC-GUI-37  GIVEN `run_pes` on and PES 2021 selected
           WHEN a compile in the normal or sideload mode ends with no error
           THEN PES2021.exe starts from its game folder; GIVEN PES 2019 picked while the compile
                ran THEN PES2021.exe still starts, or nothing if PES 2021 is running as the compile ends;
                GIVEN `run_pes` turned on while the compile ran THEN the game starts; GIVEN a
                test compile, a compile ending with an error or cancelled, or the setting off
                THEN nothing starts; GIVEN the start fails THEN the log's last line is the Error
                naming the exe, a notice gives it in the place of the compile's own, and a window set to
                close after a quick compile stays open
TC-GUI-18  GIVEN `UTW --gui compiler compile` with an export in the exports folder
           WHEN the initial check completes
           THEN the compile starts by itself, its grid and log indistinguishable from a click's,
                unless Compile was clicked before then, whose compile takes its place, or the table
                of players changed in PES is open (TC-GUI-60);
                GIVEN quick_compile_close_on_success set THEN the window closes when the run
                ends with no Error-level finding, nothing skipped for errors, no
                savefile_edits_overwritten and no Cancel clicked, as any close
                does (a tool holding unsaved work is asked first, `core/gui.md` "Closing the
                window") (`settings.md`:
                other warnings alone still close it), and stays open otherwise; a manual Compile click
                with the setting on never closes it; GIVEN the check reports
                dpfilelist_outdated THEN a normal autorun starts no run and logs no closing
                line, while a Test-mode autorun still runs; GIVEN the check itself is refused
                (the exports folder is missing) THEN the run starts all the same, is refused with
                exit code 2, and the window stays open
TC-GUI-19  GIVEN the settings menu open on the Compiler's section
           WHEN a row is changed: cpk_name typed and Enter pressed, a checkbox clicked, DDS
                compression picked, the Teams list file typed and Enter pressed, the part
                size cap typed and Enter pressed, or the part size cap stepped by the wheel
                or an arrow key
           THEN the settings file's [compiler] table holds the new value as the file spells it
                (`true`, `"auto"`, a whole number of bytes), every other key as it was, and
                the next compile writes a CPK of the new cpk_name; a text typed with no Enter
                and no focus loss is not written; a wheel notch or arrow key on the part size
                cap steps it by one and writes it; entering a Teams list file checks the grid
                again against it; drawing the form rewrites no stored value, one outside the
                box's range included, until its row is edited; each row's label tooltip leads
                with its settings key
TC-GUI-20  GIVEN a referee export whose players.txt lists slots 1, 2 and 35, slots 1 and 35
                 backed by the same model folder
           WHEN the view draws its row
           THEN the row's cells sit at the fixed positions 01 to 35 (only 01, 02 and 35 drawn),
                cells 01 and 35 share one status and their detail windows name the same folder, and a
                finding of that folder colors both
TC-GUI-21  GIVEN an export holding a shared model folder no player links (shared_folder_orphaned,
                 W) and a root logo_small.png with no main logo (logo_small_without_main, E)
           WHEN the view draws its row
           THEN the row label is red, the worse of the two findings' colors, its detail window lists
                both with their scopes, and no player or kit cell changes for them
TC-GUI-22  GIVEN exports_folder_path an absolute path to a folder that does not exist (the
                preflight refuses before any event), and no input after the click
           WHEN Compile is clicked
           THEN a repaint is requested after the refusal is available, and the next frame's
                log ends with the refusal and its exit-code line; GIVEN a run over one export
                instead THEN the frame woken after its thread ends shows the exit-code line
TC-GUI-23  GIVEN a run in flight over two exports, another tool's view active
           WHEN the window's close is requested
           THEN the Compiler's view is active with its prompt; WHEN Keep compiling is clicked
                THEN the run ends as it would have; WHEN Cancel and close is clicked instead
                THEN the run is cancelled as by TC-GUI-13 and the window closes after its last
                line, not before; GIVEN the
                prompt left unanswered WHEN the run ends THEN the prompt closes and the
                window stays; GIVEN the DpFileList upgrade in flight, or a compile whose
                Cancel was already clicked, WHEN the close is
                requested THEN it waits for the run to end, no prompt drawn, then closes;
                GIVEN no run in flight THEN nothing holds the close and no prompt is drawn
TC-BIN-43  GIVEN fpc_hide_boots_id = 60 and fpc_hide_gloves_id = 12 in the common settings, and a
                /co/ export whose slot 05 carries fpc_on and no boots or gloves
           WHEN it is compiled for PES 21
           THEN the aesthetics patch gives player 71405 boots_id 60 and gloves_id 12; GIVEN
                fpc_hide_boots_id = 627 instead THEN the run is refused before any output
                (exit code 2), the message naming the setting and its range
```

**8.47 scope.** Mip levels drawn by hand (`pipeline.md` "3. Per-model-folder parallel steps (rayon)", **hand-made mip
levels**).

```
TC-TEX-26  GIVEN a player folder whose model uses `body`, holding a red 1024x1024 body.png, a green body_mip2.png of
                1024x1024 and a blue body_mip5+.png of 64x64
           WHEN it is compiled for PES 21
           THEN the written texture's level 2 is green, levels 5 to 10 blue and the others red, and neither `_mip` file
                is written as a texture of its own; GIVEN body.dds with yellow lower levels in place of body.png
                THEN its levels 1, 3 and 4 are its top level's color; GIVEN a 2x2 body_mip2.png THEN no size finding
                names it and level 2 is its color; GIVEN a one-level body.dds of 300x300, there or in Common/ with a
                link to it, THEN texture_not_pow2 is reported on it, and not on one of 256x256; GIVEN a body_mip2.dds
                that ends inside its first level THEN folder_pack_failed names it, not body.png; GIVEN a body_mip4.dds with
                smaller levels of another color THEN level 4 is its top level's; GIVEN a body.png with a body_mip2.png beside it in
                Boots/Crocs/, which the player links beside boots.fmdl, THEN level 2 is that file's color
TC-TEX-27  GIVEN a 256x256 body.png beside body_mip7-9.png; body_mip2.png and body_mip1-3.png beside a body.png; and
                body_mip0.png beside a body.png
           WHEN each export is compiled
           THEN the first reports texture_mip_level_missing and gets its levels 7 and 8 from the file, the second reports
                texture_mip_overlap, the third texture_mip_invalid; a lone body_mip2.png reports nothing; GIVEN the
                third with a body_mip0.png of 100x60 THEN texture_not_pow2 is reported on it too, and GIVEN
                pass_through on THEN body_mip0.png is written as a texture of its own and gives body none of its levels
TC-TEX-28  GIVEN an opaque 256x256 body_mips_alpha255-255-127-0.png, which the model uses as `body`
           WHEN it is compiled for PES 21
           THEN the written texture is BC3, its levels 0 and 1 opaque, level 2 at half alpha, level 3 and below
                transparent, and for PES 17 the DDS written has the same levels; GIVEN body_mips_alpha255-0.png in
                Common/ THEN the body written there is faded too, and in Common/jessie/ the model a `.common` link names
                finds it; GIVEN a texture transparent in part THEN the list multiplies each pixel's own alpha; GIVEN
                body_mip1.png beside body_mips_alpha255-0.png THEN level 1 is that image, not faded; GIVEN
                a 16x16 body_mips_alpha255-127-0.dds holding one level, or the same as an .ftex, THEN the texture
                written has its five levels, faded by the list, on PES 21 and on PES 17; GIVEN it holding two levels
                THEN it is written with those two, each in its own color, and texture_mip_level_missing is reported on
                it; GIVEN skin.png in a subfolder named body_mips_alpha255-0/ THEN no finding names it and it is not
                faded, while body_mips_alpha255-0.png in the subfolder jessie/ is; GIVEN
                body_mips_alpha255-300.png, or such a list on the model's normal map, THEN texture_mip_invalid is
                reported, and with pass_through on the first is written under its whole name
TC-TEX-29  GIVEN a player whose `.common` link names Common/jessie/body.png, with a green body_mip2.png and an
                arms_mip2.png beside the target
           WHEN it is compiled for PES 21
           THEN the written jessie/body texture's level 2 is green, arms_mip2.png is not packed, and no level file
                is written as a texture of its own; GIVEN body_mip0.png beside the target, THEN texture_mip_invalid
                is reported on it; GIVEN a link to body_mips_alpha255-0.png with a green body_mip1.png beside it,
                THEN jessie/body's level 1 is green, and a model that names ./jessie/body finds it; GIVEN the
                player's own body.png of the same bytes as Common/jessie/'s THEN his own level 2 is not green
TC-TEX-30  GIVEN a DXT5 kit.dds of 2048x2048 that declares 12 levels, with data for the first 10 and
                5 bytes after them, and slot 05 holding a DXT5 portrait.dds of 128x128 that declares 8,
                with data for the first 6 and 5 bytes after them
           WHEN the export is checked, and compiled for PES 17 and for PES 21
           THEN no finding names either texture, the kit's goes out with 10 levels, and the portrait as it is
                under a header of 6
```

**8.48 scope.** The star rating of a player whose kit does not show
(`plans/aesthetics_export/settings_toml.md`, "From 0.1.0, a pre-match screen that shows the kit").

```
TC-SAV-23  GIVEN a /co/ export whose players each hold a model and star_rating = 7, but -7 for slot 09:
                slots 05 to 08 with fpc_on, their models using skin.dds alone (05), kitN/shirt.dds
                (06), team_kit (07) and skin.dds alone beside a linked boots folder whose model uses
                kitN/sock.dds (08); slot 09 with fpc_on and skin.dds alone; slots 10 without an FPC
                marker and 11 with fpc_off, skin.dds alone; slot 12 as 08, his linked boots using no
                kit texture
           WHEN it is compiled for PES 21
           THEN the aesthetics patch gives 71405 and 71412 the star rating 0 and the other six 7;
           GIVEN instead slot 05's model a .model whose .mtl uses kitN/shirt.dds, or a Common/ model
                that uses it, linked from his folder, THEN his star rating is 7 too; GIVEN instead a
                .model whose face.xml types it shirt and whose .mtl does not define its material, THEN
                it is 7, and 0 when the type is parts or the .mtl defines the material with skin.dds;
                GIVEN instead such a model in Common/, THEN it is 7 when his face.xml types it shirt, and
                when it is body_uniform.model, linked from his folder with no face.xml;
                GIVEN instead a .model whose material is on the shader Shirt_NB, THEN it is 7 when a
                face.xml types it shirt, whether the material names no DiffuseMap or skin.dds, and 0
                when the type is parts, even beside a model typed shirt that uses another material of
                the same .mtl, on Basic_C
```

**8.23c scope.** The window's half of the edits made in PES (`plans/aesthetics_export/settings_toml.md`,
"Edits made in PES come back to the export").

```
TC-GUI-52  GIVEN TC-SAV-25's export compiled into a savefile with the program then closed, and 71405's
                free kick changed in the savefile meanwhile
           WHEN the program starts
           THEN a notice reads "1 player changed in PES since the last compile", and Bring in PES edits
                stands beside Compile; WHEN either is clicked THEN the table lists 71405's Free kick
                motion alone, ticked, with the export's value and the savefile's; WHEN Bring into the
                exports is clicked THEN his settings.toml holds the savefile's value with its comments
                kept, and the button is gone
TC-GUI-53  GIVEN the savefile's jawline changed for a player whose folder has no ingame_face.toml, and
                a free kick changed both there and in his settings.toml for another
           WHEN the table opens
           THEN the first row has no box and says that the file is missing, the second starts unticked
                and says "changed in both", and Bring into the exports is disabled until it is ticked;
                GIVEN instead an ingame_face.toml in the first player's folder THEN his row starts
                ticked, and Bring into the exports writes the jawline there with its comments kept;
                GIVEN a free kick listed and ticked, and that player's settings.toml changed since,
                WHEN Bring into the exports is clicked THEN nothing is written, his row says
                "changed in both" and is no longer ticked, and the table says that its list has just
                changed; GIVEN instead no change left by then, THEN the table closes and a notice
                says that the list has just changed; GIVEN the list changes with no click, THEN the
                table stays open on the new one and says so, or closes when nothing is left to list
TC-GUI-54  GIVEN an edit found for a player of one of two exports
           WHEN Compile is clicked
           THEN the table opens and no run starts; WHEN Compile without them is clicked THEN the
                compile runs and reports savefile_edits_overwritten; GIVEN instead Bring in and compile
                THEN the export holds the value and the compile does not report it; GIVEN instead
                Compile only this export on the other export, Test output, or an autorun, THEN the run
                starts with no table; GIVEN instead the savefile's sleeves alone changed, for a player
                with fpc_on, WHEN Compile is clicked THEN the compile runs with no table and reports
                savefile_edits_overwritten; GIVEN instead the edited player's settings.toml broken
                while the table is open, WHEN Bring in and compile is clicked THEN no run starts and a
                notice says that the list has just changed; GIVEN instead a settings.toml that can't be
                changed once the click is answered THEN an error names the file and no run starts;
                GIVEN instead his export as a .zip, THEN the table has no box, and Cancel and Compile
                without them are its only buttons
TC-GUI-55  GIVEN the savefile's sleeves changed for a player with fpc_on, and a free kick for a player
                of a .zip export
           WHEN the table opens
           THEN neither row has a box, the first saying that his fpc_on sets it and the second player's
                line to unpack the export; the table says that none of the changes can be brought into
                the exports, and Close is its only button; GIVEN the sleeves alone changed, THEN the
                notice's Show opens the table, and Bring in PES edits doesn't stand beside Compile
TC-GUI-56  GIVEN a folder that players.txt gives to slots 06 and 08, and a free kick changed in the
                savefile to 3 for 71406 and to 5 for 71408
           WHEN the table opens
           THEN both boxes start unticked, each player's line naming the other; WHEN 71406's is ticked
                and then 71408's THEN 71406's is unticked; WHEN Bring into the exports is clicked THEN
                the folder's settings.toml holds free_kick = 5
TC-GUI-57  GIVEN free kicks changed in the savefile for a player of each of two exports, the first
                one's folder then renamed in its export, and the second export given a NO_USE file
           WHEN the table opens
           THEN it lists the first player alone; WHEN Bring into the exports is clicked THEN the
                settings.toml in the renamed folder holds the savefile's value; GIVEN instead the second
                export unticked in the compile column THEN the table lists the first player alone too
TC-GUI-58  GIVEN the window open, and a player's free kick just changed in the savefile, or just
                 changed in his export, which held the savefile's value until then
           WHEN Compile is clicked before the window has looked at either again
           THEN no run starts until it has, Compile greyed meanwhile, and the table then opens with
                that change; WHEN his settings.toml gets a third value and an answer that compiles is
                clicked THEN no run starts, and the table shows the new values and says that its list
                has just changed; WHEN his settings.toml gets the savefile's value instead THEN Compile
                without them starts the compile, and Bring in and compile starts none; GIVEN instead
                Compile only this export, and a player of another export changed in the savefile while
                the table is open, WHEN Compile without them is clicked THEN the compile starts
TC-GUI-59  GIVEN an edit found for a player, and a game folder that needs administrator rights
           WHEN Compile is clicked
           THEN the table opens and nothing asks for the rights; WHEN Compile without them is clicked
                THEN the restart as administrator is asked for
TC-GUI-60  GIVEN a window that quick_compile.bat opened, or a restart as administrator that goes on with a
                compile, and the table of players changed in PES open in it
           WHEN the first check ends
           THEN no run starts, and the table stays and says that a compile starts once it is closed;
                WHEN Bring into the exports is clicked THEN the export
                holds the savefile's value and the compile starts after that, reporting nothing
                overwritten; GIVEN instead Cancel THEN the compile starts and reports
                savefile_edits_overwritten; GIVEN instead the player's settings.toml broken by then,
                WHEN Bring into the exports is clicked THEN no run starts, then or once the table is
                gone; GIVEN instead another change of his in the savefile meanwhile THEN the table lists
                it and still no run starts, whether or not Bring into the exports was clicked; GIVEN
                instead no change left in the savefile, and Bring into the exports not clicked, THEN the
                table closes and the compile starts; GIVEN instead a compile in Normal mode and a check
                that finds the DpFileList.bin outdated THEN the table no longer says that a compile
                starts, and none does, even once the list is official again; GIVEN
                a launch for a test output THEN it waits for no table
```

**0.0.2-ux1 scope.** `--timestamps` (`settings.md` "CLI").

```
TC-CLI-13  GIVEN TC-CLI-11's root (a kit whose task fails, a disabled export)
           WHEN `compile --timestamps` runs, then `compile` alone
           THEN every finding line of the first is the second's same line, in the same
                order, prefixed by `+<seconds>.<three digits> `, each time no greater than
                the run's wall time; the second run's lines carry no prefix; `check
                --timestamps` prefixes its lines the same way
```

**0.0.2-logo scope.** `logo_missing` and `portrait_missing` (`messages.md`).

```
TC-ROOT-15 GIVEN "co Full Spring" with players and kits and no root logo file; "co Midcup Day
                 5" with none; a refs export with none; and "co Full Autumn" whose only logo
                 file is an undecodable logo.png
           WHEN each is compiled for PES 21
           THEN the first reports logo_missing (Error) on its export, and its CPK holds its
                players and kits and no e_000714_* file; the second and the refs export report
                no logo_missing; the fourth reports logo_file_invalid and no logo_missing
TC-ROOT-16 GIVEN "co Full Spring" whose player folder 01 holds portrait.dds, 02 has
                 Portraits/02.dds, 03 has neither and 04 has only Portraits/player_04.dds
           WHEN it is compiled for PES 21, then for PES 16
           THEN on PES 21 it reports portrait_missing on Players/03 (slot 03) and on
                Players/04 (slot 04) beside portrait_name_invalid, compiles both players, and
                reports nothing for 01 and 02; on PES 16 it reports no portrait_missing
TC-ROOT-17 GIVEN "co Midcup Day 5" whose player folders 03 and 04 hold no portrait, and a PES
                 21 install whose DpFileList.bin lists a CPK before the run's holding
                 common/render/symbol/player/71403.dds
           WHEN it is compiled for PES 21
           THEN portrait_missing is reported on Players/04 (slot 04) and not on Players/03,
                the exit code is 0 and the CPK holds both players; GIVEN no PES folder instead
                THEN no portrait_missing is reported and the exit code is 0
```

**0.0.2-poc2 scope.** What exists of this is in `spec/team_compiler/pipeline.md` "Resolved
decisions and open questions", "A texture a model names must exist": a texture nobody
supplies is a Warning on every engine. TC-MOD-71's last clause and TC-TEX-05's second
case are restated below and withdrawn.

```
TC-MOD-100 GIVEN slot 05 holding face_high.fmdl naming ./textures/skin, skin.dds only beside
                 it rather than in textures/, and boots.fmdl one of whose meshes names
                 ./medic_bsm, which no file supplies
           WHEN the export is compiled for PES 21
           THEN fmdl_texture_not_found is reported as a Warning twice, naming face_high.fmdl
                and ./textures/skin.dds, then boots.fmdl and ./medic_bsm, and the CPK holds
                slot 05's face and boots packages (restates TC-MOD-71's last clause)
TC-TEX-21  GIVEN TC-TEX-05's export and PES folder, only 4cc_63_midcup.cpk (listed after the
                 CPK compiled) holding the hair texture
           WHEN the export is compiled for PES 21
           THEN fmdl_texture_not_found is reported as a Warning naming face_high.fmdl and the
                hair path, the same line as with no PES folder, and the CPK holds slot 05's
                face package (restates TC-TEX-05's second case)
TC-TEX-23  GIVEN TC-MOD-100's export and TC-MOD-91's
           WHEN each is checked for PES 21 with `check`
           THEN it reports the same texture findings as the compile does:
                fmdl_texture_not_found twice for the first, fmdl_texture_kit_path once for the
                second, each texture as the model spells it
TC-TEX-24  GIVEN slot 05 holding boots.fmdl and armor_bsm.dds and linking Boots/Crocs, whose
                 boots.fmdl names armor_bsm and which holds no texture; and slot 06 holding a
                 full-body model with its hands on and armor_bsm.dds and linking Gloves/Crocs,
                 whose two gloves name armor_bsm and which holds no texture
           WHEN the export is checked for PES 21
           THEN no texture finding is reported: slot 05's own boots model, and the hands split
                off slot 06's body, combine each one's link, so the shared models find the
                texture of the player linking them
TC-TEX-25  GIVEN slots 05 and 06 holding no boots model of their own and linking Boots/Crocs,
                 whose boots.fmdl names a texture nothing supplies
           WHEN the export is checked for PES 21
           THEN fmdl_texture_not_found is reported once, on Boots/Crocs
```
