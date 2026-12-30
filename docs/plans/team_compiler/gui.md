# Unlimited Tool Works: Compiler plan: GUI grid

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

Part of the [Compiler plan](README.md). Section headings are unchanged from the single-file plan, so an existing pointer to a section still names it; only the file part of the pointer changed.

## GUI: the live-validating team grid

The primary view is a grid where **each aesthetics export is a row**, keyed internally by the
export's file name (a folder's name, an archive's with its extension), which a run's
`ExportStarted` names it by too, rather than by an `ExportId`, which restarts with each run,
or by its display name, which a folder and an archive of one stem share. From the left, a row
holds the team name label, the team ID cell, one cell per player at a fixed position by
number, the portraits cell, then one cell per kit:

```
/aa/   [714]   [01][02][03][04][··][··][··][··]   [ 3/4 ]   [GK][K1][K2]
/bb/   [???]   [01][02][03][04][05][06][07][08]   [ 8/8 ]   [GK][K1]
/cc/   [809]   [01][··][03][··][05][··][··][··]   [ 0/3 ]   [GK]
```

The grid is drawn by `libs/export_grid`, which the Export upgrader's Grid look draws too
(`plans/export_upgrader.md` "GUI"). The lib draws the rows a tool hands it: labels, lines of
cells at fixed positions, their states and messages, the legend and the detail window. It reads no export and runs no check: each tool maps its own results to
rows, the Compiler its check's findings and the upgrader its run's folders. It is a lib, not
part of this crate, because a tool crate never depends on another, and two copies of one grid
would drift apart.

- **Team name label**: fixed-width left column with the canonical `/xx/` `team_name` (the
  export's display name when its name starts with no team name); its detail
  window shows the complete `export_display_name` and resolved identity. The label doubles as the **cell
  for export-scoped and non-slot task messages**: shared model folders, Logo, Common, Collars,
  RefMarker, and root-artifact scopes have no cells of their own, and neither has a player folder
  whose name claims no slot (`15_Snuffy`, `player_folder_number_invalid`), so their status and
  messages roll up here. For example, an orphaned shared folder (`shared_folder_orphaned`) turns
  the label amber, with the details in its window.
- **Team ID cell**: between the team name and the first player column, showing the ID resolved from
  `teams_list.txt`. When the team is not on the teams list (`team_name_unknown`), the cell turns
  **red and editable**: the user types an ID and confirms with Enter, and the ID is **written to the
  teams list**, the successor to Red's interactive prompt.

  The entry is validated on confirm: numeric and in the 701–920 range (violations keep the cell
  red with the reason in the tooltip). A valid entry then tests the data folder with a write, as
  the draft's `confirmId` does, before any question: a folder that refuses keeps the cell red with
  `teams_list_read_only` in its tooltip at once, so no one is asked to reassign an ID the folder
  will not take. An ID **already assigned to another team** asks for
  confirmation before overwriting the old entry: the row's cells give way to the question
  ("{id} is in use by {team}; reassign?") with Yes and No beside it, after any message the row
  already shows ("Full or Midcup?", "Old export format"), and No brings the cells back with the
  typed ID kept. A change to a setting the check reads (not the theme, say) takes an open
  question away, as it closes a dialog.
  This is the same overwrite flow Red's prompt offered, kept because its purpose is correcting
  a stale teams list.

  After the write, the exports of the team that gained the ID and of the one that lost it are
  checked again ("Kept results" below), so the team that lost it turns red at once. While a row
  is being checked, its ID cell takes the Checking colours, in Sizes as in Status, and offers no
  field: it shows what the last check read, so a team that was just given its ID still reads
  `???` until its new row comes. While a run goes, an ID is written at once and checked at the run's end:
  until then its row is drawn as being checked, which no other row is during a run. An ID entered just before
  the run started is treated the same. The other rows keep their fields. An ID typed there is judged
  against the teams list as its file holds it then, or one just given to another team would look
  free and be taken without the reassign question.
  If the write fails, because the data directory is not writable or the file is not a teams list, the
  cell reverts and stays red with `teams_list_read_only` in its tooltip. There is no elevation
  path (see `spec/team_compiler/pipeline.md` "Resolved decisions", "Teams list").
- **Untagged export**: a team export with neither `Full` nor `Midcup` right after the team
  name (`export_tag_missing`) is not compiled and has no player to show, so its row holds two
  buttons, **Full** and **Midcup**, where its player cells would be: no space is reserved for
  them on other rows. A click renames the export's folder or archive, putting the tag right
  after the team name, in place of a `Full` or `Midcup` later in the name (`b Spring Full`
  becomes `b Full Spring`), and the row revalidates like after any rename. Each button's tooltip
  shows the name it gives. When something in the exports folder already has that name, nothing
  is renamed and the log says so, as it does for any rename the system refuses.
- **Player cells**: one per player, labeled with the player number (`01`–`23`, from the folder name
  or the root `players.txt`). The columns are **fixed positions 01–23**: a player without a folder
  in the export leaves a faint empty square with no number in its column, so columns always align
  across rows by number: missing players are visible at a glance.
- **Portraits cell**: right of the players, a wide cell counting the players that have a
  portrait (`3/4`). Referee rows have none.
- **Referee rows**: 35 fixed positions, one per referee slot: `01`–`23` on the row's first
  line, `24`–`35` on a second line under `01`–`12`. Each slot listed in `players.txt` gets a
  cell, and slots backed by the same model folder share its status (the detail window names
  the folder, making the repetition visible).
- **Kit cells**: one per kit. The `Kits/` folder has one subfolder per kit (containing
  `config.toml`, `colors.txt`, and that kit's textures), which gives the per-kit cell
  granularity naturally. `all/` is not a kit and gets no cell: its effect shows in the kit
  cells' detail windows, which name the folder (`p1 - Lakers`) and the stems inherited from `all/`.

  Kit cells use a separate fixed-slot loop (`GK`, then `K1`–`K9`) following the same
  reserve-every-position rule as player cells. They use the same square shape and are
  separated from the player group by a small gap. Color carries status; the label carries
  identity.

  Once a kit's menu colors are known, the cell additionally shows its **menu icon's pattern**,
  drawn as a strip along the cell's foot, under the label, which moves to the cell's top. That
  is the `icon_<N>` marker's pattern rendered by `color_tools` in pattern-only mode: a flat
  two-color swatch stretched over the strip, no shirt silhouette, which wouldn't read at cell
  size. The icon and the two colors come from:

  - the kit's folder, when the check keeps the kit and its `colors.txt` lists two colors. A pair
    listed after a compile therefore shows at once, before the next one;
  - else the entry the last compile left for the kit in the team's `UniColor.bin` record, kept as
    long as the compile's other outcomes. It holds the colors taken from the texture, or the
    installed ones a `Midcup` kit without `colors.txt` keeps;
  - for a kit the compile failed, that entry even when `colors.txt` lists two colors, since the
    listed pair was not written;
  - for a kit the check drops from an export that still compiles, the entry a compile would build
    on, the installed one or the bundled one (`spec/team_compiler/pipeline.md` "Bins accumulation"),
    or, when that holds none, the one the last compile left.

  A kit with none of these has no strip. Neither has one whose entry holds an icon number past 23,
  which an installed file can carry and no pattern stands for.

  This is the kit colors' proof-of-life: a row of identical all-black miniatures exposes a lazy
  set of `colors.txt` files at a glance, and a derived-color miniature shows exactly what the
  extraction fallback picked before anything ships.
- **Task-to-cell mapping**: player model and portrait tasks update every mapped player/referee
  slot cell. Kit tasks update their kit cell. Logo/Common/Collar/RefMarker/root-artifact work
  updates the team/ref row label. Run/output failures appear in the run strip and log, and
  every cell returns to its check state ("Cell states" below).
- **The detail window** shows one cell (a player, the portraits, a kit, or a team label for its
  export's own messages): its folder, its state (`Checking` while its row is being checked, unless the cell
  holds a compile's outcome), and each message with the file, folder or roster line it is about when it names one, and the catalog's When and Effect texts (their
  backticked words in the monospace font, as code), then, for a finding with one obvious fix, the
  rename that fixes it ("Row actions", below). At the window's bottom is Open folder, when the cell has a
  folder to open. Its title
  bar names the team and the cell (`/co/ 03`); for a cell alone in its group, such as the
  portraits, the team and the group (`/co/ portraits`); for a team label, the team alone
  (`/co/`). When the messages are too many for
  the screen, the window stops at the screen's edge with its buttons in view, and the
  messages scroll inside it. The cells
  carry no tooltip of their own; the ID cell and the buttons keep theirs.

  A team label's window also offers **Copy messages** when the export has a Warning or an
  Error. It puts the export's log lines on the clipboard, as the log prints them (its Infos
  too), and reads "Copied" for a moment. Some organizers tell a member what is wrong with
  their export rather than fixing it themselves, and this gives them the text to send.
  **Copy report** would put the whole run's lines on the clipboard, which they would have to
  cut down to the one export. An export with Infos alone does not offer it: every export the
  check identifies carries the Info `export_identified`, so a clean export would copy that
  line alone, with nothing in it for a member to fix.

  The window opens on a box the 3D preview's size. The box is there on every cell, so the
  text under it stays in place as the window moves between cells. What it holds depends on
  the cell:
  - a player: his 3D preview (Future Features), with his portrait in the bottom-left corner
    when he has one (in his folder or in `Portraits/`, the one the compile packs) and the
    export's logo in the bottom-right one, each the size of a portraits tile; until the
    preview is built, the box holds those two alone;
  - a kit: its main texture (`kit.dds`), fitted inside the box;
  - the portraits: every portrait the compile packs, as a 6 × 4 grid in slot order (01 to
    23), the export's logo in the last tile, at the bottom right, so 23 portraits and the
    logo fill the 24 tiles. A slot's tile shows its player's own portrait, else the slot's
    file in `Portraits/`, which also fills a slot no player folder backs (the cell's count
    still counts players alone); a slot with neither leaves its tile empty;
  - a team label: the export's logo (its root `logo*` texture), fitted inside the box.
  A picture fitted inside the box is shrunk to fit, never enlarged: a small logo stands at
  its own size, as it would blur if enlarged. A tile's picture (a portrait, or the logo in a
  tile or a corner) fills its tile either way, its shape kept.
  Portraits and logos keep their transparency: each is drawn straight on the box's
  background, with no tile or frame behind it, so a crest or a cut-out portrait shows its
  own shape rather than a square. An export with no logo shows "No logo" where the logo
  would be. In a referee export, the marker texture (`ref_marker.dds`) takes the logo's place
  in the window, because the marker is the emblem the referees wear in game, while a referee
  export's logo, portraits and kits reach no output: a referee row with no marker shows "No
  logo", and none of its portraits or kit textures. The pictures are the files the compile
  packs, taken from the export's listing when the check dropped the whole export, so a member still sees what it holds. A
  `.zip` export's pictures are read from the archive, each from its own entry, since a zip
  unpacks one entry without the rest. A `.7z` export's boxes stay empty until its deep check
  ends, which keeps its pictures with its row ("Live validation" below, "Discard-and-re-read"). One that is never
  unpacked, a disabled one for example, keeps them empty.
  - **Hover** opens it on the cell under the pointer, and leaving the cell closes it. It opens
    after 0.15 s, and then follows the pointer from cell to cell with no delay. That is
    longer than the sidebar's 0.1 s, so a pointer crossing the grid does not flash a window
    the size of the 3D preview over every cell it passes.
  - **A click pins it**: a pin shows on the cell and in the window's title bar, and the window
    stays open on that cell, with its buttons usable, and dragging its title bar moves it.
    Scrolled under the grid's title row, the cell's pin is covered with the cell.
    While a cell is pinned, hovering another opens nothing, so the pointer can cross the grid
    to the window. A click on the pinned cell, on the window's pin or on the grid's empty
    space unpins it; a click on another cell pins that one. After a click that unpins, the
    cell opens no window on hover until the pointer leaves it: egui reports it hovered on the
    next frame, which would open the window the click just closed.
  - **Esc** closes the window, pinned or not, as a click that unpins does.
  - **A double-click** opens the cell's folder in the file manager (for an archive export, the
    folder holding it, the archive selected as Open folder selects a file), and leaves the pin as it was before it.
    The portraits cell's folder is the export's `Portraits/` when it has one. Most exports have
    none and keep each portrait in its player's folder, so the cell has no folder, and the
    window reads "Portraits in the player folders" where the folder would be. In a folder
    export a double-click on it then does nothing and the window shows no Open folder; in an
    archive export both still open the folder holding the archive, as on every cell. A
    finding about such a
    portrait is on its player's cell, which opens his folder.
  - **Where it opens**: where the member last left it (at first at the grid's top right, 8
    points inside the main window's right edge, its top just under the title row, so the
    column names stay in view), not beside the cell, because a window sized for the 3D preview
    is too big to follow the pointer. In a main window wider than the default, that place is in
    the room beside the centred grid, and the detail window covers no cell once that room is
    wide enough. While unpinned it lets the pointer through, so a cell under it can still be
    hovered.
- **A message's log line** is `Severity - /team/ - code`, headed by its row's label (the
  export's display name when it has no team), then ` at ` and the file, folder or roster line
  it is about when the finding names one, then its context fields when it has any, then what
  it left out when it dropped something (the
  line's whole format: `core/architecture.md`, "Event system"). A run's finding about an
  export the grid has no row for yet has no label to take, so its file name heads it
  (`Severity - <file name> - code`), and a finding about no export is `Severity - code` and
  the rest. Past its head it is the console's line, whose own head stays `- <file name>:
  Severity `. We do not give the console the window's head, because the console has no row
  beside its lines: the file name is what tells two exports of one team apart there (a
  folder and an archive with one stem, a team's Full and Midcup exports), and the library
  parity scripts read an export's variant from it. The catalog's text, a paragraph, is the
  window's and the help's, which the code links to.

  A line acts for its cell (the team label for an export's own message). Hovering it opens
  the cell's window as hovering the cell does, under the same rules. A click on a warning or
  error line outlines the cell, scrolls it into view and pins its window; a second click on
  the line unpins the window and keeps the outline. An info line takes no click: it names
  nothing to fix, so the outline stays where the member put it.
- **A click that is refused** adds its line to the log and shows an error notice with the same text,
  since the log may be collapsed. That goes for a row's button, a finding's **Rename**, **Upgrade
  DpFileList**, **Open output folder**, and a game or a restart as administrator that cannot start: where
  this plan or `pipeline.md` gives one of these a line in the log, the notice comes with it.
- One row per team bounds the row count (~50), so no virtualization is needed; direct egui rendering
  suffices.

### Sizes and sorting

The legend's row ends, at its right, with what the cells show, the unit and the rows' order,
whether the legend is folded or not:

- **Status | Sizes.** Status is the cell states above. Sizes colours each cell by its size,
  green to red, so an organizer sees which export or player is heavy before the DLC grows.
  A cell not read yet keeps the unchecked colour, while one an earlier check measured keeps its
  size's colour through the next check, and a kit's cell its menu icon. In Sizes the warning and error rings and
  the dashed blocked look are not drawn: red means large and nothing else, and Status is a
  click away.
- **What a cell measures.** A player cell measures his folder plus the shared `Faces/`,
  `Boots/` and `Gloves/` folders he links to, since the compile copies those into his files:
  a player split over several folders shows his whole weight. A kit cell measures its folder
  plus what it takes from `all/`, the portraits cell its portraits, and a team label its whole
  export. In an export the check refuses, whose links are never resolved, a player or a kit cell
  measures its own folder alone.
- **The scale.** Each kind has three fixed thresholds: green up to the first, amber at the
  second, red from the third, blended on a log scale between. They are players 10, 20 and
  32 MB, kits 6, 10 and 16 MB, portraits 1, 2 and 4 MB, and exports 150, 300 and 500 MB, a MB
  being 1,048,576 bytes as the file managers members use count it. In Sizes the legend shows all
  four kinds' thresholds in place of the states.

  The thresholds come from a census of the exports on the maintainer's PC (2026-11-22): 828
  player totals in 36 upgraded VGL exports had a median of 7.8 MB, p75 12.4 and p90 18.9; their
  164 kits clustered at 5.3 MB; 117 exports had a median of 123 MB and p75 235 MB. An
  export's green ends at 150 MB, near the median, because 250 MB is already large for an
  export. A player's thresholds keep the same proportions to his red end, 32 MB, as an
  export's keep to its 500 MB. The red ends are
  the 4cc rules page's own (a model folder over 32 MB, an export over 500 MB, "unless it
  is absolutely required"). Fixed thresholds, not a scale relative to the folder's largest,
  because a relative scale paints someone red in a cup where every export is fine.
- **Disk | VRAM**, always shown and enabled only in Sizes: the controls are right-aligned,
  so a pair appearing on a click on Sizes would push the toggle out from under the pointer.
  Disabled, it is drawn as the Save editor's disabled formation picker: the chosen unit as a
  disabled button, not on the selection's blue, the other in the disabled grey.
  Disk is the files' size. VRAM is what the textures and
  models take in the game's video memory, read from headers at check time with no compile:
  - a DDS takes its payload;
  - an FTEX takes its levels' unpacked size, which its level records hold: its levels are
    zlib-packed on disk, and the game unpacks them into the block-compressed texture;
  - a DDS or an FTEX with a `_mips_alpha` list or `_mip` files counts as any other, although the
    texture that the compile writes can take more, in another format or with more levels;
  - a WESYS-wrapped file takes its unpacked length (the wrapper's header holds it);
  - a texture in a picture format (a PNG, a JPEG, or another the compile accepts) takes the
    DDS the compile makes of it, with its mips: always DXT5 for a normal map, a portrait or a
    texture with a `_mips_alpha` list; for any other, DXT1 when its header shows no alpha (no
    alpha channel, nor a PNG's `tRNS`), else DXT5, which a compile corrects unless a `_mip` file
    gives one of its levels;
  - a `_mip` file beside its texture takes nothing, since the game loads only the texture whose
    level it gives (`pipeline.md` "3. Per-model-folder parallel steps (rayon)"); one with no such texture
    beside it, or whose suffix is refused, counts as a texture. The level file's transparency is not read, so a picture
    without alpha counts as DXT1 even when a transparent level file makes it a DXT5;
  - any other file takes its size on disk.

  The compile, without BC7, picks DXT1 for such a picture whose pixels are all opaque
  (`dds_convert`'s codec choice), which only a full decode tells, too slow for a check. So it
  counts as DXT5, the most it can take, until a compile started from the window has converted
  it, and then takes the size of the texture made of it. The window remembers those sizes by
  each picture's content until the app closes, so a picture changed since counts as DXT5 again.
  It keeps none of a picture that has `_mip` files or a `_mips_alpha` list, since they can make a
  DXT5 of a picture that is a DXT1 without them. Nor does such a picture take the size kept of the
  same picture without them.
  A `.7z` export, read shallowly, has no VRAM size until its deep check. One set of thresholds
  serves both units, because today's exports ship DDS textures, whose VRAM size equals their
  payload on disk (the census: VRAM over disk 1.00 to 1.01 on 75 exports).
- **Sort**, in either colouring: Folder order, Errors first (an Error, then a Warning, then
  the rest), Largest export and Largest player (the export with the heaviest player first),
  in the unit chosen. Rows equal under the sort keep the folder's order. A row that asks about
  its team's ID keeps its place while it asks, so that the question shows where the member typed.
- **The window in Sizes** adds the cell's size on disk and in VRAM, the shared folders a
  player's total takes in, and the five largest files. The VRAM size notes the textures counted
  as DXT5 until a compile, and reads `not measured` while it is unknown. A label's window lists
  the five largest players instead, since that is what to shrink first; a player folder that
  serves several players is listed once. A file of the cell's own folder is named by its path in
  it, any other by its path in the export. A size too small to round to 0.1 MB reads
  `under 0.1 MB`, never `0.0 MB`.
- **The strip in Sizes** adds the exports' total in the chosen unit (`2.5 GB on disk`),
  `at least` while any export is not measured. An export that is off is left out, since the
  game never loads it, and so is the whole total while no export is measured.

### Row actions

What a member does about a row, from the row itself. Every action that writes into the
exports folder is a rename, a marker or a copy the member asks for by a click; nothing is
changed on its own. The buttons a row holds itself (**Enable**, **Disable**, **Move to unused**)
sit in the grid's last column, right of the kits, titled **Actions** in the title row like the
other columns, so on the rows with none the column reads as theirs, not as unused space.

A row's button that changes the exports folder (these three, **Full** and **Midcup**) is greyed
while its row is being checked or a compile runs, its tooltip saying it is available once that
ends. Until its check ends, the row still shows the export as it was before the click, and a
second click would act on a name or a marker already gone.

- **Open folder.** The detail panel and a log line's context menu carry **Open folder**,
  opening the scope's folder in the file manager, a file's folder with the file selected
  (`explorer /select,` on Windows, `xdg-open` on the folder elsewhere); for an archive export,
  the archive's folder, the archive selected as a file is. Its tooltip says only that it
  opens the folder holding the archive, which holds on every platform. The fix for a finding is nearly always a
  rename, a link or a removal in the file manager, so the click saves finding the folder by
  hand.
- **One-click fixes for the mechanical cases.** A finding with one obvious fix gets a button
  under it in the detail panel that applies it, the member still choosing:
  - a known file with a hidden `.txt`, in a content folder or beside them (`settings.toml.txt` →
    `settings.toml`, `players.txt.txt` → `players.txt`; kept disallowed, so the mistake is named);
  - an old `Portraits/player_05.dds` (→ `Portraits/05.dds`);
  - a player folder `15_Snuffy` (→ `15 - Snuffy`; `15 Snuffy` is a valid name,
    `spec/aesthetics_export/object_model.md` "Validation semantics", its "Folder names" item).

  The button stands under its finding, not at the window's bottom, because a cell can have several
  findings with a fix (two files with a hidden `.txt`). It names both names: `Rename 15_Snuffy to 15 - Snuffy`.
  Like the buttons above, it is greyed while its row is being checked or a compile runs.

  Each is a rename refused when the target name exists (the log says so), and the row
  revalidates as after any rename. The buttons are for a folder export only: inside an archive
  nothing is renamed, so an archive's finding has no button. In an export whose folders are nested once
  too often (`nested_folders_fixed`), the finding names the entry without the extra folder, and the
  rename is made where the entry is on disk. These fixes widen the precedent
  of the GUI renaming in an export, which the untagged row's **Full**/**Midcup** buttons set.
- **An old export offers its upgrade.** A row red with `export_layout_old` or
  `player_layout_proto` carries an **Upgrade** button. It moves the export into the `old_exports`
  folder beside the app, created when missing, and switches to the Export upgrader, which lists
  that folder. Like the other buttons that change the exports folder, it is greyed while its row is
  being checked or a compile runs. A move that is refused (the name already in `old_exports`,
  the exports folder on another drive) leaves the export where it is, writes the reason as a
  line in the log and switches to no tool.

  The upgrader is not given the export as its input, because its window takes no path: it upgrades
  what `old_exports` holds (`plans/export_upgrader.md` "GUI"). Moved there, the export leaves the
  Compiler's grid at once, and cannot stand in the way of its upgraded copy, which may have the
  same name.
  **Move to exports** on the upgrader's side is the same move the other way.
- **The empty grid.** An exports folder with no export (`no_exports_found`) shows, in the
  grid's place, the folder's path, an **Open exports folder** button and a line saying an
  export can be dropped here. A folder, `.zip` or `.7z` dropped anywhere on the Compiler is copied
  into the exports folder (refused, naming it, when that name exists) and checked like any new
  export; the drop works on a filled grid too, whose area is outlined while something is dragged
  over it. A dropped file of another type is refused, and so is a folder the exports folder is in,
  which would be copied into itself without end.

  The copy runs on a thread of its own, one export after another, because a large export takes
  seconds. Meanwhile the strip reads `Copying <name>…`, unless a compile's own line is there. Its
  end is a notice: copied, or failed with the system's reason. A refusal and a failure are also
  lines in the log: when several exports are dropped at once, only the last one's notice stays, and
  a member who missed that their new version was refused would compile the old one.

  While it is copied, the export stands in the exports folder under its name with `.copying` after it,
  which neither the check nor a compile takes for an export, and is renamed once whole. Copied under its own name, a
  compile started meanwhile would build half of it without a word. A copy the app's closing cuts short leaves that
  folder or file, and the next drop of the same export clears it.

  Windows lets nothing be dropped on a program that runs as administrator, so in a window
  restarted for a compile the drop does nothing.

  **A missing exports folder** is another case: the check is refused, and its line in the log tells the
  member to create the folder and put the exports in it. The grid is left with no row, because a row's buttons
  would act in a folder that is gone, or that the settings no longer name. The window then looks for the folder every
  two seconds, on a thread of its own, and checks the exports once it is there. We don't wait for it
  with a watch over its parent folder, because the parent may be missing too (a drive not plugged
  in, a path of several new folders).
- **Compile one export, or a chosen few.** A right-click on a row's label opens a menu
  with **Open folder** and **Compile only this export**, which is the CLI's `--export` from the
  grid, in the current output mode. The compile is greyed on a row whose export a compile skips
  whole, while a run is in flight, and while the Compile button is disabled, with that button's
  tooltip. When it first has to restart the app as administrator, the new window compiles that
  export alone too: compiling them all would install what the member did not ask for.

  A **compile column** of checkboxes at the start of each row, ticked by default, picks the
  exports the next compiles take, the one `quick_compile.bat` starts included. An unticked row
  is greyed as a disabled one is, counts among the skipped in the strip, and is left out of the
  Sizes total. A row whose export a compile skips whole has no box: its own button or colour
  already says what it needs. While no box is ticked, Compile is disabled with the tooltip
  `No export is ticked`, because a compile given no export takes them all. A compile that leaves
  some out takes the others the grid shows, so an export copied in since the last check waits
  for the next one.

  The column is hidden by default, shown and hidden from the Compile button's dropdown. The
  ticks are written nowhere: hiding the column ticks every row again, and so does the next
  start. A compile that first restarts the app as administrator keeps its exports, and the new
  window's column is hidden. A quick compile that leaves some out goes on there as an ordinary
  one, whose window stays open at its end. The column is not the `NO_USE` marker, because a
  checkbox that wrote into the export would change files on a click meant for one run.

  With the column shown, a clashing archive's **Move to unused** ends a little past the edge of
  the default window, and the grid scrolls sideways to it. Every other button fits. The
  columns are not narrowed for that one case.
- **A save the compile did not update is one click away.** When the run finds no save
  (`savefile_missing`), its log line ends in a link, **Apply in Save editor**. The Save editor
  opens with the run's patch in its Apply aesthetics patch panel, over the save that is open.
  With none open, its welcome panel asks for the save, and the patch panel opens with it. The
  save is written by the Save editor's own apply, the one save-writing path.

  The link needs a tool switch that carries a file: `ctx.open_in_tool("save-editor", path)`
  switches the view and hands the path to that tool's `StudioTool::open_file`.

  When the save's own PES is running, the run stops at the savefile step and asks **Update PES
  2021's save?**, the version the compile's:

  > This puts the compiled teams' aesthetics settings into the save.
  >
  > If the game's Edit mode is open, leave it first: the game reads the save when Edit mode opens.
  >
  > If you changed players there and left it after this compile started, click Skip, then compile again in this window: this update may write over those changes.

  **Update save** runs the step as the command line's `--edit-mode-closed` does
  (`spec/team_compiler/pipeline.md` "6. Post-processing"). **Skip** leaves the save as it was, and
  so do Esc and a click outside the question; the log's `savefile_skipped_pes_running` then names
  no flag, which the window has no use for. When the member has asked for the window's close first, the question
  waits until they have answered that prompt, which it would otherwise cover.

  The question asks to leave Edit mode as the Save editor's does (`plans/save_editor/editing_ui.md` "Writing a
  save while its game runs"), and gives a reason of its own. A member who compiles for sideloading
  often has Edit mode open to look at the players, and would not see the new settings until it is
  opened again. Leaving it first also has the game write what was changed there, which the step then
  reads with the save. It keeps the changes of the players that the compile doesn't write. Those of
  the compiled players reach the save too late for the search that Compile makes for such changes
  (`plans/aesthetics_export/settings_toml.md` "Edits made in PES come back to the export"), however long
  before the click they were made. So the question says how to keep them: the click that compiles again
  finds them, and asks about those that can be kept. It names no button, because the compile may be one
  that Compile only this export started, and Compile would then take every ticked export. We don't
  search again here, because a second question would stop the run halfway.

  The advice fails for players whose look no compile has written into that save yet, such as those of a
  new team. Nothing is recorded of them, so the next click asks nothing about them, and its compile writes
  over their changes. We leave it so, because their first compile can't ask about any earlier change either.

  The question belongs to the Compiler's view, so while another tool is shown a notice says
  `The Compiler asks: update PES 2021's save?`, its **Show** opening the Compiler. The run does
  not bring its own view to the front, which would interrupt what the member is typing elsewhere.
  The notice leaves once the Compiler is shown, by its Show or by the sidebar. Until the answer, the window's
  title reads `The Compiler · waiting for you` (`plans/core/gui.md` "Window title"), for a member who is in the game.

  The question is asked during the run and not after it, so that the run's lines, its strip and
  what follows its end (`run_pes`, a quick compile's close) all come after the answer.
- **Disabled exports stay visible.** An export with its `NO_USE` marker is a greyed row with
  **Enable** (removing the marker) rather than left out of the grid, so what was disabled can
  be seen and undone.

  Where two exports clash (`duplicate_aesthetics_export`, `multiple_ref_exports`, which skip
  every export involved), each clashing folder export's row offers **Disable** (writing its
  `NO_USE` marker). An archive offers **Move to unused** instead, a move into the exports
  folder's `unused/`, since no marker can be written inside it. `unused/` is not `old_exports`,
  which is for exports in the old format. The discovery skips a folder of that name, or it would
  be read as an export of a team called `unused`. Disabling one export clears the clash and the
  other compiles.

  An archive that holds a `NO_USE` marker is greyed with no button, for the same reason.

---

## Live validation (no Check or Refresh buttons)

The exports folder and the teams list's file are monitored continuously; checking requires no user input. The
watch is `libs/pipeline`'s, shared with the Export upgrader's list and the Balls compiler's; this
crate's `check/` decides what to check when, keeps the results and maps them to rows
(`README.md` "Crate layout"). A change of a setting the check reads checks the grid again, as a run's end does: the PES
version or folder (picked in the sidebar, or switched to the running game), or the
Compiler's own settings. Without it, the grid, the log and the toolbar's buttons would keep
describing the install the window opened on.

- **Folder watching** via the `notify` crate (`ReadDirectoryChangesW` on Windows, inotify on Linux).
  Any change under the exports folder, a deletion or a rename as much as a new file, starts a
  check once the folder has been quiet for one second. The changes are not told apart, since the
  check reads the folder again anyway, so the watch keeps only the time of the last one, and
  `notify-debouncer-full`, which pairs and merges events, is not used.

  An archive still being copied in gets no file-size test: Windows gives the copy its final size
  at the start, so its size never shows that it is unfinished. The archive cannot be opened until
  the copy ends, so a check that falls in the middle shows it as one that cannot be read, and the
  copy's end is one more change, which checks it again.

  The watch starts again with each check, before the check lists the folder. A change made
  during a check is therefore seen, while the member's own click on a row, which changes the
  folder and starts a check itself, does not start a second one.

  The teams list's file has a watch of its own, made before the check reads the list, and the second of quiet
  counts from the last change to either. When the list can't be read, the check is refused and its line in the
  log sends the member to that file, so correcting it has to be enough to start the check again.
- **Parallel checking**: a check runs on a thread of its own, never on the UI thread, and checks
  the folder and `.zip` exports at the same time on the rayon pool. Within an export, its parts
  are checked in parallel too.

  A check hands its results over in steps, and the window takes one step a frame. The first step
  comes once the check has listed the folder and knows which exports it reads: the rows of the
  exports that are gone leave, and a new export shows its label and its ID in the Checking
  colours, with no cells yet. Then each export's row replaces its old one as soon as the exports
  checked together with it ("Kept results" below) have all been checked, and not cell by cell: a
  finding on one folder can drop another, or the whole export, so a cell's colour is not settled
  before its export is.

  Each step gives every row, saying which ones the check has yet to read, so the rows and the
  record of what they were read from are replaced together. An export not read yet counts as
  changed for the next check. A check that another one replaces while it runs therefore keeps
  the rows it has handed over, and the next check reads only the rest and what changed since.
- **Deep check (plain-folder and `.zip` exports)**: full parse + validation of every file. Rust
  makes this near-instant for folders. A `.zip` is read the same way, one entry at a time from
  the file on disk, so it costs no more memory than a folder: a zip has no solid mode, and the
  zipped exports on record are deflated or stored, which unpacks fast. When compiling a full DLC, users normally
  submit plain folders, so the main workflow gets full validation automatically.

  **Deep means every check whose inputs exist before a compile**: the export's own files, the
  teams list, the settings and the installed CPKs the compile would read. A finding the
  compile reports from those same inputs is a gap in the deep check, not a compile-time
  finding: a cell that looks fully checked and turns red only at Compile tells the member
  nothing until minutes later.

  Only a finding about something the compile itself produces (a merged model's combined texture
  list, a retargeted model, a converted model over its limit) stays with the compile, and its
  catalog row says why. So does an Info that says what the compile did with a file
  (`logo_fit_applied`, `fmdl_merged`): it colours no cell, and there is nothing to fix. The
  Warnings on a model with a file per kit (`pants_kit1.fmdl`) stay too: no export on record
  holds one, and checking them before a compile would take a second copy of the face task's
  rules.
- **Shallow check, then a deep one in its turn (`.7z` exports)**: a solid `.7z` is read by
  decompressing it whole into one buffer, so its deep check costs its whole unpacked size in
  memory. A `.7z` therefore gets a shallow check first, of its entry table alone (file names,
  sizes, structure), read without decompressing. In milliseconds it runs the structure pass
  (naming, nesting, file types) and finds the team. Every other finding waits for the deep check.
  Names alone would settle some of them, but most come from checks that also need what the files
  hold, such as a model's hand weights, and a guess on a blue cell could be taken back a second
  later.

  An archive with a roster file (`players.txt`, or a referee export's `refs.txt`) gets no shallow
  check: only that file says which player each folder is, and reading it means unpacking the
  archive. Its row stays in the Checking colours until its deep check. Such
  archives are too rare for a state of their own: the team exports we have number their player
  folders and hold no such file, and a run compiles one referee export at most.

  A shallow result never takes the place of a deep one: while an archive already checked is
  checked again, its row keeps its cells in the Checking colours, as a folder's does.

  Its deep check comes once every folder and `.zip` export has been checked, one `.7z` at a
  time, each when its unpacked size fits the memory budget the compile uses (the compile's own
  check orders them the same way). The buffer is freed when the check ends, and the compile
  decompresses the archive again: a real `.7z` export (15 to 60 MB, 90 to 590 MB unpacked) is
  checked in one to two seconds, against holding every archive's contents for as long as the
  view is open.

  **Cells with only a shallow check are blue instead of purple**, since the export may still have
  issues that only its deep check would find. They stay blue, the row's buttons and ID field usable,
  until the deep check replaces them.
- **Compile-start deep check for `.7z` exports**: a `.7z` whose deep check has not run yet when
  Compile is pressed gets it then, before the process-or-skip decision. Its solid data is
  decompressed into an archive-owned buffer, never extracted into a mutable filesystem tree.
  Errors missed by the shallow check surface here with complete messages, so one compile round
  reports everything wrong with an archive instead of leaking them across successive
  attempts.
- **Kept results**: while the view is open, a change in the exports folder checks again only the
  exports it touched, and the others keep their rows. An export is unchanged while it lists the
  same files and folders and each file keeps its size and modified time, or, for an archive, the
  archive file does (`reader::SourceRevision`, which `compile` already checks its reads
  against). Without this, each archive dropped in would have every other `.7z` decompressed
  again, one after another.

  The exports of one team are checked together: when one of them changes, appears or goes, the
  others are checked again as well. Two exports of a team refuse each other, so what one shows
  depends on the other. The exports holding a collar are checked together too, since only the
  first of those replacing a stock collar keeps it. While such a check runs, only the rows it
  checks take the Checking colours, and the others stay as they are, their buttons and ID field
  included.

  Three kinds of check keep the other exports' results: one started by a change in the folder, one
  started by an ID typed into the grid, and one started by a change of the teams list's file. The last two
  check again only the exports of the teams that gained an ID or lost one, and the ones checked together
  with them. The
  first check, a changed setting and a compile's end check every export, since they change what
  the check reads beside the exports (the settings, the installed CPKs). So does the first enabled
  referee export to come or the last to go, since the check passes over the installed refs CPK
  while there is one.

  Nothing is written to disk, so each launch checks every export. Plain folders and `.zip`
  exports are checked in a moment (23 real exports, 5.8 GB as folders, in under two seconds with
  their files in the system's cache), and a `.7z` shows its shallow check meanwhile. A file of
  kept results would have to hold every row whole, and be thrown away at each new version, for
  little gain.
- **Discard-and-re-read**: a checked export's row is kept, never its contents; the compile
  re-reads them from disk (predictable memory use, consistent with the memory budget). Deep checks acquire from the same memory budget as compilation, so a first launch over a
  large exports folder cannot OOM any more than a compile can.

  A `.7z`'s pictures are the one thing kept: its logo, its portraits and its kits' main textures. Reading one from the
  solid archive later would decompress it whole again, for a window a member opens by moving the pointer over a cell.
  So the deep check reads them while it holds the archive decompressed, scales each to at most 256 pixels on its
  longer side, as the window's other pictures are, and puts them in the row. They live and go with it. An export
  with 23 portraits, 10 kits and a logo keeps at most 9 MB.

---

## Cell states

```
        (folder watcher)
unchecked (background) → checking (inverse background) → partial-ok (blue)/full-ok (purple), outlined in amber for a warning, in red for an error
blocked (dashed, no fill): the export will not compile
        (Compile pressed)
processing (color kept, a light bar sweeping the cell's bottom edge) → waiting its turn at the writer (color kept, no bar) → done (green)/done with warning (amber)/done with errors (red), or its check color outlined in red when nothing of it was written
```

Processing eligibility follows the effective disposition, not severity alone:

- `DropFile` discards only the affected file and processes the remaining folder, which ends as
  `DoneWithErrors`;
- `DropPart` discards only the face, boots or gloves package that failed to build, and the folder
  ends as `DoneWithErrors` when anything else of it was written;
- `DropSlot` removes only the affected roster assignment (and therefore its cell) while other
  slots remain eligible;
- `DropFolder` skips only that folder while sibling tasks continue;
- `DropExport` skips everything belonging to that export;
- `AbortRun` terminates the run.

An effective `DropExport` gives every player, portraits and kit cell in that row a derived
blocked state, and each one's detail window names the export-level
cause. A skipped
scope otherwise keeps its error status when Compile is pressed.

The planner's findings land in their cells as a task's do. One that is fatal to the run ends it with
nothing written, so every cell keeps its check state. A plan with no eligible tasks is a no-op
compile: it writes no artifacts and never replaces installed CPKs.

A run's task lands in a cell as a finding about its folder or file does: a player folder's
models, textures and portrait in that player's cell, a `Portraits/` file in the portraits'
cell, a kit's task in that kit's cell, every other task (the logo, the collar, `Common/`, a
shared folder) in the label. A task is in flight from when a worker starts it until the writer reports its
outcome, and a cell keeps its check state while any of its tasks is. Once none is, it shows the worst outcome of its
tasks so far, and a task of it that starts later makes it processing again. A Warning ring on the cell, from the check or from a finding of
the run, raises that outcome to at least done with warning, and an Error ring to done with errors. A task
that fails and drops its folder leaves the cell in its check colour with an Error ring, as a scope the run skipped.

The label turns done, done with warning or done with errors once its export has left the run.
Its outcome is the worst of its cells' outcomes, its own tasks' and the rings still drawn: the label's own, and
that of a cell no task reached. A Warning ring counts as done with warning, an Error ring as done with errors,
so a cell the run skipped for its error counts as an error. A row no task of the run belongs to keeps its label.

The outcomes stay until the next compile starts. A check, the one the compile's end starts
among them, draws them as they are rather than in the Checking colours. A check still going when a run starts is
let go, since the one at the run's end reads the same exports again, and no row is drawn as being checked
during the run but one just given its ID. The findings that a check makes too, which are those of the run's validation
and the Warnings on the installed kit configs, are the check's again once the check after the run has read their
export. They leave the cell once their file is mended, even
while that check still reads the other exports, and whether or not a check had read the export before the compile. Those
that only the run can make stay with the outcomes. While the compile
runs, its tasks are placed by the rows of the last check. The check after it places them again
by its own, so an export copied in since, or a player folder added or given another slot, has its
outcomes in its own cells once that check has read it. A run that puts
nothing in place (cancelled, or stopped by a failure) leaves none: every cell returns to its
check state, since a done cell would say its files were written.

A check after the compile may drop an export: its team got a second one, or it was disabled. Its row is then drawn as that
check has it, blocked or grey, and counts as skipped, because the next Compile leaves the export out and green cells
would hide that. Its outcomes come back once that is settled.

An export the compile dropped whole takes none of the run's findings, on its label or its cells: the
check shows each of them already, since they come from the same validation, and nothing of the export
was written. A button of the row, or an ID typed into it, settles such a finding without a compile, and
the run's own copy would then stay on a row that has nothing left to settle.

After a compile, **an Error ring on the check color means nothing of the folder was written, and a red
cell means the rest of it was**. A file that a `DropFile` Error leaves out ends its folder as
`DoneWithErrors`, and so does content written in spite of its Error under `pass_through`, which
overrides the eligible `DropFile` and `DropFolder` findings to keep. The completion summary counts such
folders apart from the skipped ones.

Packed archives receive their deferred deep check at compile start (see "Live validation"), so by
the time the process-or-skip decision is made their error list is complete rather than
first-error-only.

Every slot position is there even when it is empty, so 01 to 23 are the same columns in every row (a
referee row's 24 to 35 take a second line under 01 to 12). An empty slot is a faint square with no number.
A cell's detail window lists its messages by severity, the worst first, then by code.

**Label contrast is derived from the cell, not the theme.** The number/kit label color is chosen by
the luminance of the cell's background color at all times: dark backgrounds get a light-grey label,
light backgrounds a dark-grey label. These are soft extremes rather than pure white/black, to
avoid excessive contrast. This is independent of the dark/light theme, which matters most for
`Checking` cells (inverse background flips with the theme) and keeps labels readable on every
status color.

**A processing cell moves**, and nothing else in the grid does, so the eye finds the few
cells being compiled without a colour of their own (a bold label alone was too hard to see). A
light bar, 2 points tall and two fifths of the cell's width, sweeps the cell's bottom edge from
left to right, entering and leaving it, once every 0.9 seconds, in the strong text colour. Its
phase is counted from that cell's own start (`ctx.input(|i| i.time)` less the time it turned
Processing), so a short task still shows the bar setting off and the cells do not move in
step. It is clipped to the cell and painted after the Warning or Error ring, so it shows over
them. While any cell processes the view requests a repaint each frame; it stops when none
does.

The bar shows only while a worker is on one of the cell's tasks, so about as many cells move as the compile has
threads. The writer settles the tasks in a fixed order, so a cell whose work ends early may wait behind a slower one: it
stands still in its check colour until its own tasks are settled. If another of its tasks starts meanwhile, the bar goes
on from where it would have been.

---

## Toolbar

A single primary action:

- **Compile**: the only button in the default view. During a compile it becomes **Cancel**.
  While the DpFileList upgrade runs it is disabled: the upgrade has no Cancel.

  Closing the window during a compile brings the Compiler's view forward with a prompt, **A
  compile is running**, and two buttons:
  **Cancel and close** cancels the compile and closes the window once the run has ended;
  **Keep compiling** leaves both as they were (TC-GUI-23; the shell's part is `core/gui.md`'s
  close). While a compile already cancelled is stopping, and during the DpFileList upgrade, which
  takes moments and has no Cancel, the close waits for the run to end and asks nothing.

  It is a **split button**: the main part runs the compile in the *current output mode*, the
  arrow part opens the mode list above it, the list's right edge at the arrow's (see "Output
  modes and targets" in the Writer section):
  - **Compile** (normal, CPK);
  - **Compile for sideloading** (unpacked PES folder structure into the game folder's
    `livecpk\`, Red's steps 1+2; disabled on PES 15/16, where no runtime serves it);
  - **Test output** (processed exports written unpacked in their original layout, Red's
    step 1).

  Picking a mode **sticks for the session** and relabels the main part, so the prototyping loop
  the sideload mode exists for (compile → alt-tab to PES → adjust → compile again) is one click
  per iteration after the first. The mode resets to normal on the next launch (output mode is
  deliberately not a persisted setting), and a `--gui` autorun always uses its own `--mode`, so
  `quick_compile.bat` cannot be hijacked by a leftover session mode. A sideload pick made on
  PES 2017 or later stays picked after a switch to PES 15 or 16, its main part disabled with
  the tooltip "No runtime serves sideloaded files on PES 2015 and 2016", and enabled again on
  a switch back. The modes get no separate
  buttons, because the three are the same compile with a different sink, so they belong to the
  same control.

  With the sideload mode selected, a **Launch PES** button sits beside it. When that PES is not
  running, the button starts the selected version's `PES20{version}.exe` from the game folder
  (`pes_folder_path`). It never launches through Steam, whose launch is incompatible with the
  cup's mods, so every version runs from its install folder. It is disabled while that PES
  runs: the Compiler reads the running-PES probe (`spec/core/architecture.md` "Crate
  structure") while the Compile or the sideload mode is picked (the writability badge below
  uses it too), since the sidebar's own poll stops once it has switched the version. It reads
  the probe when the window draws a frame, at most every 5 seconds. A window left alone may draw
  none, and its button then keeps the old state when the game starts elsewhere or closes. We ask
  for no frame, because the pointer reaching the window brings one. A start from the button
  itself counts at once. The button starts the game and does nothing else.

  The game's `DpFileList.bin` is checked against the official list as the preflight checks it,
  with each check of the exports (when the view opens, and after a run) and again after an
  upgrade, its finding going to the log. While it is not the official one
  (`dpfilelist_outdated`, `dpfilelist_not_official` or `dpfilelist_cpk_missing`), an **Upgrade
  DpFileList** button sits beside Compile, filled in the selection blue with its edge, as
  the Export upgrader's Next is. It opens the upgrade's dialog (`pipeline.md` "DpFileList upgrade"). Once
  the member confirms, the upgrade does what `upgrade-dpfl --yes` does and deletes the CPKs
  ticked in the dialog, its lines going to the log. The button stays until a check finds the
  list official. A list made official since the last check (by hand, or with the command line)
  leaves the dialog nothing to show, so the click runs the upgrade at once, which deletes
  nothing and takes the button away. It is in the toolbar, not only in the finding's log line, because an
  outdated list stops every compile until it is replaced: the remedy sits beside the button
  it unblocks.

  While the list is outdated, Compile is disabled in the mode that installs the CPKs, its
  tooltip "The game's DpFileList.bin does not list this compile's CPK, so the game would not
  load it. Upgrade DpFileList first", since its preflight would stop the run before anything
  is compiled. Compile for sideloading and the test mode install no CPK, so they stay
  enabled, as does Compile with the other two findings, which are Warnings: a list edited on
  purpose, or an old DLC's, must stay usable. The list is checked before Compile is pressed,
  not by a run's preflight alone, so the member is not sent into a run that only fails.

  Red's staged operations as separate runs ("extracted → contents", "contents → CPK") are
  superseded by the unified pipeline and are not exposed.

  GUI autorun (`quick_compile.bat`, see `spec/team_compiler/settings.md` "CLI") presses this
  button programmatically once the initial check completes, and the table of players changed in PES,
  if the member opened it meanwhile, is closed. A run started that way is
  indistinguishable in the grid and log from a manual click, except that
  `quick_compile_close_on_success` may close the window when it ends.

  The button carries the **destination writability badge**, the reason and remedy in its
  tooltip, when the game folder cannot take what the run writes there
  (`spec/team_compiler/pipeline.md` "Post-processing"):

  - PES running, in the Compile mode alone: the selected version's game runs, as the running-PES
    probe last reported. Sideloading writes to `livecpk` while the game runs, which is what it is
    for.
  - Administrator rights needed, in the Compile and sideload modes: the check's write probe of
    the game's `download/` folder, the preflight's own, was refused, and the app is not running
    as administrator. `livecpk` sits in the same game folder, so the one probe answers for both.
    A click on the button then asks for the rights (`pipeline.md` "6. Post-processing").

  The test output stays in the output folder, so its mode carries no badge.

  The button's dropdown always contains **Open output folder** and **Copy report**.
  Open output folder creates the folder first when no run has made it yet, since a file
  manager asked for a missing folder opens another one instead; a folder it cannot create
  is a line in the log. Copy report puts every line
  of the log on the clipboard as the log shows them, the check's findings and then the
  run's, whatever the log's filter is set to: a member asking for help in the cup's thread needs the
  findings too, and before any run they are all the log holds. The Export upgrader's Upgrade
  menu offers the same.
- **Run strip**: a one-line bar next to the button. During a compile it reads the stage, the
  elapsed time, the files written with their total size so far, and the memory in use:
  `Processing · 01:12 · 592 files written (306 MB) · 310 MB of system memory in use`. The
  stages are:
  - Processing, from the start;
  - Packing the CPKs, for Compile (the one mode that writes CPKs), once the last task is
    written, until the CPKs are in place;
  - Updating the save, while the savefile step runs.

  The memory in use is what the run's memory budget holds, which is what the memory cap
  limits: the process's or the machine's total would be a figure the member cannot act on.
  The files and the memory show once the first task is written. The run sends the stage and
  the figures as events: `StageChanged` at each stage, and `MetricsUpdated` each time tasks
  are written (a player folder's are written together), with the files and bytes written so far
  and the memory held. The elapsed time is the window's own clock, which ticks each second even while another tool is in view, since
  the status bar then shows the run (`The Compiler · 12/48 · 01:12`).

  Once a run ends the strip gives the run's line, `Compile finished in 00:42 · 1184 files
  written (612 MB)`, so a member sees what the run put on disk: the label of the mode the run
  ran in, and the files and bytes of the output it put in place, which `Complete` carries.
  After a cancel the run stopped for, the line reads `Cancelled: nothing was written`; a run
  refused before it compiled leaves none. The DpFileList upgrade shows nothing in the strip.
  (The one name for it across the plans: "strip" alone means a kit here, and "status strip"
  would be confused with the shell's status bar.)

  A compile also ends with a notice, for the member who went to another tool or window meanwhile:
  `Compiled 48 exports`, whose **Open output** opens the folder that the compile wrote into. The count
  leaves out the exports skipped whole. With none left, the notice is `No export compiled: check the
  log`, and for a compile that stopped before its end, `The compile failed: check the log`, both in the
  error colour with no action. The two differ because a compile that stopped at the save leaves its
  CPKs in the output folder. A compile that went through but could not install (the PES folder not
  found, its `DpFileList.bin` missing, `download/` not writable, or the old CPK in use, by the running
  game most likely) says `Compiled 48 exports, but not into the game: check the log`. It is in the error
  colour, because the game did not get the new CPK, and keeps **Open output**, because that is where
  the CPK is. After a cancel the run stopped for there is no notice: the member chose the stop.

  While nothing runs, the strip also sums up the grid after the last run's line: `14 exports ·
  6 skipped · 3 with errors · 1 with warnings`. Each count is of exports, not of messages, and
  a count of zero is left out. An export whose first check hasn't come yet counts among the exports
  alone. One being checked again keeps its counts until the new results come, as its lines in the
  log do. This answers an organizer's first question, whether anything is wrong at all. A click
  on the error or warning count sets the log's filter to Errors or Warnings, and expands the
  log if it is collapsed. The two counts are in the link blue, never underlined, only while
  the log is collapsed. While it is open they are in the strip's own grey, still clickable,
  because the log's own filter buttons sit right below them and two blue rows of the same
  choice are one too many.

  The log starts collapsed when, open, it would push some of the grid's cells out of view
  (the grid scrolling to reach them): the grid is
  what the view is opened for, and the strip's counts still say whether anything is wrong.
  This is decided once per launch, at the view's first frame with rows. After that, the
  chevron and the counts open and close the log.

---
