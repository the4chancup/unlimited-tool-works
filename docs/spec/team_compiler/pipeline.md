# Unlimited Tool Works: Compiler spec: Pipeline

Part of the [Compiler spec](README.md).

## Per-export pipeline walkthrough

This section specifies, step by step, what happens to a single export. The steps describe *behavior
to reproduce*, not code to translate (see `README.md` "Relationship to the older compilers"): the implementation
operates on the object model, and only the game-facing output must match Red's. Red module names
(`Engines/python/`) mark where each behavior is authoritatively specified. The structure is
adapted throughout to the new export format.

### 1. Reader

1. **Discovery**: the exports folder (`exports/`) is scanned for directories and
   `.zip`/`.7z` archives (the extension compared case-insensitively; other files are ignored),
   taken in the order of their source names (`vtree::fold_name`). Each source's `ExportStarted`
   names it by its file name, extension included, so a folder and an archive sharing a stem stay
   apart in every console line.

   Exports containing a `NO_USE` or `NO_USE.txt` marker file at the source's own root (before
   nested-folder normalization; the name compared case-insensitively) are skipped with
   `export_disabled`. They do not participate in duplicate-ref detection or run planning, and
   produce only an informational log entry.

   The scan runs once per run, the Compile button's (`gui_run.rs`, which runs the CLI's
   `compile`) included.
2. **Export display name and team name**: `export_display_name` is the complete archive/folder
   stem and is used only for source identity and presentation. The first non-empty token of that
   name (split on `.`, whitespace, `-`, `+`, `_`; a name with no token is rejected) is lowercased
   and wrapped in slashes to form the canonical `team_name` (`"/" + lowercase(first token) + "/"`,
   for example `co - Spring 2026.zip` → `/co/`). `team_name`, **not** the complete export name,
   is the lookup key in `teams_list.txt` and the `/xx/` label shown by the compiler.

   Lowercasing is Unicode `str::to_lowercase`, applied identically to the teams list's Name
   column on load. It is the same fold on both sides, which is what Blue's `str.lower()`
   comparison did (Python's `lower()` is Unicode-aware too). The distinction is theoretical for
   board names, which are ASCII, but the rule is written so nobody re-derives it.

   `/refs/` and `/balls/` are both reserved keys:
   - If the key is `/refs/`, the export is routed to referee processing. Referee exports use the
     game's fixed numeric ID 999 internally, but 999 is not a valid normal `TeamId`. At most one
     non-disabled refs export may participate in a run: the Reader already knows every source's
     `team_name`, so it detects duplicate refs exports at discovery time. Each conflicting export
     is skipped with `multiple_ref_exports` and never enters validation or planning.
   - If the key is `/balls/`, the export is not team content at all. It is skipped with an info
     message (`export_balls_skipped`) pointing at the
     [Balls compiler](../../plans/balls_compiler.md), which owns balls exports.
3. **Memory acquire**: the memory budget works at **task granularity** (a model folder, a kit,
   the logo, …), improving on Blue's per-export all-or-nothing accounting. A task's budget share
   is acquired when its contents load and released as soon as the writer has written its packed
   entries. Content shared by a player's face/boots/gloves tasks stays charged until all three
   have been written. Peak memory is bounded by the tasks in flight, not the exports in flight.

   Granularity is also limited by the container. Plain-folder exports (the main DLC workflow)
   and `.zip` archives support lazy per-folder loading (direct file reads / per-entry random
   access). Solid `.7z` archives must be decompressed in one pass, so a 7z export is resident as
   a whole until its folders are written, and the budget accounts for its full size.

   An oversized acquisition (`size > cap`) must wait specifically for `in_flight == 0` and then
   proceed alone; it must not wait for ordinary capacity, which can never satisfy it. (See the
   core spec's Parallelism section; its semaphore pseudocode must preserve this oversized-request
   branch.)
4. **Load**: the export's **structure** is always loaded eagerly (folder tree, file
   names/sizes, roster, link files: what validation and ID assignment need; kilobytes). File
   **contents** are read per task, as owned bytes, through the export's `ContentSource`
   (`reader/source.rs`) as its processing tasks start (native `sevenz-rust2`/zip parsing;
   `Thumbs.db`, `desktop.ini` and `.DS_Store` ignored).

   No mutable extraction or patch-staging tree is used: export transformation happens in memory
   between source reads and CPK output. Final CPK output may use temporary files for atomic
   write-and-rename.

   **Source exports are read-only**: the compiler never writes into an export folder or archive.
   Every auto-fix (nested-folder flattening, generated kit configs, derived kit colors, …) exists
   only in the in-memory tree and is reported as a message, so the user's submission stays
   exactly as they made it.

### 2. Per-export serial steps (coordinator)

1. **Root normalization**: a folder is a **usable export root** when it directly holds one of
   the export's content folders (`Players`, `Kits`, `Faces`, `Boots`, `Gloves`, `Portraits`,
   `Common`, `Collars`, case-insensitive) or a root `logo*` image; root metadata alone
   (`colors.txt`, `notes.txt`, `players.txt`, `README.txt`, …) does not make one.

   If the export root is not usable, its child folders are scanned for a usable export root.
   Exactly one candidate is flattened in memory (`nested_folders_fixed`) with loose root files
   preserved (an outer `notes.txt` beside `wrapper/Players/` stays the export's `notes.txt`).

   Separately, a content folder whose only entry is a folder of its own name that itself holds
   only folders (`Players/Players/03 - A/`, `Kits/Kits/p1/`) is flattened one level too,
   reported with the same `nested_folders_fixed`. An inner folder holding files is content, not
   a doubled layer (`Boots/Boots/boots.fmdl` is the shared boots folder `Boots`).

   **Intentional deviation from Red** (whose `team_id_get.py` takes the first matching child):
   several usable candidates are ambiguous and reject the export (`nested_root_ambiguous`), and
   a loose root file colliding with a flattened file at the same virtual path rejects it too
   (`nested_root_conflict`). This is consistent with the suite-wide rule that collisions are
   rejected, never silently resolved.
2. **Validation, in two passes**: validation is read-only, and its expensive half, the deep
   pass, runs on the worker pool like compilation ("Deep format pass" below). Every finding is
   independent and per scope, and the report keeps the export's file order whatever the
   scheduling.
   - **Structure/roster/path pass (`aesthetics_export`)**: operates only on the eager descriptors and
     small required metadata. It validates virtual-path safety, folder and file naming, root shape,
     roster syntax and identity, link targets, source-format pairing, extension-based allowlists,
     and **texture stem conflicts** (two image files with the same stem but different extensions in
     one model folder: `texture_stem_conflict`), without loading model, texture, or archive
     payloads. This is the pass used by shallow archive checks.
   - **Deep format pass (format crates)**: runs over the sanitized export the structure pass
     leaves, before identity and planning. The Compiler materializes each scope under the
     memory budget and delegates FMDL, `.model`/MTL/XML, glTF, texture, kit-config and
     `settings.toml` parsing to their owning crates. What they find goes back to
     `aesthetics_export` as content findings, and the sanitized export is derived again with
     them ("Content findings" in the [Aesthetics export
     spec](../aesthetics_export/object_model.md)). So a content finding follows the structure
     pass's rules: it drops the folder or file it names before any ID is planned for it, a
     dropped shared folder or `Common/` file takes the players linking it down, and
     `pass_through` keeps what is eligible.

     The pass checks what `compile` reads and nothing else. A file planning leaves unread is not
     checked, since its findings would drop what `compile` builds without it:
     - a model another representation of its stem beats, in a model folder or in `Common/`;
     - a per-kit model variant left out, the folder's roles read as planning reads them, with
       the folder's `ingame_face` marker and over every source the part is built from,
       `ModelFolder::roles` (not in `Common/`, where a linked set's variants are all checked,
       whichever one a player loads);
     - in a source whose own `face.xml` controls it, a model the xml does not reference, and on
       PES 15-17 a `.mtl` too, a referenced set's variants counting as referenced;
     - a file below a `Common/` subfolder on PES 18-21 that no `.common` link names and no
       linked model or `.mtl` brings, and there a `Common/` `.mtl` that no selected `.model` and
       no Common `.model` link takes, by a followed `face.xml` or by the search;
     - a kit texture the target does not emit;
     - a refs export's kits, logo, portraits and collars, as its root `colors.txt`;
     - on PES 15-17, a `face_diff.bin` beside a member's `face.xml` holding a `<dif>`.

     A `Common/` model another representation of its stem beats is dropped with its winner
     (`common_model_beaten_dropped`), so planning never selects a file the pass did not
     check.

     On PES 15-17 an FMDL whose every mesh is hidden (`invisible`) is dropped the same way with
     the Info `model_hidden_dropped`, and a `.common` link naming it with the same Info on the
     link (a drop rides on a finding, so none is silent), unless the link names a kit's set that
     also holds a visible model. So no task converts or names a model
     that draws nothing: the task converting a model is not always the one naming it (a Common
     model's linking face lists it, a shared boots folder's merge takes it), and a task-time
     omission left the other task naming a file nobody wrote. On PES 18-21 the file is packed
     as it is, the game drawing nothing of it as the member saw.

     The pass's own lookups (a model's `.mtl` search, a `.mtl`'s texture stems) see the
     `Common/` files the report keeps, an eligible Error's file included under `pass_through`,
     so the pass never drops a player for a file `compile` packs.

     A failure only processing can meet (a conversion, a merge, a packing) stays a task
     failure: it drops the task's unit and cascades nowhere. The CLI `check` has no live check
     and runs both passes on every source kind, archives included, so a model error the next
     `compile` would report is never missed by the `check` before it.

     The deep pass runs on the run's worker pool. Within an export its model folders (player
     and shared) and `Common/`'s files are checked in parallel, and so are the files of one
     folder, each worker reading its own file. The few files left (the `Portraits/` files, the
     kits, the logo) are checked in order. The findings are collected in the export's file
     order.

     A folder source's reads are independent. An archive is one handle behind a lock (a `.zip`
     inflates one entry at a time, a `.7z`'s reads copy out of its one decompressed buffer), so
     there only the checks run in parallel. The file a worker holds is not charged to the
     memory budget: at most one per worker thread is held at a time, except a player's
     contested copies of one texture, which are held together while they are compared. A
     `.7z`'s buffer is charged as before.

     Exports held as folders or `.zip` files are also checked in parallel with each other:
     nothing in their check waits for memory, and a cup's exports are nearly always compiled
     from plain folders. `.7z` exports are checked one after another, once the others are
     done, because a worker waiting for its folder's files takes other work, and a `.7z`
     export's check started that way can wait for a permit held by the export suspended below
     it on the same thread, forever. Each source's findings are reported in discovery order
     either way.

     Routing only lists each source (a folder's tree, an archive's header), so the sources are
     routed in parallel and no archive is decompressed for an export routing sets aside.

     A source's small metadata is read by its check, through the handle the deep pass then
     reads its contents from: a `.7z` is decompressed once for the metadata, the structure pass
     and the deep pass, under one permit. `check` releases it when the deep pass ends.
     `compile` keeps a small archive's buffer and permit for its tasks and releases any
     other's the same way. A small archive is one of at most an eighth of the cap that leaves
     the cap free of kept archives by at least `MIN_FREE_BUDGET` and the run's largest other
     `.7z` (`spec/libs/pipeline.md` "What a solid `.7z` is charged").

     Measured at 4.7 on two VGL26 exports of 0.6 and 1 GB, the serial pass took 0.5 to 0.8 s of
     a 1.7 to 3.1 s folder compile: most of it model parsing on one, whole-file reads of
     8192-pixel textures (for their headers) on the other.

   Together the two passes cover these categories, adapted from Red's `export_check.py` to the
   new format:
   - **Nested folder fix**: `Players/Players/` and similar are auto-flattened with a warning.
   - **Player folders**: normal teams are numbered via the folder name, which starts with its
     number (01–23), or the authoritative root `players.txt` mapping (01–23); referee exports
     require `players.txt` mappings in 01–35 and may map the same folder to several slots (see
     "Player numbering").
     Duplicate slots are rejected; unnumbered-and-unlisted folders are rejected. Model files are
     categorized (face/boots/gloves) and validated per mode:
     - Fox: allowed FMDL names (`face_high`, `hair_high`, `oral`, `fcl_hair`, `boots`,
       `glove_l`, `glove_r`);
     - pre-Fox: `.model`/`.mtl`/XML structure checks (`face_edithair.xml` and `hair.xml`
       rejected).
   - **Shared folders** (`Faces/`, `Boots/`, `Gloves/`): same model checks. Every folder must
     be referenced by at least one player link file (a warning if orphaned, an error if a link
     references a missing folder).
   - **Root files**:
     - `colors.txt` and `notes.txt` are optional. A present `colors.txt` must parse, and a
       non-empty `notes.txt` must be valid UTF-8 (an optional UTF-8 BOM is stripped).
     - `players.txt` is optional for normal teams but required for referee exports. When
       present it must satisfy the shared roster grammar and mapping rules. A missing referee
       roster reports `players_txt_missing`.
     - Unexpected root files are warned about. A root `README.txt` (case-insensitive) is known
       and ignored: the Team creator writes one, and human readme files in exports predate it.
     - Referee exports additionally permit `ref_marker.dds` and `ref_lists.txt` (the Fox
       referee hook's file; not read, not packed).
   - **Kits**:
     - kit folder names must start with one of `p1`–`p9`, `g1` or `all`
       (`kit_folder_invalid`) and may carry a label after a hyphen or a space; duplicate slots
       are rejected (`kit_slot_duplicate` discards both);
     - `all/` textures are merged into every kit lacking the stem (`kit_textures_inherited`),
       and `all/` itself may hold nothing else (`kit_all_file_ignored`) and must have kits to
       serve (`kit_all_unused`); grammar and merge in "Kits" in the [Aesthetics export
       spec](../aesthetics_export/README.md);
     - a `Full` export's missing `config.toml` is auto-generated from the template
       (`kit_config_generated`; a `Midcup` kit without one keeps its slot's installed config
       instead, see "Bins accumulation");
     - a `Full` export's missing `colors.txt` has its two menu colors derived from the main kit
       texture (`kit_colors_derived`: dominant-color extraction via `libs/color_tools`, see the
       [library crates spec](../libs/README.md); a `Midcup` kit without one keeps its installed
       `UniColor.bin` entry, the colors it does not resend, as the old compile did), and a
       present file that yields fewer than two valid colors falls back to the same derivation
       after its `color_entry_invalid` warnings;
     - a `Full` export's kit with no derivable colors gets the loud magenta/black "no colors
       chosen" pair (`kit_colors_missing`, W; a `Midcup` one keeps its installed entry);
     - a `Full` export's kit whose effective textures lack `kit.dds` (an empty folder included)
       is a **placeholder kit** (`kit_placeholder`, I): it gets the bundled checkerboard texture
       and is otherwise a normal kit (see "Kits" in the [Aesthetics export
       spec](../aesthetics_export/README.md); a `Midcup` kit emits the textures it holds and
       keeps the installed ones for the rest, mask included);
     - a kit holds at most one `icon_<N>` marker, numbered 0–23 (`kit_icon_invalid` warns and
       falls back to the default);
     - at most one layout marker (`pre-fox` / `fox`, `.txt` tolerated; both →
       `kit_layout_conflict`, kit discarded);
     - textures named with the `kit` prefix (`kit.dds`, `kit_mask.dds`, `kit_chest.dds`, …);
     - supplied configs' FPC fields are checked against the team's FPC status (reconciled at
       compile time, see "FPC toggle" in the
       [Aesthetics export spec](../aesthetics_export/fpc_toggle.md)).
   - **Portraits/Logo/Common/Collars**:
     - portrait naming (`NN.*`, NN in 01–23, as a player folder is numbered);
     - root logo files (stem grammar `logo[_small][_<fit>]`, one file per role, main present
       whenever `_small` is, format in the raster allowlist: see "Root files" in the
       [Aesthetics export spec](../aesthetics_export/README.md); decodability is checked in the
       deep pass);
     - texture integrity (`texture_check`);
     - file-type allowlists per mode.
   - Processing consequences follow each message's effective disposition:
     - `DropFile` removes only that file;
     - `DropPart` removes only that face, boots or gloves package;
     - `DropSlot` removes only the invalid normalized roster assignment;
     - `DropFolder` skips that folder or equivalent atomic owning task scope;
     - `DropExport` blocks the whole export;
     - `AbortRun` terminates the run.

     `pass_through` overrides only eligible content-level `DropFile`/`DropFolder` dispositions;
     foundational path, roster-identity, and required-metadata failures are never overridden.
     See `plans/team_compiler/gui.md` "Cell states" for GUI outcomes.
3. **Export identity resolution**: after validation, a normal export's canonical `team_name` from
   the Reader is looked up in `teams_list.txt`. The list holds one row per team, tab-separated
   `ID` and `Name` columns, Name lowercased on load with the Reader's fold (see step 2 above).
   Further columns are ignored: the `MinBootsID`/`MaxBootsID` columns of Red's development-branch
   list are not read, and released Red's list has none (Studio derives the 40-ID block from the
   team ID, see "ID allocation" below). Rows whose Name is not slash-wrapped (Red's
   `Backup 1`, `VGL 55` placeholders) load but can never match. The complete
   `export_display_name` is never used as the lookup key.

   Valid normal `TeamId` values are 701–920. In Red, an unresolvable team prompts
   interactively; in Unlimited Tool Works an unresolvable normal team is a hard error
   (`team_name_unknown`).

   A successful lookup produces `ExportIdentity::Team { id, name }`; a referee export produces
   `ExportIdentity::Referees` without entering the normal teams list. The referee pipeline
   renders the game's fixed numeric ID 999 only at game-format boundaries. Either identity is
   wrapped in `ResolvedAestheticsExport` before run planning. (Red: `team_id_get.py`)
4. **Portrait extraction**: for `ExportIdentity::Team { id, .. }`, a player folder's `portrait.*`
   (any accepted image; a non-DDS source is encoded as "Portraits" in the export spec says) is
   renamed and staged with the portraits. The name is `player_{id}{NN}.dds` for PES ≤18 and
   `{id}{NN}.dds` for 19+. In Red, `portraits_move.py` stages face-folder portraits under the
   `player_` name and `export_move.py`'s Portraits pass applies the version-specific final
   name.

   An `ingame_face` marker or a `.copy` link emits **no face folder at all**, his boots and gloves
   parts going to player-specific folders on both engines (the categorization, rerouting and
   merge rules are "`ingame_face` marker" in the [Aesthetics export
   spec](../aesthetics_export/player_folders.md)).

   Without either, a player with boots/gloves but no face models still gets a (blank)
   face folder: the absence of the default PES face is the final element of FPC, so the folder
   must exist (the rule of Red's unreleased development branch; released Red generates no face
   folder, packing only those members ship). That holds for every roster-mapped player folder
   without the marker, a `.copy` link or a face model, whatever else it holds: a portrait alone,
   textures alone, a boots link alone, an empty `face/`, nothing. Referee folders follow the
   same rule: referees are full FPC, and a referee without a face model is one whose
   full-body model, split as boots, brings his head (`referees.md` "Referee export
   processing").

   The blank folder is:
   - on Fox, `face/real/{id}{NN}/#Win/face.fpk` holding only the template `face_diff.bin`, plus
     an empty `face.fpkd`, generated as every package's is (Red's `generic.fpkd` is that empty
     package; there is nothing in it to replace): no model, no `.skl`, no `.fclo`;
   - on pre-Fox, `face/real/{id}{NN}.cpk` holding a `face.xml` with one
     `<model level="0" type="face_neck" path="./oral_dummy_*.model" material="./dummy.mtl" />`
     and a `<dif>` from the template `face_diff.bin`, plus `oral_dummy_win32.model` (the
     template `dummy.model`) and `dummy.mtl` (an empty `<materialset>`).

   On pre-Fox a player's boots and gloves are models of his face, so his folder is blank only when
   it holds no model at all.

   The blank folder's diff is always the bundled template, whatever `face_diff.bin` the player
   folder holds: without a face model the file has no face to shape, and the two other files
   found in such folders across the VGL26 exports are outdated FPC-dedicated diffs.

   A face file left in a player folder with no face model, with or without the marker
   (`face_diff.bin`, `face_diff.xml`, on PES 18-21 `fcl_hair_sim.fclo`, and on PES 15-17 the
   member's own `face.xml` under the marker), is not read and is reported as
   `face_file_not_used`, by `check` too. It is an Info, since the output is what it would be
   without the file, and 467 face folders of the VGL26 exports hold one. Under the marker the
   reroute itself reports nothing: the marker is the member's own instruction.

   The same rule covers every other file a model folder admits that no package reads, planning
   giving it no role (`plan/roles.rs` `player_file`):
   - a `.skl` pairing no model;
   - a `.common` link to a kind no role takes (on PES 15-17 any link in a shared folder:
     reading one there is deferred until the cup next plays a pre-Fox version);
   - a `materials.toml`;
   - a `.xml`, `.bin` or `.fclo` under no face name.

   Such a file is not read and is reported `file_not_used`, a Warning, on the folder, by
   `check` too, over mapped player folders and every shared folder. It is a Warning, where
   `face_file_not_used` is an Info, because the member put a model, a skeleton or a link there
   and nothing wears it. Not reported:
   - a model another representation of its stem beats and the other engine's companions (step
     3 "Format conversion");
   - a left-out kit variant (`kit_variant_model_left_out`);
   - a Fox `face.xml`, whether it is followed or `xml_ignored_fox`;
   - on Fox, the distant hair (`hair_d_win32.model`, `messages.md` "User-supplied `face.xml`");
   - a file the structure pass already named (`file_type_disallowed`).

   A `Common/` file of a kind no task reads (`.fclo`, `.xml`, `.bin`, `materials.toml`) is
   `file_not_used` too, on the export. A Common model, `.mtl` or `.skl` directly in `Common/`
   no link or conversion takes is silent (a subfolder's on PES 18-21 is `file_not_used`, step
   4's "Common"): `Common/` is a library, and an entry nobody uses is not a mistake. A refs
   export's kits, logo, portraits, collars and root `colors.txt` are `file_not_used` (README
   "Phase 3 scope").

   Processing reads only the files a role names, so a file with no role never reaches a task;
   the finding is validation's, and the two agree because both read `player_file`.

   Conflicting portraits for the same number fail the export. Referee identity uses its
   separate slot-derived face paths and does not construct a normal `TeamId`. (Red:
   `portraits_move.py`, `export_move.py`)
5. **Notes collection**: a root `notes.txt` is strict UTF-8; an optional UTF-8 BOM is stripped
   and CRLF/CR newlines are normalized to LF. Invalid encoding reports the file-scoped
   `notes_encoding_invalid` and drops only the note. Empty or whitespace-only notes produce no
   entry. Valid non-empty content is stored as a manifest-staged non-model artifact under a team
   header (`/refs/` for a refs export), replacing Red's "Other Notes" extraction from the Team
   Note txt.

   `teamnotes.txt` is rendered only after final export outcomes are known: it is a
   deterministic UTF-8/LF run artifact, atomically replaced, ordered by canonical export order,
   and contains only accepted exports with non-empty valid notes. An
   *accepted* export is one run planning keeps, the set whose team colors are applied. The
   note's text is read while the export's source is open for validation, as the root
   `colors.txt` is, so no task reads it.

   The file is one entry per export: a header line `--- /co/ ---` (the export's team name),
   then the note, its line ends made LF and its leading blank lines and trailing whitespace
   removed, then one empty line between entries; the file ends with one LF.

   It is written (to a temporary file beside it, then renamed) once the run's CPK is in place,
   so a run that writes no CPK leaves the previous file as it was. A run that writes its CPK and
   has no note to collect removes a previous `teamnotes.txt`, as Red reset the file at every
   run: a file left over would show the notes of exports this run did not compile. A failure to
   write or remove it is `teamnotes_write_failed` (E, on the run), after which the CPK stays in
   place.
6. **Player folder categorization**: each player folder is categorized into optional
   face/boots/gloves inputs for run planning. Any category may be absent, for team players and
   referees alike: the unified player folder format has no separate face-folder concept, so a
   player folder with only boots/gloves is structurally valid. Run planning turns these inputs
   into model tasks.

   Normal teams receive boots/gloves IDs from the **hardcoded per-team block scheme**; referee
   tasks receive their fixed slot-derived `k99XX`/`g99XX` IDs instead (see "Player folders" in
   the [Aesthetics export spec](../aesthetics_export/object_model.md)). Assigned IDs travel in
   the `aesthetics_patch.toml`'s `boots_id`/`gloves_id` keys, on every engine.

   A missing local savefile stays a **warning** that skips only the savefile step: the patch is
   still written. Because allocation is deterministic (fixed per-team blocks, exclusive IDs by
   player number, a folder one player wears taking his, shared IDs in alphabetical order),
   recompiling the same exports later with a savefile configured produces identical IDs, so a
   CPK-now/savefile-later split remains consistent.

   A face-content FMDL with positive `skh_*_l`/`skh_*_r` weights is **hand auto-split** ("Hand
   auto-split" in the [Model conversion spec](../model_conversion/hand_split.md)), which makes
   the folder a gloves input even when no file is named as a glove. Categorization works from
   file names, before anything is compiled, and a gloves ID and a gloves task exist only for a
   folder planning sees with gloves, so the weights are read before planning. The deep pass,
   which already parses every model, records the models the split may take apart, and planning
   gives each player folder holding such a face part (its own model or a Common model a `.common`
   link brings in) a gloves task, the weighted model among that task's files.

   A `.model` named as gloves is recorded only when it holds more than hands: besides the finger
   weights it has weights on a bone of the body that the hand skeletons lack, such as an elbow's
   ("Pipeline integration" in the same spec, which also lists the gloves that stay whole). When
   it feeds a player's face on PES 18-21, planning makes it a part of that face, in the `fcl_hair`
   merge, and his gloves task still reads it for its hands.

   The face task and the gloves task each split the model, the face task keeping the body and
   the gloves task the hands. The split is deterministic, so the two agree, and a model needing
   it is rare enough (one full-body model and three designs' hand models on record) that
   splitting it twice costs less than a task that hands its output to another. Pre-Fox targets
   get the split with their face compilation, and a `.model` source compiled for Fox with its
   conversion.

   The same reading records the FMDLs holding a material of the `metal` family (the converter's
   own shader rule, so the pass and the conversion agree), whatever the target. Planning flags
   each model folder one of whose pre-Fox packages converts one (a player's face, an
   `ingame_face` player's boots or gloves, a shared boots or gloves output):
   - its textures task, planned for the template even when the folder holds no texture, emits
     the template environment cubemap as `env.dds` in the folder's texture home, unless a
     source of the folder holds an `env` texture or a texture link of that stem
     (`env.dds.common`), which the sampler then names in the team's Common output as any
     linked texture;
   - the converting package points each converted `Basic_CNSR` material with no
     `EnvironmentMap` sampler at it (the Unified model format spec's `environment` role),
     without consulting the flag: the converter writes `Basic_CNSR` for the family the pass
     flags with the converter's own rule, so the shader and the flag agree.

   The flag is planning's, not the converting task's, because the texture is the textures
   task's entry: a face CPK holds no DDS, and a task that emits what another task names would
   have to agree with it on the path, which the plan settles once instead. A metal FMDL
   directly in `Common/` (PES 15-17) gets its map the same way from the Common textures task,
   `env.dds` in the team's Common output unless a texture directly in `Common/` has the stem
   `env`.

### 3. Per-model-folder parallel steps (rayon)

After validation and export-identity resolution, a serial **run-level** planning phase resolves
`duplicate_aesthetics_export`, shared/Common dependencies, deterministic IDs, cross-export and known-path
collisions, `overrides/` precedence, canonical export order, and staged non-model artifacts into an
immutable **build manifest**. Its tasks cover model folders and the non-model work (kits, logo,
Common, collars, portraits, referee marker) alike. Each task is an atomic unit: it commits whole
or not at all.

Canonical export order uses normalized source-relative path plus source kind as its stable key,
never the potentially duplicated `export_display_name`: it is discovery's order, by the source's
file name (extension included, so a folder and an archive of one stem stay apart), case-folded
and then as spelled. `duplicate_aesthetics_export` is found before planning, by the validation
pass once every export's identity is resolved, so `check` reports it as `compile` does; planning
never sees the conflicting exports.

The manifest allocates every task an output namespace that cannot conflict with another task's.
A cross-export collision drops the losing task or export rather than an arbitrary entry that
could leave its model/XML/package incomplete; an override stays path-granular and intentionally
supersedes the export entry.

No preflight over the tasks' paths is built: no two tasks can claim one path today, so the
folder and export forms of `duplicate_path` have no trigger, and the writer's duplicate
invariant is the backstop. No two tasks can claim one path because:
- every path is keyed by the team's ID, a player ID, a boots or gloves ID of the team's block, a
  kit name or a player folder's name;
- two exports of one team are refused;
- the collisions inside one export are refused or merged before its tasks are planned;
- collars have `collar_id_conflict`.

A step that adds an output two tasks can claim adds the check with it.

Folder-internal names that depend on deep parsing (glTF material-role image names, model
fallback/merge products) are resolved deterministically inside that task and checked for
collisions within its allocated namespace, by name folded as the file system folds it
(`insert`: two files of one package whose names differ in case alone collide, as planning's own
duplicate check folds).

All identity, allocation, roster, portrait-conflict, and run-global collision checks finish
before tasks are dispatched. Deep task failures may be at most `DropFolder` unless the writer can
roll back the whole export. Each planned face/boots/gloves model folder is then processed as an
independent parallel task (Red: `export_move.py`):

1. **Format conversion**: when several source representations coexist (e.g. `boots.fmdl` +
   `boots.model` + `boots.glb`), selection is **target-native first, then glTF, then conversion
   from the opposite native format**. If the selected model's format doesn't
   match the target PES version, convert via the IR (see the [Model conversion
   spec](../model_conversion/README.md)). Until glTF support lands (Phase 7, after Release
   0.1.0), a selected glTF representation drops the folder with an error rather than falling
   through to the opposite native format, so the same export never compiles differently once
   glTF is read. Selection is per model stem, each stem on its own: a `hair_high.model` beside
   a `face_high.fmdl` is selected and converted, not dropped by a folder-wide choice, which
   would lose it silently.

   A selected native model of the target's own engine runs the conversion pre-check
   (`model_convert::needs_conversion`, `conversion.md` item 3 "When re-binding changes
   anything": a used bone the target's skeleton lacks, or a vertex blending bones whose deltas
   to the target's pose differ). It is then either packed from its source bytes, its texture
   paths pointed, or converted like a model of the other engine and moved onto the target's
   skeleton. `skeleton_retargeted` then says that bones moved, and a `bone_folded_*` finding names
   each bone whose weights went to another.

   Its bind pose is the `.skl` paired with it (a member's own, a Common model's, a hand-split
   face part's in the gloves task that re-converts it, which reads the face's `.skl` for that).
   An FMDL with none is taken to sit on PES 21's pose, the pose Red's template skeleton gave
   every Fox export, so without an `.skl` the check can find only a bone the target lacks or a
   difference between PES 21's tables and the target's.

   On PES 15-17 a `.model`'s pose is its own bone table, so the check needs no companion. The
   face, the shared boots and gloves writer (an `ingame_face` player's parts included) and the
   Common models task run it on every `.model` they pack, a moved model keeping the
   export's `.mtl` (the conversion's material set is dropped: moving bones changes no
   material). A `.model` whose `.mtl` is a Common file is read with that `.mtl`, which the face
   task's files include for it. A `Common/` `.model` with no `.mtl` in `Common/` is packed as it
   is (a linking player's own `.mtl` may define its materials, or nobody links it; the import
   has no set to read it with). A flagged model the import cannot read fails as any conversion does.

   Not pre-checked:
   - the models a member's own `face.xml` lists, and the hair the game loads by name beside
     it: the member assembles that face, and the compiler packs it as he wrote it. Beside a
     linked shared face's `face.xml`, his own hair that the xml does not name is pre-checked
     like his other models;
   - an FMDL collar on Fox.

   A Fox collar: no `.skl` is read beside one, and no Fox version's body table differs from PES
   21's on bones a measured model blends (4.17g3a: the game's own high-neck collar, the
   tracer's four FMDLs and the hand-split body are not flagged on any Fox version without an
   `.skl`). A `.model` collar: its materials live in the game's shared `uniform.mtl`, which the
   export does not hold, so the conversion takes the templates' copy of it (PES 17's,
   "Collars") as the collar's set, and a flagged one (the stock PES 17 collar is flagged on PES
   15, measured at 4.17g3b) is posed as any flagged `.model` is.

   A file only the other engine reads is ignored with no finding when its model is not
   selected (a `.mtl` beside a `.model` an FMDL beats on Fox) or when the target has no
   counterpart for it (`fcl_hair_sim.fclo` on PES 15-17): TC-MOD-26 keeps the unselected model
   itself silent, and its companions follow it.

   The `.skl` paired with an FMDL is its bind pose in a conversion, and is then not packed:
   moved onto the target's skeleton, the model no longer sits on the pose it describes. A
   converted model's material set is packed as `<stem>.mtl` beside it.

   The SKL the conversion generates takes the path a member's `.skl` of that stem would (the
   slot's skeleton, the merge rules), so a generated skeleton is not a new case. The exception
   is a role with no skeleton slot (`face_high`, `hair_high`, `oral`, a glove). There the
   generated SKL is dropped with no finding, whereas a member's own `.skl` is reported
   (`skl_no_slot`, for a glove `file_not_used`). The generated one needs no finding because the
   member authored no file, and the conversion's own findings tell what it changed.

   Every converted face gets a generated SKL, since its `skf_*` bones keep their own pose
   (`conversion.md` item 4) and the SKL covers every bone off the template tables. The Fox face
   output has no file for it (the game's own face packages ship no `.skl`; Konami's FMDLs carry
   the bind pose in `bone_matrices`, which the converter does not yet write: worklog 4.17 "Open
   for converge").

   On PES 18-21 a model with hand weights is converted first and split in the target's format
   as a native one is: the split code stays engine-native at the cost of a second IR round
   trip, milliseconds. On PES 15-17 it is split first ("Pipeline integration" in the [Hand
   auto-split spec](../model_conversion/hand_split.md)).

   Selection and conversion are the same in a shared folder as in a player's:
   - a shared folder's `.model` converts in its Fox Models task with its `.mtl`;
   - a shared `Faces/` folder's FMDL converts in each linking player's pre-Fox face with its
     paired `.skl`;
   - a shared folder whose selected model is a glTF is removed at planning with every player
     folder linking it dropped by `model_gltf_unsupported` naming the shared file, as
     validation drops a player whose link names a dropped folder: a player without the boots
     or face he linked would compile to something he did not ask for.

   A `.model` directly in `Common/` with its `.mtl`, on PES 18-21, converts in each linking
   player's Models task as his own `.model` does:
   - the link is baked away as a Common FMDL's is (step 7);
   - its `.mtl` is the one a `.model.common` link's search finds ("Link files (`.common`)" in the
     [Unified model format spec](../model_format.md));
   - the conversion's skeleton falls under the generated skeleton's rule above.

   A Common `.model` no player links is ignored there with no finding, since Fox has no Common
   model output.

   A shared `Boots/` or `Gloves/` folder's FMDL on PES 15-17 converts in the folder's own boots
   or gloves task, and an `ingame_face` player's FMDL parts in his. The boots and gloves writer
   converts an FMDL as the face does:
   - its paired `.skl` is the bind pose;
   - the `.model` goes in the FMDL's place, and its material set where a member's `.mtl` goes
     (merged into `boots.mtl`; packed for a glove as step 7 says and named by its
     `glove.xml` entry);
   - its texture paths are pointed at the package's texture home;
   - a metal material is given the environment map, which a shared folder's textures task
     emits beside its models.

   A conversion finding names its source below the task's folder (`face/hat.fmdl`), or by its
   export path when a player's task converts a shared folder's file (`Faces/Round/hat.fmdl`): a
   bare name would not say whose. A Fox file with no role in a shared folder (an FMDL a
   `.model` of its stem beats, its `.skl`, `fcl_hair_sim.fclo`) is ignored on PES 15-17 as a
   player's is.

   The game's own textures cross engines by rule, not by path:
   - the Fox `dummy_nrm`/`dummy_srm` an FMDL names are no texture at all (the FMDL import reads
     them as the role absent, `model_format.md` "Textures": pre-Fox has no sampler for a
     missing normal or specular map, so a converted `shaded` material takes the `Basic_*` rung
     its real textures give);
   - a kit stand-in (`team_kit*`, `team_gk_kit*`, written in the game's
     `dummy_kit*`/`dummy_gk_kit*`, "Kit-dependent assets") is pointed at the target's
     convention, on pre-Fox the team's Common texture directory
     (`model/character/uniform/common/<team>/dummy_kit.dds`, where a member's own pre-Fox
     `.mtl` names it `team_common_folder/team_kit.dds`), since the Fox directory means nothing
     to PES 15-17 and the modded exes substitute the stem there.

   The other way, a `.mtl` path naming the team's Common (`team_common_folder/<stem>.dds` or its
   long form, how a member's pre-Fox `.mtl` names a texture in `Common/`) is pointed at the
   first of the part's texture places holding its stem, nearest first, as any reference is.
   With none, it is pointed at the Fox Common texture directory, at its subdirectory below
   `Common/`, whether or not `Common/` holds the stem, since an installed CPK may hold it there.
   Whether it is supplied is decided apart, by the deep check (`mtl_texture_not_found` for a
   path nothing supplies, `mtl_texture_unused_missing` where no mesh uses it). A path naming the game's own file directly below the uniform Common
   folder that no texture place holds is written in the long form
   `model/character/uniform/common/<name>`, a short `common_folder/<name>` respelled to it.
   The same places written in the Fox long form (`team_folder/<sub>sourceimages/` and
   `sourceimages/` below the game's Fox common directory), as a converted FMDL's material set
   names them, are read the same way, the file name in each written `<stem>.dds`.
2. **ID replacement**: the team folder becomes the team's ID in file contents and in file
   names. The team folder is spelled `team_folder` in a `.mtl`, a `face.xml` and an FMDL's Fox
   common directory, the only spelling the deep pass admits there
   (`fmdl_common_path_invalid`, `mtl_common_path_invalid`). The file contents replaced are:
   - FMDL texture path tables, via the `fmdl` crate's texture-path rewriting,
     `ops::paths::rewrite_texture_paths`;
   - `.mtl` texture paths pre-Fox, the short `team_common_folder/` and `common_folder/` forms
     written long.

   An FMDL texture directory takes the same two short forms as a `.mtl`, so a member learns
   one spelling for both formats:
   - `team_common_folder/<sub>` (`<sub>` an optional `Common/` subfolder path such as `Boots/`
     or `kitN/`) stands for
     `/Assets/pes16/model/character/common/team_folder/<sub>sourceimages/`;
   - `common_folder/` stands for the game's own
     `/Assets/pes16/model/character/common/sourceimages/`.

   Both are read in any letter case.

   `sourceimages/` is the folder Fox keeps every Common texture in, which the short forms leave
   out. Each export FMDL's short directories are read as their long forms the moment its
   texture table is read, by one function. So every later rule (the deep pass's checks, the
   pointing above, this replacement, the PES 15-17 conversion) sees the long form alone, and an
   FMDL compiles to the same texture paths whichever spelling it uses (not the same bytes: the
   `fmdl` rewrite appends a changed path's strings and keeps the old ones, which nothing reads).

   We do not map `common_folder/` to the pre-Fox `model/character/uniform/common/` as a `.mtl`
   does: an FMDL is Fox's, and its Common textures sit in Fox's folder. A directory the short
   forms cannot spell (one below the team's Common not ending `sourceimages/`, one below the
   game's `sourceimages/`) is written long. The compiled FMDL always holds the long form with
   the team's ID, the path the game loads.

   The same read writes a kit stand-in's file name in the game's spelling (`team_kit.dds` →
   `dummy_kit.dds`, "Kit-dependent assets"), in an FMDL's texture table and in a `.mtl`'s
   sampler paths alike, so the compiled model names what the exes substitute.
3. **Fox mode fixups**:
   - FMDL files renamed by stripping prefixes to the allowed names (arbitrary names route to
     the `fcl_hair.fmdl` merge, Red's fallback generalized);
   - all models resolving to the same allowed name (including `.common` links to Common models,
     which Fox cannot load at runtime) **merged into one FMDL** (see "Common model links and
     model merging" in the [Team export spec](../aesthetics_export/README.md));
   - missing template files injected (`face_diff.bin`, `fcl_hair_sim.fclo` when
     `fcl_hair.fmdl` exists, and the default `boots.skl`/`fcl_hair_sim.skl` skeletons from
     template `body.skl` when no part brings a custom SKL for that slot; see "SKL pairing"
     there);
   - `face_diff.xml` converted to `face_diff.bin`.

   A hand-split model (step 6 of "Per-export serial steps") is split before its texture
   paths are rewritten: in the face task it is replaced by the body, in the gloves task its
   `glove_l` and `glove_r` become parts of those names, merged with any authored ones like any
   other part, their textures where the source part's are. The face task reports
   `model_hand_split` (I) on it. The model is imported without its skeleton: the round trip
   keeps the FMDL's own bone table, which is what the split keeps, and the body still pairs the
   source's `.skl`, if any. What the IR round trip reports (`model_convert`'s loss findings) is
   not shown: the round trip stays in one engine's format, so the step that words those losses
   for a converted model never runs on it, and on the measured model the only one was the
   dropped bone-matrix block, which no community FMDL carries.
4. **Pre-Fox fixups**:
   - `face.xml` created, with every model of the player folder listed under its category's type
     attribute (boots and gloves models included: the typed XML is why pre-Fox needs no
     per-player boots/gloves folders) but the hair the game loads by name, which keeps its name
     and gets no entry; or a user-supplied one checked and re-serialized (see "User-supplied
     `face.xml`" under the XML/MTL checks);
   - `glove.xml` for shared gloves folders;
   - `.common` links resolve to Common paths in the generated XML (Red's common-link behavior).

   On a pre-Fox target the team's Common output (the Common row of the Game paths table) holds
   the `.model`, `.mtl` and texture files directly in `Common/`, as Red copies the folder: each
   model under its packed name (below), each `.mtl` under its own name with every texture path
   naming a Common texture's stem pointed at
   `model/character/uniform/common/{team_id}/<stem>.dds`, each texture as DDS.

   A `.model.common` entry's `path` is
   `model/character/uniform/common/{team_id}/oral_<stem>_*.model`. An entry whose `.mtl` the
   search finds in Common, directly or through a `.mtl.common` link, names it as
   `model/character/uniform/common/{team_id}/<name>`, a `Common/` subfolder's file with its
   subfolder before the name (`.../common/{team_id}/jessie/oral_legs_*.model`, step 4's
   "Common"). The player's face CPK holds neither. A texture link (`hair.png.common`) points a
   player's `.mtl` path at the Common texture the same way.

   An FMDL directly in `Common/` is converted once there, by the Common models task, as the face
   converts a player's own (item 1):
   - it becomes `oral_<stem>_win32.model` with its material set as `<stem>.mtl`;
   - its paired `Common/<stem>.skl` is the bind pose;
   - its texture paths are pointed at the Common texture directory;
   - a metal material is given the environment map (step 6).

   A member's `Common/<stem>.mtl` beside it is two files of one name and fails the task. An
   `x.fmdl.common` entry names them as a `.model.common` entry does (`.../oral_<stem>_*.model`
   with `.../<stem>.mtl`). The link's own `.mtl` layering does not apply, because the FMDL
   carries its materials. Under `ingame_face` the link's FMDL converts in the boots and gloves
   writer as his own FMDL parts do, from the Common file.

   A model is packed as `oral_<stem>_win32.model` and its entry's `path` names it with `*` in
   the place of `win32` (`./oral_<stem>_*.model`), as the game's own XMLs and Red's do; the
   `material` names the `.mtl` as it is packed (`./face_high.mtl`).

   The generated file is the shape Red writes:
   - `<?xml version='1.0' encoding='UTF-8'?>`;
   - a `<config>` root;
   - one `<model level="0" type="…" path="…" material="…" />` per entry (`ratio="…"` last when
     set) indented by three spaces;
   - then the `<dif>` element with the diff's base64 on one line between two line ends;
   - CRLF line ends throughout.

   The entries follow the models' export paths, case-folded, and the dummy, when added, comes
   last.

   The packed name is the stem lowercased as Red does, with `oral_` and `_win32` each added only
   when the stem lacks it (an old export's `oral_hat_win32.model` keeps its name), and the type
   is read from the stem without them. `_ratio_<n>` is the token after `ratio_` up to the next
   `_` or the stem's end (`visor_ratio_2_parts` gives `ratio="2"`, where Red took the whole
   rest, `2_parts`). The `.mtl` is packed under its own name, its texture paths rewritten (step
   6).

   `xml_face_neck_added` is reported for a face holding a model; a blank face's dummy (step 4 of
   "2. Per-export serial steps") is the compiler's own and reports nothing. (Red's 3-digit glove
   ID padding, `g567` → `g0567`, has no equivalent: the Studio format has no ID-named folders,
   since IDs are auto-assigned. The Export upgrader normalizes old IDs when parsing them.)
5. **Texture conversion**: all image formats are interchangeable as texture sources (see the
   [library crates spec](../libs/README.md)): DDS, FTEX, PNG, JPEG, BMP, WebP, TGA, TIFF, JPEG
   XL. Material references (FMDL path tables, `.mtl`, `.materials.toml`) name textures by
   **stem** (filename without extension). The compiler resolves each stem to the actual file
   in the model folder and converts according to the selected PES version, not just the
   Fox/pre-Fox split.

   BC7 is supported on PES 19–21 only, which retain supported BC7 inputs. No compile encodes
   BC7: every version encodes raster sources, and PES 15–18 a BC7 source too, to BC3, with BC1
   for eligible fully opaque color textures under the library spec's alpha/role rules (`spec/libs/dds_convert.md` "Target codecs and CPU encoder"). Role-specific
   normal/data handling still applies; already-compatible blocks avoid re-encoding.

   A cube-map DDS (the `DDSCAPS2` cube bit, or the DX10 header's cube flag;
   `ftex::dds::is_cube_map`, the predicate the FTEX writer reads cube-ness by too, so the two
   cannot disagree) is not decoded. On PES 15-17 it goes out as it is, as the template
   `env.dds` does and as Red copies it. On PES 18-21 it is written as the FTEX cube map Red
   writes (`ftex::dds_to_ftex`: the color space's texture type with the cube bit, 0xD). A
   WESYS-wrapped cube map is not recognized (its header is compressed; no export has one) and
   fails its task as today.

   The only cube maps exports carry are referees' copies of the template `env.dds`, named by
   their pre-Fox `.mtl` materials (the converge census, 2026-10-09), a leftover of the pre-Fox
   template on PES 18-21. No Fox material samples a cube map (the community's shader
   reference, `resources/Materials.wikitext`: a Fox reflection is the GGX shader's own or the
   Glass shader's 2D `GlassReflection_Tex_SRGB`), so the Fox form is drawn by nothing, and the
   rule keeps Red's harmless output rather than adding a finding for it.

   A texture's role comes from its stem, its kit token left out (`pants_nrm_kit1`): one ending in
   `_nrm` (any case) is a normal map, any other is color, the suffix of the role table in the
   [Unified model format spec](../model_format.md) and of the game's own maps (`skin_nrm`,
   `oral_nrm`, `dummy_nrm`).
   It is not read from the sampler of the model naming it: a stem is converted once per folder,
   whichever models and samplers name it, by a task that reads no model.

   Raster sources decode via `image`, missing mipmaps are generated, and Fox output uses FTEX
   with target-appropriate headers. Two image files with the same stem but different
   extensions is a conflict (`texture_stem_conflict`). Zlib DDS compression is optional (PES
   ≤17), chosen by the `dds_compression` setting (`settings.md`).

   An in-memory conversion cache eliminates repeat conversion on the edit→compile→test loop;
   see the [library crates spec](../libs/README.md) for design and engagement rules (≤2-team
   limit, no disk persistence).
6. **Texture relocation to common** (player folders only): **all** textures of a player folder's
   own models (and a referee's), whether used by one of its models or several, are moved to a
   **per-player common subfolder** in the packed output, and the texture paths inside the FMDL/MTL
   files are rewritten to match.

   The destination is fixed at player-folder split time: the player's textures are set aside
   for the common subfolder and emitted once, and each parallel model task only rewrites its own
   model's paths. A folder mapped to several team or referee slots still emits its textures
   **once**, into a single common subfolder keyed by the source folder's name, and every mapped
   slot's instantiated model references that one location.

   This is Red's in-game-verified referee layout. Its preprocessing runs once per distinct
   referee folder, rewriting texture paths to the name-keyed per-referee common subfolder and
   copying the folder's common content once, before the per-slot instantiation pass. The paths
   are rewritten:
   - MTL/XML to `model/character/uniform/common/{team ID}/{folder name}/` (packed under
     `common/character1/`);
   - Fox FMDL to `/Assets/pes16/model/character/common/{team ID}/{folder name}/sourceimages/`.

   Referees are the team with ID 999 here, nothing more: the same path shape with `999` where a
   team's ID goes (Red's source spells the placeholder `XXX`/`000` before substitution).
   Textures referenced in place from the export's `Common/` folder sit one level up,
   `…/common/{team ID}/` (pre-Fox) and `…/common/{team ID}/sourceimages/` (Fox), which is Red's
   Common location on each engine.

   The shared textures commit once, after all of the player's face/boots/gloves tasks report.
   Identical destination bytes deduplicate. The same destination with different bytes from two
   combined folders (a texture `.common` link standing at a path counting as differing from a
   file there, two links as the one `Common/` texture they name) reports
   `shared_texture_conflict`, which leaves the player's folder out. `check` reports it too, by
   comparing the files as they are, and so does a compile before its tasks start: one picture
   stored in two formats counts as differing there, even where both would be written alike. That
   comparison misses one case, which the textures task still reports: a gloves folder that
   combines only with hands split off a face part of the player, of a face he links, or of a
   `.common` link's Common model. The player's own copy wins over a combined folder's (below).

   The player's texture sources are its own folder (its subfolders included, each texture
   resolved and emitted as `spec/aesthetics_export/player_folders.md` "Subfolders" says) and
   each shared face, boots or gloves folder it combines.

   Each of a combined folder's files stands at its path below the player folder, as his own
   file there would. A combined `Faces/Round/jessie/hair_high.fmdl` resolves nearest first from
   `jessie/`, among his textures and the combined folder's at each place, and its
   `jessie/skin.dds` is emitted at `jessie/` in his texture home. That is why the lookup
   mirrors that tree: a name resolves to the texture the game finds there.

   A source counts for the package it feeds: the player's own folder and a combined face folder
   for the face, a combined boots (gloves) folder for the boots (gloves). Stems compare
   case-folded.

   Local files win over imported ones. A texture path the player's own folder holds, as a
   texture or as a texture link standing there, is his whatever the packages: every model of
   his naming it (a combined folder's merged part included) uses it, and the combined folder's
   copy is left out, with `shared_texture_overridden` (I) when the two differ or his is a link,
   so a member overriding a shared face's texture sees it was meant. A player's material files
   layer over a Common-linked model's the same way.

   Two combined folders of different packages holding one texture path with different bytes,
   `_mip` files or `_mips_alpha` lists is `shared_texture_conflict`, and the player folder is left
   out, not only the lower package.
   The conflict is an Error a member fixes either way, and keeping the higher package would
   salvage part of a folder already reported broken while a kept model could still name a
   texture only the dropped package held. Two of one package cannot occur, a player combining
   one folder of each kind. Planning cannot tell which model names which texture (it reads no
   model bytes), so a source stands for its package.

   The writer commits a model folder's tasks as one group:
   - when the folder has two tasks or more, it holds their batches until the last one arrives
     (the textures, when the folder has some), then commits the packages that succeeded and the
     textures;
   - if the textures fail (`folder_pack_failed`), none of the folder's packages commit, since
     each would point at a texture the CPK lacks;
   - if every package failed, the textures stay out;
   - a folder that plans no package (one holding `ingame_face.toml`, a player's or a referee's,
     with textures and no model) plans no textures task, and each of its textures is
     `file_not_used`, since a texture serves a model and dead content in the CPK tells the
     member nothing.

   Rationale: a single, predictable location for every player's textures (no per-user-count
   special cases), and textures shared between the player's face/boots/gloves are packed once
   for free.

   **Shared model folders normally keep their textures with their own ID-based shared-model
   output.** When Fox combination instead merges a shared model into a player-exclusive FMDL,
   the shared folder's textures are copied to the player's common subfolder (all of them, not
   only those the merged part names: planning reads no model bytes, and a shared folder's
   textures are its models') and the merged FMDL's paths are rewritten. A shared output that is
   still used plainly keeps its own texture copy. This is compiler-internal (the export format
   has no common concept; the models' own texture references are the ground truth) and
   generalizes Red's referee-only common preprocessing (`referee_tools.py`) to every player.

   **Textures that resolve into the export's `Common/` folder are the exception: they are never
   relocated.** Whether reached through a texture link (`hair.png.common`), a stem set in a
   Common material file, or a Common-linked model's own textures (merged into the player's FMDL
   on Fox or not), such a texture is packed once in the team's Common output (the Common row of
   the Game paths table). The model's path is rewritten to point there, on both engines, as a
   member's `team_common_folder/` path points there with the team ID substituted (Red's
   `common/XXX/` handling, whose `XXX` the Studio format spells `team_folder`, `messages.md`
   "User-supplied `face.xml`"). Relocating them per player would defeat the reason a texture is
   in Common (one file for many players), and Common is a location the game already reads on
   both engines, so nothing is gained by moving it.

   The rule in one line: *resolved in the player folder → the player's; resolved in Common →
   the team's* (format side: "Link files" in the [Unified model format
   spec](../model_format.md)). **Intentional deviation from Red's packed layout for teams**
   (verified extensively in-game for players as well as referees, across versions): see the
   parity test section.
7. **Packing**: a pre-Fox face is packed into one nested CPK for each player ID or referee slot,
   whose entries repeat the outer path (`common/character0/model/character/face/real/{id}/face.xml`
   and so on, as in Red's output and the installed PES 2015 DLC). Pre-Fox boots/gloves emit loose files
   in the shape of the installed DLC's:
   - a shared boots folder's model as `boots.model` and the `.mtl` it uses as `boots.mtl` (the
     game loads them by those names and every DLC boots folder has exactly them; a folder
     holding several boots models merges them with `pes_model::ops::merge`, as `ingame_face`
     does);
   - a shared gloves folder's models, under their own names lowercased at their paths below the
     folder, as a face's are but without the `oral_` and `_win32` affixes, and the `.mtl` files
     they use, at the root (below). A `.mtl` no model uses is not packed, the same rule as an
     `ingame_face` player's own gloves folder, which a `.mtl` of his boots must not reach. The
     models are
     listed in a generated `glove.xml`: the shape of the generated `face.xml` with no `<dif>`,
     each entry's `path` `./<name>.model` as Red and the DLC write it (`./<sub>/<name>.model`
     for a subfolder's, as `face.xml` lists one), its type from the model-name table;
   - either folder's textures as DDS at their paths below the folder, each `.mtl` path naming
     its texture relative to the packed `.mtl`: `./<stem>.dds` beside it, `../<stem>.dds` for
     the folder's root texture a gloves subfolder's `.mtl` resolves nearest first, a boots
     folder packing its one `boots.mtl` at the root. PES 17 loads the `./` and `./<sub>/`
     paths but not the `../` one, so every gloves `.mtl` is packed at the root (below).

   Fox mode packs allowed types (`.bin`, `.fmdl`, `.skl`, `.fclo`) into an FPK plus a generated
   empty `.fpkd` (player-owned and merge-copied textures having been relocated to the
   per-player common subfolder; plain shared-output textures remain in that model's own texture
   location). Packed entries are emitted to the writer queue.

   In a gloves output on PES 15-17 (a shared folder's, or an `ingame_face` player's own, both
   built by the same code; his textures name game paths, so only the `.mtl` names change for
   him), every `.mtl` the output packs (a member's, or a converted model's `<stem>.mtl`) sits at the
   output's root, named by its path below the folder with each `/` written `_`, lowercased:
   `grip/materials.mtl` packs as `grip_materials.mtl`, a converted `grip/glove_r.fmdl`'s set
   as `grip_glove_r.mtl`. `glove.xml` names it there (`material="./grip_materials.mtl"`)
   while the model keeps its subfolder path (`./grip/glove_r.model`).

   The `.mtl`'s textures are then named from the root, `./<stem>.dds` or `./<sub>/<stem>.dds`,
   never `../`. The textures stay where they are packed, and the lookup still resolves nearest
   first from the `.mtl`'s source folder.

   The game does not load a `.mtl` texture path that climbs out of the `.mtl`'s folder. In PES
   17 Edit mode (2026-10-15) a right glove whose `grip/` `.mtl` named `../magenta.dds` drew
   white, and so did the game-rooted `model/character/glove/<id>/magenta.dds`. A root `.mtl`
   naming `./magenta.dds` or `./sub/magenta.dds`, a `grip/` `.mtl` naming `./magenta.dds` beside
   it, and a `grip/` model whose `.mtl` sat at the root all loaded.

   We move the `.mtl` files rather than copy each texture a subfolder `.mtl` reaches above into
   its folder, which the textures task, emitting each texture once at its path, would have to
   learn from the `.mtl` files. We also move them rather than pack the folder flat, which would
   collide two subfolders' `glove_r.model`.

   Two `.mtl` files whose flattened names meet (`grip/a.mtl` and a root `grip_a.mtl`) fail the
   task as any two files of one packed name do. PES 15 and 16 are unmeasured and taken to read
   as PES 17 does (the same engine).

### 4. Per-export non-model steps

These are logical per-export steps (Red: `export_move.py`, plus `bins_update.py` for its
namesake step). They are ordinary manifest tasks and may run
alongside model tasks once their dependencies are satisfied: this section describes behavior,
not a serial scheduling requirement.

- **Kits**: per kit (each `KitFolder` of the validated export; `all/` is not one): a `Full`
  export's missing kit configs (`config.toml`) are generated from the template, retaining the
  template's five `[colors]` defaults and its FPC kit values (the template carries them
  whatever the team's FPC status). A `Midcup` kit without one emits no config of its own, its
  slot's installed config standing (see "Bins accumulation"). The kit's two-color `colors.txt`
  (grammar: "Root files", "Colors" in the [Aesthetics export
  spec](../aesthetics_export/player_folders.md)) feeds only `UniColor.bin`, not the config's
  distinct five RGB fields. Supplied configs' FPC fields are reconciled with the team's status
  (see "FPC toggle" in the [Aesthetics export spec](../aesthetics_export/fpc_toggle.md)).

  The kit's *effective* textures (own files plus the `all/` files it inherits, already merged
  by `aesthetics_export`) are renamed by replacing the `kit` prefix with the kit's ID,
  `u0{team_id}{slot}`, and converted. For example `kit_chest.dds` in team 701's `p2/` becomes
  `u0701p2_chest.dds`; an inherited `all/kit_back.dds` becomes `u0701p1_back.dds`,
  `u0701p2_back.dds`, … one per kit, since the game has no shared kit textures. Each kit task
  reads a shared file itself: kit tasks stay independent, and the game-facing output is
  byte-for-byte what a copy in the kit folder would give. A `Midcup` kit's textures are packed
  as they are, the installed ones staying for the rest.

  Two textures the game requires are **filled from bundled templates** when a `Full` export's
  effective set lacks them:
  - `kit.dds` from the placeholder kit texture: a placeholder kit, reported once
    (`kit_placeholder`);
  - for pre-Fox targets only, `kit_mask.dds` from the mask template, silently, as Red's
    `kit_masks_check` did (most kits ship no mask: 70 of 641 surveyed).

  **Mask and srm are engine-specific, not two names for one map**: pre-Fox reads `{kit}_mask`,
  Fox reads `{kit}_srm`, each by name convention only. The config's five texture fields (main,
  back, chest, leg, name) never name either, in any game (all 788 PES 17 and 1359 PES 21 stock
  configs checked; the community converters' "rewrite `_srm` to `_mask` in the config" touches
  the `chest` slot and is a no-op). Their channels mean different things (stock PES 17 masks
  average (148,133,13), stock PES 21 srms (75,141,0): Fox packs specular/roughness/metallic),
  so **neither is ever converted into the other**: a channel formula would be invented, not
  taken from anywhere. Rule:
  - `kit_mask` is emitted for 15–17 targets and `kit_srm` for 18–21;
  - the one the target's engine does not read is **not emitted** and reported once
    (`kit_texture_not_used`, I), as is a `kit_*` stem outside the seven the compiler builds
    (`kit_spec`), both dropped from the set at planning so that the kit task never reads them;
  - a pre-Fox target lacking a mask gets the template as above;
  - a Fox target lacking an srm gets nothing: Red never made one, the game falls back on its
    own, and 0 of 365 kits in the maintainer's library ship an `_srm` at all (14 ship a mask).

  This is what the community converters do for Fox→pre-Fox (drop the srm, write a flat
  (150,130,0) mask; Red's template is flat (151,130,0), the same default) and the mirror of it
  for the direction none of them handles. Dropping a `_mask` on Fox targets is an **intentional
  deviation from Red**, which converts it to FTEX and ships a file the game never opens.

  The placeholder is the **magenta/black checkerboard**, the Source-engine "missing texture"
  pattern every 4cc viewer recognizes, so a placeholder that does get rendered (a stray
  non-full-body player, the GK) is read as exactly what it is, not as a black kit someone
  chose. It is 64² DXT1 with a full mip chain like Red's mask template (~3 KB, so a full-body
  team's nine placeholder kits cost nothing), with 8-pixel checks so the two-color 4×4 DXT1
  blocks encode it losslessly. It passes the kit-texture checks by construction and is never a
  source for color derivation.

  **Layout conversion**: when the kit's layout marker names the other engine than the target
  (`pre-fox` compiled for 18–21, `fox` for 15–17; see "Kit layout marker" in the [Aesthetics
  export spec](../aesthetics_export/README.md)), the kit's emitted textures that the uniform
  models map (the effective `kit`, and its `kit_mask` / `kit_srm` where the target takes one)
  are decoded, **re-laid out** and re-encoded before the rename/convert step, reported once per
  kit (`kit_layout_converted`, I). This applies to the kit's own or inherited textures only: the
  placeholder and the mask template are flat and engine-neutral, so a placeholder kit with a
  map of its own has the map re-laid by its marker and reported, the placeholder never
  (TC-KIT-20).

  Only the two **sock islands** differ between the layouts: the shirt, sleeves, collar strip
  and shorts sit at the same texels in both. The re-layout is a fixed table of axis-aligned
  rectangle moves, `KIT_LAYOUT_REMAP`, two bands per sock island, in the units of a 2048-px
  texture and scaled to the texture's own size. On the left sock, pre-Fox u 8–168 ↔ Fox u 8–128
  and pre-Fox u 168–448 ↔ Fox u 128–376, over v 632–1160 in both; the right sock is the mirror
  image (u → 2048 − u).

  A band is resampled along u only, row by row, from its own source rectangle (Lanczos3, the
  compiler's one resampler; near the rectangle's edge the filter uses only the texels inside
  it), so rows never mix and a flat band stays flat. The Fox→pre-Fox table is the inverse of the
  pre-Fox→Fox one, so the two are one const read in either direction.

  Every texel outside the destination rectangles keeps its value (for pre-Fox→Fox that includes
  the strip the narrower Fox sock leaves, u 376–448, which no Fox model reads). A BC1 or BC3
  source keeps the very blocks no destination rectangle touches: the rectangles' outer edges
  are multiples of 8, so on a 2048 or 1024 texture they fall on block edges and the rest of the
  kit is not compressed a second time. A BC7 source is encoded whole: a kit laid out for PES
  15-17, which cannot read BC7, is not held as BC7, and one laid out for Fox and compiled for
  PES 15-17 is re-encoded anyway. So is a source in any other codec the suite has no encoder
  for (BC2, BC4, BC5): its touched blocks cannot be written back, so its conversion encodes it
  whole. The same move is applied to every mip level the source carries, the rectangles scaled
  to the level and rounded to whole texels (a band rounded to no width is skipped).

  **The games' own uniform models (the base data CPKs) are the source of truth** for the table,
  read by `scripts/provenance/kit_uv/`.

  *Outlines* (`kit_uv_diff.py`): the sock islands span u 8–440 pre-Fox and 8–372 in Fox (left;
  mirrored on the right), v 640–1152 in both; the shorts islands have one outline in both (u
  16–644 / 1404–2032, v 1164–1948).

  *Socks* (`kit_uv_sock_angle.py`): the two engines' sock meshes are different meshes on bodies
  of different proportions, so texels are paired per row (v does not move: each row sits at the
  same fraction of the sock's length in both, within 0.03) by two measures that do not depend
  on the leg's size or place, the angle around the leg's axis and the fraction of the ring's arc
  length. Both engines put the seam at the same angle (about 112°, within 3°) and turn once
  between the island's ends. The Fox unwrap is uniform (each 16 px holds about 4.4 % of the
  ring everywhere) and the pre-Fox one is not (3.0–3.3 % at u under 100, rising to 4.1–4.2 %
  from u 256 on), which is why one scale does not fit: the map's slope rises smoothly from
  about 0.7 to about 0.93. Two bands approximate it: the table sits within 6 px rms of the angle
  pairs and 10 px rms of the arc pairs (one scale: 10 and 15; three sock variants, both
  islands). That residual is mostly real: the two measures differ from each other by up to
  about 9 px, and the map shifts by up to about 10 px either way with v, which no rectangle
  table follows.

  *Shorts* (`kit_uv_pants_height.py`): not re-laid. On the shorts u runs along the body's
  height, and a nearest-3D-point match (`kit_uv_fit2.py`) showed Fox texels 36–60 px "lower";
  that was the Fox body standing 33–44 mm taller at the hip (44–59 px of u), not the layout. In
  both engines the crotch notch and the waist sit at the same u (280 and 272, 640), each u
  holds the same fraction of the garment's height (within 0.01) and each v the same angle
  around the leg (within 6°). The two games only split the shorts between their model files
  differently (pre-Fox: `pants_*` up to u 460 plus a `_sub` strip; Fox: a `pants_*` hem strip
  up to u 184 plus a `_sub` body), which a texture does not see.

  No kit drawn by hand for both layouts exists in the community to check the table against.
  The nearest thing is PES Master's two kit creators (the PES 2017 one and the PES 2018-2021
  one), which draw the same 21 brand templates for each layout from named layers, and it is a
  cross-check, never a source. It agrees: its shorts are identical in both layouts (20 of 21
  templates), and on the socks nothing moves along v while its two bands (u 8–195 onto 8–137,
  then a shift of −60 px) sit within 15 px of the table.

  The table is lead-authored (it is a measurement) and lives with the kit step
  (`processing/kit_layout.rs`). Its test golden, `tests/fixtures/kit_layout/`, is where the
  models put each stripe of a striped kit, written by `kit_layout_fixture.py` from the models
  alone, never from the table; the table's stripe centres sit within 3.8 px of it. Placeholder
  textures are engine-neutral and are never re-laid out.

  `_chest`, `_back`, `_leg` and `_name` are glyph atlases the game reads cell by cell, not
  textures mapped through the uniform models, so the uniform table does not apply to them.
  Their own arrangement differs between the games' stock files, and neither engine reads the
  other's (`kit_leg_atlas.py`):
  - every stock PES 17 `_back`, `_chest` and `_leg`, 797 of each, stacks its ten digits in a
    column, 128×2048 or 64×1024;
  - every stock PES 21 one, 1,357 of each, lays them in a row, 2048×256 or 1024×128;
  - `_name` is a 4:1 strip in both.

  So a `_back`, `_chest` or `_leg` atlas in the other engine's arrangement is re-arranged into
  the target's when the kit is compiled. Its shape alone (tall or wide) says which arrangement
  a file has, so no marker is involved, and `_name` is left as it is (its letters sit in the
  same places in both games).

  The two arrangements are not the same cells turned. PES 15-17 put each digit in an equal
  tenth of the column. PES 18-21 put it in a fixed slot of the row, 160 long and the row's
  height in a 2048-long atlas, starting at 0, 190, then 200d - 60 (340, 540, ... 1740), each
  ending at the next slot's start if that comes first (digit 1's, at 340), about 150 empty
  after the 9. A slot has a column cell's proportions scaled by 1.25, and the same team's
  glyphs keep their proportions between the games, so a digit moves by a uniform scale (1.25
  into a row, 0.8 into a column), top edges together, the part past its slot's end left out.
  It does not move by stretching a cell onto a tenth, which the stock rows contradict
  (`number_atlas/README.md`, the table `NUMBER_ATLAS_SLOTS` in `processing/kit_layout.rs`).

  The re-arranged atlas is a row as long as the column, an eighth of it high, or a column a
  sixteenth of the row's length wide. Outside the glyphs it holds the source's top-left texel,
  which on every stock atlas is the glyph's color at alpha 0, so filtering never darkens a
  glyph's edge. Its top level is re-arranged and its mip chain generated by the conversion, as
  a raster source's is.

  The TOML config is compiled to the game's 120-byte binary via `libs/kit_config`
  (texture-name fields derived from the effective texture set, the PES 15 shirt-pattern
  clamp applied; see the [Kit config editor
  spec](../kit_config_editor.md)) and emitted under the game's kit-config name for its slot
  (old `XXX_DEF_1st_realUni.bin` pattern with the team ID applied).

  A supplied config's value past its packed field's maximum (the same on every version), or
  a shirt pattern PES 15 has none for, is reported by the deep pass, so by `check` as by
  `compile`, and clamped when the binary is emitted. The finding is
  `kit_config_version_clamped`, on the file (which is kept), and it names the field, the value
  and the maximum (`kit_config`'s `kit_value_out_of_range` and
  `kit_pattern_unsupported_pes15` findings).

  A sleeve or fit option the config's shirt model does not take (`kit_config`'s three
  `kit_*_requires_model_144_or_160` findings: cut-out short sleeves, undershirt-only long
  sleeves, the tight fit) is one Warning, `kit_config_option_ignored`, naming the option and
  the shirt model: three rows for one condition, "this model ignores that option", would say
  the same thing three ways. The config is checked as it is emitted, not as written: on a team
  whose kit-FPC status is On the FPC values set the shirt model to 176 (above), so a config
  written for model 144 or 160 with one of the options goes out on a model that ignores it,
  and the Warning names 176.

  The status is read from the export the structure pass kept, before the deep pass's own
  drops. So a team whose only `fpc_on` folder the deep pass drops gets the Warning with 176,
  while planning, which reads the status after the drops, emits the config unpatched. That
  folder's Error is in the same report, and a second status computation for one false Warning
  on a broken export is not worth its rule. A folder planning drops for its glTF
  (`model_gltf_unsupported`) is the same case: `check`, which plans nothing, may show that
  false Warning without the Error `compile` reports.

  `kit_config`'s two Infos (a shirt model outside the documented set, an undocumented sleeve
  value) are not reported by the compiler. In game a shirt model outside the set is a model the
  game has (150 is a sleeveless shirt on both engines) and a raw sleeve value draws the
  long-sleeve variant without sleeves, so neither tells a mistake from a choice; they are the
  Kit config editor's. So is its `kit_collar_zero`: the census of the kit configs on the
  maintainer's PC (`just kit-config-census`) found no config with a zero collar, so the finding
  meets only a value typed by hand.
- **Logo**: the game's three PNGs are *produced*, not passed through: the main `logo*` file is
  decoded (`image`, via `dds_convert`'s decoders), made square per its fit tag (`crop` /
  `stretch` / `fit`, default `fit`), resampled with Lanczos3 to 512² and 256², and encoded as
  PNG; the 128² one comes from `logo_small*` the same way when present, otherwise from the main
  image. Alpha is preserved (formats without it yield opaque logos). The three sizes are the same
  in every supported version (checked against PES 21's own files, not only ≤19-era exports).

  The three are named `emblem_0{team_id}_r_ll/_r_l/_r.png` (PES ≤19) or `e_000{team_id}…` (PES
  20+): Red's destination names unchanged, so the CPK layout is parity-identical. `_r_ll` is the
  512² one, `_r_l` the 256² one and `_r` the 128² one (the one `logo_small*` feeds when
  present), measured on team 701's files in PES 21's `4cc_45_uniform.cpk`.

  A source smaller than its largest target is upscaled and reported (`logo_upscaled`); a
  non-square source made square is reported with the mode applied (`logo_fit_applied`). The
  three files are one atomic producer: if any input fails to decode, no logo is emitted for the
  team.

  The geometry, for a source of w × h and a target of N²:
  - `stretch` resamples the whole image to N × N;
  - `crop` cuts the long side to the short one around its centre (the cut starts at half the
    difference, rounded down) and resamples that square to N × N;
  - `fit` resamples the image with its proportions kept, the long side to N and the short one
    to N × short / long (rounded half up, at least 1), and places it centred (the offset
    rounded down) on a fully transparent N² canvas.

  `fit` resamples before it pads, not after: Lanczos over a padded image would blend the logo's
  edge with the border's transparent black and leave a dark fringe. A square source is
  resampled as it is and reports no `logo_fit_applied`, whatever its tag; a source already at
  N² is not filtered at all. Each target is resampled from the source, never from a larger
  target.

  A source is *upscaled* when either of its sides is stretched to reach the file's largest
  target (512 for the main file, 128 for the small one): the long side under it for `fit`, the
  short side under it for `crop` and `stretch`. Both findings are per source file (context
  `file`, with `mode` or the source's `size` and the `target`). `logo_upscaled` is the deep
  pass's, so `check` reports it, scoped on the file it measures. `logo_fit_applied` is reported on
  the export's one logo task (`processing/team_assets.rs`), which is scoped on the main file: a
  failure drops the logo alone. The PNGs are 8-bit RGBA, written by
  `dds_convert::encode_png`. A DDS or FTEX source gives its top mip level.
- **Collars**: an FMDL collar compiled for PES 15-17 is converted as a player's
  FMDL with no `.skl` beside it is (`collar_12.fmdl` becomes `collar_012.model`), but its
  `.mtl` is not written. A collar in the target's
  own format is packed as it is:
  - an FMDL on PES 18-21 without the same-engine pre-check (step 3 "Format conversion" says
    why);
  - a `.model` on PES 15-17 through it, read with the templates' `uniform.mtl` as its set
    (below), so that one posed off the version's skeleton (the stock PES 17 collar is, on
    PES 15) is moved onto it as a player's `.model` is, its author's material names kept.

  The game draws every collar with the team's kit texture (pre-Fox: the base data's
  `uniform_config.xml` gives `nocloth` collars the `collar` model type and the shared
  `uniform.mtl`; Fox: the exe assigns the type), so a collar has no textures or `.mtl` of its
  own. On Fox its materials are the ones embedded in its FMDL, the author's (the diffuse
  overridden). On pre-Fox the shared `uniform.mtl` supplies them, so a collar *converted* for
  pre-Fox has its materials named as the stock collars' are:
  - On PES 17 the first material of the converted form (the FMDL's first; a part the converter
    splits off it for meshes whose alpha or shadow flags differ counts as another, the flags
    having no effect under `uniform.mtl`) becomes `uni_collar` and every other `uni_shirts`,
    the list collapsed to those two names with each mesh pointed at its name, since a `.model`
    lists a material once.
  - On PES 15-16 every material becomes `uni_shirts`: those versions' `uniform.mtl` defines no
    `uni_collar`, and their stock collars use `uni_shirts` alone (measured on PES 16's collars
    1, 50 and 105; PES 17's use both).

  The conversion's losses about a material (`mesh_flags_dropped`, `dummy_texture_added`, ...)
  are not reported for a collar: they describe the `.mtl` it never writes. A collar whose
  conversion fails is left out with `model_conversion_failed`, and the team's kits, which
  planning pointed at its ID before the task ran, wear the game's own collar of that ID.

  The reverse, a `.model` collar compiled for PES 18-21, names materials the game's
  `uniform.mtl` defines, and the converter builds an FMDL material from a `.mtl`'s shader and
  samplers. So the templates ship the stock `uniform.mtl` of PES 17, the newest pre-Fox
  version, and a `.model` collar converts with it as its `.mtl`, as a player's `.model`
  converts with his. It is one file for every version, not one per version: the collar
  materials it defines are what the conversion reads, and the newest is the one a collar made
  for any pre-Fox version was most likely made against.

  The FMDL's materials are then the target game's own, by name, not the converter's:
  `uni_collar` gets the shader `pes_3ddf_collar`, and `uni_shirts` `pes_3ddf_shirt_nb`. The rest
  depends on the game, as a reading of every collar in the four games' `dt35` CPKs showed. A few
  special ones aside (PES 18's 15, the 914 to 916 of PES 18 and 19, PES 21's 131), the games go in
  pairs:

  | | PES 18 and 19 | PES 20 and 21 |
  |---|---|---|
  | Technique of `uni_collar` | `pes3DDF_Collar` | `pes3DDF_Collar_NC` |
  | Technique of `uni_shirts` | `pes3DDF_Shirt_NB` | `pes3DDF_Shirt_NB_NC` |
  | Textures of both | `Base_Tex_SRGB` and `DetailMaterial_Tex_LIN`: `dummy.tga`; `SpecularMap_Tex_LIN`: `dummy_srm.tga`; `NormalMap_Tex_NRM` and `DetailNormal_Tex_NRM`: `dummy_nrm.tga` | `Pattern_Tex_LIN`: `uni_pattern.dds` |
  | Alpha flags of the meshes | 0 | 32 |

  The textures are the game's, in `/Assets/pes16/model/character/common/sourceimages/`. Both sets
  have the same parameters (`MatParamIndex_0` 40, `BlendNormalYParam` 0.666, `RepetitionParam` 80,
  `PatchAnisoRoughnessParam` 0.4, three more at 0), to which PES 20 and 21 add
  `PatternIndexParam` 1, and shadow flags 0. Many of PES 19's collars name another specular map,
  `accessory_srm.tga`; the set takes the one that most of them and all of PES 18's have.

  Two more things were settled in PES 19 itself (2026-12-30), with several collars on one kit:

  - **Vertex colours.** For PES 19 every vertex becomes white, with alpha 255 on `uni_collar` and 0
    on `uni_shirts`. PES 17's collars have no vertex colours, and where a collar without them should
    be, PES 19 showed plain black, even for one of its own once they were taken out. PES 19's own
    collars also use them to darken the folds, but nothing in PES 17's says where the folds are. PES
    18's own have no vertex colours, and PES 21 draws a converted collar in the kit's colours without
    them, so the other games get none, and those that a `.model` collar has are left out.
  - **The normal map** (`NormalMap_Tex_NRM`), the one place where the game's own collars have another
    picture. Theirs is `shirts_nrm.tga`, a picture of the creases that a collar's second UV map points
    into, and PES 18 and 19 lay it out otherwise than PES 17. With it, a converted collar showed the
    creases of another part. How far the map would have to move differs from collar to collar, so the
    flat `dummy_nrm.tga` takes the picture's place, for PES 18 too.

  We don't give every game PES 21's set, because PES 19 then shows the collar in colours that are
  not the kit's (in game, 2026-12-30). Nor do we keep the converter's materials (`fox3ddf_blin`
  from `uniform.mtl`'s `Shirt_NB`, with or without its samplers), which draw nothing on PES 21: two
  stock PES 17 collars converted that way showed the plain neckline of a collar ID with no model,
  where a copy of the stock FMDL under the same ID drew its collar (4.y-ingame2, 2026-10-10). A
  material of any other name fails the conversion.

  A glTF collar is dropped in validation with `model_gltf_unsupported`, so `check` reports it too,
  the file alone, since a collar is its own unit (its export compiles without it, as it does
  without a conflicting one). A collar already in the target's format, a `.model` on pre-Fox as
  an FMDL on Fox, keeps its author's material names: the author made it for that engine, and
  renaming what the game already finds would turn a working collar into a guess. Its bytes go
  out as they are, but a `.model` on pre-Fox the conversion pre-check flags is first posed
  onto the version's skeleton, as a player's `.model` is.

  Only a model directly in `Collars/` is a collar: one below a subfolder, kept when the
  file-type check is lenient (`file_type_disallowed`, Info), is neither named, claimed nor
  compiled, as a kit's subfolder file is not read (nor, on PES 18-21, a `Common/` subfolder's
  no link names or brings).

  These are custom collar models that replace one of PES's many stock collar models (the
  game's `nocloth` set). The compiler derives the replaced model's ID and sets it as the collar
  and the winter collar in all of the team's kit configs, which puts the custom model on every
  player at once, a quick alternative to per-player models. This automatic ID extraction and
  kit-config rewriting is an **intentional deviation from Red**, which passes collar files
  through without changing the configs.

  The replaced ID comes from the filename, which must be `collar_<ID>`, the ID with or without
  zero padding (`collar_12` and `collar_012` name the same collar). The file is emitted under
  the game's three-digit name, `collar_012.fmdl` on Fox and `collar_012.model` pre-Fox, at the
  target's `nocloth` path ("Game paths reference"). A name that doesn't parse, or an ID that is
  not a stock collar of the target version (the per-version sets, counted in the installed
  games' base data CPKs, are in `messages.md`, `collar_id_invalid`), reports
  `collar_id_invalid`.

  Two teams replacing the same stock collar ID is an error, which `check` reports too. Once every
  export is validated, a run-wide list of the IDs claimed so far catches it: the later claimant in
  canonical export order reports `collar_id_conflict` and its collar is discarded. The list starts
  empty. A file named for the FPC collar, 105, never reaches it: the deep pass refuses it first,
  as `collar_id_conflict` with FPC the claimant, since replacing that collar would break FPC teams
  everywhere. An export holds one collar: the configs
  take one ID. Its `Collars/` files are read in path order: the first valid `collar_<ID>` file
  whose ID no export claimed is kept, and every other valid `collar_<ID>` file is the same
  conflict, naming the export that claimed its ID or, when its ID is unclaimed, the export
  itself, which by then holds a collar.

  "All of the team's kit configs" includes, for a `Midcup` export, the kit slots it does not
  resend. Their entries in the working `UniformParameter.bin` get the collar in place, as they
  get the FPC values ([FPC toggle](../aesthetics_export/fpc_toggle.md) "Kit slots absent from
  the export are patched in place"), after them. A slot whose installed config cannot wear it
  (there is none, or it does not decode as a kit config) is left alone with
  `kit_config_collar_unpatched` (W, the team export's, naming the slot), unless the FPC patch
  has named that slot already (`kit_config_fpc_unpatched`): one warning per slot, whichever
  edit found it.

  Custom collars are **compatible with team FPC**: collar rewriting runs after FPC
  reconciliation, so the custom ID deliberately overrides the FPC collar value in the configs.
- **Common**: on pre-Fox: `.mtl` texture IDs and relative→absolute path fixes, `oral_`/`_win32`
  model-name prefixes, face XML references to renamed common models updated. In both modes:
  texture conversion, dummy ID replacement.

  On PES 15-17 a subfolder of `Common/` is packed under the team's Common output at its own
  path (`Common/refkit/x.model` as `common/<team>/refkit/oral_x_win32.model`, a model under its
  packed name), its files processed as `Common/`'s are. A member's `face.xml` Common path names
  it with the subfolder, and a `.common` link by sitting at the same path below a player or
  shared folder (`refkit/legs.model.common`, "Link files" in `model_format.md`). Red packed the
  whole folder, and the referee exports' `Common/refkit/` ("Referee export processing" in
  `referees.md`) is the one real use.

  On PES 18-21 a subfolder's file is read only through a `.common` link: one at its path below
  a player or shared folder (step 6), or one whose linked model or `.mtl` brings it ("Common
  textures" under "Resolved decisions"). One no link reaches is `file_not_used`.
- **Kit-dependent assets**: `kitN`/`kit1`…`kit9` tokens in file names and written paths (FMDL
  path tables, `.mtl` sampler paths, `face.xml` model paths) pass through **verbatim**. The
  modded exes match that spelling directly, and the historical `u0XXXp0` magic is legacy that
  only the Export upgrader understands and respells.

  In an export the legacy token is refused, as the old kit stand-in is. A legacy token (`u0`,
  three ASCII letters or digits, `p` or `g` and a digit, in the letter case the upgrader
  matches) is `kit_token_old`, naming the upgrader, before anything is compiled, when it
  stands:
  - in a file or folder name below a player, Boots or Gloves folder or in `Common/`;
  - or in a path a model, `.mtl` or `face.xml` there names to a file of the export, its
    folder's own or the team's Common, or, in a player, Boots or Gloves FMDL, to a game
    folder the upgrader rewrites to `./`: any but the game's kit texture folder and the
    folders below its common folder (checked by the deep pass).

  Before, a file so named packed as an ordinary texture and the exes' `u0???p0` swap still
  served it, so files spelled the old way lived on in exports nobody upgraded. We refuse rather
  than read both spellings because two spellings of one thing are what a new member cannot
  tell apart.

  The match is the upgrader's, one function in `aesthetics_export` for both tools, so whatever
  the compiler refuses the upgrader respells, and a case the upgrader leaves (`U0XXXP1`, a
  `u0XXXg` with no digit) is no token to either. The upgrader respells nothing in a shared face
  folder or a collar, so the compiler checks neither. A path into the game's own folders is not
  checked: the game names its kit textures `u0???pN`, and the upgrader leaves such a path as
  written. Nor is a path naming a texture the game supplies (a `dummy_` stem or a kit
  stand-in) in an FMDL, or in a `.mtl` into the team's Common, which the upgrader leaves as
  written too.

  A variant set serves the export's kit numbers from its fallback (`kitF`, else the lowest
  variant with `kit_variant_missing`): copied into each gap on PES 15-17, written once under
  the reference's spelling on PES 18-21, where FoxDen loads it for a kit without a variant of
  its own, unless the folder holds a file of that name, which then serves. Per-kit *model* sets
  collapse to one `face.xml` entry on pre-Fox or to the fallback on Fox
  (`kit_variant_model_left_out`), until the compiler builds the per-kit packages FoxDen reads.
  Rules and rationale: "Kit-dependent assets" in the [Unified model format spec](../model_format.md).

  How the compiler finds a set: a *variant* is a file whose stem holds the token `kit1` to
  `kit9` (delimited by `_`, `-`, `.` or the stem's ends, spelled exactly so), and the files of
  one folder whose stems differ only in that token's digit are one set, whose *reference* is
  the stem with `kitN` in the token's place. A file whose token is `kitF` belongs to the set as
  its *fallback*, and counts wherever this paragraph asks whether a set has a file. A set's
  fallback, in what follows, is its `kitF` file when it has one, else its lowest variant, and
  only the second reports `kit_variant_missing`. A path naming a `kitF` file (`pants_kitF`,
  `./kitF/x`) is not found by any check that looks it up, and the file is not emitted under its
  own name, but for a model or a `.mtl` of `Common/` on PES 15-17 (below).

  In any folder a texture's token may be a whole folder name instead (`kit1/x.dds`,
  `kit2/x.dds`): the files of one stem in sibling folders `kit1` to `kit9` (and `kitF`) are one
  set, whose reference is `kitN/x`, completed below as a stem set is, each copy in its number's
  folder.

  A texture set can lack a kit number the export defines (its `Kits/` folders `p1` to `p9`;
  `g1` is not a number of its own). When its fallback is the lowest variant, each such number
  is a `kit_variant_missing` on the folder, which validation reports before any task runs, for
  `check` and a compile alike. The set is completed later, by the task that converts the
  folder's textures (a model folder's, or `Common/`'s), which reports nothing. On PES 15-17 it
  emits the fallback's converted bytes under each missing variant's name. On PES 18-21 the gaps get no copy: the fallback's bytes are emitted once under the
  reference's name (`pants_kitN.ftex`, a folder set's in its `kitN` folder), whatever numbers
  the export defines, none included, since FoxDen keeps a path whose variant for the kit picked
  does not exist. A folder that holds a texture at that path already (a member's own
  `pants_kitN.dds`, in any letter case) gets none, and no gap of the set is reported: a second
  file of one path would stop the whole run.

  The set is found from the files, not from the models' references: a set exists only to be
  referenced, and reading every model's path table for the rare set
  nobody references would cost a second read of each model. An export with no kit folder
  defines no number, so no gap is reported or copied. A model's texture path naming a
  reference (`pants_kitN`) is pointed at the folder's texture home when the folder holds any
  variant of that set, the file name kept as it is.

  A model's category and allowed name are read from its stem with the kit token and one
  delimiter next to it removed (`boots_kit1` and `kit1_boots` are boots, `face_high-kitN` a
  `face_high`), on both engines. Read from the whole stem, `boots_kit1` names no suffix and
  would be face content, its meshes merged into the face's `fcl_hair` instead of the boots.

  On Fox, and on PES 15-17 where no `face.xml` names the set (below), a model file of a set
  other than its fallback in the same folder is not compiled. The same folder means every file
  the part is built from: the folder's own, directly and in its subfolders, and a combined
  shared folder's, the player's own winning a name both hold. A set split between them is one
  set, since the part merges them and two lone variants would both be drawn. Planning reports
  `kit_variant_model_left_out` on the folder, once per set that leaves out a file (a set of
  `kitF` alone leaves out none).

  A set's variants are its model files of either native format (`pants_kit1.fmdl` and
  `pants_kit2.model` are one set). A variant present in both formats is one variant, the
  target's format (`.fmdl` on Fox, `.model` on PES 15-17) its selected representation, as the
  selection order says.

  On pre-Fox every variant is packed under its own name and the set is listed once: the lowest
  variant's (`kitF`'s in a set of `kitF` alone) `face.xml` entries (its own, and its hands'
  when it is hand-split) with the kit token in their `path` and `material` spelled `kitN`, so
  the game respells the whole entry for the kit picked. The other variants get no entry. The
  set is completed as a texture set is: for each kit number the export defines that it lacks,
  the files the listed entries name, respelled for that number, are packed from the fallback's
  (its models, and its `.mtl` when the entries' `material` carries the token), and
  `kit_variant_missing` is reported on the folder, once per set and number, when the fallback
  is the lowest variant. The game skips an entry whose respelled model is missing, so without
  the copy that kit would show the player without the part, and a team adding a kit would have
  to add a model to every player with a set.

  A lone variant (`pants_kit1.model` with no other number) is an ordinary model, listed under
  its own name and not completed: the game loads it for every kit, which is what completing it
  would give, minus the copies and the warning.

  The set is found over the face's packed names after a linked shared face's files are copied
  in under the player's own, so a set split between the two (the shared folder's `pants_kit1`
  and `pants_kit2`, the player's own `pants_kit2`) is one set, as the copy makes it.

  The entry's `material` is the lowest variant's `.mtl` (the `.mtl` search), its token
  respelled when it carries the variant's own (`pants_kit1.mtl` is written `pants_kitN.mtl`; a
  shared `pants.mtl` is written as it is). So the game needs each other variant's `.mtl` under
  the respelled name: a variant whose own search finds another file is
  `kit_variant_mtl_differs` (W), the model still packed. A member's own `face.xml` naming a set
  (`./pants_kitN.model`) is checked through its lowest variant: `model_material_undefined`
  compares that variant with the `.mtl` the entry names, and a higher variant's materials are
  not compared with its respelled `.mtl`, a respelling that is processing's alone.

  This pre-Fox set listing holds for a player's face, its subfolders and a linked `Faces/`
  folder. Where no `face.xml` names the set, under `ingame_face` (his boots and gloves hold
  parts, not entries) and in a shared `Boots/` or `Gloves/` folder's own output (one
  `boots.model`, one `glove.xml` listing every glove, so every variant would be worn at once),
  the fallback is used and the others are left out with `kit_variant_model_left_out`, as on
  Fox: the member's base model is what both engines agree on.

  A lone variant (`pants_kit1.model` with no other number) is an ordinary model there, a part
  of his boots or gloves under the marker as any other. A `.common` link to a per-kit variant
  has no role on PES 15-17 (`file_not_used`): the Common models task packs the linked model and
  lists no set. A member's own `face.xml` may name a set of `Common/`
  (`team_common_folder/oral_pants_kitN_win32.model`): the entry keeps its `kitN` name, by which the
  game finds the variants that the Common models task packed. Such a set is not completed for a kit
  it lacks, so its `kitF` file serves none: it is packed with the others, under a name that the game
  never asks for.

  The kit stand-in (`spec/model_format.md` "Kit-dependent assets": `team_kit*` and
  `team_gk_kit*`, folded) is a **reserved, game-substituted name**. The texture-existence checks
  (`mtl_texture_not_found`, `material_texture_not_found`, FMDL path checks) skip it, and every
  output writes it in the game's spelling, the stem lowercased with `team_` replaced by
  `dummy_` (`team_kit_srm` → `dummy_kit_srm`, `team_gk_kit` → `dummy_gk_kit`), its directory
  compiled as any other path's (the team's ID for `team_common_folder/`). The compiler reads an
  export's stand-ins in the game's spelling where it reads a texture path for processing, by
  one function beside the short Common forms' ("ID replacement"), so every later rule meets
  the game's spelling alone, as it did before the Studio spelling existed.

  The old spelling in an export (a stem that, folded, is `dummy_kit` or `dummy_gk_kit`, alone
  or followed by `_`, in an `.mtl` sampler path or an FMDL texture entry) is
  `dummy_kit_name_old`, checked by the deep pass on the path as written. The game's own
  `dummy_nrm`, `dummy_srm` and `dummy_bsm`, and any other `dummy_` stem, are no stand-in and
  keep their names, never looked up.

  Red's `dummy_kit_replace.py` (copying the team's kit 1 textures over `dummy_kit*` in Common
  as a fallback for the substitution) is **not ported**: that fallback dates from when the
  substitution lived in Sider scripts; it is in the exes now and stable. Released Red never
  ran it either: the check that calls it looks for the team's Common in the wrong folder.
- **Bins accumulation**: team colors and per-kit colors are staged for in-memory copies of
  `TeamColor.bin` and `UniColor.bin` (fixed per-team byte offsets; Red: `bins_update.py`):
  - team colors come from the root `colors.txt`, when present: its first four valid colors,
    the `TeamColor.bin` record's capacity, slots it does not fill keeping the working bin's
    bytes;
  - per-kit colors come from each kit folder's `colors.txt`, or are derived from the main kit
    texture when it's missing (shirt-region dominant color plus either the shirt's second tone
    or the shorts-region dominant; `libs/color_tools`), with the menu icon number from the
    kit's optional `icon_<N>` marker, default 3.

  The `colors.txt` grammar is "Root files", "Colors" in the [Aesthetics export
  spec](../aesthetics_export/player_folders.md).

  A kit's entry goes into its team's `UniColor.bin` record by kit number (p1 to p9 are 0 to 8,
  g1 is 0x10): it replaces the entry of that number or joins the others, and the record is
  written again with its count, its entries in ascending kit number and unused entries after
  them (`FF` and seven zero bytes, as Red writes them). That merge is a `Midcup` export's: a kit
  it does not hold keeps its entry, and a team with no committed kit keeps its record's bytes.

  A `Full` export (`spec/aesthetics_export/object_model.md` "Coverage tag") rebuilds what the
  compiler holds for its team from the export alone, since the record's count is what makes
  the game offer a kit:
  - the `UniColor.bin` record holds its committed kits plus the entry each kit whose task
    failed had, as everywhere, and nothing else (the count theirs, every other entry unused);
  - every team needs one player kit and one goalkeeper kit, so a `Full` export holding no
    player kit folder is compiled as if it held an empty `p1/`, and one holding no `g1/` as if
    it held an empty `g1/`, each a placeholder kit (a `Midcup` export adds to kits installed
    and gets neither);
  - the team's kit configs in `UniformParameter.bin` (the entries named for its team ID,
    `714_…`) that the export's kits do not name are removed, a failed kit's entry kept as it
    was, and no absent kit slot is FPC-patched, there being none.

  A `Full` export with no root `colors.txt` still keeps its `TeamColor.bin` record's bytes
  (`team_colors_missing`): there is nothing to rebuild it from. What a `Full` export cannot do
  is remove files: compiled into a CPK above another that holds the team's older content (a
  midcup CPK over the cup's main one), a player or kit it no longer has still loads from below.

  A record whose counted entries repeat a kit number is the base game's placeholder for a team
  with no kit colors (ten white entries numbered 0 under a count of 2, 750 of the bundled
  base's 821 records) and is read as holding no kit, which makes a first compile's record the
  one Red writes. A record holds ten entries; when the merge gives more (possible only with an
  installed entry the export format has no slot for, a second goalkeeper kit) the
  highest-numbered are left out.

  A `Midcup` kit folder gives only what it holds:
  - without `config.toml` it emits no config of its own: its slot's installed config is edited
    in place like an unresent slot's (the FPC values, then the collar, with the same findings,
    and the template written where nothing is installed or the installed config does not
    decode, `kit_config_generated` on the kit folder);
  - without `kit.dds` it is no placeholder: the textures it holds are emitted, the installed
    ones staying for the rest;
  - the `config.toml` it does supply names a `back`, `chest`, `leg` or `name` texture it holds
    or the installed CPKs before the run's already hold for its slot (a number font sent once
    in the `Full` export; with no installed CPK readable, only what it holds);
  - without a usable `colors.txt` it writes no `UniColor.bin` entry: the installed one
    stands, its colors never derived from a main texture.

  A kit's colors are its task's, and so are `kit_colors_derived` and the `kit_colors_missing` of a
  main texture that gives none, which take a decode. The `kit_colors_missing` of a kit with neither
  two usable colors nor a main texture is validation's, so `check` reports it. A `colors.txt` line that does not
  parse (`color_entry_invalid`) is the deep pass's, for the kit files and the root file alike. The root `colors.txt` is no task's file: its
  colors are read while the export's source is open for validation (a `.7z` is not
  decompressed again for them) and applied for every team export planning keeps, which also
  reports `team_colors_missing` for one without the file. A referee export has no record and
  its file is not read.

  Both color bins are written whole on every run that writes a CPK, with every record's header
  set from its position: the team ID (100 plus the record's index) and, in `TeamColor.bin`, the
  color count 4. A sound record is unchanged by this. An installed bin's record whose colors
  were written over its header (`resources/bins/README.md` measures them) gets its header
  back, so the game finds the team again, and keeps its other bytes until an export with colors
  is compiled for that team; `bin_header_repaired` names the bin and the teams, so the
  corruption is noticed.

  Kit configs are staged for `UniformParameter.bin` compilation (Fox only; Red's
  `UniformParameter{18,19}.bin` are only its bundled per-version fallback bases), the referee
  template tree's among them when a refs export commits ("Referee export processing" in
  `referees.md`). When the team's kit-FPC status is On, kit slots absent from the export are
  FPC-patched from the installed cup content (see "FPC toggle" in the [Aesthetics export
  spec](../aesthetics_export/fpc_toggle.md)).

  The slots patched are the kits the team's working `UniColor.bin` record holds, the ones the
  game offers, that the export has no kit folder for (a placeholder record holds none, and a
  kit number no slot names, a second goalkeeper kit, is left alone). We take the record, not
  every slot from p1 to g1, because a team's base entries cover all ten slots and a warning per
  slot the team never had would bury the one it needs. A kit whose task failed is not absent,
  so its entry is not patched either.

  Each such slot's `UniformParameter.bin` entry is decoded, given the FPC values when it lacks
  them (`kit_config_fpc_adjusted`), and encoded again. A slot with no entry, or one that does
  not decode as a kit config, is left alone (`kit_config_fpc_unpatched`). Both name the slot
  and are the team export's. A config so edited, or given the export's collar ("Collars"), is
  encoded again for the target version, so on PES 15 an installed shirt pattern of 12 or more,
  which PES 15 has none for, is clamped, and reported as a supplied config's is
  (`kit_config_version_clamped`, the team export's, naming the slot): the edit changes it, so
  the member hears of it. The bin is written whenever the run changes it: a committed kit
  config, a patched slot, a removed config.

  `check` reports the Warnings on these edits too (`kit_config_fpc_unpatched`,
  `kit_config_collar_unpatched`, `kit_config_version_clamped`). For a `Midcup` export that gives
  FPC values or a collar, it makes a normal compile's edits on the installed bins and writes
  nothing. It assumes every kit of the export will compile, and leaves these Warnings out when the
  installed CPKs cannot be looked in (with no `DpFileList.bin`, for example).

  A kit's UniColor/UniformParameter entry is applied only if that kit's task actually commits:
  a failed kit never mutates the global bins. Final bins are built after all task outcomes are
  known.

  The working bins are fetched from the user's installed CPKs, so recompiles update the current
  cup state. The download folder's `DpFileList.bin` (the binary list PES loads CPKs from) is
  walked from the bottom up, since the bottom has the highest PES loading priority (Red
  approximates the same precedence by sorting the DPFL's CPK names in reverse alphabetical
  order). As in Red, the walk starts just below the compiler's own output CPK, skipping it and
  anything with higher priority: this keeps each compilation idempotent even after newer midcup
  CPKs are added further down the list.

  One exception: in multi-CPK mode the walk starts at the bins CPK itself (`bins_cpk_name`),
  the copy installed in `download/`, for the working bins, the shared-IDs records and the
  loose kit configs. Both cups played on one install, the main cup and a side event compiling
  into `teams2`, write that one CPK, so a compile replacing `4cc_08_bins.cpk` builds on what
  it holds, and the bins CPK it writes keeps what the run does not rebuild: each team's
  shared-IDs record the run plans none for, and each loose kit config the run writes no file
  at, on every version, but for a kit that a team's `Full` export no longer has. On PES 2018 to
  2021 such a file sits beside its
  `UniformParameter.bin` entry, and the game needs both. A compiled team's colours, kits and
  record follow its export's coverage as in any other compile, so a `Midcup` export extends
  what the team has. The bins CPK's entries are not used for the texture and portrait
  lookups, which still start below it. A single-CPK or Midcup compile still skips its own
  CPK, and only the bins CPK's own records and configs are carried, never a lower CPK's:
  reading them would keep a row once copied from a lower CPK after that CPK is compiled again
  with a newer one.

  Each bin is taken from the first CPK the walk finds it in, with the supplying CPK reported;
  the bundled bases only serve from-scratch compiles. A bin no CPK of the walk holds comes from
  the bundled base, and so does every bin when the walk cannot be made: no PES folder, no
  `DpFileList.bin` (`dpfilelist_missing`), or a list that does not name the run's CPK, so
  nothing is known to come before it (the rule the texture lookup of "Resolved decisions"
  follows). A listed CPK with no file in `download/` is passed over. The walk opens every CPK
  listed before the run's, also once each bin is found. A normal run holding a refs export that
  a `NO_USE` file does not disable passes over the installed refs CPK, whether or not it ends up
  writing one; in test and sideload mode that CPK stays installed, so it is read. The texture
  lookup ("Resolved decisions", "A texture a model names must exist") needs every table of
  contents, and each is read once per run.

  The walk runs before any export is read, and a list, a CPK or a bin in it that cannot be read
  stops the run there (`installed_bin_unreadable`, Fatal), so the previous CPK is kept. We
  abort, not fall back to the next CPK or the bundled base, because the run's CPK sits above
  the ones it walks, and a bin built on an older copy would hide the cup's later kits and
  colors for every team the run does not compile. A bin is parsed as it is taken, so one that
  does not parse as its format (a `UniColor.bin` that is not whole records) cannot be read
  either: found there, not when the CPK is finished after every export was processed.

  The same walk locates pre-Fox kit-config bins for FPC patching. Bins updating is
  unconditional (Red's `bins_updating` setting is dropped; see "Resolved decisions").

### 5. Writer (single-threaded)

1. **Override priority**: the writer gives the `overrides/` tree (Red's `sideload/`)
   precedence over export entries at the same output path, and emits accepted overrides before
   export content in canonical order. Overrides target the normal team CPK(s);
   there is no refs-specific overrides tree unless one is introduced later.

   Every file below `overrides/` in the data directory is one CPK entry at its path relative to
   that folder (`overrides/common/etc/TeamColor.bin` is the entry `common/etc/TeamColor.bin`).
   `compile` lists the tree once, before its tasks start, and in the modes that apply overrides
   (normal and sideload; "Output-mode artifact routing") a tree holding a file is reported as
   `overrides_active` (the folder, the file count).

   The writer adds the override entries first, in path order, so they create the CPK even when
   no export commits anything. An entry a task or the bins then bring at an override's path is
   left out, the override having won, and reported as `duplicate_path` (Warning, on the run,
   naming the path); the task's other entries and its contributions to the bins are kept. An
   override that cannot be read fails the CPK (`cpk_write_failed`): a file the operator put
   there on purpose is not silently skipped.

   Paths compare exactly, case included, as the CPK's own duplicate check compares them: an
   override is made by copying a file out of a CPK, under the name it had there, so folding
   case would be handling for a spelling nobody produces.
2. **Incremental CPK writing**: the writer accepts completed task batches as they arrive, but
   final payload layout follows canonical manifest order, not arrival order. Per-task atomicity
   discards every staged entry from a failed task. Ordered draining and memory admission must be
   coordinated so waiting later batches cannot prevent the next batch from completing. Written
   entries release their bytes; shared/cache-owned bytes remain charged while retained.
3. **Duplicate invariant check**: all collision winners are decided deterministically: an
   override's by the writer (item 1), the others by the manifest (or, for deep-derived names,
   inside the owning task), never by rayon completion or writer arrival order. The writer treats
   any path that still arrives twice as an internal invariant violation.

   Canonical manifest order and normalized CPK timestamps make otherwise identical builds
   reproducible. The CPK header's tool-version string is `Unlimited Tool Works <version>` (the
   workspace version), so the same release reproduces the same bytes.
4. **Bins last**: after all exports complete, the accumulated bins (committed mutations only)
   are written.
5. **Output modes and targets**: normal (CPK), test (unpacked tree per export in `test_output/`),
   sideload (unpacked PES-folder structure in the game folder's `livecpk\`). Test-mode directory
   names derive from the canonical source key, not from potentially duplicated display names.
   Multi-CPK mode (the cup DLC mode) routes team content into **size-split `teams` parts** plus
   the bins CPK: see "Multi-CPK mode: teams parts" below.

   In normal mode referee content routes to its own CPK named by `refs_cpk_name`, separate from
   those team targets; `refs_cpk_name` affects only normal CPK mode (test mode writes referee
   content per export, sideload at its game paths in `livecpk\`: "Output-mode artifact
   routing"). The refs CPK is one of the run's CPKs when the run holds a refs export that is
   not disabled (known from the export's name and its `NO_USE` marker, before any of its files
   is read), in single and multi-CPK mode alike, after the others. The preflight judges it
   with them, and it is written, with the referee template
   tree, only when the refs export commits something, as the single CPK is written only when
   something commits. A refs export disabled by `NO_USE` counts as absent here as everywhere:
   the run writes and checks no refs CPK for it, and a deploying run does not ask
   `DpFileList.bin` to name one.

   The refs CPK is not the walk's boundary: it holds no working bin, and taking it as the
   earliest CPK would put every CPK listed between it and the team CPK (stadiums, parts,
   midcups) out of the walk. So the walk passes over the installed CPK of its name instead,
   when a normal run holds a refs export that is not disabled (the run replaces it, and a refs
   export's `.common` texture link is therefore never satisfied by an installed texture). A run
   in test or sideload mode replaces no installed CPK, so it reads that one too.

   The refs export's entries never go into the team CPK, the teams parts or the bins CPK. The
   team side is written only when a team export commits something, there are overrides, or, on
   PES 18-21, the referee template tree's kit configs went out: each is also the entry of its
   name in `UniformParameter.bin` ("Referee export processing" in `referees.md`). So a run
   whose only committing export is the refs export writes:
   - on PES 18-21, the refs CPK and the team side for the bins, in multi-CPK mode the teams
     parts with it, every slot the placeholder (step 6: the mode compiles the whole DLC from
     the root, and a root holding a refs export alone is a DLC with no teams);
   - on PES 15-17, whose configs are loose files alone, the refs CPK alone, with no bins, since
     the referees change none.

   An entry of the refs export at an override's path is left out like any other (the override
   goes into the team side, step 1).

   Every emitted CPK name (team, teams part, refs) is a validated `CpkStem` (shared `pipeline`
   type):
   - filename stem only, 1–28 characters from ASCII alphanumeric, `_`, `-`, and `.`;
   - no separators, control characters, trailing dot, Windows reserved-device names, or
     user-supplied `.cpk` suffix;
   - uniqueness is checked case-insensitively.

   Deployment/DpFileList/locked-file/marker-summary logic runs per generated CPK, including the
   refs CPK and every teams part.

6. **Multi-CPK mode: teams parts.** Red's multi-CPK split by *content type* (`4cc_40_faces` /
   `4cc_45_uniform` / `4cc_08_bins`) is replaced by a split by *size*: all team content (faces,
   portraits, boots, gloves, common, kits, kit configs, logos) goes into a sequence of
   **`teams` CPKs**, plus the separate bins CPK.

   The reason is a hard external limit: the cup DLC is versioned in Git, and Git for Windows
   cannot handle objects of 4 GiB or more (`unsigned long` is 32-bit under MinGW; the `size_t`
   conversion is still ongoing upstream in 2026). A **32-team** `4cc_40_faces.cpk` already sits
   at 3.77 GB, so a 48-team cup lands near 5.7 GB, well past the limit, while the uniform CPK
   was barely used. The faces/uniform distinction stops paying for itself, and one uniformly
   filled sequence of parts replaces it.

   - **The slots come from the DpFileList, midcup style.** The official DPFL reserves a run of
     numbered names with the same stem (`4cc_41_teams`, `4cc_42_teams`, …), exactly like the
     `4cc_61_midcup` … `4cc_75_midcup` run (and `4cc_20_stadiums` … `4cc_35_stadiums`). The
     compiler takes as its part slots every entry of the **official** DPFL (the embedded one,
     or its `templates/` override) matching `{prefix}_{NN}_{teams_cpk_stem}` (the
     `teams_cpk_name` setting names the stem, default `teams`), ordered by number.

     The stem match is **exact**: the text after `_NN_` must equal the stem, so `teams` never
     claims `teams2` slots. That is what makes a **second slot run usable for a side event**.
     With `teams_cpk_name = teams2` and the DPFL reserving `4cc_51_teams2` … in place of the old
     `4cc_50_other_faces`/`4cc_55_other_uniform`, the same compile fills that run instead,
     sharing only the bins CPK (there was never an `other_bins`).

     There is no parts-count setting: capacity is a cup-level decision made once in the
     artifact every user already receives, and the compiler can never emit a part the users'
     game will not load. How many slots and which numbers is the DPFL author's call; the
     official list reserves **five slots** per run (41 to 45, and 51 to 55 for `teams2`), which
     at the default cap gives 15 GiB, roughly 2.5× a 48-team cup.

     The slots are the official list's, not the installed one's, because the cup maintainers
     build the DLC with `--no-deploy` on machines whose install, if any, is not the DLC's, and
     the DLC is what users receive with the official list. A run that deploys then needs the
     installed list to name every CPK it writes (the parts, the placeholders, the bins CPK),
     each judged as the single CPK is ("Destination writability preflight"), so an older list
     is `dpfilelist_outdated`.
   - **Only a normal compile splits.** `multicpk_mode` changes where a normal compile's CPKs go;
     test and sideload mode write their loose files as they do without it.
   - **The run's first CPK is its boundary.** The working-bin walk and the installed texture
     lookup start below the earliest CPK the run writes in the list's order (the refs CPK
     aside: step 5), which is the bins CPK in the official list (its working bins and
     shared-IDs records at the bins CPK itself, above), since every part the run writes
     replaces the one installed under its name.
   - **The overrides go into the bins CPK.** An entry at an override's path is left out
     whichever CPK it would have gone to, so an override replaces a team's file as it does in a
     single CPK.
   - **Filling is deterministic first-fit by canonical team order, one team per decision, made by
     the writer on exact sizes.** Teams are never split across parts. The writer holds a team's
     task batches until the team is complete, then places the whole team into the current part
     if it fits under `cpk_part_max_size` (TOC included); otherwise it closes the part, opens
     the next slot, and places it there.

     This costs nothing measurable: the writer already lays out entries in canonical order, so a
     team's batches were waiting for their earlier siblings anyway. Holding them until the
     team's *last* batch lands adds a few seconds of retention for one team's compiled output
     (on the order of 100–250 MB) while the workers keep processing the next teams. A held batch
     gives its memory permit back when it is held, not when it is written: the team's next task
     cannot start until its charge fits, so a team whose charges exceed the budget would
     otherwise wait forever on its own held batches. The held team's output is thus the one
     thing outside the budget. Writing is disk-bound and writes the same bytes either way.

     No planning-time estimate, no sidecar state, and no hard-limit check is needed because the
     decision is made on bytes actually produced. A single team larger than the cap is
     impossible in practice at 3 GiB and is a fatal `cpk_team_exceeds_cap` rather than a silent
     split.

     Whether teams *could* straddle parts was considered (PES merges every CPK into one virtual
     filesystem, so the game would not care) and rejected for tidiness: a team living in one CPK
     is what maintainers expect when they open one. Minimizing Git churn is not a goal here: a
     cup DLC is compiled **once**; midcup changes go to the designated midcup CPKs (one per day,
     compiled in single-CPK mode with `cpk_name` set to that day's slot), so parts are never
     rewritten and cascading cannot occur.
   - **Every slot is always written.** Slots the run does not fill receive the **empty
     placeholder CPK**: the same 6,272-byte CPK, holding only an 11-byte file `placeholder`,
     that the official DLC already ships for unused `midcup`/`test`/`stadiums` slots
     (`4cc_68_midcup.cpk` is one). This satisfies the DPFL without relying on PES tolerating
     listed-but-missing files, and it makes superseded content trivial: a recompile that needs
     fewer parts overwrites the stale higher slots with placeholders.

     The placeholder is the shipped file itself, embedded
     (`resources/templates/placeholder.cpk`), not written by the `cpk` crate: our writer's
     layout is not CRI Packed File Maker's, and a copy is identical by construction where a
     re-creation would need a parity test of its own.

     Running out of slots (content exceeds `slots × cap`) is fatal: `cpk_slots_exhausted` names
     the shortfall so the DPFL author can add slots.
   - **`cpk_part_max_size`** defaults to 3 GiB, comfortably under Git for Windows' 4 GiB object
     ceiling, and is configurable. It applies to teams parts only. A single-CPK run that
     exceeds it (a midcup day gone wild) is not split (single-CPK names have no slot run) but
     gets `cpk_size_over_limit` (W), since the CPK is fine for PES and only the repository will
     object.
   - **No legacy DPFL support in multi-CPK mode.** Multi-CPK is run only by the cup maintainers
     assembling a whole DLC from the managers' exports, and they are always on the latest
     tooling. The compiler ships the current official DPFL as an embedded template (see
     "Resolved decisions"). When the installed one lacks the required slots, the compiler
     refuses the run with `dpfilelist_outdated` and offers the **DpFileList upgrade** described
     under "Post-processing".

   `test_output/` and `teamnotes.txt` are resolved beneath `output_folder_path`; a CLI
   positional exports-root overrides `exports_folder_path` for that invocation only.

   **Test mode is Red's step 1.** Red's `1_exports_to_extracted.bat` stopped after
   pre-processing, leaving the checked and edited export in `extracted/` with its original
   item-folder layout, before the files were rearranged into PES paths and packed. It was the
   one staged run that stayed useful during development, because it shows what the compiler
   *did* to an export before that is obscured by relocation and packing. Blue kept it as
   `--mode test` (processed model folders emitted under `{export}/{itemfolder}/{model}/`, no FPK
   packing, no game paths). The Studio keeps it under the same name for the same reason; a
   regression suite does not replace it. The suite says *that* final output differs from a
   reference; test mode is for the moments without a reference: developing a new pipeline step
   (glTF conversion, a new version's game paths) or a cup maintainer asking why a texture was
   renamed.

   Sideload mode is the complementary view: the same content *after* relocation, unpacked, what
   the CPK would contain. In Red's terms it is **steps 1+2** (`extracted/` →
   `patches_contents/`, the PES folder structure that step 3 packed), and its purpose is
   prototyping for aesthetics makers (cup streams never sideload). A runtime in the game serves
   loose files from that structure without a CPK, without touching `download/` or the
   DpFileList, and without restarting the game between iterations, so a modeler can compile →
   alt-tab → see the change.

   Output goes to `{pes_folder_path}\livecpk\`, the root that runtime serves (written with the
   same access path as deployment to `download/`, elevation included). Studio is the folder's
   only writer, so a sideload run replaces its whole contents with the run's output and a file
   dropped from the export never lingers there. The tree is staged like a CPK ("Staging" below)
   and replaces `livecpk\`'s contents only once the run has written it whole: a run that fails
   before the replacement, is aborted or writes nothing leaves the previous tree in place, as a
   normal run leaves the previous CPK. The replacement itself removes the previous tree, then
   renames the new one into place, or copies it when the rename fails, as it does when the
   output folder is on another drive than the game. A file of the
   previous tree held open stops the removal partway, and a copy that fails stops partway too:
   the run then fails naming the folder, and the next run replaces whatever is left. A sideload
   run deploys nothing to `download/`, so a missing `DpFileList.bin` is the Warning a
   `--no-deploy` run gets, and a `pes_folder_path` that is not a folder is an
   invalid configuration (exit code 2): there is no folder to put `livecpk\` in.

   The runtime is not Studio's:
   - **PES 18–21: FoxDen** (`Tools_4cc/FoxDen`, the community's `dinput8.dll` proxy, maintained by
     a close contributor, who takes requests). Its LiveCPK serves `livecpk\` while the folder
     exists, picks up files written while PES runs on their next load, and loads however PES is
     started, so a PES the user launched is served too. Studio neither installs nor drives it.
   - **PES 17: Sider 3**, the user's own, with `livecpk\` as a `cpk.root` line in its `sider.ini`.
   - **PES 15/16: none exists**, so `--mode sideload` with those versions is refused as an
     invalid configuration (exit code 2, the "CLI" section of `settings.md`). Pre-Fox
     sideloading is revisited after the first full release (decision entry
     "sideloading through FoxDen").

   The cost Blue paid, a second code path in the coordinator, is contained by deciding the
   **output target once, at manifest planning**, and consuming it at exactly one seam: each
   task's final *materialize* step (relocation to game paths, Fox FPK packing). In normal and
   sideload mode it relocates and packs; in test mode it places each processed entry by the
   export's layout instead, and packs nothing.

   A test-mode entry sits at `test_output/<source>/<folder>/<name>`:
   - `<source>` is the export's source as discovered (its folder name, or its archive's file
     name with the extension);
   - `<folder>` is the export folder the task works on. A portrait, the logo, a collar and the
     referees' marker are each a task of one file, whose `<folder>` is the one that file is in;
     for a file at the export's root there is none, and its entries sit directly in `<source>/`;
   - `<name>` is the entry's file name at its game path (`shirt.ftex`, `u0714p1.ftex`,
     `71405.dds`), behind the subfolders of `<folder>` its texture sits in (`jessie/hair.ftex`;
     a `Common/` kit set's `kit1/armor_bsm.ftex` and `kitN/armor_bsm.ftex`): the file name alone
     would put two textures of one name in one place.

   A model package's files are emitted once, by their names in the package (`fcl_hair.fmdl`,
   `face_diff.bin`), not packed into an `.fpk` per ID. A player folder's boots and gloves
   packages go below a `boots/` or `gloves/` of their own under `<folder>`: their files can
   share a name (one `.mtl` both use), which one folder cannot hold twice; the face's files
   and a shared `Boots/` or `Gloves/` folder's one package stay at `<folder>`'s root. The bins
   go under `test_output/_bins/`
   at their game paths, and `test_output/` is replaced whole once the run has written it, as
   `livecpk\` is, so an export no longer compiled leaves no folder behind.

   Everything upstream (checks, model conversion, texture work, name editing) and everything
   downstream (the writer, memory permits, events) is identical. Bins and `teamnotes.txt` are
   emitted in every mode. The loose-folder sink is shared between test and sideload modes. The
   parity test reads the normal run's CPK rather than a loose tree: the CPK is what ships, so
   parity checks its writer as well. A sink receives each entry by its output-relative path and
   knows nothing of game paths, which are the materialize step's alone, so a new output shape
   (another engine's archive tree, worklog 4.0a) is a new `OutputSink` variant, not a change to
   the coordinator or the writer.

### 6. Post-processing

- **Staging**: every generated CPK is written to a run-scoped staging folder,
  `output/.staging/{run_id}/`, beneath the `output/` folder next to the exe (created on demand). No
  CPK is ever written directly at its final path, so a failed or cancelled run leaves nothing
  half-written where PES or the user could pick it up.

  A run holds an exclusive lock on `.staging/{run_id}.lock`, taken before its folder is made
  and released after the folder is removed. Once it holds its own, a run removes every other
  `.staging/` folder whose lock it can take or that has none, a killed run's, and leaves the
  folders of runs still alive. A lock, not the folder's age or its process id, because the OS
  releases it when the process dies, however it dies, and std can take it on every platform.
- **Deploy CPKs**: deployment is **always attempted**; there is no `move_cpks` switch (see "Why
  no `move_cpks`" below). Each staged CPK is copied to
  `{pes_folder_path}/download/{name}.cpk.partial` (the download folder is normally on another
  volume, so this is a copy, not a rename). The old CPK is then moved aside to
  `{name}.cpk.old`, and the `.partial` renamed into its place. Moving the old CPK is the only
  step that needs it unlocked, and each rename is atomic, being on the same volume. The old CPK
  is not replaced directly, so that it can come back when a later step of the run fails ("One
  transaction" below).

  So a failure is named by its step, not by the OS error: the copy failing is
  `deploy_target_unwritable`, a rename failing `old_cpk_locked` (Windows reports a file held
  open without delete sharing as access denied, the same error as a folder needing
  elevation). Either removes the `.partial` and degrades the run (below). After the deployment
  transaction commits, the staging folder is deleted, so nothing is left in `output/`. Nothing
  else is written in `download/`, and no record of the installed CPKs is kept: Red's list of
  them (`patches_output/these_cpks_were_moved_to_download_folder.txt`) has no reader.

  A run that writes several CPKs (multi-CPK mode, or a refs export beside the teams) installs
  all or none:
  1. every CPK is copied to its `.partial` first;
  2. then each old CPK is moved aside to `{name}.cpk.old`, which is the step a locked CPK fails
     (`old_cpk_locked`: the ones already moved go back, the `.partial`s are removed, and every
     CPK of the run is promoted to `output/`);
  3. then each `.partial` is renamed into place. The `.old` files stay until the run commits.

  A `.partial` that cannot be renamed into place (a folder is at the CPK's path: it is no old
  CPK, so it is not moved aside) undoes the same way, the new CPKs already in place removed
  before their `.old` files go back, and is `old_cpk_locked` naming that CPK. Preflight findings
  about several CPKs are one finding each, naming them together: a list lacking every teams slot
  is one `dpfilelist_outdated`, not five. Renaming each new CPK over its old one could not be
  undone once the next fails, so the old CPKs are moved first, when moving them back is still
  possible.
- **Degraded run: promotion to `output/`**: if deployment cannot happen (`pes_folder_not_found`,
  `old_cpk_locked`, `deploy_target_unwritable`, `dpfilelist_missing`, ...), the staged CPKs are
  **promoted** to `output/{name}.cpk` instead of discarded: renames on the same volume, all of
  them or none, any previous CPK moved aside first as in `download/`. The message says so, and
  the CLI reports the error and the promoted path. `output/` is thus Red's `patches_output/` in
  its new place, reached by degradation or by `--no-deploy` rather than by a setting.

  A machine without PES installed compiles this way automatically: the CPK lands in `output/`,
  the bins are built from the bundled fallback bases, and the run says why. The savefile step
  is skipped.
- **`--no-deploy` (CLI only)**: skips the deployment, and the savefile step with it, and
  promotes the staged CPKs to `output/` as a clean run, no error. This is the production flag
  for cup maintainers building DLC on a machine whose install must not be disturbed, and for
  build boxes. It is a flag, not a persisted setting, because the GUI's job is installing into
  the user's game.
- **Why no `move_cpks`.** Red's setting existed because Red's bins came from its bundled
  `Engines/bins/`, so a compile was meaningful without a PES install. The Studio's pipeline is
  built around a present install: its bins accumulation reads the installed CPKs, the version
  selector checks the install's exe, and the savefile step reads the install's save.

  A "don't install" switch on top of it was carrying real weight:
  - dual-severity messages (`cpk_name_unlisted` W/E);
  - conditional checks (`pes_version_mismatch`, `dpfilelist_missing`);
  - a marker message (`ref_marker_requires_move`);
  - `run_pes` depending on it;
  - two preflight target sets;
  - and, worst, a coherence hole, since the savefile was still written while the CPK it
    referred to was not installed.

  The promotion path already had to exist for failed deployments, so the setting's only unique
  behavior was reachable at zero cost by degradation; the flag covers the one deliberate case.
- **DpFileList upgrade**: the compiler never edits `DpFileList.bin` as a side effect of a
  compile (the Balls compiler's "check, never write" rule holds for every tool). It does offer
  one explicit, consent-based action. The current official DPFL ships as an embedded template
  (`templates/` override applies, so maintainers can hot-swap it between releases).

  There is one official list, not one per PES version, and its entries are
  `resources/templates/DpFileList.txt`, one CPK per line in load order:
  - the eleven base CPKs (`4cc_01_db` to `4cc_18_referees`);
  - `4cc_20_stadiums` and its fifteen midcups (`4cc_21_stadiums` to `4cc_35_stadiums`);
  - the size-split slot runs of "Multi-CPK mode" (`4cc_41_teams` to `4cc_45_teams`,
    `4cc_51_teams2` to `4cc_55_teams2`) in place of the obsolete faces/uniform split;
  - fifteen midcups (`4cc_61_midcup` to `4cc_75_midcup`);
  - `4cc_99_test`.

  A numbered run counts from 1; the stadiums run counts from 0 because its first CPK is the
  base one, the midcups following it. Fifteen midcups of each kind are one per matchday of the
  longest cups. Every other layout an install may carry is not the official one, including the
  list of the last PES 21 cup. No installed list has this layout yet, so the embedded file is
  written for the release from that entry list. The game loads a list of this length whole:
  PES 2015 and PES 2021, one per engine, each loaded the last CPK of a 53-entry list in an
  in-game test (the longest installed list has 45), and the versions between them are taken to
  do the same.

  On every compile that deploys, at its preflight, the installed DPFL's entries are compared
  with the bundled one's, in order (`--no-deploy`, sideload and test mode install no CPK, so
  they compare nothing):
  - the same entries in the same order → nothing to do;
  - any difference, while every target of this run is listed → `dpfilelist_not_official` (W):
    the run compiles and deploys as usual, because a list edited on purpose, or an old DLC's,
    must stay usable, and the finding says how the list differs (entries missing, entries the
    official list lacks, or the order) and names the upgrade;
  - missing any target of this run (typically the pre-`teams` layout, or a list without
    `4cc_99_test` under the default `cpk_name`) → `dpfilelist_outdated` (F: the game would
    not load the CPK, and the run stops before reading any export, since the member has to
    upgrade the list and compile again anyway);
  - separately, a listed CPK with no file in `download/`, other than the run's own target →
    `dpfilelist_cpk_missing` (W), naming the files: when any listed CPK is absent the game
    rejects the whole download folder and runs vanilla, which is why a DLC ships a
    placeholder in every unused slot. The run compiles and deploys; the upgrade below writes
    the placeholders.

  With any of these findings the CLI prints the subcommand, `UTW compiler upgrade-dpfl`,
  and never upgrades on its own.
  - The upgrade is an **override, not a merge**: the bundled official DPFL replaces the
    installed file byte for byte, the old one kept as `DpFileList.bin.bak` (replacing an older
    backup: the list a user last had is the one worth keeping). The other cases:
    - a list that cannot be read as a list is replaced and kept the same way, with nothing
      renamed;
    - an install with no list gets the official one;
    - a list that is already the official one byte for byte is left as it is, no backup
      written.

    The aesthetics community gives zero support for custom-edited DPFLs (they have caused a
    long tail of problems), so preserving a user's own entries would be preserving exactly the
    state the upgrade exists to end. The command is honest about it: it lists every installed
    entry that the official list does not contain and that is not renamed (below) as
    `dpfilelist_cpk_dropped`, an empty placeholder aside.
  - **An old DLC's CPKs are renamed by stem**, a best effort so a DLC cut for an older list
    keeps loading under the official one. A name's stem is what follows `{prefix}_{NN}_`.

    Each installed entry the official list lacks, whose file is in `download/`, is matched to
    the official entries of its stem, trying in order:
    1. the same stem;
    2. the stem's alias (below), for a stem that another one took the place of;
    3. the stem without trailing digits (`stadiums0` is `stadiums`).

    The aliases are fixed:
    - `faces` and `uniform` are `teams`, and `other_faces` and `other_uniform` are `teams2`;
    - `stockkit` is `misc`;
    - `base` is `db`, or `misc` when the installed list has a `db`: the PES 2021 DLC of the
      4cc winter 2023 cup kept its database in `4cc_01_base`, while a PES 2019 list has
      `4cc_01_db` and, in `4cc_03_base`, what `misc` holds now;
    - `base2` is `misc`. In the DLCs of the PES 2016 cups it held the database, and `base` what
      `misc` holds now. A name decides the load order alone, and some collars and sleeves are in
      both CPKs, so the two take the names in their old order.

    Some old lists split what `4cc_10_seasonal` holds now over several CPKs (`interface`,
    `competition`, `scoreboard`, `cutscenes`). These have no alias: the official list has one
    name for them all, every slot near it is taken, and a CPK moved past the stadiums would
    replace files that the stadiums are there to replace. So they are listed as no longer
    loaded.

    **An empty placeholder takes no name**, since it holds nothing: a file that is the
    placeholder CPK byte for byte counts as a free name, which a rename may take, and is not
    listed when its own name goes. Most old lists have twenty midcups or more for the official
    fifteen, many of them empty: a PES 2017 install with files in 61 to 67 and 77 to 79 keeps all
    ten, as 61 to 70.

    Within one official stem the old files, in their list order, take the official names in
    their list order, so load order is kept (fifteen midcups in 60 to 74 become 61 to 75;
    `4cc_40_faces` and `4cc_45_uniform` become `4cc_41_teams` and `4cc_42_teams`;
    `4cc_38_balls` becomes `4cc_16_balls`). The old files of a stem are all its installed
    files once one of them needs a name, those already under an official name included (in
    the example, `4cc_61_midcup` becomes 62).

    Files moving to a lower name that the old list has are renamed first to last, and all others
    last first. So, in every list found so far, none lands on a file not yet moved, and a run that is
    stopped partway is finished by the next one. The exception is a stem whose files still to
    move are all under official names already, which the next run leaves alone: after a stop between
    the two stadium CPKs of a PES 2016 DLC, `4cc_30_stadiums` keeps its name, and so loads after the
    one that moved.

    A rename never overwrites a file but an empty placeholder. So a file whose new name is held by
    one that does not move keeps its own name, and so do those before it that wait for it: with
    files in all of 60 to 79, 61 to 75 stay as they are. A file left without an official name (60
    and 76 to 79 there, or a stem the official list does not have) is listed
    (`dpfilelist_cpk_dropped`).
    `upgrade-dpfl` without `--yes` shows every rename before anything is done.
  - **The upgrade leaves no listed CPK missing.** After the renames, for every official entry
    with no file in `download/` it writes the empty placeholder CPK ("Every slot is always
    written" in "Multi-CPK mode"); it never overwrites a file that is there. When any listed
    CPK is absent the game rejects the whole download folder and runs vanilla, and the
    official list names 53 CPKs where an old DLC ships about 40.
  - The DPFL binary format is small and version-stable enough to own here. Measured on the PES
    2017, 2019, 2020 and 2021 files: a 16-byte header (a `u32` that is 0, or 100 on PES 20's,
    `u32 entry_count`, 8 zero bytes), then `entry_count` records of 48 bytes each (the CPK file
    name with `.cpk`, NUL-terminated), then an all-zero tail of no fixed length (1204 bytes on
    PES 21's file, 905 on PES 17's, 1765 on PES 19's) that the reader accepts and ignores. The
    reader takes each record's name up to its first NUL and ignores the rest of the record:
    PES 19's list carries a number at offset 36 of each record (28 for the first, counting
    down to 0 for the last) and a stray byte after one name, where the other lists hold
    zeros, so a list's order is its records' positions, which that number agrees with. The
    header's first word is ignored too. The upgrade writes the bundled file byte for byte, so
    the writer never chooses a tail. PES 15, 16 and 18 are checked the same way when an
    install is available. The reader already exists for the bins walk; the upgrade only
    copies the bundled file.
- **Destination writability preflight**: for every planned destination (the single CPK, or
  every teams slot plus the bins CPK in multi-CPK mode, plus the refs CPK when the run holds
  a refs export that is not disabled, under `download/`):
  if the file exists, open it for writing without truncating; if not, create and remove a probe
  file in its folder. The deployment stage re-checks regardless; the preflight makes its
  failures rare, not impossible.

  A `compile` that deploys runs the `download/` probe once before it reads any export, so a
  run that cannot deploy says so first (`deploy_target_unwritable`) and still compiles to
  `output/` (TC-DEP-04). Before the probe it checks, in order:
  1. that the PES folder exists (`pes_folder_not_found`);
  2. that it holds `PES20{pes_version}.exe` (`pes_version_mismatch`, a Warning);
  3. that `download/DpFileList.bin` exists (the working-bin walk reports `dpfilelist_missing`);
  4. that it lists the run's CPK (`dpfilelist_outdated` when the official list names it, else
     `cpk_name_unlisted`);
  5. and then how it differs from the official list (`dpfilelist_not_official`,
     `dpfilelist_cpk_missing`, both Warnings).

  After the probe it opens the savefile that `savefile_path` resolves to, when the game will load
  the run's CPKs (TC-SAV-05). One that cannot be read, or is of another version, is
  `savefile_invalid` here, rather than at the end of a compile whose deployment it would roll
  back. It stops the run even while PES runs, and even if nothing would have been written to the
  save, which is known only once the exports are compiled.

  The first Error or Fatal ends the checks. After an Error the run compiles to `output/`; after
  a Fatal (`dpfilelist_outdated`, `cpk_name_unlisted`, `savefile_invalid`) it stops there,
  having read no export (TC-DEP-05, TC-DEP-08). The probe does not report an old CPK in use:
  PES may be closed before the run ends, and the deployment stage meets the lock if it is not.
  The CLI's message for each of these Errors names the path the CPK is promoted to instead.
- **Aesthetics patch**: written to the output folder (`output_folder_path`) as
  `aesthetics_patch.toml`, one per run in every output mode, its header naming the CPKs the run
  publishes (none for a sideload tree). It holds the resolved savefile writes for the compiled
  players (format and rules in "Aesthetics patch" in the [Savefile
  spec](../pes_savefile/operations.md)), on every version:
  - each compiled player's `[appearance]` (his `settings.toml` and `ingame_face.toml` resolved
    to concrete values, `name = true` and the FPC markers included), with a star rating of 0 where
    `plans/aesthetics_export/settings_toml.md` "From 0.1.0, a pre-match screen that shows the kit"
    says so;
  - his resolved boots and gloves IDs: the authored stock ID, else the marker's or the
    coverage's default, or the auto-assigned ID of a package that was actually packed;
  - the ID of the player whose face he wears, from his `.copy` link;
  - from a `write_names` export, his name and shirt name.

  A player is left out whole in two cases: when his folder gives the compile a face, boots or gloves
  to make and none of them was written, and when he has `fpc_on` and one of the three failed. His
  look may hide his body for a model that is not there, and the game would then show him without one.
  The save keeps what it held of him. The blank face made for a folder with no face model counts as
  a face here, so without `fpc_on` a player with no face model whose boots fail stays in the patch,
  without the boots' ID.

  It is written with the CPKs as one more file of the run's publication, test and sideload
  trees included (none when the run publishes nothing, the previous patch staying as it was; a
  failed write is `patch_write_failed`). The exception is a run with nothing to put in it,
  which writes none and moves an earlier patch to `aesthetics_patch.toml.bak`. So an earlier
  run's patch never stands beside a newer CPK.

  The savefile builder applies it whole; names come only from an export carrying the
  `write_names` marker, so a managed team's players keep their manager's names. The patch
  travels with the CPKs: its header names the CPKs it describes, whether or not this machine
  deployed them. This is what separates the **DLC builder** from the **savefile builder**: the
  DLC builder compiles every export and hands over CPK + patch, the savefile builder applies
  the patch in the save editor to the official save, which the DLC builder never touches (it
  holds the teams' custom tactics, which only the savefile builder receives). Reported as
  `patch_written` (I) with the path.
- **Savefile update**: the local savefile, when one is configured, is updated by **applying the
  patch just written** through `pes_savefile`'s `apply_patch`. The compiler has no second write
  path, so the local result and the savefile builder's later result hold the same values by
  construction. Saving uses a `.bak` backup, the same convention as the save editor's, and is
  reported as `savefile_written` (I) with the path, as every other output of the run reports
  itself. The run also notes what it left in the save in `compile_record.toml`, in the output
  folder, so that the next compile can warn of edits it writes over (`savefile_edits_overwritten`;
  `spec/aesthetics_export/settings_toml.md` "Edits made in PES come back to the export").

  A team or player of the patch the save lacks is reported per item (`savefile_team_missing`,
  `savefile_player_missing`, the save editor's `apply-patch` skips) and the rest is applied; a
  save holding none of the patch's players is not rewritten, so its `.bak` stays the user's
  previous backup. A missing savefile stays a warning (`savefile_missing`, naming the patch):
  even the DLC builder is expected to compile against a template save, to test the DLC in PES.

  **While the compile target's PES runs and the savefile is that version's own save — the
  `EDIT00000000` (`EDIT.bin` on PES 15) in its folder under `Documents\KONAMI`, the shape
  discovery finds, under any root — the savefile is written only when the member says
  so**: with `compile`'s `--edit-mode-closed`, or with **Update save** when the window asks
  (`plans/team_compiler/gui.md` "Row actions"). PES can write the save it holds over the file when
  the member leaves Edit mode (PES 2021 even with nothing changed there, once a player's screens were
  opened), so a write made while Edit mode is
  open can be lost then unless Edit mode's **Load** reads it in first. One made with Edit mode
  closed stands, and opening Edit mode reads it in without restarting the game. The flag, or the
  click, is the member's word that Edit mode is closed.

  Without it the step is skipped with `savefile_skipped_pes_running` (W), and the rest of the
  run is unaffected. The finding's line names the save and the game, and on the command line the flag
  too (`version=PES 2021, flag=--edit-mode-closed`, as `savefile_missing` carries the command that
  applies the patch: a console line prints a finding's code and context, not the catalog's
  text). Its catalog text asks the member to leave Edit mode and compile again, and names both
  ways of saying so.

  We do not refuse the write outright, as the first rule did on the belief that the game writes
  its save back when it exits: that made a member close the whole game for every edit, which
  Load makes unnecessary. Nor do we write with a warning: a write made while Edit mode is open
  can be lost without a word, and the warning would come after it.

  This matters mostly for **sideload mode**, whose whole point is compiling while PES stays
  open: model iterations land through sideloading, and the savefile half of the export (what the
  aesthetics patch holds) lands with the flag or the click, or with the next compile told to write
  it or made with PES closed. In normal mode a running PES already fails deployment on the locked
  CPK, so the rule adds nothing there.

  The compiler shares its words with the Save editor's writing commands, so the two read as one
  rule:
  - the flag's `--help` line is "The game's Edit mode is closed: write the game's own save even
    while its PES runs.";
  - the Save editor's refusal reads "<version> is running: the game can write the save it holds
    over the file when you leave its Edit mode, so nothing was
    written. Close the game's Edit mode, then run the command again with
    `--edit-mode-closed`. The save is then written, and opening Edit mode reads it in without
    restarting the game.", `<version>` the game's;
  - the Compiler's skip is `savefile_skipped_pes_running`, the finding described just above.

  The tests never read the machine's process list: the tool carries its running-PES probe
  (`Tool::with_running_probe`), which the in-process command-line tests set, and a unit test's
  is one reporting no game. The check uses the same running-PES detection as the core plan's
  version-selector poll; the CLI performs it once, at the savefile stage. Only the target
  version's game counts, the Save editor's rule for its writing commands (`save_editor/editing_ui.md`
  "Writing a save"): the savefile is always the target's version (another is
  `savefile_invalid`), a game only writes back its own version's save, so a PES of another
  version running leaves the step to run, and a configured `savefile_path` at any other path
  is written without the flag, no game writing that file back.

  The savefile is likewise **skipped whenever the CPKs were not deployed**:
  - a degraded run promoted to `output/`;
  - a deployment refused by its preflight;
  - `--no-deploy`;
  - test mode, whose loose tree in `output/` the game never reads.

  It is skipped too after a deployment the game will not load (`dpfilelist_cpk_missing`: the
  installed list names a CPK `download/` lacks, so the game runs vanilla), which commits
  silently, the warning having said why.

  Sideload mode counts as deployed: its tree in `livecpk\` is what the game loads, and its
  savefile half waiting for Edit mode to be closed is the reason the running-PES skip exists.
  The incoherence it prevents is a savefile pointing at boots/gloves IDs whose content is not
  installed, exactly what the "only for content actually written" rule exists to prevent, on
  either engine.
- **One transaction: CPKs, patch, savefile**: a deployment keeps every old CPK it replaces
  aside as `{name}.cpk.old` (one CPK too, not only a multi-CPK run) until the patch is written
  and the savefile step has ended without `savefile_invalid` or `savefile_write_failed`; only
  then are the `.old` files removed.

  The save was opened before the compile too ("Destination writability preflight"), so
  `savefile_invalid` comes here only when the save changed in between, or when `auto` finds
  another one by then. Either of those two findings, or `patch_write_failed`, rolls the
  deployment back: the run's CPKs leave `download/` and the old ones return, so the game keeps
  loading what it loaded before the run, and the finding is Fatal (`AbortRun`, exit 3). After a
  savefile failure the staged CPKs are promoted to `output/` beside the patch, which names them,
  so the compiled artifacts remain available; after a patch failure nothing more is published, as
  for every `AbortRun`.

  A `.old` left by a run that was killed before its commit needs nothing: the next run's move
  aside replaces it (a rename replaces an existing file) and its commit removes it. We keep the
  old CPK aside, not rename the new one over it as the one-CPK deployment did, because a rename
  over it cannot be undone once the savefile fails.

  Sideload mode has no rollback: its previous `livecpk\` tree is gone once the new one is in
  place, and keeping it would cost a copy of every model on each iteration, the mode's whole
  point being speed. Its savefile failures stay Errors (exit 1), the new tree in place.
  `savefile_team_missing` and `savefile_player_missing` roll nothing back: the rest of the
  patch is applied.
- **Run PES**: with `run_pes` on, the window starts `PES20{version}.exe` once a compile in the
  normal or sideload mode ends with exit code 0, unless it was cancelled or that version is
  running at that moment, for which the running programs are read again. The version and its game folder are the
  ones the compile started with, not the
  selector's at its end, since another version can be picked while it runs. The condition is the
  exit code, not the deployment alone, because a run with
  an Error exits 1 whether its install fell back or an export failed, and the member should see
  that error before the game covers the window (`quick_compile_close_on_success` keeps the
  window open for the same reason). A test compile writes nothing the game reads, so it never
  starts the game. The command line never does either: scripts and build boxes run it, and a
  game starting there is not wanted. The window starts it through sideload mode's Launch PES
  button's launcher, so both start the same exe the same way. Windows refuses a plain start of an
  exe set to "Run as administrator" (error 740): how the app then gets the rights is in
  `plans/team_compiler/pipeline.md` "6. Post-processing". A start that fails, a declined prompt
  included, is an Error line in
  the log and an error notice in the place of the compile's own, and the window then stays open even with
  `quick_compile_close_on_success` on, or nobody would read them.

### Run driver shapes

The walkthrough above in the crate's own types (`pub(crate)`), each with the fields the
walkthrough speaks of; the code has others. Field types not spelled out are the
`aesthetics_export` types the validated export already carries.

```rust
// plan/: serial, over the identity-resolved exports in ExportId order.
pub(crate) fn plan_run(exports: Vec<ExportToPlan>, version: PesVersion) -> PlanReport;
pub(crate) struct ExportToPlan {
    pub(crate) export_id: ExportId,
    pub(crate) export: ResolvedAestheticsExport,
    pub(crate) team_colors: Option<Vec<Rgb>>,         // its root colors.txt; None: no file
    pub(crate) notes: Option<String>,                 // its root notes.txt
    pub(crate) hand_weighted: BTreeSet<ScopePath>,    // models with hand weights (deep pass)
    pub(crate) metal_models: BTreeSet<ScopePath>,     // FMDLs with a metal material (deep pass)
}
pub(crate) struct PlanReport {
    pub(crate) manifest: BuildManifest,
    pub(crate) messages: Vec<Message>,       // team_colors_missing, kit_config_generated, ...
}
pub(crate) struct BuildManifest {
    pub(crate) tasks: Vec<BuildTask>,        // canonical order: by export, then each player
                                             // folder's packages and textures by first roster
                                             // slot, shared boots then gloves folders by id,
                                             // Common, portraits, kits by slot, logo, collar
    pub(crate) team_colors: Vec<(u16, Vec<Rgb>)>,     // TeamColor.bin
    pub(crate) team_kits: Vec<TeamKits>,              // UniColor.bin, UniformParameter.bin
    pub(crate) patch_teams: Vec<PlannedPatchTeam>,    // the patch's [[teams]] blocks and their
                                                    // item rows, settled against the committed
                                                    // tasks before the patch is written
    pub(crate) notes: Vec<(String, String)>,          // teamnotes.txt
    pub(crate) shared_ids: Vec<(u16, SharedIds)>,     // each team's shared-IDs record
}
pub(crate) struct BuildTask {
    pub(crate) export_id: ExportId,
    pub(crate) team_id: u16,                 // 999 for a refs export
    pub(crate) kind: TaskKind,
    pub(crate) charge: usize,                // source bytes it reads; see "Memory budget"
    pub(crate) group: Option<TaskGroup>,     // its model folder's tasks, when they are two or more
}
pub(crate) struct TaskGroup {
    pub(crate) tasks: Range<usize>,          // the folder's packages, then its textures if any
    pub(crate) ends_with_textures: bool,     // whether it has some
    pub(crate) charge: usize,                // the members' charges, one shared permit
}
pub(crate) enum TaskKind {
    Models { folder: ModelFolder, package: ModelPackage, ids: Vec<PackageKey>, kits: Vec<u8> },
                                             // one package, built once, emitted per key
    Textures { folder: ModelFolder, kits: Vec<u8> },  // the folder's textures, once
    CommonTextures { folder: ScopePath, textures: Vec<FileDescriptor>, kits: Vec<u8>,
                     environment_map: bool }, // one per texture directory of Common/
    CommonModels { folder: ScopePath, files: Vec<FileDescriptor>, textures: Vec<String> },
                                             // pre-Fox: one per Common/ directory with models
    Portrait { player_id: u32, file: FileDescriptor },
    Kit { slot: KitSlot, kit: KitFolder, edits: TeamKitEdits }, // all/ inheritance applied
    Logo { logo: LogoFiles },
    RefereeMarker { marker: FileDescriptor },
    Collar { file: FileDescriptor, id: u8 },
}
// processing/: one task. The coordinator reads its files from the export's content source
// (opened once per export) and hands task and bytes to the pool, which only converts and packs.
pub(crate) fn process_task(index: usize, task: BuildTask, files: TaskFiles, ctx: &CompileContext)
    -> TaskBatch;
pub(crate) type TaskFiles = BTreeMap<ScopePath, Vec<u8>>;    // every file the task reads
pub(crate) type Entry = (String, Vec<u8>);                   // output path, bytes
pub(crate) type Finding = (Code, Vec<(&'static str, String)>); // a succeeding task's note
pub(crate) struct TaskBatch {
    pub(crate) index: usize,                 // its manifest position: the writer's order
    pub(crate) entries: Vec<Entry>,          // empty when the task failed
    pub(crate) group: Option<TaskGroup>,     // decided with its group's last batch
    pub(crate) uniparam: Option<Entry>,      // a kit's config, applied only if committed
    pub(crate) uni_color: Option<(u16, KitColorEntry)>, // a kit's UniColor.bin entry
    pub(crate) messages: Vec<Message>,
    pub(crate) permit: Option<Arc<pipeline::Permit>>, // released when the writer has the
                                             // entries; shared by a group's or a `.7z`
                                             // export's tasks
    pub(crate) output: Option<pipeline::Permit>, // its entries' bytes, charged when the
                                             // task returns, released with `permit`
}
```

`ModelFolder` is a mapped player folder or a plainly linked shared boots or gloves folder,
with what its packages read beside its own files (the shared folders it combines, its
`.common` model links, the `Common/` files it may reach) and its `TextureHome`, where its
textures go: the team's per-player Common subfolder, or a shared output's own folder. A task's
output is placed by `processing/materialize.rs`, the one output-mode seam (`EntryTarget`: game
paths, or test mode's per-export folders), and written through `output/sink.rs`'s
`OutputSink` (one CPK, or a folder of loose files) by the writer's `CpkOutput`, which commits
in manifest order and decides a model folder's group once its last batch is in.

**Admission.** One coordinator thread acquires each task's permit in manifest order and only
then hands the task to the pool; the writer, on its own thread, commits batches in manifest
order from a reorder buffer and drops each batch's permit after writing it. Every task admitted
before the next one in writer order is already running or done, so the batch the writer waits
for always holds its permit and the run cannot stall on canonical order ("Admission must
remain progress-safe", `core/parallelism.md`).

A model folder's group (`TaskGroup`) is admitted as one, its members' charges acquired together
as one permit they share: the writer holds the folder's batches until the last one arrives, so
tasks holding permits of their own could leave a later one waiting for memory only they free.

A `.7z` export's tasks read the buffer its check kept when the keep rule admitted it
(`spec/libs/pipeline.md` "What a solid `.7z` is charged"), else the archive opened once more
for all of them. Either way the export is charged once, by the sum of its entries' sizes, and
its tasks share that permit and acquire none of their own, since an oversized export permit
would otherwise block its own tasks' requests forever. The coordinator reads all of a `.7z`
export's tasks before handing any to the pool, then frees the decompressed archive and gives
each task a share of the export's permit (an `Arc`), so the charge stays held until the writer
has the last of them.

The writer reports each batch's messages as it commits it, so findings come out in manifest
order whatever order the pool finishes in, and reports an export's `ExportProcessed` after its
last task; an export with no task reports it once planning is done.

The coordinator, not the pool, reads each task's files: an archive is one sequential stream, so
pool threads sharing it would only wait on each other, and the pool's work (conversion,
packing) needs no source handle. A file that cannot be read fails its task with
`source_read_failed` (naming the file; `DropFile` for a portrait, the logo, a collar or the
referees' marker, `DropPart` for a part of a player's models, `DropFolder` for any other task)
before the pool sees it; a failure to
convert or pack is `folder_pack_failed`.

**Charges while a task runs.** The permit a task acquires covers its source bytes, the one
size the coordinator knows before reading. What the task allocates while it runs is charged
to the run's budget as it allocates, through `MemoryBudget::charge`, which never waits (a
task waiting for bytes while it holds some can wait on itself, `libs/pipeline.md`):
- each decoded image, a decode or a copy of one, at its RGBA size over every level the source
  carries (from `dds_convert::probe`, before the decode, plus the source's own size for the
  copy of its blocks), held until the image is freed;
- a model task's parsed and merged parts at their source size, an estimate, until its package
  is built;
- and the batch's entries at their byte length, charged when the task returns and released
  with its permit.

The source permit stays held until the writer has the batch, as before, although the source
bytes are freed when the task returns: counting them twice for that while errs on the safe
side. Two retentions stay outside the budget:
- a multi-CPK run's held team ("Writer", given back when held);
- the conversion cache, which is charged together with its eviction (`libs/dds_convert.md`),
  since charging it without eviction would hold bytes no task's completion releases and stall
  the run once the cache passes the cap.

**Output.** The CPK is written to `output/.staging/<pid>-<unix ms>/<cpk_name>.cpk` and renamed
to `output/<cpk_name>.cpk` (the run id is per process, so two CLI runs never share a staging
folder). The run's folder is then removed, and `.staging/` too when no other run's folder is in
it, so a finished run leaves nothing but the CPK; a run that emits no entry writes nothing and
leaves the previous CPK. The output folder is created and probed for writing (a file created
and removed) before any export is read; a refusal is the CLI's exit 3 naming the path
(TC-CLI-06), not a pipeline message.

That is the normal mode's promotion. Deployment into `download/`, its fallback to this
promotion, and the test and sideload trees are "Deploy CPKs" and "5. Writer" above.

### Game paths reference

| Content | Pre-Fox (PES 15–17) | Fox (PES 18+) |
|---|---|---|
| Faces | `common/character0/model/character/face/real/{id}.cpk` | `Asset/model/character/face/real/{id}/#Win/` |
| Boots | `common/character0/model/character/boots/k{id}/` (four digits, `k0625`, as the Fox folder) | `Asset/model/character/boots/k{id}/#Win/` |
| Gloves | `common/character0/model/character/glove/g{id}/` | `Asset/model/character/glove/g{id}/#Win/` |
| Shared boots/gloves output's own textures | the folder itself | `Asset/model/character/boots/k{id}/#windx11/` (FMDL paths `/Assets/pes16/model/character/boots/k{id}/`), `…/glove/g{id}/#windx11/` (`/Assets/pes16/model/character/glove/g{id}/`); a subfolder's at its directory, then the platform folder (`k{id}/jessie/#windx11/`, FMDL `.../boots/k{id}/jessie/`), as every folder's textures go into a platform folder of their own (Red's `move_files_to_windx11`) |
| Kit configs | `common/character0/model/character/uniform/team/{team_id}/` | same |
| Kit textures | `common/character0/model/character/uniform/texture/` | `Asset/model/character/uniform/texture/#windx11/` |
| Collars | `common/character0/model/character/uniform/nocloth/` | `Asset/model/character/uniform/nocloth/#Win/` |
| Common | `common/character1/model/character/uniform/common/{team_id}/` | `Asset/model/character/common/{team_id}/` |
| Referee faces (NN = slot 01-35) | `common/character0/model/character/face/real/referee0NN.cpk` | `Asset/model/character/face/real/referee0NN/#Win/` (`face.fpk` and `face.fpkd`; textures under `referee0NN/sourceimages/#windx11/`) |
| Referee boots | `common/character0/model/character/boots/k99NN/` (only `ingame_face`'s relocated parts: a referee's local boots ride in his `face.xml`, `referees.md` "Referee export processing") | `Asset/model/character/boots/k99NN/#Win/` (`boots.fpk` and `boots.fpkd`) |
| Referee gloves | `common/character0/model/character/glove/g99NN/` (as the boots row) | `Asset/model/character/glove/g99NN/#Win/` (`glove.fpk` and `glove.fpkd`) |
| Referee kit configs (loose, `referees.md` "Referee export processing") | `common/character0/model/character/uniform/team/referee/` | same |
| Referee common (per referee folder) | `common/character1/model/character/uniform/common/999/{folder}/` (MTL/XML paths `model/character/uniform/common/999/{folder}/`) | `Asset/model/character/common/999/{folder}/sourceimages/#windx11/` (FMDL paths `/Assets/pes16/model/character/common/999/{folder}/sourceimages/`) |
| Portraits | `common/render/symbol/player/` | same |
| Logos | `common/render/symbol/flag/` | same |
| TeamColor.bin | `common/etc/TeamColor.bin` | same |
| UniColor.bin | `common/character0/model/character/uniform/team/UniColor.bin` | same |
| UniformParameter | - | `common/character0/model/character/uniform/team/UniformParameter.bin` |

### Resolved decisions and open questions

Resolved decisions:

- The team info file is dismissed in favor of root `colors.txt`/`notes.txt`; the canonical
  first-word `team_name` (not the complete `export_display_name`) is looked up in `teams_list.txt`.
- `ExportIdentity` keeps normal 701–920 `TeamId` values separate from referees. Validation
  preserves all issues while producing a sanitized eligible export. Normal-team numbering comes
  from folder names or root `players.txt`, while referee exports require the unified
  player-folder format's root `players.txt` slot mapping.
- Player-owned textures relocate to per-player common while plain ID-based shared outputs retain
  their own textures. A multi-mapped folder (one source folder listed under several
  `players.txt` slots: rarity-repeated referees, or one model backing several team players) is
  instantiated per slot but emits its textures **once**, into a single common subfolder keyed
  by the source folder's name that every mapped slot's model references (Red's
  in-game-verified referee layout, with no texture duplication across slots).
- Cross-export duplicate precedence is resolved by run-level manifest preflight; multiple normal
  exports resolving to the same team ID are rejected with `duplicate_aesthetics_export`.
- **ID allocation**: 40-ID per-team blocks (23 player-exclusive + 17 shared), applied independently
  in the disjoint boots and gloves namespaces (`plan/ids.rs`); `allocation_scheme_version = 1` is
  the aesthetics patch's header field (`pes_savefile`'s `ALLOCATION_SCHEME_VERSION`,
  `spec/pes_savefile/operations.md` "Aesthetics patch (new)"), which the run's patch carries.
  Permanent per scheme version but upgradeable: the sizing, the upgrade mechanism and a
  scheme change's cost on each engine live in "Assigns IDs automatically" of the
  [Aesthetics export spec](../aesthetics_export/player_folders.md).
- **Root normalization**: exactly one usable nested root is flattened; multiple usable roots
  (`nested_root_ambiguous`) and loose-root/nested collisions (`nested_root_conflict`) reject the
  export, an intentional deviation from Red's first-match rule.
- **Model source selection**: target-native first, then glTF, then conversion from the opposite
  native format.
- **Kit colors fallback**, in order:
  1. the kit's `colors.txt`;
  2. when missing or yielding fewer than two valid colors, derivation from the kit's own main
     texture (`kit_colors_derived`), never from the placeholder checkerboard;
  3. when that is impossible too (no decodable own texture, or a placeholder kit), the fixed
     **magenta/black "no colors chosen" pair is written** (`kit_colors_missing`, W): magenta
     (255, 0, 255) as the first color, black (0, 0, 0) as the second.

  The kit's own main texture is the `kit` texture of its effective set, so one inherited from
  `all/` counts: it is what the kit wears in the game.

  Loud on purpose: the menu dots and scoreboard strip then show a pair nobody would pick, so the
  omission is seen in the first menu instead of being papered over. The alternatives were both
  quiet failures: skipping the entry leaves whatever a previous cup's bin held, and a stand-in
  such as the team's root colors looks right while being unchosen. The pair matches the
  placeholder texture, so a fully placeholder kit is consistently "unfinished" everywhere it
  appears.
- **`colors.txt` grammar and TeamColor capacity**: one grammar for the root and the kit files,
  one color per line, written in "Root files", "Colors" in the [Aesthetics export
  spec](../aesthetics_export/player_folders.md); the root file fills up to four team colors, the
  `TeamColor.bin` record's capacity.
- **Per-player common path templates**: the referee rows of "Game paths reference" carry Red's
  name-keyed per-referee common layout on both engines, the shape of "Texture relocation to
  common" with 999 as the team ID.
- **FPC markers are player-level presets** (`fpc_on` = hide, `fpc_off` = un-hide, for that
  player's appearance settings only). Non-FPC players are valid on FPC teams, so mixed-marker
  teams are ordinary supported usage.

  Team **kit**-FPC status is two-state (`On`/`Unknown`): any `fpc_on` writes the FPC kit values
  into every config; otherwise supplied configs are left untouched. The compiler never
  auto-reverts FPC values. Kit slots absent from the export are FPC-patched from the installed
  cup content (`kit_config_fpc_adjusted`), so a midcup export can add an FPC player without
  resending untouched kits (see "FPC toggle" in the [Aesthetics export
  spec](../aesthetics_export/fpc_toggle.md)).
- **Bins updating is unconditional**: Red's `bins_updating` setting is dropped: it only existed
  before "fetch the latest installed bins and update those" was a thing, and skipping bins
  updates is never useful now that recompiles patch the current cup state.
- **Working-bin lookup follows `DpFileList.bin`**: the download folder's DpFileList is walked
  from the bottom up, starting just below the compiler's own output CPK (at the bins CPK
  itself in multi-CPK mode: "Bins accumulation"), and each bin comes
  from the first CPK the walk finds it in, with the supplying CPK reported. The bundled bases
  only serve from-scratch compiles (see "Bins accumulation").

  The bottom has the highest PES loading priority. Red approximates this by sorting the DPFL's
  CPK names in reverse alphabetical order, and searches only CPKs whose names hold `midcup` or
  `bins`, a filter dropped here. Skipping the compiler's own output CPK and anything with
  higher priority keeps recompiles idempotent even after newer midcup CPKs are added.
- **Templates and fallback bins are embedded in the exe, with an override directory**: Red's loose
  `Engines/templates/` and `Engines/bins/` files, ~6 MB total, ship inside the binary
  (`include_bytes!`, one per file, the referee trees' files listed by game path; no
  directory-embedding crate), version-locked to the compiler logic that consumes them. The
  files are:
  - refscpk trees;
  - the per-version player skeletons from `resources/skeletons/` (Red's single `body.skl`
    generalized, see the Model conversion spec's "Skeleton data");
  - `face_diff.bin`;
  - the template environment cubemap that the material schema's `metal` family falls back to
    on pre-Fox (see the Unified model format spec's "Textures");
  - `kit_mask.dds` and the checkerboard `kit.dds` for placeholder kits;
  - dummy model/MTL;
  - `fcl_hair_sim.fclo`;
  - the generic kit config;
  - the `TeamColor`/`UniColor`/`UniformParameter` fallback bases (in `resources/bins/`, Red's
    own: PES 18 builds on `UniformParameter18.bin`, 19–21 on `UniformParameter19.bin`);
  - and the current official `DpFileList.bin` (for slot discovery and the DpFileList upgrade:
    see "Multi-CPK mode: teams parts" and "Post-processing").

  Red's `file_critical_check` class of missing/mismatched-template errors disappears.

  A `templates/` folder in the data directory shadows embedded resources per file, so cup
  maintainers can hot-swap fallback bins or referee template content between releases. Each
  active override is reported (`template_override_active`), and an override file that exists
  but cannot be read reports `template_override_unreadable`. An override is named as the
  resource's own file is, the folder flat: `templates/UniColor.bin`,
  `templates/UniformParameter19.bin`, `templates/face_diff.bin`, `templates/body.skl`; a file
  there that names no resource is not read. The referee template trees are the exception,
  since the Fox and pre-Fox trees share file names: each is a folder named for its engine whose
  files sit at their game paths
  (`resources/templates/referees_fox/common/character0/.../referee_ACL_1.bin`), and an override
  is named the same way below `templates/` (`templates/referees_fox/common/...`), replacing
  that one file of the tree.

  A compile reads the overrides once, before any export is read and before the working-bin walk
  (whose bundled bases they replace), and one that cannot be read stops the run there,
  whatever the resource. We abort, not drop each folder that would use it, because the file was
  put there on purpose (an unreadable `overrides/` file fails the CPK for the same reason), and
  a locked `face_diff.bin` dropping every face folder would ship a CPK without its faces. An
  override of one of the three bins, or of `DpFileList.bin`, is parsed as it is read, as the
  walk's bins are, so one that does not parse cannot be read either; the other resources are
  packed or converted as they are, so theirs fail where the embedded one would be used.
- **Teams list: embedded upstream, one working copy in the data directory.** The current cup's
  `teams_list.txt` ships *inside* the binary like the templates (upstream), and the only copy on
  disk is `data/teams_list.txt` (working). It is made from the embedded one by whichever of three
  comes first: a `compile`, an ID typed into the grid's ID cell, or the Save editor's **Export
  teams list** (`check` never writes it). **Writes are best-effort, never elevated**, detected by
  attempting them: a data directory that cannot take the file leaves the embedded list to be
  read, with a warning naming the path, never a failure. The file keeps Red's name and `.txt`
  extension: it is the file cup organizers already pass around, and `.txt` opens in a text
  editor on double-click where `.tsv` opens nothing, or a spreadsheet that rewrites cells.

  **The savefile is a second source for the list.** In-game team names in a 4cc save are the
  `/xx/` names, so the savefile's `TeamEntry { id, name }` rows for IDs 701–920 are a teams
  list, and the authoritative one for the cup the user is actually playing, ahead of whatever
  the last release embedded.

  The [Save editor](../save_editor/README.md)'s **Export teams list** action (it owns the open
  savefile; the Compiler writes the list only to create it and through the grid's ID cell) runs the *same* reconciliation as the updater
  with the savefile as the incoming list (added / kept / overridden, reviewed before writing;
  savefile value wins a conflict), never a blind overwrite. It is on-demand, not automatic: the
  list must keep working with no savefile present (`savefile_missing` is a warning, and the
  compile goes on), and
  rewriting user data as a side effect of a compile would be a surprise. Placeholder rows
  (`Backup N`, `Invitational N`) come along and are inert.
- **Collar contract**: the replaced stock collar ID comes from the `collar_[ID]` filename
  (`collar_id_invalid` otherwise).
  - Two teams claiming the same ID is an error caught by a run-wide claimed-ID list as validation
    ends (`collar_id_conflict`, later claimant in canonical order loses).
  - The list starts empty; the deep pass refuses a file named for ID 105, the FPC collar, as
    `collar_id_conflict` naming FPC, before any claim.
  - Custom collars are compatible with team FPC: collar rewriting runs after FPC reconciliation
    and deliberately overrides the FPC collar value (see "Collars").
- **Pre-Fox local boots/gloves get no ID of their own**: they ride as typed face-XML entries, so
  only shared folders get compiler-assigned IDs, `ingame_face` the exception. The routing is
  "A link plus local models combines" and "`ingame_face` marker" in the [Aesthetics export
  spec](../aesthetics_export/player_folders.md); the ID a local-only category gets is steps 2
  and 3 of "Player settings in exports" ([`settings_toml.md`](../aesthetics_export/settings_toml.md)).
- **Virtual-path safety** is specified on the shared `vtree::ScopePath` type (see the [library
  crates spec](../libs/README.md)): traversal/absolute paths rejected, separators normalized,
  case/Unicode collisions detected before extraction or packing. `aesthetics_export` uses the
  shared type.
- **Source snapshot**: a source's revision is taken when the reader lists it:
  - for a folder, each listed file's size and modified time;
  - for an archive, the archive file's size and modified time.

  `compile` checks it after each task's read: a folder's task checks the files it read, an
  archive's task the archive file (a `.7z`, read once for all its tasks, is checked once, after
  that read). A file that is gone, or whose size or modified time is no longer the listing's,
  aborts the run with `source_changed_during_run`: the staging output is discarded and nothing
  is deployed, so the previous CPK stays as it was.

  The check comes after the read, not before it, so a file saved over while it was being read
  is caught too. Only what a task reads is checked: a file added to a folder after its listing
  is in no task, so it changes nothing the run writes. `check` reads each source right after
  listing it and checks nothing.

  The check is against a member saving over a file while the cup is compiled, not against a
  hostile one: a replacement of the same size that keeps the modified time (or lands inside the
  file system's time granularity) goes unseen.
- **Merge-copy collisions within one child** have a winner: the parts merged into one output
  FMDL (Fox baking of local, shared, and `.common`-linked models into one allowed name) come from
  the player's folder, at most one combined folder of the package and `Common/`, whose textures
  stay in the team's Common output, so two copies of one destination are the player's and the
  combined folder's, and the player's wins (step 6, `shared_texture_overridden`). Group-wide
  collisions between two combined folders keep the `shared_texture_conflict` rule, which leaves
  the player folder out.
- **Common textures are one task per directory of `Common/`, which no player task waits on
  (Fox).** The textures of each directory (`Common/` itself, or a subfolder with the kit-token
  folders below it) are converted once, by one task placed after the export's shared folders
  and before its portraits, into the team's Common output. A player package that bakes in a
  Common-linked model reads the Common model itself and points the part's stems that Common holds
  at that output, each resolving nearest first from the model's own directory in `Common/` (a
  stem resolves in the folder of the file that set it, `spec/model_format.md` "Link files"), a
  subfolder's texture at its path in that output.

  The task commits on its own, not inside a player's group: its textures serve every linking
  player, so a group holding it would tie all of them together. When it fails, its failure is
  reported and the linking players still commit, as a player linking a shared output that
  failed does; dropping them instead would need the writer to track a dependency across groups,
  for a failure the member fixes in one place, `Common/`. That is the rule for a failure of the
  conversion itself. A Common texture the deep pass finds wrong (`messages.md` "Textures") never
  reaches the task: the file is dropped before planning, and a player whose texture link names
  it follows `link_target_dropped`, like any link to a dropped target.

  On PES 18-21 the Common tasks read:
  - the files directly in `Common/`;
  - the subfolder files a `.common` link names (a link at the same path below a player or
    shared folder, `spec/model_format.md` "Link files");
  - the files a linked model brings, those beside it that travel with it: the models and `.skl`
    of its stem, the `.mtl` files its search may read, and every texture directly in its
    directory or in one above it up to `Common/`, where its names resolve nearest first, the
    textures a `.mtl` link brings too. None of them is `file_not_used`.

  They are read just as every texture directly in `Common/` is packed, whether a model names it
  or not: knowing which of them a model names would take a second texture resolver at
  planning, before any model is read, and a slip in that resolver would leave a texture
  silently unpacked.

  Each file they read is packed at its path before the platform folder, as Red packs a Common
  subfolder (`Common/kit1/x.dds` as `common/<team>/kit1/sourceimages/#windx11/x.ftex`). Since Fox
  reaches Common through links alone, a subfolder file no link names or brings is
  `file_not_used` there. On PES 15-17 a subfolder is packed at its own path ("Common" under
  step 4).

  In each directory of `Common/` that is read, a glTF is selected as a player folder's is (step 3
  "Format conversion": target-native first, then glTF, then the other engine's format):
  - one with no model of the target's format of its stem beside it is dropped at planning with
    `model_gltf_unsupported`, the file alone, as a collar's is, and a model of the other
    engine's format of that stem is beaten by it, read by nothing, and a mapped player whose
    `.common` link names that beaten model is dropped with
    `model_gltf_unsupported` naming the glTF, as one linking a shared folder whose model is a
    glTF is (the link would load the glTF, and compiling him without the part would give him
    something he did not ask for);
  - one a target-native model beats is silent.

  A player's `.model` whose `.mtl` is a Common file (a `.mtl.common` link, or the search
  reaching `Common/`) has its texture stems pointed as a Common part's are, at the team's Common
  output. A texture of the folder's with one of those stems shadows nothing: a stem resolves in
  the folder of the material file that set it (`spec/model_format.md` "Link files"), where the
  deep pass checks it. A Common `.model` converted with the folder's own `.mtl` is the other
  way round: its stems resolve in the folder first, then in `Common/`. On PES 15-17 the face's
  `.mtl` search already names such a set in the Common output.
- **Texture references are stem-based (input)**: all material references (FMDL path tables,
  `.mtl`, `.materials.toml`) name textures by stem (filename without extension) in their
  source/authoring form. Any image format (DDS, FTEX, PNG, JPEG, BMP, WebP, TGA, TIFF, JPEG XL)
  may be used as a source for any model format: they are fully interchangeable. The compiler
  resolves each stem to the actual file in the folder and converts to the target format. Two
  image files with the same stem but different extensions is `texture_stem_conflict` (checked
  in the structure pass).

  FMDL path tables were already stem-based; Studio-format `.mtl` and `.materials.toml` write
  stems; the Export upgrader strips extensions from old `.mtl` texture paths when migrating.

  **Output** `.mtl` files (written at compile time) keep `.dds` extensions on texture paths, as
  the game expects; FMDL output path tables remain stem-based. Omitted or blank texture roles
  are auto-named from the material name + role suffix (fixed table; see "Textures" in the
  [Unified model format spec](../model_format.md)); this happens during deep parsing, not the
  structure pass.

  A stem resolves in the folder of the material file that set it, so material files linked from
  Common (`*.materials.toml.common`, `*.mtl.common`) name Common's textures while local
  overrides name the player folder's. A texture link (`hair.png.common`) makes the Common file
  resolve under that stem in the player folder.

  Where a texture resolved decides where it is packed (step 6):
  - player folder → relocated to the player's common subfolder;
  - Common → referenced in place, once per team.
- **A texture a model names must exist** (`fmdl_texture_not_found`, `mtl_texture_not_found`): a
  player whose texture nobody supplies may not look as its author meant, so it is reported, as
  a Warning that keeps the package on every engine. Real models carry leftover meshes hidden
  inside them whose materials name a texture nobody shipped (VGL26's /dbg/ player 10: a
  three-vertex, one-triangle mesh inside the head, naming `./medic_bsm.tga`); the game plays
  them, and dropping the package would swap in the default boots or face, a bigger change than
  one hidden mesh's texture.

  A texture used by one of the model's meshes is supplied when:
  1. its stem resolves in the model's folder, links included; or
  2. its path names the team's Common output and the export's `Common/` holds it; or
  3. its path names the team's Common output and an **installed CPK** holds that path.

  Case 3 is the midcup export: a partial export ships a changed player whose model points at
  Common textures compiled on an earlier day, and its `Common/` is not in the export. For the
  same reason, on PES 18-21, a texture `.common` link whose target is not in the export
  (`common_link_missing`) is satisfied by an installed CPK holding the texture at the team's
  Common path; a model link is not, since a Fox merge needs the source model.

  The CPKs searched are those the installed `DpFileList.bin` lists **before** the CPK being
  compiled, nearest first, and never a later one: compiling `4cc_67_midcup` looks in
  `4cc_66_midcup`, then `4cc_65_midcup`, and so on down the list. Each midcup CPK is additive
  over the ones before it, so it may rely on them, and removing a later one must not break it.
  It is the walk "Bins accumulation" makes for the working bins; Red's texture lookup also kept
  only CPKs named `midcup`, `uniform` or `faces`, a filter dropped here. A multi-CPK run
  searches before the first CPK it writes. Each CPK's table of contents is read once per run.

  A path naming anything else (the game's own textures, a `dummy_*` stem or a kit stand-in) is
  kept as it is and not looked up: the game's data CPKs are not read. When the lookup cannot be
  made (no PES folder, no `DpFileList.bin`, or a list that does not name the CPK being
  compiled, so nothing is known to come before it), case 3 cannot be decided, and the finding
  is a Warning that keeps the folder and says the textures could not be looked for.

  What the rule compares: a path names the team's Common output when its directory, once its
  team folder became the team's ID, is the team's Common texture directory
  (`/Assets/pes16/model/character/common/<team>/sourceimages/`) or, for a subdirectory of the
  Common output, `.../common/<team>/<sub>/sourceimages/` (`<sub>` at any depth, a `Common/`
  subfolder's, which /hdg/'s models name for their per-kit sets; on PES 15-17
  `model/character/uniform/common/<team>/<sub>/`, a `.mtl`'s Common form, `messages.md`
  "User-supplied `face.xml`"). An FMDL's team folder is `team_folder` (any letter case), a
  short `team_common_folder/` read as it before any rule ("ID replacement"). The deep pass has
  already refused any other folder there but the game's own `sourceimages/`
  (`fmdl_common_path_invalid`, the community's `000` included), so the rule never meets one.

  The export's `Common/` holds it when it holds the stem at that subdirectory among the files
  the target packs (on PES 18-21 a subfolder file only when a link names or brings it, "Common
  textures" above). An installed CPK holds it when its table of contents lists the path the
  Common textures task writes for that stem there
  (`Asset/model/character/common/<team>/<sub>/sourceimages/#windx11/<stem>.ftex` on Fox,
  `<sub>/` empty for a direct file). A player's texture home has the same shape
  (`.../common/<team>/<folder>/sourceimages/`), so a path naming one an earlier CPK packed is
  found the same way. A `kitN` subdirectory (`common/<team>/kitN/sourceimages/armor_bsm`, the
  spelling "Kit-dependent assets" writes for a set of `kit1` to `kit9` folders) stands for its
  set: the path is supplied when a file of the set is (`Common/kit1/armor_bsm.dds`,
  `Common/kitF/armor_bsm.dds`, or an installed CPK's `kit1/` copy), as a `pants_kitN` stem is
  by a file of its set. Both compare folded, as stems fold everywhere else.

  A texture is used when the material instance of one of the model's meshes names it; an entry
  of the texture table no mesh uses is not looked up, since the game never loads it. A stem
  starting with `dummy_` (a kit stand-in read in the game's spelling among them) is never
  looked up, wherever its path points: the game substitutes it or holds it. The validation pass
  makes the check, so `check` reports it as `compile` does. The Warning is reported once per
  missing texture in each package, however many of its models name it. The package is compiled
  with the path as the model names it.

  The texture link resolves to the installed texture: the model's path names the team's Common
  output, and nothing is packed for it. `check` reads the same tables of contents for the link,
  reporting nothing about the walk itself, so `check` and `compile` agree on it. When the
  lookup cannot be made, the link's `common_link_missing` stays an Error: the link is the
  member's statement that the file is in `Common/`, and its row has no Warning.

  Red never checked a Fox model's textures at all, and only warned for a pre-Fox one; its
  warning for an FMDL with no team ID in its texture paths (`fmdl_no_texture_ids`) has no
  equivalent, since nothing is found by ID here.
- **Conversion cache engages only for ≤2 teams**: the in-memory texture conversion cache is
  bypassed for compiles of 3+ teams; see the [library crates spec](../libs/README.md) for rationale.
- **Output-mode artifact routing**: `teamnotes.txt` is written under `output_folder_path` in
  every mode.
  - In sideload mode the bins, the `overrides/` files and referee content land at their game
    paths inside `livecpk/`, since that tree is what the CPK would contain, the referee
    template tree with them when the refs export commits something.
  - In test mode the bins go under `test_output/_bins/` at their game-relative paths, referee
    content is written per export like a team's, and overrides are not applied: test mode
    shows what the compiler did to an export, and an override is not the export's. For the
    same reason it writes no referee template tree, which is no export's either.
  - Normal single-CPK, multi-CPK and refs routing is the writer's (step 5 above).
- **The aesthetics patch is the compiler's only savefile write path**: a compile writes
  `aesthetics_patch.toml` to its output folder with the CPKs it publishes (each compiled
  player's look and IDs, and a `write_names` export's names, on every version). A configured
  local savefile is updated by applying that patch, never by a separate write.

  Reason: the DLC builder and the savefile builder are different roles (the official save
  carries the teams' custom tactics, which the DLC builder must not have), so the compile's
  savefile half has to be a file that can be carried to another machine and applied there.
  Making the local write use the same file removes the possibility of the two drifting. A
  missing local savefile remains a warning, not a supported quiet mode, because the DLC builder
  still compiles against a template save to test in PES.
- **Missing savefile stays a warning**: deterministic ID allocation keeps a later savefile-inclusive
  recompile of the same exports consistent, so the CPK step may proceed.

Open questions, **implementation/spec work** (no user preference involved; resolved during the
phase that owns them):

- **Task-batch commit protocol.** The required guarantee is fixed: incremental CPK writing must
  never expose entries from a failed atomic task. Resolved: the writer commits each batch whole,
  in manifest order from a reorder buffer, a failed task's batch holding no entry, and holds a
  model folder's batches until the last one arrives, deciding the group as one
  (`output/writer.rs` `CpkOutput`; "Admission" above).
- **Cancellation and fatal-output cleanup.** Partial CPKs must be discarded and the previous
  CPKs, published or installed, must remain untouched on failure or cancellation, as required by
  the runtime catalog (a loose tree remains untouched until its replacement starts). The
  mechanism is fixed in "Post-processing" (run-scoped `output/.staging/`; in `download/` a
  `.partial` copy, the old CPK moved aside, then a rename; promotion to `output/` on deployment
  failure); across multiple CPKs a run installs all or none ("Deploy CPKs"; `output/deploy.rs`
  `install_all` and `undo`), and the savefile's half is "Post-processing" above (a dead
  run's `.staging/` folder is removed when the next compile starts, TC-DEP-07).
- **Complete memory accounting.** Resolved: a task acquires its source bytes before loading
  and charges what it allocates while running without waiting ("Admission", the paragraph
  "Charges while a task runs"; `spec/libs/pipeline.md` "Memory budget"), not through a permit
  that grows by waiting, which can wait on its own bytes. Solid 7z archives charge their
  full decompressed buffer until all dependent tasks drain; the conversion cache is charged
  with its eviction.
- **`teams_list.txt` contract.** Resolved in `teams_list` (Phase 2):
  - tab-separated (not whitespace: Blue's `split()` turned `Backup 1` into `Backup`);
  - a header line is required and its fields are preserved on write;
  - `ID` and `Name` are located by header position and further columns (`MinBootsID`,
    `MaxBootsID`) are carried verbatim;
  - Name folded through `TeamName::new` on load;
  - a line whose Name does not fold is a placeholder kept verbatim and never looked up;
  - a line whose Name folds but whose ID is outside 701–920 is an error, as are duplicate IDs
    or names;
  - a UTF-8 BOM is tolerated on read and never written;
  - blank lines are dropped;
  - CRLF or LF read, CRLF written.

  This is the file Red's unreleased development branch writes: 220 rows, all ASCII. Released
  Red's separates its two columns, header `ID Name` included, by a space, which this reader
  refuses naming the file.

**Pre-Phase-3 gates** (the normal-team versus referee `ExportIdentity` boundary, sanitized
validated-versus-eligible projection, roster-entry scope/disposition semantics): confirmed
2026-09-30 in the [Aesthetics export spec](../aesthetics_export/object_model.md), "Validation
semantics".

**Pre-Phase-4 gates:** finalize analyzed-output enumeration and namespace allocation (including
folder-internal deep-derived names, without adding a separate `AnalyzedRun` type) and freeze every
model task's planned model-ID assignments before processing implementation begins: done, the
`BuildManifest` of "Run driver shapes" and `plan/ids.rs`.

---
