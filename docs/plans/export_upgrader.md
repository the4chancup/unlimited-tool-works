# Unlimited Tool Works: Export upgrader plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

The Export upgrader is built through the CLI (`spec/export_upgrader.md`, Phase 6). What is
left is step 13, the optional glTF pass (Phase 7), and the tool's view (Phase 8).

---

## What it does

What exists of this is in `spec/export_upgrader.md` "What it does", steps 1 to 12.

The shared validation's `logo_missing` (`plans/aesthetics_export/object_model.md`
"Validation semantics") reaches the upgrader too. An export upgraded as `Full` (from its name,
from `--coverage full`, or by default) whose `Logo/` folder gives no logo writes nothing. On
the maintainer's machine, 19 of about 100 old exports that would be `Full` have no `Logo/`
folder. Most are from 2016 to 2020, and at least one holds only faces, likely a mid-cup
export named neither way, which the Error now stops before a compile resets its team. The
text names the two
ways out: put the logo in the old export's `Logo/` folder, or upgrade it with
`--coverage midcup` when it only adds to what is installed. In names that already say `Full`, that word is
changed to `Midcup` instead, since the option is refused for them.

The shared validation's `portrait_missing`, a Warning for a player with no portrait on PES
2017 to 2021, reaches the upgrader the same way. Being a Warning that drops nothing, it
leaves the run clean.

What worklog 0.0.2-poc1, poc4 and poc6 built is in `spec/export_upgrader.md` "What it
does": step 3 ("When the save and the folders disagree"), step 8 (the hide ID of a
custom ID no folder claims) and step 10 (a `.dds` beside a `.ftex` of one stem).

What worklog 0.0.2-poc5 and poc7 built is in `spec/export_upgrader.md` "What it does",
step 7 (a model hidden by distance, anti-blur duplicates dropped). The last step:

13. **Optional glTF conversion** (`--convert-to-gltf`, off by default): after the structural
    migration is complete and verified (step 10's report is clean), a second pass converts all
    model files to glTF in place. Every `.fmdl` (Fox exports) or `.model`+`.mtl` (pre-Fox
    exports) in player folders, shared folders, and Common is imported to the IR and exported as
    one `.glb` per model via `model_convert`'s `ir_to_gltf`.

    Old exports are always single-engine (Fox-only or pre-Fox-only; Red cannot handle mixed
    states), so there is no dual-set superset merge to automate: each model converts plainly
    through one path. Skeleton transforms come from the FMDL's companion SKL or the embedded
    template skeleton, or from a `.model`'s inline bone table (see "Skeleton reconstruction from
    FMDL" and "Skeleton in `.model`" in the [Model conversion
    spec](../spec/model_conversion/gltf.md)).

    Textures stay in place: existing DDS/FTEX referenced by stem from the generated
    `materials.toml`, whose entries carry the `family` inferred from the native shader plus the
    native engine table (see "Emission" in the [Unified model format plan](model_format.md)).

    - A `.mtl.common` link converts to the matching `.materials.toml.common` link, and the
      Common `.mtl` it points at is converted in place like any other.
    - Texture links (`hair.dds.common`, created by step 7's path normalization or already
      present) are format-neutral and stay as they are.
    - For pre-Fox exports, `.mtl` texture paths are stripped of extensions (normalized to
      stem-based references, matching the Studio format).

    Replacement is transactional per model folder: all parts convert first, and the
    structurally-migrated originals remain recoverable until publication completes. Multiple
    writes/deletes are not a single atomic filesystem operation. Conversion or publication
    failure restores the native folder, or retains a clearly identified recoverable copy if
    rollback itself fails. Success is not reported for a partial migration.

    The two-step design keeps the structural migration lossless and parity-testable: the test
    suite validates the structural step against Red's reference output, and the glTF conversion
    has its own roundtrip tests in `model_convert`.

## Model-folder mode

Model-folder mode is removed in 0.0.2: the `upgrade-models` command, its module, its help,
its spec section and its scenarios (EU-MF-*, `spec/withdrawn_ids.md`) go, and the view
has no second input. An old model that arrives after a team's upgrade comes in a Midcup
export, a team export holding only what it adds, so the upgrader knows the team and reads
the save's settings for its players as for any export. A bare folder of model folders names
no team, so its upgrade could carry nothing of the save, and the mode existed only for it. No release presented the command (the
upgrader's first preview is 0.0.2's), so it goes without a deprecation.

## CLI

What exists of this is in `spec/export_upgrader.md` "CLI". Step 13 adds `--convert-to-gltf` to
`upgrade` (off by default):

```text
UTW export-upgrader upgrade [<export>...] [--all <DIR>] [--savefile <EDIT> | --loose] [--coverage full|midcup] [--convert-to-gltf] [-o <dir>]
```

Three additions to the built commands (the coverage tag and the staging folder's sweep are
built: `spec/export_upgrader.md` "CLI"):

- **An export already upgraded** stops at its read with one Error, `already_upgraded`, and nothing is
  written. Read as an old one, it would give an Error for each of its player files, hundreds of lines that never say
  what is wrong.
  - A team's export is one when its root has a `Players` or `Kits` folder and none of the folders only
    the old format has: `Faces`, `Kit Configs`, `Kit Textures`, `Logo`, `Other`. We do not count
    `Collars` among them, because an upgrade carries that folder over. A `Kits`
    folder alone at the top is such an export, not a main folder with an export inside it.
  - A referee export is one when its root has a `players.txt` and neither `refs.txt` nor
    `refs list.txt`.
  - The Team Note says nothing here: the `notes.txt` an upgrade writes counts as one.

- **Several exports at once.** `upgrade` takes one or more exports, with one `--savefile` or
  `--loose` for all of them. It is for an organizer moving a cup's library (about 50 teams)
  to Studio once per cup.

  **Which exports.** The ones named, then, with `--all <DIR>`, every export directly inside
  DIR: its folders and its `.zip` and `.7z` files, sorted by file name without regard to
  letter case. Any other file in DIR is passed over without a line, and so are two kinds of
  folder that are no exports: those whose name ends in `.upgrading`, which an interrupted run
  left and the export's own turn removes, and those whose name ends in `.copying`, which are
  still being copied in. At least one of the two is given. `--all` exists because a `cmd` line
  holds 8,191 characters, which 50 full paths can pass.

  **Each as if run alone.** Each export has its own verdict and its output written or not,
  every output goes inside `-o` or beside its input, and nothing an export does stops the
  run. The exit code is the highest any export's run gave.

  **Read ahead, written one at a time.** The run writes the exports one after another, in
  order, and while it writes one it reads the next three, each on a thread of its own, since
  reading takes most of an upgrade's time. We do not run whole upgrades side by side: four at
  once are hardly faster, two exports giving one output folder would race for it, and a run's
  lines would have to be put back in order. No more than four exports are held at once,
  because a `.7z` is held in memory whole, decompressed.

  **What refuses the whole run**, before any export is read: an argument error that is the
  same for all (a flag, a savefile that does not read as a save), and an `--all` folder that
  is missing, is no folder or holds no export.

  **What refuses one export alone**, its block saying so:
  - a missing export path;
  - a save lacking one export's team;
  - a flag that export's kind refuses (`--savefile`, `--loose` or `--coverage` given with a
    referee export among team exports);
  - a flag that export's kind requires and the run lacks (neither `--savefile` nor `--loose`
    with a team export among referee exports);
  - an abort of its own (its output folder exists, one of its files cannot be written).

  **What is printed.** A run of one named export, without `--all`, prints as today. Every
  other run, `--all` over a folder of one export included, prints:
  - before each export's findings, the line `Upgrading <the input's file name>`, with an
    empty line before it except before the first;
  - a refused or aborted export's reason as the line `error: <reason>`, the last of its
    block;
  - after the last export, an empty line and the tally `Upgraded: <n>. Not upgraded: <m>.`,
    an export counting as upgraded when its own exit code is 0.

  These lines go through the event stream as the findings do, so they keep their order and
  reach a run's log file. We do not make them findings: a finding line names its export by
  itself, and these lines exist for the two that do not (the verdict, whose scope is the
  run, and a refusal).

  The window's log shows the naming lines and the tally as `Info` lines and leaves the empty
  lines out. A refusal is an `Error` line naming its export, `Error - <the input's file name> -
  <reason>`, as the draft's line for an export that cannot be read is. So a refusal travels as
  an event of its own, carrying the name and the reason, which the console prints as the
  `error: <reason>` line above.

  **An export given twice** (named twice, or named and also inside the `--all` folder) gets no
  special case: once its first turn has written the output, its second is refused because the
  output folder exists.
- **The progress line.** On a terminal, `upgrade` draws the console's
  progress line as `compile` does, counting the input exports and the files written
  (`plans/core/architecture.md` "The console's progress line and run summary"). A run of
  several exports counts them all from its first frame (`n/N exports`): the command
  announces how many it will run before the first starts, because it starts each when its
  turn comes, and every export counts as done once, whatever its outcome. The parts counter
  is the current export's: it leaves the line when the next export's turn starts, and a
  refused export, which writes no file, shows none.

## GUI

The tool view upgrades every old export in the `old_exports` folder beside the app into the
`exports` folder the Compiler reads. Its draft is
`docs/prototypes/tools/export_upgrader.js` (`core/gui.md` "Prototypes before
implementation"), whose second version the maintainer accepted. It reuses the Compiler's
widgets: the grid, its cells and colours, the legend, the toolbar, the detail window and the
log panel are one shared widget, so the two tools read alike, and an upgrade's result is
checked in the next tool exactly as it was shown here.

The view takes no path of its own (no drop target to fill, no Output into field), because
the bundle's folders already say where old and new exports live.

- **The folder.** On opening, the view reads `old_exports` and lists every export in it (a
  folder, `.zip` or `.7z`), each read as the upgrade reads it up to the write, four at a
  time: its cells show what the run would do and what stops it, before anything is written. The folder is
  watched as the Compiler watches `exports`: a second after the last change in it, every export
  is read again, so one copied in appears. Another exports folder picked in the settings has them
  read again too, since each row names where its export goes. A change made during a run is read once the run has
  ended, and that read takes the place of the run's outcomes, as any read does.
  A folder, `.zip` or `.7z` dropped on the view is copied into `old_exports`, by the
  Compiler's own drop (`plans/team_compiler/gui.md`, `export_grid`'s `ExportsDrop`): its notices, its
  line in the strip, its outline over the list's area while files are dragged over the window. Each
  refusal is an `Error` line in the log too, such as one for a name `old_exports` already holds. A missing
  `old_exports` is made when an export is dropped, since a member who has one to upgrade should not have
  to make its folder first. An export still being copied in (`.copying`) is not listed. An empty folder
  shows `No old exports found`, the folder's path and the drop's invitation.
- **The arguments**, one row under the title bar:
  - **Save**, prefilled with the newest save `pes_savefile::discovery` finds for the
    selected PES version (empty when it finds none), with a Browse button, whose file picker
    opens in that save's folder (in the system's own choice when there is none). Every export is
    read again with the save picked, even when it is the one already in the field. A path typed in the field
    counts once Enter is pressed or the field is left, because reading at each letter would try a path that is not
    finished. The save's file is watched too, and a second after it changes every export is read again: PES and the
    Save editor write a changed save over the old one, which is how a member adds the team that a row says is
    missing. The field follows the
    selected version's discovered save until the member edits or picks one; a version selected
    during a run is followed once the run has ended. One save serves
    every export, since a cup's teams come from one save. The field turns red while any
    listed team is missing from it, its tooltip naming those teams, and each such export's
    row says so (below). While another path is typed or read, the tooltip is the usual one again, since what
    is missing from that save is not known yet.
  - **Upgrade without the save**, the `--loose` switch, its tooltip saying what loose does
    (each boots or gloves folder goes to the player at its ID's position in the team's old
    block of 25, and no player's looks are read). Ticked, it disables the save field and
    Browse, whose tooltips then say to untick it to use a save, and every export is read again
    with no save. The field keeps its value for when it is unticked, because a member trying
    both ways would pick the save again.
  - The field, Browse and the switch are greyed during a run.
  - `into` and the `exports` folder's path, as text: where every upgraded export goes. A path too long for the row
    is cut before the look toggle, and its tooltip shows it whole.
  - At the row's right end, the **look toggle**, `Files | Grid` (below).
- **Two looks, one set of cells.**
  - **Grid**, the default from five exports on: the Compiler's grid (`libs/export_grid`,
    `plans/team_compiler/gui.md` "GUI: the live-validating team grid"), three lines an export.
    The **Face** line holds a cell per player slot (his face folder, to `Players\NN -
    Name`), then the portraits (`n/N`) and a cell per kit (its two colours as the
    Compiler's swatch).
  - The **Boots** and **Gloves** lines hold, under each player, the boots or gloves
    folder the save has him wear, by its four-digit ID. A folder one player wears moves into
    his own on a Fox export; on a pre-Fox one, or when his folder holds one of its files with
    other bytes, it stays shared with a link in his folder (the spec's step 3, "Builds player
    folders"). One two or more wear stays shared, with a link in each wearer's folder, and its
    cell stands under each wearer.
  - Right of the portraits, the team's files: `Note` (its colours and notes), `Logo`,
    `Common` and `Collar` on the Boots line; on the Gloves line one cell counting what the
    upgrade leaves out (`3 out`), in place of a list. A file left out of a folder that has a
    cell of its own (a backup file in a face folder) is reported on that cell, not in the
    count: each finding stands on one cell, the one its log line acts for. One about a single player, such as a
    value of his settings that is left out, stands on his cell and not on the label, and the one that says why he
    was given a boots or gloves folder stands on his cell of that folder alone, though others wear it too.
  - The team's label cell, at the row's left, carries the export's own state; its detail
    window gives the old name and the upgraded one (`exports\<name>`, EU-ROOT's naming).
  - **Files**, the default under five: the explanatory page's map (`docs/web/
    upgrade_explained.html`) drawn for each export. A box stands per folder or file of the
    old export on the left and per folder or file of the upgraded one on the right, with a
    line from each old box to every place it goes, in the colour of what it carries:
    players, boots and gloves, kits, team files, and dashed for what is not carried or for
    information read (the Note's kit colours into each kit). `Kits/all`, where a texture that
    every kit shares is written once, has its box after the kits', with a line from
    `Kit Textures/`. A kit whose textures are all there has none from `Kit Textures/` to its
    own folder.
  - A box under the pointer keeps its own lines and the boxes at their other ends, and dims
    the rest. The dimming ends 120 ms after the pointer leaves, as on that page, so going
    from box to box does not flicker.
  - Each export's block opens with its two names, each under its column: on the left
    its label and its old name (`old_exports\<name>`), on the right its upgraded name
    (`exports\<name>`) and its `Full`/`Midcup` combo. An export that cannot be read
    writes nothing, so its right side holds the reason and its action instead. The labels
    `Old export` and `Upgraded export` are one row that stays above the exports as they
    scroll, and a legend of the lines' colours stands above the map.
  - **The toggle** picks either look whatever the count; until the member picks one, the
    count chooses. The pick lasts the session, because the right look depends on the day's
    folder.
  - A box's state is its cells' (the worst while any is unread or wrong, the run's once
    every one is through), so the two looks never disagree. An Error comes before `Not
    written`, so the box to fix keeps its red outline as its cell does.
  - A box acts for the first of its cells in that state: that cell's window opens on it, and
    a click pins that cell. The window of a red `Kit Configs/` is then the wrong kit's, and not
    the first kit's, which would read `Ready`.
  - Every cell that stands for something found has a box, except that of portraits kept in the
    players' own folders. A kit of which nothing is written has a box on the left alone, the
    folder of the file its finding names, or the Note's own when that file is the Note.
    A boots or gloves folder with no model in it is written nowhere, yet what it says of its wearer
    goes into his settings, so a dashed line joins it to his box.
    An empty face folder, which leaves its player with no face, has a dashed line too: its box
    says `empty`, and his does not list a face.
- **Cell states** are the Compiler's colours with the upgrader's words: `Not read yet`,
  `Reading`, `Ready`, `Warning` and `Error` (outlines), `Upgraded`, `Upgraded with warnings`,
  and `Not written` (the dashed red outline). A cell being written keeps its colour, and the
  Compiler's light bar sweeps its bottom edge (`plans/team_compiler/gui.md` "Cell states").
  The legend, above the grid, lists them as the Compiler's does.
- **An export with an Error is not written.** Its cells turn `Not written` once the run
  passes it, the Error's cell keeping its red outline so the eye finds what to fix, and the
  log gives `migration_not_clean` for it. The others are written. This is the upgrader's
  rule, a clean export or nothing, applied per export.
- **An export that cannot be read** is one line in place of its cells, in the error
  colour, with the action that resolves it beside the message, never in the rightmost
  column:
  - a team the save does not hold: **Browse…**, the Save field's own, since picking another
    save resolves it (ticking the loose switch does too);
  - an export already in the UTW format ("CLI", `already_upgraded`): **Move to exports**, which moves
    it into `exports` as it is. A notice and a log line say when it cannot be moved, as when
    `exports` holds one of its name;
  - an export whose upgraded folder is already in `exports`: **Open the existing folder**, so the
    member sees what the earlier run made and renames or removes it. The window looks for those
    folders of every export at the end of each read, one export's included, because after a run the
    exports it wrote would otherwise read as ready again. While a row shows this message, the
    `exports` folder is watched too, and the row is back, with nothing read again, a second after
    its folder has gone;
  - an export that upgrades to the same folder as a ready one above it, as an archive left beside the folder
    extracted from it does: `Skipped: co Spring upgrades to the same folder`, naming the other by its file name.
    Only one of the two can be written, so only the first is ready. The row has no button, since the run writes the
    first and nothing is left to do. At the end of each read the window looks again, so the second's row is
    back once the first is no longer ready or goes to another folder.
- **Full or Midcup** is a combo at each row's right (in Files, at the block's head, where
  no column title names it, so its entries read Full export and Midcup export),
  prefilled with the name's guess. Its tooltip says what the two are, then what in the name
  decided the guess (`coverage_tag_chosen`'s `source`).
  - It is greyed on the name's tag when the name carries one, since the CLI refuses the other
    there, and its tooltip says to rename the old export to change it.
  - A pick reads that export again with `--coverage`, because the tag decides kits and settings
    too, not the output's name alone. Only its row shows as being read. Reading every export
    again would grey every combo after each pick, and a member may have a pick to make on
    each export. As with any read, the last run's outcomes, `Not written` among them, stay on the
    view until it ends.
  - It is greyed too while its export is read and during a run. Picks last the session.
  - The read and the run pass `--coverage` for an export only when the combo differs from the
    guess, so the report's `source` stays the guess's whenever the member left it alone.

  A referee export has no combo, and neither has one whose read was refused or stopped. An export whose upgraded
  folder is already in `exports`, or is also another export's, keeps its combo, because the other choice gives another folder
  name: a member who picked it by mistake can then pick the first again. The grid's column for it
  is titled **Export type** in the title row like the others, so it does not read as unused
  space on a row without the combo.
- **The detail window** is the Compiler's (`plans/team_compiler/gui.md` "GUI: the
  live-validating team grid", the detail window), opened and pinned by its rules. It opens
  when the pointer rests on a cell, a box, a label or a log line, a click pins it, and Esc
  closes it. A log line's click also outlines its cell or row. The cells, boxes and labels
  carry no tooltip of their own.
  - It shows the old paths a cell is read from and the path it is written to, its state, its
    findings, who wears a boots or gloves folder (and so whether it moves or stays shared),
    the list of what is left out for the count's cell, and **Open the old folder**, which opens
    the old export's folder whichever cell the window is on. On an export read
    without the save, the window of a boots or gloves cell says that the folder's ID gives it to
    that player.
  - It has no top box, since the upgrader has no 3D preview to keep the text below.
  - A label's window also offers **Copy messages**, the export's log lines.
  - A double-click opens the old path the cell is read from first: a folder, or a file's
    folder with the file selected. A label opens the old export's folder, and an archive
    export opens the archive's folder with the archive selected. On Linux nothing is selected, as
    with the Compiler's Open folder (`plans/team_compiler/gui.md`). The left-out count's cell
    stands for no one path, so a double-click on it does nothing.
  - A box of the Files look stands for its cells as a cell does. A pinned cell's pin shows on
    every box that acts for it, on the left and on the right, since a click on one of them
    unpins it. Where no box acts for it, the pin shows on every box that holds it.
- **A log line** is the Compiler's, `Severity - /team/ - code`, then ` at <the old path>`
  when the finding names one, and acts
  for its cell as there; the finding's own text is the window's.
- **The toolbar** is the Compiler's:
  - **The strip.** Before any run it gives the counts
    (`13 old exports · 8 ready · 1 with errors · 3 cannot be read · 2 with warnings`).
    After a run, until the next read or click on Upgrade, it gives the run's line and only the counts that line leaves out
    (`Upgrade finished in 00:18 · 7 written to exports · 2 with errors · 3 cannot be read ·
    2 with warnings`). It has no count of the ready exports, since those are the ones written, nor
    of the ones not written, since those are the ones with errors. When a run was cancelled or could
    not write a folder, only the rows show which ready exports were not written. During a run it
    reads `Upgrading · mm:ss · n of N exports`, n being the exports the run is done with, written or not. The status
    bar shows the same count while another tool is open. A click on Upgrade takes the run's line away because the
    exports that run wrote now say that their folder exists, and are counted under `cannot be read`. As in the Compiler,
    a click on `with errors` or `cannot be read` sets the log to Errors and one on
    `with warnings` sets it to Warnings. They are in the link blue only while the log is
    collapsed.
  - **The log** starts collapsed when, open, it would push some cells or boxes out of view,
    as the Compiler's does. This is decided once every export has been read: with no save found, a team export's
    row is one line until a save is picked, so deciding then would leave the log open over the full rows.
  - **Switch to the Compiler** stands left of Upgrade, always enabled but during a run. Once an
    upgrade has written an export it takes the accent colour, the view's one blue button, until the
    next run starts, because the upgraded exports are already in the Compiler's folder and
    it is the next step.
  - **Upgrade** is a split button. Its arrow, greyed during a run, opens a menu:
    - **Open old_exports folder** and **Open exports folder** create the folder first when it is
      missing, since a file manager asked for a missing folder opens another one instead. A folder
      that cannot be created is a line in the log.
    - **Copy report** puts every line of the log on the clipboard, whatever the log's filter is set
      to, for a member asking for help in the cup's thread.

    An export is **ready** when it has been read and the run would write it. So the read also runs the
    checks the run makes on its finished output (the spec's "Verification"), on the files it plans to write, and their
    findings stand on the row like any other: a missing logo is red before the run, on the Logo cell, or on the label
    when the export has no `Logo/`. A Warning that keeps the output from being written is ringed red too, as an
    Error is. We do not leave these checks to the run alone, because the window then called an export ready that
    the run refused. Only a fault of the disk or of a file being read can still stop a ready export.

    Upgrade is enabled once any export is ready,
    and during the run it reads Cancel. A change in `old_exports` disables it until the exports
    have been read again, because the run upgrades whatever the folder holds: half of an export
    still being copied in would land in `exports`, and that folder would then block the upgrade
    of the whole one. An export dropped on the window disables it until its copy ends, since the folder shows no
    change while a large archive is copied. While it is disabled its tooltip says why: the exports are still to be read,
    the Save field is empty and a team export is listed, a path is being typed in it, or none is ready. A ready referee export needs
    no save, yet beside a team export it waits for the field too, because the run would leave the
    team's out.
- **The run** upgrades every ready export through the command's own code, so the view
  upgrades nothing the command line would refuse. An export with an Error goes through it too, for the verdict that
  turns its cells `Not written`. One whose row is a message stays out: the run would read it again only to refuse
  it, and its row and the log already say why. The click first looks for every export's upgraded folder, so the
  exports an earlier run wrote say that it exists and stay out: a second click would otherwise show them as `Not
  written`, as if the first had failed. When none is left to upgrade, no run starts, and with the switch ticked no
  dialog opens. The run takes the exports in the grid's order
  and writes them one at a time ("CLI", Several exports at once), so the cells change down
  the grid as each export is written. It ends with the notice `Upgraded N exports`, carrying Open exports
  folder. A run that writes none ends with `No export upgraded: check the log`, in the
  error colour and with no action, as no folder holds anything new to open.
  - **Cancel** stops the run. Exports already written stay in `exports`, and one being
    written leaves nothing, by the upgrade's own staging (never a half-migrated output), unless the run was
    already at its last file: it is then upgraded as if Cancel had not been clicked.
    The strip then reads `Cancelled after 00:12 · 2 written to exports`, followed by the
    counts it gives after a run. The exports written keep their outcome, and Switch to the
    Compiler takes the accent once one was. An export stopped midway and those the run had not
    reached show as read again, since nothing of them reached `exports`. The log ends with
    `The run was cancelled`, without the line that gives a finished run's exit code, and no notice is
    published: the member chose the stop.
  - **A run that crashes** leaves the view as Cancel does, but the strip reads `Stopped after 00:12 · 2 written to
    exports`, the log ends with `Run stopped because it crashed`, and the notice, in the error colour with no
    action, is `The upgrade crashed: check the log`. `Upgraded 2 exports` would tell a member who is in another
    program that all is done.
  - The window's close during a run asks: `An upgrade is running`, with Cancel and close and
    Keep upgrading. After a Cancel it asks nothing and waits for the run to end.
- **Upgrading without the save asks first.** With the loose switch ticked, Upgrade opens a
  dialog before the run. The save is where the players' looks live (skin colour, build,
  strip style, the in-game faces) and the old exports hold none of it, so an upgrade
  without it carries none, and a compile of the result gives those players the default
  look. The dialog says that and the remedy (cancel, untick the switch, and pick the save the
  teams were made in). Its Upgrade stays disabled until `I understand the players' looks will be
  lost` is ticked, and also while the toolbar's would be, with the same tooltip: an export
  can be copied into `old_exports` behind the dialog. Cancel, Esc or a click outside returns to
  the view, the switch still ticked. It is asked on every
  such run, because each run's loss is its own. The CLI asks nothing: `--loose` is already
  the opt-in step 11 requires, and a prompt would stall a script.
- **A referee export** (its name's first word `refs`) takes no save: its row is read and
  written whatever the save field holds, and has no Full or Midcup combo.
  - In the Grid it has the two lines of the Compiler's referee row, a cell per referee slot: `01` to `23`,
    then `24` to `35` under `01` to `12`. The first line is named `Refs`, since a referee's folder is moved whole
    and not as a face, boots and gloves. Right of the slots stand `List` (`refs.txt`, or `Refs list.txt`, to `players.txt`),
    `Marker` (`ref_marker.dds`) and `Common`, and on the second line the count of what is left out.
  - Slots that share a folder have a cell each, and the window of each names them all. A slot the list
    leaves out is an empty square, as a team's missing player is.
  - In the Files look it has one box per referee folder that the list names, the upgraded one naming its slots, then the same
    team files. The other folders stand with what is left out.
- No settings section: the tool has no settings (step 6: it reads no teams list).

## Dependencies

What exists of this is in `spec/export_upgrader.md` "Dependencies". The optional glTF
conversion (step 13) uses `model_convert`'s `ir_to_gltf` path, which makes `model_convert` a
build dependency; the runtime `--convert-to-gltf` flag only determines whether that path is
executed.

## Acceptance

What exists of this is in `spec/export_upgrader.md` "Acceptance", whose rules (format, the
defaults a scenario naming no version or export takes, the test data) the scenarios below
follow. Step 13's scenarios are written with Phase 7.

**Several exports at once** ("CLI").

```
EU-CLI-11  GIVEN two of EU-CLI-01's /co/ exports, a third export of another team, and a save
                 holding /co/ but not that team
           WHEN `upgrade` names all three with that save
           THEN the two are written, each block under a line `Upgrading <its file name>`, the
                third's block ends with an `error:` line refusing it for its team, the last
                line is `Upgraded: 2. Not upgraded: 1.` and the exit code is 2; WHEN one export
                is named alone THEN no naming line and no tally are printed; GIVEN an unknown
                flag THEN exit 2 before any export is read; GIVEN a path that does not exist
                named between two exports THEN its block ends with its `error:` line, the two
                are written and the exit code is 2; GIVEN a clean export, one whose upgrade
                ends with an Error and a missing path THEN the tally reads `Upgraded: 1. Not
                upgraded: 2.` and the exit code is 2
EU-CLI-13  GIVEN a folder holding two old export folders, one named in capitals, an old
                 export `.zip` and a file that is neither
           WHEN `upgrade --all <the folder>` runs
           THEN the three exports are upgraded in the order of their names, letter case set
                aside, each under its naming line, the other file is passed over without a
                line and the tally counts three; GIVEN a folder holding one export THEN its
                naming line and the tally are still printed; GIVEN the folder also
                holding the staging folder an interrupted run left, `co Full -
                Spring.upgrading`, THEN it is passed over without a line and `co -
                Spring` is upgraded; GIVEN one of the folder's
                exports also named THEN it runs first, and its second turn is refused, its
                output folder existing; GIVEN a folder that is missing, is a file or holds no
                export, neither an export nor `--all`, or two exports named with a savefile
                that is no save THEN exit 2 and no export is read
EU-CLI-14  GIVEN two exports named, the first's output folder already there
           WHEN `upgrade` runs
           THEN the first's block ends with its `error:` line, the second is upgraded, the
                tally reads `Upgraded: 1. Not upgraded: 1.` and the exit code is 3
EU-CLI-15  GIVEN two exports named, the second of a team the save lacks
           WHEN `upgrade` runs with the progress line drawn
           THEN the line's exports counter reads 0/2 from its first frame and 2/2 at the end,
                the refused export counted as done; the first export's parts counter is
                drawn while it runs and gone from the last frame, the refused one having none;
                GIVEN instead exports whose upgrade stops before writing (a folder holding
                nothing an old export holds, a name that is no team, an archive that does not
                open, an archive whose Note does not read, a referee export with no
                `refs.txt` or an unreadable one) THEN each counts as done once
EU-CLI-17  GIVEN the output of EU-CLI-01's upgrade, which holds a `notes.txt` and, from the old
                export, a `Collars` folder, EU-REF-01's, and one that holds `Kits` alone
           WHEN each is upgraded, as a folder and as a .zip
           THEN `already_upgraded` is the only finding, nothing is written, and the
                exit code is 1; GIVEN an old export with a `Players` or `Kits` folder beside a folder
                only the old format has, or an old referee export with its folders in `Players` and
                its `refs.txt` THEN it is upgraded as any
```

**Phase 8 scope.** Phase 8 delivers the view ("GUI"). What a scenario observes is what a frame
draws, through the headless harness (the frame's AccessKit nodes and painted shapes; a dropped
path as egui's dropped-files input; a click as press and release frames), the output written,
and the notice published. `manual` marks only what needs a native dialog.

The inputs are Phase 6's fixtures, copied into an `old_exports` folder under the test's own
folder, with an `exports` folder beside it. The discovered save is one placed under a
Documents folder there.

What the upgrade writes is the Phase 6 scenarios'. These scenarios observe that the view
reaches the same code with the arguments shown and shows its report.

```
EU-GUI-01  GIVEN the selector at PES 21, EU-CLI-01's `co - Spring` export in old_exports and a PES 21
                 save holding /co/ under the test's Documents folder
           WHEN the view is drawn
           THEN the Save field holds the discovered save, the loose switch is off, the look is
                Files (one export), /co/'s block names its old and upgraded names, and once its
                reading ends every box is Ready and Upgrade is enabled; the Portraits cell
                reads how many player folders hold a portrait out of all of them (`2/3`); a
                finding under Portraits/ lands on the Portraits cell, not on the left-out
                cell; GIVEN no discovered save THEN the field is empty and Upgrade disabled
                until a save is picked or the loose switch ticked; WHEN the pointer rests on the
                disabled Upgrade THEN its tooltip gives the reason: the old exports are still
                to be read, the Save field is empty, or no old export is ready; GIVEN the Save field
                holding a flag (`--loose`) where the path goes, a referee export read with it, and a
                team export added since, WHEN Upgrade is clicked THEN no run starts and
                the log gives an Error line naming `--savefile`; GIVEN old_exports cannot be
                listed THEN Old export is named with `cannot be read`; GIVEN old_exports
                holding only a folder with no old export in it THEN its row is one message
                saying so and Upgrade stays disabled
EU-GUI-02  GIVEN EU-GUI-01's folder and save, the export's Other/ holding one file
           WHEN Upgrade is clicked
           THEN exports holds the folder `upgrade --savefile` writes (EU-ROOT's naming), the
                count cell reads `1 out` and its detail lists the Other/ file with
                leftover_dropped, the log shows the report's lines,
                the notice `Upgraded 1 export` with Open exports folder is published, and Switch
                to the Compiler takes the accent colour; WHEN that is clicked THEN the Compiler's
                view is active
EU-GUI-03  GIVEN five old exports, one of them /co/ whose Note holds EU-ROOT-06's unreadable colour entry
           WHEN the view is drawn and Upgrade clicked
           THEN the look is Grid, /co/'s Note cell is outlined red before the run, the other
                four are written, /co/ is not (its cells Not written, the Note's outline kept)
                and the log gives migration_not_clean for it; WHEN Files is picked THEN the same
                five show as maps and stay so with a sixth export added
EU-GUI-04  GIVEN two exports, one of a team the save does not hold, one whose upgraded folder
                 already exists in exports
           WHEN the view is drawn
           THEN each is one line in the error colour: the first's names the team and the Save
                field is red, its tooltip naming the team, and Browse… beside its message
                opens the same file picker as the Save field's, in the folder of the save found
                for the sidebar's PES version; the second's carries Open the existing folder beside
                its message; Upgrade is disabled; WHEN a save is picked THEN it fills the field, the
                exports are read with it, and it stays when another version is chosen; GIVEN the
                field's own save now holding the first's team WHEN it is picked again THEN the
                first is read and no longer refused; WHEN the
                picker is cancelled THEN nothing changes; WHEN the loose switch
                is ticked THEN the first is read and Upgrade is enabled, and choosing another
                version reads nothing again; WHILE a run goes THEN the Save
                field, both Browse buttons and the switch are disabled; WHEN the second's folder is
                removed from exports THEN its cells are back without a read; GIVEN two exports
                upgraded by a run WHEN the other tag is picked for one and it has been read again
                THEN the other's row says its folder exists
EU-GUI-23  GIVEN the old export `co Spring` and, beside it, the archive it was extracted from, `co Spring.zip`
           WHEN both have been read
           THEN the folder is ready and the archive's row is one line in the error colour, `Skipped: co Spring
                upgrades to the same folder`, with its Full or Midcup combo and no button; WHEN Midcup is picked
                for either THEN both are ready once it has been read, and WHEN Full is picked for it again THEN
                the archive's row is that line again; WHEN Upgrade is clicked THEN the folder is upgraded and the
                run's lines name the archive nowhere; GIVEN the folder with an Error THEN the archive is ready;
                GIVEN their upgraded folder already in exports THEN both rows say that it exists, and WHEN
                it is removed THEN the first is ready and the second skipped again, without a read
EU-GUI-18  GIVEN an export already in the UTW format in old_exports
           WHEN the view is drawn
           THEN its row is one line in the error colour that says so, with Move to exports; WHEN
                that is clicked THEN the export is in exports, unchanged, no longer in old_exports
                nor in the grid, and a notice says it was moved; GIVEN exports holding one of its
                name THEN nothing is moved, and a notice and a line in the log say why; WHILE a run
                goes THEN Move to exports is disabled
EU-GUI-21  GIVEN two team exports with no tag in their names, one with no Logo folder and one whose Logo folder holds no
                 logo
           WHEN they have been read
           THEN logo_missing stands on the first's label and on the second's Logo cell, the strip counts
                both with errors and Upgrade is disabled; WHEN Midcup is picked for the first THEN, once
                it has been read again, it has no such finding and Upgrade writes it; GIVEN an export
                whose player 05 has a file no player folder may hold THEN file_type_disallowed stands
                on that player's cell; GIVEN a texture that two of its kits share THEN kit_textures_inherited
                stands on the cell of each; GIVEN a Note with other notes THEN notes_found stands on the Note's cell;
                GIVEN a player whose settings leave a value out THEN settings_value_refused stands on his face
                cell, the label holding none
EU-GUI-05  GIVEN EU-GUI-01's folder, the loose switch ticked
           WHEN Upgrade is clicked
           THEN the loose dialog opens, saying what the players lose and how to keep it, and no
                run starts, its Upgrade disabled until its box is ticked; WHEN Cancel is clicked THEN the view is back, the switch still ticked;
                WHEN the box is ticked and the dialog's Upgrade clicked THEN the output is the
                one `upgrade --loose` writes for that export; GIVEN old_exports changed while the
                dialog is open THEN its Upgrade is disabled until the exports have been read
                again; WHEN the window of a boots cell is opened THEN it says the folder's ID gives
                them to its player, not that the save does
EU-GUI-06  GIVEN EU-GUI-01's folder, its name carrying no tag, and a second export beside it
           WHEN Midcup is picked in its combo
           THEN its row alone is read again, its label's window then names the Midcup output, and
                its cells show what `upgrade --coverage midcup` reports, and whether Upgrade is
                enabled follows from that; WHEN Upgrade is clicked THEN the output is that
                command's and the report's source is `flag`; GIVEN the combo left alone, or Full
                picked again after Midcup, THEN no --coverage is passed and the source is `default`;
                GIVEN an export whose name carries Midcup THEN its combo is greyed on Midcup; GIVEN
                one whose name says Additions THEN its combo starts on Midcup, and its tooltip says
                that word decided it; GIVEN Midcup picked for a second export while the first is
                read THEN the second is read next, and both keep their pick; GIVEN another save or
                exports folder after the pick, or no save until then, THEN the export is read with
                its pick; GIVEN a run in flight, or every export being read, THEN every combo is
                greyed; GIVEN a pick after a run THEN every row shows its read again once the picked
                export's ends
EU-GUI-07  GIVEN a referee export in old_exports and no save picked
           WHEN the view is drawn and Upgrade clicked
           THEN its row has no Full or Midcup combo, Upgrade is enabled, and the output is
                EU-REF-01's (its players.txt from refs.txt); GIVEN a team export beside it and a
                save that holds the team THEN each is written as its own command writes it; GIVEN
                the Save field holds a path that does not load THEN the referee export is still read
                and written, and the team's alone is left out, its line in the log naming the save
EU-GUI-17  GIVEN an old referee export whose refs.txt names 35 slots, one folder backing two of
                 them, with a ref_marker.dds, a Common folder and a Note
           WHEN the Grid is drawn
           THEN its row has two lines, a cell for each of the 35 slots, List, Marker and Common, and
                1 out; the window of each of the two slots names both, and every cell's window gives
                where it comes from and where it goes; WHEN Upgrade is clicked THEN every cell but
                the count's turns Upgraded; GIVEN a finding in the folder two slots share THEN it is
                on both cells; GIVEN a folder that refs.txt does not list THEN it counts once in the
                count's cell; GIVEN a refs.txt that leaves a slot out, or that is not UTF-8 and so
                gives none, THEN the place of each slot not given is an empty square; GIVEN a slot
                given twice THEN its cell is the first line's; GIVEN a slot whose folder is missing
                THEN its cell's window opens nothing; GIVEN the referees' folders at the export's
                root and not in Players THEN the cells are the same; GIVEN the export as an archive
                THEN a cell's window selects the archive
EU-GUI-19  GIVEN EU-GUI-17's export
           WHEN Files is picked
           THEN each referee folder that refs.txt lists is one box on each side, the two slots named in one; GIVEN
                two folders that it does not list THEN each is a box that leads to Not carried
EU-GUI-08  GIVEN EU-GUI-03's five exports and the upgrade in flight
           WHEN Cancel is clicked
           THEN the run stops, every export exports holds is whole (as its own `upgrade` writes
                it) and none is partial, the log ends `The run was cancelled`, no line of it says that
                the run finished, and no notice is published; GIVEN another tool's view active and the window's close requested
                during a run THEN the Export upgrader's view is active with the close
                prompt, `An upgrade is running`, offering Cancel and close and Keep upgrading
                and asking the shell nothing yet; WHEN Keep upgrading is clicked THEN the
                prompt closes, nothing is cancelled and the next close ask shows it again;
                WHEN Escape is pressed THEN the prompt closes and nothing is cancelled; WHEN
                Cancel and close is clicked THEN the run is cancelled and the shell is asked
                to close once, when the run ends, and a second run's end asks nothing more;
                WHEN Cancel and close is clicked too late to stop the run THEN the run ends as
                a finished one and the window still closes once it ends; WHEN the run ends
                with the prompt unanswered THEN the prompt closes, no close is asked and the
                window stays; WHEN the close is requested after Cancel was clicked THEN no
                prompt is drawn and the shell is asked to close once, when the run ends;
                GIVEN a run in flight with no close asked THEN no prompt is
                drawn; WHEN Cancel is clicked too late to stop the run THEN the run ends as a
                finished run, its notice is published and the log has no cancelled line; WHEN
                a cancelled run wrote nothing THEN the strip reads `0 written to exports` and
                Switch to the Compiler takes no accent; WHEN Cancel is pressed and the run
                ends on its own before the release THEN the release, on the button now reading
                Upgrade, starts no upgrade
EU-GUI-09  GIVEN an empty old_exports, whose view shows its path and the drop's invitation
           WHEN a folder and a .7z, each an old export, are dropped on the view
           THEN the strip names each while it is copied, a notice says each was copied, and both
                are listed and read, the originals untouched; WHEN they are dropped again THEN
                nothing is copied, and a notice and a log line name each; WHEN a .txt is dropped
                THEN it is refused the same way; GIVEN old_exports is missing THEN dropping an
                export makes it, and dropping a .txt does not; GIVEN it cannot be made THEN the drop
                fails, a notice and a log line giving the system's reason; GIVEN an upgrade in flight
                THEN the copy goes on, and the strip shows the upgrade's line; WHEN files are dragged
                over the window THEN the list's area is outlined, the legend left out
EU-GUI-10  manual  GIVEN the view open
                   WHEN the Save field's Browse button is clicked
                   THEN the native picker opens in the selected version's save folder and the
                        picked file fills the field
EU-GUI-11  GIVEN EU-GUI-03's exports, one with an Error on its Note
           WHEN the pointer rests on a cell, a Files box, the label or a log
                line THEN the detail window opens on it — a box's and a log
                line's on its cell —
                as the Compiler's does (TC-GUI-09, TC-GUI-15), and a click
                pins it as there (TC-GUI-24); WHEN Esc is pressed THEN the
                window closes; GIVEN a read export THEN a face cell's window
                is titled for its face, shows `Ready`, From the face folder,
                with `: empty` after one that holds no file,
                and To the player folder, and paints no top box; the label's
                window's From is the old export and its To the output's
                folder; GIVEN an export not yet read THEN its label's window
                says `Not read yet`, never `Unchecked`; GIVEN one upgraded with
                a Warning THEN its label's window says `Upgraded with
                warnings`, as the legend does; GIVEN an export that
                cannot be read, with no finding to say why, THEN its label's
                window gives the row's message in the error colour, under
                `Error`; GIVEN the export
                with the Error THEN the window of each of its cells but the
                label's says `An export with an Error is not written: fix
                the red cell first`, and neither the label's window nor a
                clean export's cell's says it; GIVEN an archive export THEN
                its label's window says the archive was extracted to read
                it, a folder export's label's window saying the folder
                alone; GIVEN a kit cell THEN its window's From lists the
                kit's own inputs in order, the Note's colors line only when
                the Note gives the kit one, and its To is the kit's folder;
                GIVEN the Note, Logo, Common, Collar and portraits cells
                THEN each window's From is the old path it is read from and
                its To the path or paths it is written to; WHEN a finding's
                code is clicked in a window THEN the help opens at that
                finding's message; a label's window offers Copy messages
                when the export has log lines, which puts them on the
                clipboard, and offers none when it has none; WHEN an Error
                log line is clicked THEN its cell is outlined and its window
                pinned, and an Info line's click leaves the pin and the
                outline as they were
EU-GUI-12  GIVEN the strip's counts with the log collapsed
           WHEN `cannot be read` is clicked
           THEN the log opens on Errors; the counts are in the link blue while the log is
                collapsed and in the strip's grey while it is open
EU-GUI-13  GIVEN a /co/ export in old_exports holding kits, boots and gloves folders its
                 players wear, a portrait and files the upgrade leaves out, on a PES 21 save
                 holding /co/
           WHEN its read ends THEN a boots or gloves folder has a cell with its four-digit
                ID under each player who wears it, a finding on the folder marks each of
                those cells, one that names a wearer (wearer_by_name) marks his alone,
                and a folder nobody wears counts in the left-out cell; WHEN
                a kit cell's window is opened THEN its From lists that kit's own inputs
                and no other kit's: a texture two of its fields name shows once,
                and one moved to Kits/all/ because every kit shares it still shows, with
                `: shared` after it, while To names Kits/all after the kit's own folder; a kit
                file that cannot be read shows in its kit's From, and a kit of which nothing is
                written has no To; WHEN the
                window of a boots or gloves folder one player wears is opened THEN To is his
                player folder, with a sentence saying the folder moves into it, unless his
                folder already holds one of its files with other bytes: then the folder stays
                shared, To is the link in his folder, and the sentence says so; a worn folder
                holding no model has no To, though its wearer's face folder is still copied;
                one whose files his folder already holds byte for byte merges with nothing
                copied, its To still his folder; WHEN the window of a folder two players wear is opened
                THEN it stays shared, each wearer's window showing From the folder, To the
                link in that wearer's folder, and the sentence naming both wearers; WHEN the
                window of a folder that the upgrade paired with its wearer is opened THEN the
                sentence says that he wears another ID in the save; WHEN the
                Portraits cell's window is opened THEN it has no To until a Portraits/ write
                is planned, then To `Portraits`; WHEN the left-out cell's window is opened
                THEN it lists each left-out path and says they are not carried, and a
                double-click on it opens nothing
EU-GUI-14  GIVEN a /co/ export in old_exports holding its players' face
                 folders, a worn boots folder and collars, kit configs and
                 textures and its Note, on a PES 21 save holding /co/
           WHEN a cell of the folder export that stands for an old path is
                double-clicked THEN the old path it is read from first opens:
                a folder, or a file shown selected in its folder; WHEN a kit
                cell of the folder export is double-clicked THEN its first
                input's file is selected, or the Note where the Note alone
                gives the kit; WHEN the folder export's label is
                double-clicked THEN the old export's own folder opens; WHEN the
                window's Open the old folder is clicked THEN the old
                export's folder opens, not the cell's own path; WHEN a
                player cell with no face folder is double-clicked THEN
                nothing opens; GIVEN the same export as an archive in the
                folder's place WHEN a face or kit cell, or the label, is
                double-clicked THEN the archive is selected; WHEN a player
                cell with no face folder is double-clicked THEN nothing opens;
                GIVEN the folder export's content inside one more folder, and its face
                folders in a Faces inside Faces, WHEN a cell is double-clicked
                THEN the path that opens has those folders in it
EU-GUI-15  GIVEN two old exports, both Ready, and an upgrade in flight
           WHEN the run has written the first, the second still being read
           THEN the first one's label shows Upgraded while the run still goes, and the
                second's keeps Ready, and the strip counts 1 of 2 exports, showing nothing beside
                that line, as the status bar does once another tool is open; WHEN a run has ended and
                every export is clean THEN one line, `Upgrade finished in` with the time, stands alone
                in the strip; GIVEN another tool's view
                active THEN the upgrade's elapsed time in the status bar and the window title still moves
                every second
EU-GUI-16  GIVEN the view open on old_exports holding one export, read
           WHEN an export is copied in and the folder has then been quiet for a second
           THEN every export is read again and the new one has its row, Upgrade disabled from the
                copy's start until that read ends; WHEN another exports folder is set THEN
                every export is read again and its label's window names that folder; WHEN an
                export is deleted THEN a second later its row and its log lines go; WHEN the last one is
                deleted THEN the list reads No old exports found, the strip shows no count and
                Upgrade is disabled; WHEN old_exports itself is deleted and later made again with an
                export in it THEN that export has its row; WHEN the folder changes again while a
                read runs THEN another read follows it; GIVEN a referee export read, and
                old_exports gone since, or given a team export that the window has not listed while
                the Save field is empty, WHEN Upgrade is clicked THEN no
                run starts and the log gives an Error line saying why; GIVEN a team export that the window has
                not listed while the field holds a save WHEN Upgrade is clicked THEN the run takes it too, and
                each listed export's row still shows its own outcome; GIVEN an upgrade in flight
                WHEN the folder changes
                THEN the read waits for the upgrade's end; WHEN another PES version is selected
                THEN the Save field keeps the upgrade's save and no read starts until its end
EU-GUI-24  GIVEN two old exports, both ready
           WHEN Upgrade is clicked, and clicked again once both have been written
           THEN no second run starts, each row says that its upgraded folder exists, the strip reads `2 old
                exports · 2 cannot be read`, and Upgrade is disabled; GIVEN a first run cancelled after
                the first export WHEN Upgrade is clicked again THEN the run takes the second alone, and
                the first's row says that its folder exists; GIVEN the switch
                ticked and both written WHEN Upgrade is clicked THEN no dialog opens; GIVEN the switch ticked, one
                export ready and the dialog open WHEN that export's upgraded folder is made meanwhile and the
                dialog's Upgrade clicked THEN the dialog closes, no run starts and Upgrade is disabled;
                GIVEN an export that its errors kept from being written, and the other written, WHEN
                Upgrade is clicked again THEN no run starts and the first's row keeps its error colour
EU-GUI-25  GIVEN a team export read with the save in the Save field
           WHEN another path is typed in the field
           THEN nothing is read while it is typed, and Upgrade is disabled, its tooltip saying to press Enter
                in the Save field first; GIVEN a team that the save read last does not hold THEN the field's
                tooltip names it, but not while another path is typed or read; WHEN Enter is pressed,
                or the field is left, THEN every export is read with that path; GIVEN a team that the
                field's save does not hold WHEN that file is replaced by a save that holds it THEN a
                second later the exports are read again and its row is no longer
                refused; WHEN another file beside the save changes THEN nothing is read; WHEN the save changes
                during a run THEN the exports are read again only once the run has ended
EU-GUI-26  GIVEN a run of two exports that crashes once the first is written
           THEN the notice is `The upgrade crashed: check the log` in the error colour, with no action; the strip
                reads `Stopped after` with the time and `1 written to exports`, the log ends with `Run stopped
                because it crashed`, the first export shows Upgraded and the second Ready, and Switch to the
                Compiler takes the accent
EU-GUI-20  GIVEN neither old_exports nor the exports folder there
           WHEN the arrow of the Upgrade button is clicked
           THEN a menu opens above it with Open old_exports folder, Open exports folder and Copy
                report; WHEN either folder is picked THEN it is created and opens in the file
                manager, and the menu closes; GIVEN the folder already there THEN it opens as it is;
                GIVEN a folder that cannot be created THEN nothing opens and a line in the log says
                why; GIVEN the log's filter set to Errors WHEN Copy report is picked THEN the
                clipboard holds every line of the log; WHEN an entry is picked with the keyboard
                THEN the menu closes too; WHEN the pointer rests on the arrow THEN its tooltip
                says what the menu holds; GIVEN an upgrade in flight THEN the arrow is disabled
                and keeps its tooltip
EU-GUI-22  GIVEN more old exports than the window shows with the log open, in either look
           WHEN their first read ends
           THEN the log is collapsed; WHEN the member opens it THEN it stays open; GIVEN exports
                that all fit with the log open THEN it is never collapsed by itself; GIVEN no save found, so
                that their rows are one line each and all fit, WHEN a save is picked and they have been read
                THEN the log is collapsed
```

**0.0.2-ux1 scope.** The progress line ("CLI"). Observed through the console printer's
counters with the line drawn (the console's own test harness), on EU-CLI-01's export.

```
EU-CLI-12  GIVEN EU-CLI-01's /co/ export and its save
           WHEN `upgrade` runs with the progress line drawn
           THEN the line's exports counter reads 0/1 from the first event and 1/1 after the
                output's validation, never a total of 2; its parts counter appears once the
                files are planned, its total the number of files the output holds, and
                reaches it; the finding lines on stdout are those of a run without the line
```

**0.0.2-logo scope.** `logo_missing` from the shared validation (above, "What it does").

```
EU-MDL-43  GIVEN an old export "co - Spring" with faces, kits and no Logo folder, on a PES 21
                save, one of its players with no portrait
           WHEN it is upgraded, then upgraded again with --coverage midcup
           THEN the first run reports logo_missing (Error) on "co Full - Spring", writes
                nothing and ends migration_not_clean with exit code 1; the second writes
                "co Midcup - Spring" with no logo file, reports no portrait_missing and ends
                migration_clean; GIVEN a Logo folder added THEN a run as Full reports
                portrait_missing (Warning) on that player, writes "co Full - Spring" and ends
                migration_clean; WHEN it is upgraded with --loose THEN portrait_missing is
                reported when its models are .fmdl files, and not when they are .model files
```
