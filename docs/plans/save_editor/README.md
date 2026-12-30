# Unlimited Tool Works: Save editor plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

The save editor (`crates/tools/save_editor`) is the successor to **4ccEditor** and absorbs the
**Midcupping** scripts. It edits PES save files (player stats, appearance, teams, tactics),
enforces AATF rules, diffs saves (gameplay and aesthetics), handles team import/export (new
Team TOML format, legacy `.4ccs`/`.4cct` import, Texport read/write) and FPC invisibility.

It can also **generate `settings.toml` and `ingame_face.toml` files from an existing savefile**
(via `pes_savefile`'s `PlayerSettings` model). This gives teams a migration path from the
manual-editing workflow to the [Compiler](../team_compiler/README.md)'s compile-time aesthetics
(written to the savefile through the aesthetics patch).

The savefile codec, the data model, and all interchange formats live in the `pes_savefile` lib
crate; see the [Savefile plan](../pes_savefile/README.md). Platform context is in the
[core plan](../core/README.md).

The porting stance: **full feature parity with 4ccEditor, improved wherever the
Win32 UI imposed friction**, but only with improvements that are actually
useful, never decoration. Concrete improvements are listed per section.

The plan is split into parts:

| Part | Covers |
|---|---|
| This file | The parity contract with 4ccEditor; Crate layout; `libs/team_widgets`; Comparator; Build order and verification |
| [Editing UI](editing_ui.md) | Editing UI: the toolbar, the player list, the player and team views, the Squad screen; Writing a save while its game runs |
| [Tactics editor](tactics.md) | Tactics editor: the pitch, the instructions, the formation pictures |
| [Aesthetics](aesthetics.md) | Full Player Customization (FPC); Read-only aesthetics; Aesthetics transplant |
| [Interchange formats](interchange.md) | Interchange formats in the UI: Team TOML, the legacy imports, Texport, the aesthetics patch |
| [AATF rules](aatf.md) | Configurable AATF rules: the ruleset dropdown, the Live and Multi-team AATF lists, the quick actions |
| [Acceptance](acceptance.md) | Acceptance |

---

## Background: 4ccEditor

What exists of this is in `spec/save_editor/README.md` "Background: 4ccEditor".

| Component | Files | Size | Fate in the Rust port |
|-----------|-------|------|----------------------|
| Win32 UI | `main.cpp`, `window.cpp`, `resource.rc`, `menu_lists.cpp` | ~320KB | UI replaced by egui; retain the relevant domain tables in `menu_lists.cpp` as codec/conversion references |

---

## Feature inventory (the parity contract)

What exists of this is in `spec/save_editor/README.md` "Feature inventory (the parity contract)".

Everything 4ccEditor can do, with its fate in the port. This is the checklist the
implementation is measured against.

### File operations

| 4ccEditor | Fate |
|-----------|------|
| Load 15/16/17/18/19/20/21 EDIT file (7 menu items) | One **Open savefile** action; auto-detect the version by master keys / container shape. The loaded file's version governs its codec and editing widgets; never reinterpret the open file, whatever the sidebar's selector holds (the editor reads it for nothing). The File menu (its order, its entries' labels and when its shortcuts act: `editing_ui.md` "The toolbar") lists the saves `pes_savefile`'s discovery finds under `Documents\KONAMI` for every version as one-click entries, the first of each version with its 4ccEditor shortcut (Ctrl+5 to Ctrl+9 for PES 15 to 19, Ctrl+0 for 20, Ctrl+1 for 21), and the saves opened or saved earlier, remembered between runs; Ctrl+O is the file picker's; see "Savefile discovery" in the Savefile plan |
| Save EDIT file (encrypted; always asks for a path; the first save after a load keeps the file it replaces as `<file>.BACKUP`) | Kept; plus **Save as…**, and the file each save replaces kept as `.bak` (one level), at every save rather than the first after a load only |
| Import Texport file (per-version submenu) | Kept, auto-detected version; plus **Texport export** (new: PES itself can import the result; see [Savefile plan](../pes_savefile/README.md)) |

### Player operations

| 4ccEditor | Fate |
|-----------|------|
| Set all ability stats (dialog: every ability stat to N, 40 to 99, prefilled with the player's first; weak foot, form and injury untouched) | Kept, same fields and range; no edit flag set (the dialog writes the ability stats, as typing them does, and typing sets none) |
| Bump all ability stats ±N (dialog, Ctrl+B: N from -10 to 10, remembered; each ability stat kept within 40 to 99; weak foot, form and injury untouched) | Kept, same, no edit flag set; N is read whole (4ccEditor reads two characters, so -10 bumps by -1) |
| Copy player stats (source PID → dest PID: height, weight, every ability, form, injury, weak foot, registered and playable positions, playing style, skills, COM styles, stronger foot and hand, star, playing attitude, the free-kick motion only, and the edited-player and gameplay edit flags) | Kept, the same field set but the free-kick motion, the star and playing attitude, looks that stay the target's, and the edited-player flag, which stays the target's with the name it gates on PES 2019 (the free-kick motion is a motion like the others; star and attitude affect no play, keys of `[appearance.presentation]`); each player is picked by team, then by roster slot (two combo boxes: one list of a cup save's 4,600 players cannot be browsed), in the Copy/swap stats window (`editing_ui.md` "Editing UI") |
| Swap player stats (two PIDs; the same field set as Copy) | Kept, a button of the same window |
| Move a player up or down the list (the spinner beside it: one step per click, within one team; the two players' records trade places between their ids, `base_copy_id` traded back to match each slot, shirt numbers and the captain left with the slots) | Kept as drag reorder, with the same effect (`editing_ui.md` "Editing UI", the Player list bullet) |
| Toggle FPC settings (Ctrl+I) | Kept as one Player menu entry whose label says what it will do (see `aesthetics.md` "Full Player Customization") |
| Quick actions: Make Gold / Make Silver / Make Bronze (from the Autumn 26 edition) / Make Regular / Set stats | Kept, **driven by the AATF rules file** instead of hardcoded rates: the buttons and the checker can never disagree |
| Hidden shortcuts: PgUp/PgDn (previous/next player from any field) | Kept, the list's selection moving from team row to team row, or 7 rows with one team listed (`editing_ui.md` "Editing UI", SE-GUI-53) |
| Hidden shortcuts: Ctrl+Shift+P (a joke preset), Ctrl+Shift+B (a sound), Ctrl+Shift+H (show the dribbling-motion and hand controls) | Not kept: every control is always drawn |
| Hidden shortcuts: Ctrl+O (the Open dialog), Ctrl+5 to Ctrl+1 (the Open dialog for PES 15 to 21, reading the file as that version) | Kept as the File menu's: Ctrl+5 to Ctrl+1 open that version's discovered save at once, since Open detects the version and the dialog would only add a step; Ctrl+O opens the file picker (File operations row above) |
| Hidden shortcut: Ctrl+Shift+T on the team selector (empties the team's slots past 23; its team index looks one off) | Dropped: cups no longer trim a roster to 23 this way |
| Is a copy? (Appearance; ticking it also sets the ability, COM, motion, playable-position, registered-position, skill and playing-style edit flags) | Kept, the same flags set where the save's version stores them (PES 2015 stores none) |

### Team operations

What exists of this is in `spec/save_editor/README.md` "Team operations".

Each operation below acts on the selected row's team, a player's or a team row's own (under
All teams too, as 4ccEditor's do), on every filled roster slot, as one undoable edit. With no row
selected the Team menu is disabled.

4ccEditor's Set player names to positions alone renames every row its list shows, which under
All teams is every player of the save. That is not kept, so no team operation reaches past one team.

| 4ccEditor | Fate |
|-----------|------|
| Clear visual settings flags (all players on team) | Kept |
| Set edited/created flag (all players on team) | Kept |
| Set / remove FPC invisibility (whole team) | Kept |
| Set boot/glove IDs for everyone (boots: unchanged, incremental or same for all; gloves: unchanged, like the boots, or same for all; incremental gives slot `k` the start ID + `k` − 1, slots 1 to 23) | Kept, every filled slot of the roster numbered by its slot (4ccEditor stops at the first id missing from the team, a bug not kept), in 4ccEditor's own layout, the maintainer's design: a group per side (`Boot IDs`, `Glove IDs`), its options stacked (`Unchanged`, `Set values starting from:`, `Set all to the same ID:`; `Set like boot IDs`), each option's field in one column across both groups, the incremental range's last ID beside its start, read-only and following it (the start plus 22, slot 23's), drawn as a flat box a shade off the panel with its number in `#a0a0a0`, the draft's (`#5b5b5b` on the light theme; egui's weak text grey on that box is as faded as a disabled widget's text, barely readable), the one-ID boxes as wide as the range, each group as wide as its options and fields and the window as wide as the groups; `Set` applies and closes, `Cancel` closes; a value past the field's range is an error line under the groups |
| Set player names to positions (each name becomes its registered position's full name, "Goalkeeper", and the edited-player flag is set) | Kept, same, and written: 4ccEditor renames the players in memory but never marks the records changed, so its Save writes none of it back (measured, the slice 2 parity run) |
| Load squad (`.4ccs`, with stats/aesthetics/tactics checkboxes) | Kept as read-only legacy import, same section checkboxes; Team TOML import is the primary path. Cross-version import applies the playstyle/skill conversion maps |

### Tactics operations

| 4ccEditor | Fate |
|-----------|------|
| Export / import tactics (`.4cct` "nightly" files) | Import kept (read-only legacy); export replaced by Team TOML (tactics are a section of it) |
| Copy / swap presets (1↔2↔3) | Kept |
| Copy / swap formations (kick-off / in-possession / out-of-possession) | Kept |
| Full tactics editing (see `tactics.md` "Tactics editor") | Kept at full parity + interaction improvements |
| (none) | New, after 0.0.1: Save a picture of the formations, bare or with each preset's settings (`tactics.md` "Formation pictures") |

### Database operations

What exists of this is in `spec/save_editor/README.md` "Database operations".

| 4ccEditor | Fate |
|-----------|------|
| Output rosters to TSV (`EDIT.tsv` in the working folder, no dialog, UTF-8; every team, hidden ones included, in roster order (ours: every cup team, `editing_ui.md` "Only the cup's teams are shown"); per player: number, name, registered position, Finishing as the "rating", captain mark, height, playing style, skills, COM styles) | Kept, the same columns and label spellings, UTF-8 with a byte-order mark (4ccEditor's `ccs=UTF-8` writes one, and a spreadsheet reads accented names right by it); written where a save dialog says, `EDIT.tsv` its default name, the open save refused as the destination as the team file panel's exports and the Comparator's report export refuse it |
| Fix database (clear all visual flags, reset kit slots, PES17 kit-ID repair; a player's base-copy id cleared when it is neither his own nor 0 and his base-copy flag is off, the flag cleared when the id is his own or 0; every team's strip-edited flag cleared) | Kept as a maintenance action that runs with no question, its notice naming what it changed (a question before an action Ctrl+Z undoes reads as a warning that the member erred), under the aesthetics lock (it clears what Clear visual flags clears), one undo step, but for two parts. The base-copy repair never clears a copy id, only the flag, where the record has one (PES 15 to 18): PES 17 and 18 show another player's face with the flag off too, and a compile that gives a player one leaves the flag as it was, so 4ccEditor's rule would take the member's copy away. On 19 to 21 4ccEditor tests a flag it never reads (an uninitialized field). The PES 17 kit-ID repair is not kept: its 2,500 writes step 131 bytes (`write_dataOld` advances its cursor 3 bytes, then the loop adds 0x80) over a strip table whose entries are 132 bytes (`spec/pes_savefile/model.md` "Kit slots and the strip table"), so all but the first land inside entries' bodies, and each writes 0xC0 into the strip-number byte; a repair of that table waits for its layout to be measured. The kit slots reset where the model has them (PES 17, the one version 4ccEditor writes them on) |
| (none) | New, after 0.0.1: Save formation pictures for a range of teams (`tactics.md` "Formation pictures") |

---

## Crate layout

What exists of this is in `spec/save_editor/README.md` "Crate layout".

Planned files that do not exist yet:

- `src/session/undo.rs`: field-level undo/redo stack over model edits
- `src/session/selection.rs`: team/player selection, cross-team filter query
- `src/session/recent.rs`: discovered saves (`pes_savefile::discovery`) + recent files list
- `src/view/`, the view, in the pre-move tree's shape:
  - `mod.rs` (master-detail layout, open/save actions, unsaved-changes prompt)
  - `player_list.rs` (drag-to-reorder, dirty dots, colour-coded names)
  - `info_strip.rs` (General info and Main stats)
  - `quick_actions.rs` (the Make buttons and Set stats under the list)
  - the player view's other panels (`abilities.rs`: the positions, skills, COM styles and
    ability stats; `appearance/`)
  - the team view (`team.rs`, `tactics.rs`)
  - `panels/` (`aatf.rs`, `comparator.rs`, `transplant.rs`, `interchange.rs`: Team TOML /
    `.4ccs` / `.4cct` / Texport import-export dialogs)
  - `widgets.rs` (editor-local reusable widgets: version-gated control, ID picker). A color is
    drawn by how the save stores it:
    - An RGB one (the team colors, the only RGB fields a view draws) is `color_tools`' picker,
      `libs/color_tools.md`, not a widget of this crate. The host converts between the
      picker's 8 bits and the save's 6 per channel: a picked channel `c` is stored as
      `c * 63 / 255` rounded, a stored `v` shown as `v * 255 / 63` rounded (the
      Compiler's widening of 5:6:5 colors), so a save always holds the nearest color it can.
      4ccEditor stores `ceil(c / 4.05)` and shows `floor(4.05 v)`, so a value can read one
      higher here (`v` 32: 130, where 4ccEditor shows 129). The difference is kept on
      purpose, since the stored value is what reaches the game.
    - A palette index (skin, iris, wrist tape, spectacles, gloves, hair accessory, as
      `settings.toml`'s `skin_color`, `"white"` to `"custom"`) is a choice of its palette's
      entries, never a picker whose free color no record can hold.

Placement rules for the planned parts:

- **The views' fields map 1:1 to 4ccEditor's tabs**, which is the parity contract ("Editing
  UI"); a panel is a file of its own, or a function in its group's file, never a section
  grown inside another panel's.
- **`view/panels/` are the Midcupping-derived and new features**; each is self-contained and can be
  developed in the build order below without touching the views.
- **The tactics editor, the card pickers and the violations list are `libs/team_widgets`** (see
  below); the view and panel files here are hosts: they hand the widget the session's team, apply
  the edits it reports to the undo stack, and add what only this tool has (preset copy/swap,
  jump-to-player).

---

## `libs/team_widgets`

The tactics editor above, the skill/COM/playstyle pickers of the player view, and the AATF
violations list are not this tool's alone: the [Team creator](../team_creator.md) shows the same
formation, cards and instructions to a new manager over a team that does not exist in any save
yet. Tool crates never depend on tool crates (core spec, guardrail 1), so the widgets live in a
lib, `libs/team_widgets`, an egui widget crate in the class the core spec already allows for
`color_tools` and `model_viewport`: egui-dependent, `wasm32`-clean, and nothing else but
`studio_core`'s shared widgets (the checkbox every view draws), so its controls look as the
host's do.

Contract, the same one the color picker has. A widget takes:
- `&mut` model (`pes_savefile`'s `TeamTactics` for the tactics and pitch widgets, a player's
  card flags or playing style for the card pickers);
- the host's `RosterRow`s where it names a roster slot (each slot's name, position, portrait,
  medal and overalls, read by the host so the widget never reads a player record);
- the version's schema for gating;
- and the AATF rules where it shows limits.

It draws, and it returns what changed. It never sees a session, an undo stack, a file, or a
savefile byte. The host decides what an edit means: this editor pushes it onto the undo stack,
the creator writes it into its draft.

Contents:

- `pitch`: the drag-and-drop formation canvas, position labels and snapping, the per-slot detail
  popover, lineup and bench lists with swap-by-drag.
- `tactics`: preset selector, sliders, style toggles, advanced instructions (with target-player
  pick), set-piece role palette, auto flags, click-to-assign modes.
- `cards`: skill, COM-style and playstyle pickers, version-gated, with one remaining-count badge:
  the player's own tier as the host's AATF rules file reads him (`player_tier`, then that tier's
  `card_limits`), or `No tier matches`; the host computes both and passes the one badge, so the
  widget never recognizes a tier itself. The playing styles are listed in the order the
  version stores them, which is the game's own Edit-mode list, not the canonical order the
  Team TOML names them in: a member compares the combo against the game's list.
- `violations`: the AATF results list grouped per player, emitting a "selected" event for the
  host's jump-to that names the row's player and its violation (the host lands a
  `FieldedNotA` one on the team row, its preset shown).

  The groups lead with the team's own rows, then the players' by slot (`check_team` returns
  the team's rows last), each group's errors before its warnings; a team header heads each
  team's rows. The heads read:
  - the team header `Team <id> <name>` while editing (a report's `<id> <name>`);
  - a group's head `Player <id> - <number> - <name>` (`Team-wide issues` for the team's own).

  `Player <id>` and the hyphens are in the weak colour. The number and name, the team header
  and `Team-wide issues` are in the strong text, every name in its colour codes as the player
  list draws it, the number in the body font: the grey id steps back, and the name reads as
  the list shows it. Suggestions are drawn only when the host asks, in their own group after
  the violations.

  A row is the rule's name in words and a sentence saying what is wrong, each stat, card,
  playing style and allowance in it named as the game names it (Attacking Prowess, never the
  rules file's `attacking_prowess`; `FieldedNotA` is a rules file's word, never the member's).
  The names and sentences are the widget's, one per `ViolationKind`, and `check-aatf`'s lines
  print the same ones, so the window and the command line word a violation alike: the
  rules-file spellings are for the program alone, since managers and rule makers both read
  the game's names. The exact names and sentences are drafted first, in the draft's
  `violationSentence` (`plans/aatf_rules.md` "The interpreter", its paragraph on violations in
  words).

  A `check-aatf` line is the `aatf_violation` finding (`spec/save_editor/README.md` "Messages"), its `rule` the name in
  words and its `problem` the sentence. A height row's
  players (a bracket's, the pool's draws) are lines under it, wrapping in the plain text colour
  (`plans/aatf_rules.md` "The height findings name their players").
- `names`: a savefile name drawn with its colour codes applied as text colours, the in-game
  look, for the player list, the view titles and the lineup rows alike.
- `event_logo`: a ruleset's event logo decoded into a texture (through `dds_convert`'s PNG
  decoder, the one the portraits use) and its size, fitted proportions kept in the box 28
  high and up to 84 wide. The Save editor's top-right logo and the Ruleset editor's General
  field both draw it, so the two show it alike; each host decodes it once per logo, not per
  frame. Here, not in `studio_core`, which holds what runs with no tool installed, and not
  once per host, which would let the two sizes drift.

Stock-formation constants stay in the Team creator (its only consumer) until this editor wants
an "apply stock formation" action, at which point they move here.

---

## Comparator (gameplay + aesthetics)

What exists of this is in `spec/save_editor/README.md` "Comparator (gameplay + aesthetics)".

The panel over the spec's `diff` report:

- Load a second save (same version); the panel lists per-team, per-player
  differences. The Second save dropdown lists the game's own save of the open save's
  version (`pes_savefile::discover_savefiles`), then the recent saves of that version
  (`recent_files`, newest first), each once and the open save left out, each entry its folder
  and file name (`backups\EDIT00000000 - VGL26`) with its full path in the tooltip; then,
  under a separator, `Browse…`, which opens the file picker for any other file. A save picked
  through it stays in the list while it is picked. When the picked save becomes the open one, by
  being opened or written over by a save, nothing is picked any more: a save is not compared with
  itself, and what was read of it is no longer what its file holds. For the same reason the open save, which
  `Browse…` can reach, is refused under the dropdown: `The picked save is the open one: pick another.`
  When something else writes the picked save, as PES or a compile does, it is read again the next time
  the window is shown and before an export. We don't watch the file while the window stays shown,
  because that is one more part to keep working for something that the next opening covers. The version comes from what each source
  already holds (discovery's folder, the version `recent_files` stores), so listing reads no
  save. A save of another version, which only `Browse…` can reach, is refused under the dropdown, saying what to pick:
  `The picked save is a PES 2021 save: pick a PES 2017 one.` (the command line keeps `diff`'s
  own sentence, naming both versions).
- The panel keeps one width, 570 points, whatever it shows: the width its rows and its Show
  row need ("Window widths", `core/gui.md` "Other UI components"). The Second save dropdown and
  Export end their row at its right edge, so the room the prompt and the refusal leave stands
  between the label and them.
- Filter toggles: All / Gameplay / Aesthetics; a team filter; export the diff as
  text.
- Clicking a diff row jumps to that player in the editor; its tooltip says so, `Click to
  switch to this player`.
- A player's rows stand under his head, `Player <id> - <number> - <name>` in the AATF lists'
  colours (the `violations` widget's paragraph): one head for a player wherever a list names
  him.
- A row is drawn in the views' terms: the field under the label its view draws, its value as
  that view shows it (a free-kick motion 15, where the save stores 14).

  A field no view shows is named in words from the report's name with its stored value (the
  draft's `fieldTerm` and `fieldWords`), but for an edit flag, which reads `on` or `off` as
  every other flag in the list does (Edited player, Edited abilities: a 0 and 1 beside
  Motion's `on` read as two kinds of value):
  - its words in sentence case;
  - Id as ID and Com as COM (the views' "COM playing styles");
  - a PES 2015-only field marked so;
  - the face's unnamed bits "Other face data".

  So `NoseHeight` is "Nose height", `Color1Red` "Color 1 red" and `Pes15JawDepth` "Jaw depth
  (PES 2015)". The same words label the unsaved-changes prompt's, the toolbar's changes
  list's and the aesthetics patch preview's rows.

  The changes list and the prompt also list team and tactics rows, which the Comparator never
  shows (its rows are `diff`'s per-player differences), in the same words:
  - a roster slot as the player list numbers it (`Player(3)` is "Slot 04", `Number(3)`
    "Slot 04's number");
  - a man-marking byte, the marked opponent's formation slot, as `Opponent's starter 5`
    (numbered from 1; 255 reads `None`) on the row of the own starter who marks
    (`Preset 1 · Man marking · <his name>`). Shown bare, the byte would read as one of the
    team's own players.

  A slot's number row the prompt lists under its player reads `Shirt number` instead, as the
  strip labels it, since the item already names him.

  Export writes the CLI's report unchanged, stored values included. That report's text names
  each field as the views label it (Header on PES 2017, where the save's schema says
  `Heading`), while `--json` keeps the schema's name, a key a script can match that no
  rewording moves. Not the report's values on screen, because a member reads a row against the
  view it jumps to, and a motion one lower than the view's reads as a wrong row. Not view
  values in the report either, because the report is what the compare scripts it replaces
  print.
- The picked save is the report's first and the open save its second, so a row reads picked,
  then open: what the member's edits changed against the save he compares with.

  A row stands in three columns, Item, Picked save and Open save, named by a head row at the
  top of the list, as the unsaved changes list names its own (not one `old → new` text: values of every
  length then start at one place, and the eye runs down a column). Item is 190 points wide
  and Picked save 200, each cut with an ellipsis where its text is longer, and Open save takes
  the rest, cut the same way where the row is narrower than its text (a long name; a panel
  dragged narrow). A row that cuts a value shows the whole row's text on hover, above the
  hint of what its click does.
- Export writes the report of the toggled scope over the whole save, the text `save-editor diff
  <picked> <open>` prints with `--gameplay` or `--aesthetics` (All: neither); the team filter
  narrows the screen only. Not the rows shown, because the command has no team filter, and an
  Export no command writes could not be checked against the CLI.
- The views' terms (a field's label, its stored-to-shown transform) are read from the views'
  own tables, not from a second table for the panel, which would drift from the views; the
  unsaved-changes prompt reads the same ones.
- The rows of the players both saves hold group per team:
  - A player stands under the first team in the open save's order whose roster holds him
    (`No team` when none does), not one heading per roster, which would repeat a player on a
    club and a national team.
  - There is one group per team, in the open save's team order (the team selector's), its
    players in the report's order, `No team` after the teams. Not a heading at each change
    along the report's order, which heads a team once per run of its players, and a real
    save's teams hold ids far apart.
  - The players only in one save come last, under `Only in the picked save` and `Only in the
    open save`, as the report lists them.

  The comparison runs on a worker thread, the held list marked `Comparing…` until it lands,
  and a frame draws only the rows in view: two real PES 2021 saves differ in 34,379 rows
  (about half a second for the command).
- Another save opened keeps the pick and compares it again (a member compares several saves
  against one reference), refused as any pick is when the versions differ.

---

## CLI

What exists of this is in `spec/save_editor/README.md` "CLI", whose shared rules (exit codes, how a save is written, the
running game) hold for this command too.

```
UTW save-editor import-texports ./tactics --base ./EDIT00000000 --out ./EDIT_new              # every team file of the folder
UTW save-editor import-texports ./tactics --base ./EDIT00000000 --out ./EDIT_new --gameplan   # the tactics alone
```

`import-texports` brings the Texports that a cup's managers sent in into the cup's save, all at once. The organizer would otherwise
import them one by one, in the Save editor's window or in the game.

- **The folder is read with its subfolders, at any depth, and files are told by what they hold.** PES 2015 to 2017 give every Texport the same
  kind of name (`TEXPORT00000000`), so the files of several managers fit in one folder only when they are renamed or kept in a
  subfolder each. Real folders hold names such as `TEXPORT00000000 maydave o`, which no rule on names would find.
- **Each file goes onto the team whose ID it holds**, as the game's own import does. The window imports onto the selected team
  instead, because there the member has one file in hand.
- **What is taken** is the whole file, its team name included, as in the game, or with `--gameplan` only what the window's Gameplan box takes. A
  cup that patches its teams' looks and stats another way wants the tactics alone. The other boxes get no flag, since nobody has
  asked to import a folder without its tactics.
- **The import is the window's**, so that both leave the same save. That takes in its choice of boxes, and the step it makes after
  reading the file: where neither the file nor the save gives an instruction a target, the save keeps its own byte there.
- **Files of another PES version are converted**, with the notes that `import-toml` prints. Each note names its file, since one
  run reads many.
- **Files are named by their path from the folder given**, in every line that is printed, because files in different subfolders can
  have the same name.
- **Problems with one file leave out that file alone.** The other teams are written, and the exit code is 1:
  - the save has no such team, however many files name it;
  - two or more files name the same team of the save. None of them is imported, because only the organizer knows which one counts;
  - the file is damaged;
  - the file, or a subfolder, cannot be opened. Whatever its name, nobody can tell what it holds;
  - the save cannot take one of its values: a manager that another team has or that the save lacks, for example. Files are
    imported in the order of their team IDs, each checked against the save as the ones before it left it. With `--gameplan` the
    manager is not read, so such a file goes in;
  - the file is no Texport although its name says so: it ends in `.ted` or starts with `TEXPORT`, either in capitals or not. That is how a
    file cut short, or one still zipped, shows.
- **Other files that are no Texport get a warning** and leave the exit code at 0: folders hold readmes, screenshots and saves too.
- **Folders where no file is a Texport, or is named as one,** are refused (exit 2) in one sentence that takes the place of the warnings,
  and nothing is written. So is a path that is no folder. Folders whose only Texports cannot be read are not refused: each file
  gets its error, and the exit code is 1.

Once the save is written, it prints one line for each team imported, in the order of their IDs and with its file, then the notes, then
the files left out, those with a warning among them. Notes and files left out are in the order of the files' paths. As with `apply-patch`, when no team was imported and `--out` is `--base`, the save is not written again, so its `.bak` stays the
previous backup.

| Code | Severity | When |
|------|----------|------|
| `texport_imported` | Info | the file was imported onto its team (`team`, `file`) |
| `texport_team_not_in_save` | Error | the save has no team with the file's ID (`team`, `file`) |
| `texport_team_twice` | Error | several files name one team, and none of them is imported (`team`, `files`) |
| `texport_not_imported` | Error | the file cannot be opened, is named as a Texport and cannot be read as one, or cannot be written into this save (`file`, `error`) |
| `texport_other_file` | Warning | a file that is no Texport, passed over (`file`) |

The import's notes (`import_value_capped` and the others) keep their codes and gain `file`.

## Build order and verification

The build is split across three phases (see the
[core plan](../core/development_plan.md#development-plan)):
- `pes_savefile` (codec, model, conversions, fingerprint ops, interchange formats, comparator,
  FPC invisibility) is built in Phase 2 as a standalone lib;
- the editor's non-UI substance a command drives (the tool crate's settings, CLI and the
  `session/` operations its commands run, plus the `aatf` rules engine) lands in Phase 5;
- the view lands in Phase 8 with the `session/` wiring only it drives (undo, selection, recent
  files, the FPC toggle, AATF quick actions), each built in the slice that uses it.

Within Phase 8, the draft comes first: `docs/prototypes/tools/save_editor.js` (`core/gui.md`
"Prototypes before implementation") shows the master-detail layout, every view and every
panel of the five slices below with sample data, and is refined with the maintainer. A slice
that changes what the draft shows changes the draft first.

The draft is the third arrangement (step 0.0.1s, `editing_ui.md` "Editing UI"): no tabs, a team row per team
and the team view, the player's fields in three columns, Appearance a collapsed section. The
second's (the team bar above every tab, the Player / Team tab groups) was built in slices 1-3
and 8.9f's slice 4, and is ported to the third in step 0.0.1s3. The arrangements' panels and
dialogs are the same, function for function. The view builds up as:

1. Open/save + the player's fields (abilities and skills, appearance), the card pickers as the
   first `team_widgets` content
2. The team's fields + batch operations + FPC
3. Tactics editor in `team_widgets` (pitch canvas last: everything else works without it)
4. The Comparator panel and Live AATF (the transplant after Release 0.1.0)
5. Interchange format dialogs (Team TOML, legacy import, Texport, the two Generate actions)

Verification:

- Field-level parity: the same save opened in 4ccEditor and in the new editor
  must display identical values for every field, all versions (spot-checked per
  panel; automated for the codec layer in `pes_savefile`'s roundtrip tests).
- Batch operations and Fix database compared against 4ccEditor's output on the
  same input save (byte-diff of the decrypted payload).
- AATF: the official ruleset's parity with `aatf.cpp` and the rest of the AATF rules plan's
  "Development phase and verification".
- Comparator output parity against the Midcupping scripts, its aesthetics scope against
  the transplant script's byte slice.
- Texport export verified by importing into the game (manual, per version).
