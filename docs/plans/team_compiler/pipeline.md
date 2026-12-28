# Unlimited Tool Works: Compiler plan: Pipeline

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Per-export pipeline walkthrough

### 1. Reader

What exists of this is in `spec/team_compiler/pipeline.md` "1. Reader".

In **Discovery** (step 1): In the GUI this scan is continuous (folder watcher, see
`plans/team_compiler/gui.md` "Live validation"); in the CLI it runs once. A disabled export is
a greyed row of the grid with **Enable**, never compiled (`plans/team_compiler/gui.md` "Row
actions").

Also in **Discovery**: a folder whose name ends in `.upgrading` (any letter case) is skipped
with a Warning, `export_upgrade_unfinished`, naming it.

Such a folder is the Export upgrader's staging folder (`spec/export_upgrader.md` "CLI"), which
an upgrade killed part way (the console closed, Ctrl+C) leaves beside the output it was
writing. Upgrading into `exports/`, as the upgrader's window does, puts it where the compiler
looks, and its first word is the team's, so without the skip a half-migrated export would
compile, or refuse its team's finished export as a duplicate.

The skip is a Warning, not the Info `export_disabled` gets, because the folder is a failure the
member has to clear (remove it, then upgrade the old export again; the upgrader refuses while
it exists, EU-CLI-05), not a choice they made. The skipped folder takes no part in duplicate
detection or planning, as a disabled export does.

A folder named `unused` (any letter case) directly in the exports folder is skipped with no
message: it holds the archives the grid's **Move to unused** set aside
(`plans/team_compiler/gui.md` "Row actions"), which is the member's own choice.

In **Load** (step 4): the eagerly loaded structure is also what the grid needs.

### 2. Per-export serial steps (coordinator)

What exists of this is in `spec/team_compiler/pipeline.md` "2. Per-export serial steps (coordinator)".

In **Validation, in two passes** (step 2), after its "Deep format pass" bullet: Plain-folder
full checks run both passes. Packed archives run the structure pass during live checking, and
this deferred deep pass at compile start, before eligibility is decided.

Among the categories the two passes cover:

- **Shared folders** (`Faces/`, `Boots/`, `Gloves/`): same model checks, including glTF-only
  material files (`materials.toml` catch-all and `*.materials.toml` name-matched; see the
  [Unified model format plan](../model_format.md)'s "Material files").
- Among the **Root files**, `ref_lists.txt` is the Refs arranger's file for the Fox referee
  hook, and a missing referee roster's invalid `ParsedAestheticsExport` remains available to
  the Refs arranger for repair.
- Under **Portraits/Logo/Common/Collars**: Collar findings map to the team-name cell (collars
  have no cell of their own).

In **Export identity resolution** (step 3): The GUI also performs an early lookup after
structural validation so the live grid can show or edit the ID immediately. An unresolvable
normal team turns the grid's **team ID cell** red and editable: the user types an ID, confirms
with Enter, and it is written to the teams list (see "GUI: the live-validating team grid").

In **Player folder categorization** (step 6), assigned IDs reach the save through the
aesthetics patch, so a compiled team CPK and its savefile must be deployed together. The
aesthetics patch written with the CPK is how they travel together when the savefile is on
someone else's machine (see "Post-processing"). The deploy-together rule is distribution
guidance, not a compile blocker.

### 3. Per-model-folder parallel steps (rayon)

What exists of this is in `spec/team_compiler/pipeline.md` "3. Per-model-folder parallel steps (rayon)".

**A member's `face.xml` on PES 18 to 21.** Today the file is ignored there (`xml_ignored_fox`), and a `.model` takes the `.mtl` that the
search by name finds. Red's exports put that knowledge in the xml: of the 1,446 entries of the Autumn 26 exports, 55 name a `.mtl` that has the
model's own name. Where the search picks another one, the model's materials are not in it, and the player is left out. On PES 18 to 21 the file
will say of a folder's `.model` files what it says on PES 15 to 17:

- a `.model` that an entry lists is converted with the `.mtl` that the entry names, in place of the search's;
- a `.model` that no entry lists is left out, with `xml_model_unlisted`. The hair that the game loads by name is kept, with its `hair.mtl`, but
  for `hair_d_win32.model`, which is compiled into nothing on PES 18 to 21, with an xml or without. It is the hair of the low-detail player that the
  older games draw far away, and its material is in the game's own `hair_d.mtl`;
- an Error in the xml leaves the folder out, as it does on PES 15 to 17, because a file that can't be followed says nothing about which models to
  take. The `<dif>` is not read;
- a model of `Common/` that an entry names is taken as if a `.common` link stood for it in the folder. The game's older engine loads it from the
  path alone, so those exports have no link (51 entries);
- an entry's type decides between the gloves, the boots and the face where the model's name says another place (47 entries, such as
  `glovel_xeno.model` typed `gloveL`).

An FMDL is not the xml's to choose: it carries its own materials, and one that takes the place of a `.model` of its name is compiled as today.
`xml_ignored_fox` stays for a folder with no `.model` to compile, where the file says nothing.

We follow the xml in the Compiler, and do not have the Export upgrader rename the `.mtl` files after the models: one file often serves several
models of a folder, so it would become several copies, which a member would then have to edit together.

**A material that no `.mtl` defines, on a mesh nobody can see.** Today every material name of a `.model` must be in its `.mtl`
(`model_material_undefined`, which leaves the folder out). Members hide the head by putting in its place a model with one tiny triangle for each
of the head's materials, often far below the pitch, beside a `.mtl` that is empty or belongs to another model. So a name will count only
when a mesh that can be seen uses it: one with at least one face, whose vertices span a millimetre or more on some axis. In the Autumn 26 exports the
largest of the tiny ones spans 0.54 mm, and the smallest real mesh with a missing material 10 mm.

- For PES 15 to 17 the model is packed as it is.
- For PES 18 to 21 the conversion needs a definition for every name, so the names that only such meshes use get a plain one, and the meshes stay. We
  do not drop them instead, because they are often all that the model holds, and a head with nothing in it would be a case of its own.

A mesh that can be seen, with a material that its `.mtl` lacks, leaves the folder out as today. PES 2017 draws such a mesh, in the kit's picture or in
white, so this is to change (worklog `cupmats2`).

In **Format conversion** (step 1): duplicate sources within the selected representation are
ambiguous and drop the folder (`model_source_ambiguous`).

In **Texture conversion** (step 5), **hand-made mip levels**. The game samples a smaller mip
level of a texture the farther the camera is from it, so levels drawn by hand make a model
show, fade or hide with the distance. Today that takes a DDS whose levels were drawn by hand,
which GIMP and Photoshop can write and Paint.NET cannot, and a member who resaves a copied
model drops the levels without noticing they were there. So the levels can also be files of
their own beside the texture, where anyone copying the folder sees them:

- `<stem>_mipN` gives level N, `<stem>_mipN-M` levels N to M, `<stem>_mipN+` level N and
  every smaller one, in any accepted source format. Level 0 is the texture itself, so a
  `_mip0` file is refused (`texture_mip_invalid`, E). The suffix is matched in any case and
  comes last (`body_nrm_mip2` gives `body_nrm`'s level 2). A `_mip` file with no texture of
  its stem beside it in the same lookup namespace is an ordinary texture, as today. On PES
  18-21, where a `Common/` subfolder's files are read only when a `.common` link reaches
  them, a link to a texture there reaches its `_mip` files too.
- Once a texture has an override, level 0 is the texture's top level, and each other level
  comes from the override whose suffix names it or, when none does, from the texture's top
  level, halved down to that level's size as a raster source's chain is. An override never
  feeds the levels below its own: with a 1024 × 1024 `body.png`, `body_mip2.png` and
  `body_mip5+.png`, levels 2 and 5 to 10 are the two files resized, and levels 1, 3 and 4
  are `body.png` at a half, an eighth and a sixteenth of its size. This holds whatever the
  texture's format: a DDS or FTEX texture's own lower levels are dropped once it has an
  override, so every hand-made level is one a member can see. A DDS or FTEX override gives
  its top level. A texture with no override keeps its levels as today, but for a list of alpha
  values on a file with one level (below).
- An override of any size is resized to each level it gives (a file already at the level's size
  is taken as it is). The member can draw it at full size, and the levels keep working when the
  texture is later swapped for a larger or smaller one. The resize does not weigh colors by
  their alpha, because a DXT5 normal map holds a normal component there; nor does the halving
  that makes the other levels.
- A level past the texture's smallest is a Warning (`texture_mip_level_missing`), and the
  file's other levels are used: a texture swapped for a smaller one keeps its levels, with
  less effect. Two files giving one level are an Error (`texture_mip_overlap`).
- `_mips_alpha<a0>-<a1>-...` on the texture's own name multiplies
  each level's alpha by its value over 255, from level 0, the last value repeating for every
  smaller level: `body_mips_alpha255-255-127-0.png` keeps levels 0 and 1, halves level 2's
  alpha and makes level 3 and below transparent, the usual fade. A list longer than the levels that
  the texture is written with is a `texture_mip_level_missing`. A DDS or FTEX texture that
  holds one level gets the others made when the list has several values, since an image editor
  often saves one level and the fade would otherwise be lost with no word. Materials still name it
  `body` (a `body.png` beside it is `texture_stem_conflict`). Each level is generated from
  the unmultiplied chain, so level 3 is not made from level 2's halved alpha; a level an
  override file gives is taken as drawn. A value over 255 or a malformed list is `texture_mip_invalid`;
  a normal-role texture is `texture_mip_invalid` too, since DXT5nm's alpha holds a normal
  component. The check goes by the name (`_nrm`), so a BC5 texture named otherwise is a normal
  map to the conversion alone: its list does nothing, and no finding says so. We do not open
  every listed file to tell, because a fade has no use on a normal map. We use a name, not a
  text file beside the texture, because a separate file is one more thing a copy can lose, the
  failure these files exist to end.
- The override files and the alpha list are part of the conversion cache's key, so a
  `body.png` cached without them is not reused once they appear, and two folders with the
  same `body.png` and different levels get their own textures. BC1 eligibility reads every
  emitted level, so a faded level keeps a block-compressed texture in BC3.
- For the checks that compare a folder's textures, an override file and an alpha list belong to
  their texture. Two shared folders a player combines conflict (`shared_texture_conflict`) when
  they hold one texture with different levels or lists, and `pants_kit1_mip2.png` is no member
  of a kit set of its own (`kit_variant_missing`).
- PES 15-17 move to smaller levels at a shorter distance than PES 18-21, so one set of levels
  fades a little earlier there. We do not shift the levels by one on PES 15-17: the cups play
  the Fox games and are not expected to go back.

### 5. Writer (single-threaded)

What exists of this is in `spec/team_compiler/pipeline.md` "5. Writer (single-threaded)".

Under **Output modes and targets** (step 5), sideload mode: for PES 15/16, where no sideloading
runtime exists, the GUI disables the mode.

### 6. Post-processing

What exists of this is in `spec/team_compiler/pipeline.md` "6. Post-processing".

- **Degraded run: promotion to `output/`**: the GUI offers **Retry** (for the locked case:
  the user closes PES and retries the deployment alone, no recompile) and **Open output
  folder** (a status-bar notice action after the run, and a permanent entry in the Compile
  dropdown).
- **DpFileList upgrade**: with any of the preflight's DpFileList findings the GUI shows
  **Upgrade DpFileList**, which asks before it writes. The dialog is honest about the override:
  it lists every installed entry that the official list does not contain and that is not
  renamed as "will no longer be loaded", an empty placeholder aside, and shows every rename
  before anything is done.

  For each entry the dialog lists as "will no longer be loaded" whose `.cpk` still sits in
  `download/`, it shows the size and offers deletion, since renaming a 3.7 GB file as a backup
  is pointless. The user confirms per file, and none of these is deleted without that
  confirmation.
- **Destination writability preflight**: the two failure modes users actually hit are
  detectable long before Compile:
  - the download folder needs elevation because PES sits under `Program Files`;
  - the old CPK is locked because PES is still running.

  So they are checked **live**, like the version selector's exe check, not discovered at the
  end of a multi-minute run.

  The probe's failure kind is read from the OS error: `ERROR_ACCESS_DENIED` → elevation needed,
  `ERROR_SHARING_VIOLATION` → in use (cross-checked against the running-PES probe,
  `spec/core/architecture.md` "Crate structure", which names the culprit). The check runs at
  startup, on window focus, whenever a relevant setting changes (`pes_folder_path`,
  `pes_version`, CPK names, `multicpk_mode`, `savefile_path`), and whenever the PES process poll changes state.

  Results show as a warning badge beside the Compile button, its tooltip giving the reason and
  the remedy. The button stays enabled, since the user may close PES during the compile.
- **A game folder that needs administrator rights**: the click that would write there asks for
  them. Windows' permission prompt opens before anything is read, because a compile done first
  would be lost to the restart. On Yes the app restarts as administrator, and the new window
  carries on with the click. There is no **Relaunch as administrator** button: nobody restarts
  the app for its own sake, so it would only be a second thing to click before Compile.

  | Click | On Yes, the new window | On No |
  |---|---|---|
  | Compile | starts the compile | compiles to the output folder |
  | Compile for sideloading | starts the compile | nothing, since `livecpk` is in the game folder and has no other place |
  | Upgrade DpFileList | opens the upgrade's dialog | nothing |

  The new window compiles what the click asked for: the same output mode, and one export alone
  after Compile only this export. It stays open at the end, unless `quick_compile.bat` started
  the run with `quick_compile_close_on_success` on.

  A restart closes the window, so when a tool would hold the close (unsaved work, a run in
  flight), no prompt opens and nothing starts. The log's last line says what to do:
  `Error - Writing to the game folder needs the app restarted as administrator. Save or finish
  your work in the Save editor first, then try again`.
- **A game that needs administrator rights**: Windows refuses a plain start of a PES exe set to
  "Run as administrator". The app then relaunches itself as administrator, and the new window
  starts the game. The member answers one permission prompt, and later starts from that window ask
  for nothing, where asking for the game alone would prompt at every start.

  The game alone is started through the prompt, and the window stays as it is, when a tool would
  hold the close (unsaved work, a run in flight), since starting a game should neither lose that
  work nor ask about it. The same goes for a quick compile about to close its window, which has
  nothing to relaunch for. A prompt that is declined or fails starts nothing, leaves the window
  open and is a line in the log.
- **The savefile in the live preflight**: the live check of the destinations ("Destination
  writability preflight", above) opens the savefile too, as a compile does before it reads any
  export, so a save of another version or a damaged one (`savefile_invalid`) shows before Compile
  is pressed.
- **Tactical patch** (Release 0.1.0): a team export may carry its Team TOML as `team.toml` at
  its root (`aesthetics_export/object_model.md` "Validation semantics"), from which the
  compile takes the team's tactics alone. The run
  gathers every such team's tactics into one tactical patch written to the download folder,
  then asks at its end: *"A tactical patch was made with the following teams: /a/, /co/,
  /egg/. Do you want to apply it to the save?"* Only a yes writes the tactics to the save;
  no, or no answer, leaves the save's tactics as they were, the patch kept beside the CPKs.

  It is asked, never applied with the aesthetics patch, because a team's tactics in the
  official save are the organizer's to change: a team that slips a Team TOML into its export
  in the middle of a cup must not change its tactics unseen. The list names every team, so
  the organizer sees whose tactics would change before saying yes. The command line asks the
  same on an interactive terminal and applies nothing when it cannot
  ask.

### Recovery manifest

An export is sometimes lost, and the cup's DLC is then the only copy of what it held. For a
team the files carry the team's ID, but the export's player, model and kit folder names are
gone (a player folder's name survives in the save only sometimes), and so are its settings.

So the writer packs a folder per compiled export into the CPK that holds the export's files,
at a path no game version reads: every version ignores files it does not look up, as the 7 KB
placeholder CPKs holding only `placeholder.txt` show. The Decompiler (`plans/decompiler.md`)
reads it back. Only a CPK carries one: the test tree and the sideload tree are a member's own
install, not a DLC anyone recovers an export from.

- **Where**: `4cc/exports/<team id>/<export folder name>/` for a team's export, and
  `4cc/exports/refs/<export folder name>/` for the referee export, which has no team ID. The
  other export kinds follow the same scheme under their own marker word (`balls`, `stadium`,
  `billboards`), each planned with its kind (`plans/balls_compiler.md` and
  `plans/stadium_compiler.md`, "Recovery manifest"). A team ID is a number, so it never
  collides with a marker word.
- **`manifest.toml`**: the export's kind and folder name (an archive's name without its
  extension), the Studio version and the PES version it was compiled for; every file the
  export packed, as its CPK path, the source path relative to the export folder, and the
  conversion it took (passthrough, rewrap, a texture encoded with a named codec, a model
  converted, a portrait converted).
  - **A file the compile made with no source in the export** (the generated `face.xml`, an
    injected skeleton template, a placeholder kit's textures, the bins) is recorded as
    generated, with no source path, and is never written into a decompiled export: the next
    compile makes it again. Written back under a source's name, a generated `face.xml` would
    be read as the member's own and name files the export does not hold.
  - **A path an override won** is not the export's file and is not listed.
  - **A source packed more than once** (a kit texture in `Kits/all/` that several kits
    inherit, a logo packed at three sizes) has one of its entries marked as the one the
    Decompiler restores: the one packed as it was where there is one, else the largest.
  - **The export's empty files** are listed by path, since a name without content has
    nothing to pack: its link files, and its markers (`fpc_on`, `fpc_off`, `icon_<N>`,
    `pre-fox`, `fox`, `write_names`, an empty `ingame_face.toml`).
- **The export's files that the CPK holds under no path of their own, as files**: its
  settings (`settings.toml`, `ingame_face.toml`, each kit's `config.toml`, each model folder's
  `materials.toml`), its lists (`players.txt`, a refs export's `ref_lists.txt`) and its
  `colors.txt`, `notes.txt` and `README.txt` files, at their paths relative to the export
  folder, beside the manifest. The rule is the general one, not the list: every file with
  content that the export model knows travels here unless the manifest already maps it to a
  CPK path, or the decompiled export would compile to something else, or lose what was
  written for people. That includes `ref_lists.txt`, which the compile neither reads nor
  packs into a path the game reads (`spec/aesthetics_export/player_folders.md`, whose
  sentence gains this exception when the manifest is built).

  They are packed as files, not embedded in the manifest as strings, because their bytes then
  go in and come out as they are (comments, blank lines, line endings), where an embedded copy
  needs escaping on the way in and out, and a member can take one out with any CPK tool.

  The `settings.toml` and `ingame_face.toml` matter beyond the folder names: the savefile
  settings reach the game only through the aesthetics patch, so without them the save is the
  only place they survive, and `ingame_face.toml` is also the in-game face's marker.
- **The replica it allows is the compiled one, not the sources**: a decompiled export
  recompiles, by the same Studio version, to the same CPK. A file packed as it was comes back
  exact, under its source's name even when it was packed under another (a pre-Fox model's
  affixed name). A converted one comes back in its compiled form, in its source's folder
  under its source's stem and the compiled form's extension (`face_high.glb` as
  `face_high.fmdl`, `skin.png` as `skin.dds`), which the next compile passes through.

  One kind of file comes back close, not equal: what the compile derives from a source it
  does not pack. A logo's 512² image is restored as the logo, so its 256² and 128² are
  derived again from the 512² and not from the member's larger original, and can differ by
  that resampling.

  We do not embed sources (an uncompressed texture before encoding, a glTF before conversion):
  they would grow every member's DLC download for a file only an organizer recovering a team
  ever needs. Leftovers the upgrader dropped are not recorded either: they never reached a
  player.
- **No hashes, no sizes, no times, no absolute paths**: the decompiler hashes the CPK's own
  bytes if it needs to, and has no source to check a hash against otherwise. A time or a path
  would make two compiles of one export differ and could show a member's user name.
- **In multi-CPK mode** a team's manifest folder goes into the teams part that holds the team.
- Built early, ahead of the decompiler, because only DLCs compiled after it ships carry it, so
  every cup compiled without it is one more that can only be recovered by the decompiler's
  heuristic.

### Resolved decisions and open questions

What exists of this is in `spec/team_compiler/pipeline.md` "Resolved decisions and open questions".

Resolved decisions:

- **Teams list: embedded upstream, one working copy in the data directory.** `data/teams_list.txt`
  is edited by the grid's ID cell, the Save editor's Export teams list and the updater's merge
  (see the core plan's "Self-update"). We do this, not Red's loose file beside the exe, because
  the grid writes into the list, which makes it user data: it must follow the settings file into
  the user config directory when that mode is chosen, or a replaced program folder loses the
  user's ID assignments. And a single on-disk file leaves nothing for a user to edit by mistake.

  **Writes are best-effort, never elevated**: when the data directory is not writable (the
  typical case is a portable install unpacked under Program Files), an ID typed into the ID
  cell is not written, the field emptied with the reason in its tooltip, and the updater's
  merge is reported as skipped
  (`teams_list_read_only`). Studio is a portable app, and elevating for a one-line edit is
  handling a corner case nobody should be in. Detection is by attempting the write, not by
  inspecting the path: there is no list of protected directories to keep right.
- **Which exports a change checks again**: those whose files changed, for as long as the view
  is open; no result is kept on disk (`gui.md` "Live validation", "Kept results").
- **Only a `.7z` is checked shallowly first**: a `.zip` is read one entry at a time, as a folder
  is, and gets the deep check at once; a solid `.7z`'s shallow check reads its entry table
  alone, and its deep check runs once the other exports are checked, within the memory budget
  (`gui.md` "Shallow check, then a deep one in its turn").
- **Model source selection**: in-representation duplicates are rejected (`model_source_ambiguous`).
- **Source snapshot**: the grid's kept results compare the same value (`gui.md` "Live
  validation", "Kept results").

Open questions, **implementation/spec work** (no user preference involved; resolved during the
phase that owns them):

- **Shared/Common dependency graph.** Define cache ownership when a player task needs shared or
  Common models for a Fox merge while those folders also have independent output work (each
  player task reads and converts its parts itself today; the ordering of Fox's Common textures is
  settled above).
- **`teams_list.txt` contract.** Still open: atomic writes and concurrency between the grid's
  ID-cell write, the updater merge and the Save editor's Export teams list. Callers own I/O.
  Three write the file so far: `compile` only creates a missing one, and the ID cell and the Save
  editor each replace it whole through a temporary file beside it. The question opens with the
  update merge of Release 0.1.0.
- **Run-result semantics.** Define separate compile and deployment outcome types so scoped errors,
  `pass_through`, failed moves, and failed savefile writes map predictably to GUI state and CLI exit
  codes. The exit codes are fixed (`spec/team_compiler/settings.md` "CLI"): deployment adds
  none, a degraded run exits 1 and an aborted one 3. What remains is the outcome types for GUI
  state.

  Deployment is transactional across generated CPKs and the savefile, with backups and
  rollback. PES launches only after the complete transaction succeeds. (No system CPK is part
  of it: the Fox referee marker is a collar model inside the refs CPK,
  `spec/team_compiler/referees.md` "Referee export processing".)
- **Superseded installed outputs.** Within the teams slot run this is solved: every slot is written
  each multi-CPK run (content or the empty placeholder), so stale parts cannot survive. What
  remains:
  - the single-CPK-versus-multi-CPK crossover: a `4cc_99_test` left from a test compile is not
    touched by a DLC compile, and vice versa (decide whether that needs a message);
  - the rule that an unrecognized user file is never deleted.

  Retired official names are handled by the DpFileList upgrade's confirmed per-file deletion.
