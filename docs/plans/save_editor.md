# Unlimited Tool Works: Save editor plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

The save editor (`crates/tools/save_editor`) is the successor to **4ccEditor** and absorbs the
**Midcupping** scripts. It edits PES save files (player stats, appearance, teams, tactics),
enforces AATF rules, diffs saves (gameplay and aesthetics), handles team import/export (new
Team TOML format, legacy `.4ccs`/`.4cct` import, Texport read/write) and FPC invisibility.

It can also **generate `settings.toml` and `ingame_face.toml` files from an existing savefile**
(via `pes_savefile`'s `PlayerSettings` model). This gives teams a migration path from the
manual-editing workflow to the [Compiler](team_compiler/README.md)'s compile-time aesthetics
(written to the savefile through the aesthetics patch).

The savefile codec, the data model, and all interchange formats live in the `pes_savefile` lib
crate; see the [Savefile plan](pes_savefile/README.md). Platform context is in the
[core plan](core/README.md).

The porting stance: **full feature parity with 4ccEditor, improved wherever the
Win32 UI imposed friction**, but only with improvements that are actually
useful, never decoration. Concrete improvements are listed per section.

---

## Background: 4ccEditor

What exists of this is in `spec/save_editor.md` "Background: 4ccEditor".

| Component | Files | Size | Fate in the Rust port |
|-----------|-------|------|----------------------|
| Win32 UI | `main.cpp`, `window.cpp`, `resource.rc`, `menu_lists.cpp` | ~320KB | UI replaced by egui; retain the relevant domain tables in `menu_lists.cpp` as codec/conversion references |

---

## Feature inventory (the parity contract)

What exists of this is in `spec/save_editor.md` "Feature inventory (the parity contract)".

Everything 4ccEditor can do, with its fate in the port. This is the checklist the
implementation is measured against.

### File operations

| 4ccEditor | Fate |
|-----------|------|
| Load 15/16/17/18/19/20/21 EDIT file (7 menu items) | One **Open savefile** action; auto-detect the version by master keys / container shape. The loaded file's version governs its codec and editing widgets; never reinterpret the open file, whatever the sidebar's selector holds (the editor reads it for nothing). The File menu (its order, its entries' labels and when its shortcuts act: "The toolbar") lists the saves `pes_savefile`'s discovery finds under `Documents\KONAMI` for every version as one-click entries, the first of each version with its 4ccEditor shortcut (Ctrl+5 to Ctrl+9 for PES 15 to 19, Ctrl+0 for 20, Ctrl+1 for 21), and the saves opened or saved earlier, remembered between runs; Ctrl+O is the file picker's; see "Savefile discovery" in the Savefile plan |
| Save EDIT file (encrypted; always asks for a path; the first save after a load keeps the file it replaces as `<file>.BACKUP`) | Kept; plus **Save as…**, and the file each save replaces kept as `.bak` (one level), at every save rather than the first after a load only |
| Import Texport file (per-version submenu) | Kept, auto-detected version; plus **Texport export** (new: PES itself can import the result; see [Savefile plan](pes_savefile/README.md)) |

### Player operations

| 4ccEditor | Fate |
|-----------|------|
| Set all ability stats (dialog: every ability stat to N, 40 to 99, prefilled with the player's first; weak foot, form and injury untouched) | Kept, same fields and range; no edit flag set (the dialog writes the ability stats, as typing them does, and typing sets none) |
| Bump all ability stats ±N (dialog, Ctrl+B: N from -10 to 10, remembered; each ability stat kept within 40 to 99; weak foot, form and injury untouched) | Kept, same, no edit flag set; N is read whole (4ccEditor reads two characters, so -10 bumps by -1) |
| Copy player stats (source PID → dest PID: height, weight, every ability, form, injury, weak foot, registered and playable positions, playing style, skills, COM styles, stronger foot and hand, star, playing attitude, the free-kick motion only, and the edited-player and gameplay edit flags) | Kept, the same field set but the free-kick motion, the star and playing attitude, looks that stay the target's, and the edited-player flag, which stays the target's with the name it gates on PES 2019 (the free-kick motion is a motion like the others; star and attitude affect no play, keys of `[appearance.presentation]`); each player is picked by team, then by roster slot (two combo boxes: one list of a cup save's 4,600 players cannot be browsed), in the Copy/swap stats window ("Editing UI") |
| Swap player stats (two PIDs; the same field set as Copy) | Kept, a button of the same window |
| Move a player up or down the list (the spinner beside it: one step per click, within one team; the two players' records trade places between their ids, `base_copy_id` traded back to match each slot, shirt numbers and the captain left with the slots) | Kept as drag reorder, with the same effect ("Editing UI", the Player list bullet) |
| Toggle FPC settings (Ctrl+I) | Kept as one Player menu entry whose label says what it will do (see "Full Player Customization" below) |
| Quick actions: Make Gold / Make Silver / Make Bronze (from the Autumn 26 edition) / Make Regular / Set stats | Kept, **driven by the AATF rules file** instead of hardcoded rates: the buttons and the checker can never disagree |
| Hidden shortcuts: PgUp/PgDn (previous/next player from any field) | Kept, the list's selection moving from team row to team row, or 7 rows with one team listed ("Editing UI" below, SE-GUI-53) |
| Hidden shortcuts: Ctrl+Shift+P (a joke preset), Ctrl+Shift+B (a sound), Ctrl+Shift+H (show the dribbling-motion and hand controls) | Not kept: every control is always drawn |
| Hidden shortcuts: Ctrl+O (the Open dialog), Ctrl+5 to Ctrl+1 (the Open dialog for PES 15 to 21, reading the file as that version) | Kept as the File menu's: Ctrl+5 to Ctrl+1 open that version's discovered save at once, since Open detects the version and the dialog would only add a step; Ctrl+O opens the file picker (File operations row above) |
| Hidden shortcut: Ctrl+Shift+T on the team selector (empties the team's slots past 23; its team index looks one off) | Dropped: cups no longer trim a roster to 23 this way |
| Is a copy? (Appearance; ticking it also sets the ability, COM, motion, playable-position, registered-position, skill and playing-style edit flags) | Kept, the same flags set |

### Team operations

What exists of this is in `spec/save_editor.md` "Team operations".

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
| Full tactics editing (see "Tactics editor" below) | Kept at full parity + interaction improvements |
| (none) | New, after 0.0.1: Save a picture of the formations, bare or with each preset's settings ("Tactics editor", "Formation pictures") |

### Database operations

What exists of this is in `spec/save_editor.md` "Database operations".

| 4ccEditor | Fate |
|-----------|------|
| Output rosters to TSV (`EDIT.tsv` in the working folder, no dialog, UTF-8; every team, hidden ones included, in roster order (ours: every cup team, "Only the cup's teams are shown"); per player: number, name, registered position, Finishing as the "rating", captain mark, height, playing style, skills, COM styles) | Kept, the same columns and label spellings, UTF-8 with a byte-order mark (4ccEditor's `ccs=UTF-8` writes one, and a spreadsheet reads accented names right by it); written where a save dialog says, `EDIT.tsv` its default name, the open save refused as the destination as the team file panel's exports and the Comparator's report export refuse it |
| Fix database (clear all visual flags, reset kit slots, PES17 kit-ID repair; a player's base-copy id cleared when it is neither his own nor 0 and his base-copy flag is off, the flag cleared when the id is his own or 0; every team's strip-edited flag cleared) | Kept as a maintenance action that runs with no question, its notice naming what it changed (a question before an action Ctrl+Z undoes reads as a warning that the member erred), under the aesthetics lock (it clears what Clear visual flags clears), one undo step, but for two parts. The base-copy repair runs only where the record has the flag (PES 15 to 18): on 19 to 21 4ccEditor tests a flag it never reads (an uninitialized field), and clearing copy ids there would change players' looks. The PES 17 kit-ID repair is not kept: its 2,500 writes step 131 bytes (`write_dataOld` advances its cursor 3 bytes, then the loop adds 0x80) over a strip table whose entries are 132 bytes (`spec/pes_savefile/model.md` "Kit slots and the strip table"), so all but the first land inside entries' bodies, and each writes 0xC0 into the strip-number byte; a repair of that table waits for its layout to be measured. The kit slots reset where the model has them (PES 17, the one version 4ccEditor writes them on) |
| (none) | New, after 0.0.1: Save formation pictures for a range of teams ("Tactics editor", "Formation pictures") |

---

## Crate layout

What exists of this is in `spec/save_editor.md` "Crate layout".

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

## Editing UI

The tool view (the panel right of the suite sidebar) is a master-detail layout after
4ccEditor's own window, without its dialog sprawl. The detail has three screens, chosen by a
sliding toggle at the left of the title's row, `Stats | Appearance | Gameplan` (the draft's
`pageToggle`): Stats and Appearance are the selected player's, Gameplan his team's view.

- **Stats holds everything a build depends on, together**: general info, positions, skills
  and abilities. 4ccEditor's tabs split those over pages a member flicked between, and every
  page but the one shown hid what an edit on it depended on (the skills' card budget counts
  the positions' extra A ratings). Appearance depends on none of them, so it is the one part
  that gets a screen of its own.
- **The toggle follows the selection and moves it.** A player row selected shows Stats or
  Appearance, whichever was shown last (the choice stays as the selection moves from player
  to player); a team row shows Gameplan. Pressing Gameplan with a player selected selects
  his team's row, so the list shows where the screen came from. Pressing Stats or
  Appearance with a team row selected selects the player last shown on that team since the
  save was opened, its first player when none was.
- **The title's row is the same on all three screens**: the toggle, then the ID and the
  name, starting at the pane's left edge, with a separator line under the row. A toggle
  that stood elsewhere on another screen would slip from under the pointer. The row has as
  much room over it, under the toolbar's line, as under it, over the separator (about 9.5
  points each); the separator stands 11 points over the screen's first frames, whose tops
  are level with the player list's frame ("The player view"). The team view
  has no second line under its fields' row: the row keeps 8 points under it instead, twice
  the rows' gap less the point the screens moved down to stand level with the player list,
  which would otherwise take the Tactics' bottom past the pane's and scroll it.

Members used to 4ccEditor asked for its tabs back. The first arrangement dropped them for the
vertical room a tab row takes; a toggle on the title's own row takes none.

```
┌──────────────────────┬────────────────────────────────────────────────────────────────┐
│ [team selector ▾]    │ 70101 QUADS ONLY                                               │
│ [filter 🔍]          │ General info         Skills  Gold: 6 of 8   Ability stats      │
│ 701 ■■ /3/           │ Name (10/61)         ☐ Heading  ☐ Man Mar…  Attacking Prowess 77│
│  ≡ 1 GK /3/ QUADS ON…│ [QUADS ONLY       ]  ☐ Flip Flap ☐ …        Ball Control     77│
│  ≡ 2 CB /3/ UNCANN… ●│ Shirt name (11/18)   ⋮                      ⋮                  │
│  ⋮ (drag to reorder) │ [PLACEHOLDER      ]  Tricks, COM playing styles                │
│ 718 ■■ /f/           │ Number [1]   Age [21]     ☐ Trickster ☐ Long Ball Expert       │
│  ⋮                   │ ⋮  Main stats, Playable positions                              │
│ [Make Gold][Make Silver]                                                              │
│ [Set stats] [77]     │ ▸ Appearance                                                    │
└──────────────────────┴────────────────────────────────────────────────────────────────┘
```

- **Team selector** with an `All teams` entry (4ccEditor's `ALL`; every team dropdown of the
  tool that has such an entry spells it so), plus a **filter box
  that searches across all teams** (name, shirt name, ID): finding a player no
  longer requires knowing their team first. Matching uses the colour-code-free
  `display_name()` (see the pes_savefile spec's "Name colour codes"), a team's own name
  included. A team whose name or ID matches lists all its players under its row: a search for a
  team shows its squad, not only the players whose own names happen to match.

  A name or shirt name matches when it holds the typed text anywhere. An ID, a team's or a
  player's, matches when it starts with the number typed: `82` lists teams 820 to 829 with
  their squads, `820` team 820 with its squad, `8200` its players 01 to 09, `82005` that one
  player, so a player's slot digits count only from the fourth digit typed. Found anywhere in
  the number, `820` also listed the players whose IDs merely hold those digits (74820, slot 20
  of team 748; all of team 782, 78201 to 78223), a row for every team ending in 8.

  A double click on a team row sets the selector to that team and clears the filter, so the
  list holds that team alone ("show me this team"). The row's tooltip says so (`Double-click to
  filter to this team`).

  Picking another team selects its team row, so the detail shows that team's view, its
  tactics with it: a manager who picks a team usually wants its tactics next. Picking All
  teams, or the team the selection is already on, keeps the selection, a selected player
  included: narrowing the list to the player's own team is a way to see his teammates, not
  to leave him (that team's row heads the list, a click away).

  The open dropdown ends, under a separator, with four radio buttons in a column that stay
  while the teams scroll, in an area as tall as any dropdown's list (300 points, `core/gui.md`
  "Dark/light theme"), the radios added under it, not taken from it: `All`, `4cc` (IDs 701 to 780, the Backup rows included), `VGL` (781
  to 850) and `Invitational` (851 to 920), the teams list's own sections. The category
  shortens the dropdown's teams and the player list alike. Its name takes the place of
  `All` in the dropdown's first entry, which reads `4cc teams`, `VGL teams` or
  `Invitational teams` (`All teams` under `All`), on the closed selector too, so a
  shortened list is not read as the whole save. `VGL teams` lists the VGL teams' rows and
  players alone, since a category that shortened the dropdown and not the list would have
  the two disagree. Picking one leaves the dropdown open, so the shorter list is seen at
  once. A team picked that the new category leaves out gives way to that first entry, and a
  selection it leaves out moves to the list's first player. A click
  elsewhere that selects a team's row or a player (a violation's row, an unsaved change's
  row, the import window's `Select the team with this file's ID`) widens a category that
  leaves his team out to `All`, since the list must show the row it selects. The category
  is remembered in the tool's settings (`team_category`: `all`, `4cc`, `vgl` or
  `invitational`; a view setting, as `scroll_names` is) and stands in the player list's
  dropdown only: the Comparator's filter, Multi-team AATF's range and the Copy/swap stats
  window list every cup team.
- **Only the cup's teams are shown** (0.0.2-cup). The teams whose id lies in the cup's range,
  701 to 920 (`teams_list`'s), and the players on their rosters are all the Save editor
  lists: the team selector, All teams, the filter's search, Live AATF, Multi-team AATF's range,
  the copy and swap dialog's team list, the roster sheet, the comparator's rows and the
  report it exports read those alone, and Fix database repairs those alone. So do the
  commands that name no team: `check-aatf` without `--teams`, `export-toml --all-teams`,
  `export-teams-list` and `diff`, which reports a player when a cup team's roster holds
  him in either save (it compares players, not teams; the comparator heads him by the first
  cup team that rosters him in the open save, `No team` when none does there). The game's own clubs and national
  teams, and every player on no cup team's roster, stay in the save and are written back
  byte for byte; nothing lists, checks or edits them, and no setting shows them. A team
  named by its id on the command line is still read, whatever its id. Hidden, not listed,
  because no member edits them, a save made from the stock game holds more of them than of
  the cup's, and they alone share players between rosters, a case every list rule would
  otherwise have to carry.
  A save holding no cup team (one made from the stock game) says so, since it would
  otherwise open to an empty list with no reason given: opening it raises a warning notice,
  `This save holds no cup team (ids 701 to 920).`, and `check-aatf` without `--teams`,
  `export-toml --all-teams` and `export-teams-list` refuse it with the same words. Their
  silence, or a merge that kept every row, would read as a clean check, an empty export or
  a list already up to date, not as a wrong file.
- **Player list**, 255 points wide (its rows' frame and the scroll bar's strip; egui's panel
  margins and separator come on top) and not resizable. Under the design width the window
  scales instead of narrowing (`spec/core/gui.md` "Shell layout", the paragraph "Scaling with
  the width"), so the view always has the room the 1280-point layout gives it, and a list
  dragged wider would only take that room back.

  Its scroll bar stands outside the list's frame, egui's solid bar (4 points from the content,
  6 wide), so a selected or hovered row's fill reaches the frame's edge and the bar covers none
  of a row's marks (their hover and click), whereas egui's floating bar lies over the content.
  The strip stays while a filter leaves nothing to scroll, so the list keeps its width. The
  controls above and below it (the team combo, the filter, the quick actions) end at the
  frame's right edge, not at the bar's, so the column reads as one box; Set stats and its box
  still fit at that width.

  A **team row** heads each team's players, set apart from a player row by a fill and its
  name in the strong text colour. The fill is mid grey (127) at 48 of 255 over the list's
  own colour, one palette value for both themes: the draft's `#202020` on the dark list,
  grey 231 on the light one's white, so each theme sets the row apart by the same contrast
  (about 1.2). Not egui's faint colour, which adds a little light: on the dark list it
  came out `#0f0f0f`, nearly the list's own, and on the light list's white it adds nothing (no bold: the app installs no bold face, and
  a second font file for one row costs more than it shows). It shows the team's id, its
  colours 1-2 as swatches and its name (no `[click for gameplan]` after it: the toggle's
  Gameplan goes there and selects the row, which shows what the row is for, and the label
  cluttered the list), and a dot when the team's own fields (name, short name, colours, ids, kit
  slots, tactics) have unsaved changes.

  A click on a team row selects the team, and the detail shows the team view. A team row never
  drags and is no drop target. All teams lists every team's row and players. Under a filter a team's
  row stays while its own name or any of its players matches.

  The team row replaces the team bar above the old tabs: the team is one click away from its
  players, where a manager looks for it, rather than a strip that took a row from every
  player. A save opens on All teams with the list's first player row selected.

  **Up and Down** move the selection to the list's previous or next row as shown (team rows
  included, so the detail turns to the team view on one), the list scrolling to keep it in
  view, the first and last rows stopping it. They do so while no control holds the keyboard (a
  focused number steps with them, a text field moves its cursor) and no dialog or popup is
  open.

  **PgUp and PgDn**, from any field (4ccEditor's hidden shortcut, which stepped one player),
  move the selection from team row to team row while the list holds two team rows or more
  (All teams, or a filter several teams match), one per press, PgUp from a player to his own team's
  row first. With one team row (a team picked) they move it 7 rows at a time. The first and
  last rows, or team rows, stop them. The team rows counted are the list's as filtered,
  wherever it is scrolled, so a press does the same whatever the window's height. A page of
  rows, as a list box's keys move, crossed into the next team at a place that depended on the
  window's height.

  A team row they select scrolls to the list's top, so its players fill the list under it, as
  far as the list's end lets it rise. Scrolled only the least that shows it, a PgDn left the
  new team's row at the bottom with its players out of sight below. The 7-row steps and the
  arrow keys keep scrolling the least that shows the row, since they walk a team's rows rather
  than jump to the next team. Either scroll lands on the frame the key moves the selection
  (0.0.2-pgframe): scrolled a frame later, a held PgDn drew each new team's row at its old
  place for one frame before it rose, so the highlight flickered up and down.

  A player row shows his slot in the roster (`01` to `23`, the slot `NN` of his id, always
  two digits, so no column is kept for right-aligning a one-digit number), position and name,
  with no team name under All teams or a filter: the team row above its players already names it.
  The row shows the slot, not the shirt number, because the slot is the `NN` of his export's
  `NN - Name` folder and of his id, and General info shows the shirt number.

  The rows' text, as every name the views draw (the lineup lists, the popover, the view's
  title), is the body text, 12.5 as the drafts', not egui's 14-point default font, at which
  DMF and CMF overflow the position's column. The three are columns, as the draft's `.prow`:
  the place in the weak colour, the position in a 28-point column, the name after it, elided
  when too long with the dot and the mark kept after it, each 5 points from the last. A row (a
  team row too) is 18 high, its text centred in it, the rows touching with no gap between
  them, as the draft's; a selectable's height plus egui's 3-point item spacing made them 21.
  The row's drag handle `≡` stands 4 points from its edge and 4 before the place, as in the
  Tactics view's lineup lists, so the name gets the room the column's narrow width leaves.

  The list's **drag-and-drop reordering** replaces the up/down spinner, and moves what the
  spinner moves: the players' records trade places between the ids, each id staying in its
  roster slot. `base_copy_id` is traded so each matches its new slot, and the in-game face
  run's face structure and hairstyle stay too, since the spinner's record, the `.4ccs` one,
  holds of that run only the skin, iris and player gloves. The shirt numbers, held by the
  roster's slots, stay where they are, as does the captain mark.

  The roster's own order is never changed: by 4cc rule slot `NN` holds player
  `team id × 100 + NN` (`plans/aatf_rules.md` "The host"), and reordering the roster itself
  would break it. A drop several rows away is the spinner pressed that many times, so the
  players in between shift one slot along.

  A drop selects the moved player in his new slot, and an undo or a redo of the move, or the
  X on its row of the unsaved changes list, keeps the selection on him, in whichever slot
  the step puts him. Players selected together stay selected the same way, each in the
  slot the step puts him. The selection names a slot, so
  left where it was it would land on another player: after an undo, the panels beside the
  list would show the player who now holds the slot, not the one the member just moved.

  A drop works on a row of the dragged player's own team, in one team's list or under All teams,
  where each team's rows run unbroken under its team row. A drop on another team's row does
  nothing, and drag is off while a filter is typed, where neighbouring rows are not one team's
  neighbouring slots. While a drag is held over a row of his team other than his own, the
  slot the drop moves him to is marked by a line between two rows, 2 points thick in the
  selection colour, with a short serif at each end (the draft's `.dropabove` and
  `.dropbelow`; until it is built that row is outlined, the draft's `.dragover`). The line is
  on the row's lower edge when he comes from above, since the rows down to that one move up
  and he lands under them, and on its upper edge when he comes from below. A line, not the
  outline the lineup lists draw, because a drop here inserts the player and shifts the rows
  between, where a lineup drop swaps two rows: an outline round one row promised a swap. A
  row the drop moves nothing onto (his own, another team's) gets no line; an empty slot has
  no row. The line is drawn over the rows, after them, so the next row's background never
  covers its lower half, and a pointer on the very edge two rows share marks the upper
  row's drop alone, the one the release goes to.
  A drop has one slot to go, so the list never shows two lines, and a drag that ends
  without a drop (a release outside the list, Esc) leaves none.

  While a row is held, it floats with the pointer, the point first pressed staying under the
  pointer, and its place in the list is left blank, as for a dragged lineup row (SE-GUI-65).
  It keeps floating while the wheel scrolls the list, and Esc drops it back with no move. A
  draggable row shows the pointing hand wherever the
  pointer is on it (egui leaves the arrow over a row that can be dragged and clicked both, so
  the row sets the pointing hand itself). The lineup rows keep the move cross, which Windows
  draws for egui's grab hand.

  A dot marks players with unsaved changes. Names render with their savefile colour codes
  applied as text colours (the in-game look; 4ccEditor shows the raw control characters), and
  the name edit field keeps the raw string so codes survive a roundtrip untouched. A code's
  first six bytes are the RGB hex; its alpha is not drawn, and a code whose six are not hex
  leaves the text the normal color (the game does not check them: `spec/pes_savefile/codec.md`
  "Name colour codes, as measured"). Both themes draw every code as it is, the in-game
  look, so a white or pale code reads faintly on the light panel: a name keeps the game's
  colours, and the light theme's 4.5 rule for a text colour (`core/gui.md` "Dark/light
  theme") does not apply to it.
- **The quick actions** under the list, in two columns: on the left the medal tiers' Make
  buttons (the tiers whose ids are `gold`, `silver` and `bronze`, in the ruleset's order: Make
  Gold, Make Silver, Make Bronze under the official one), on the right the other tiers' (Make
  Goalkeeper, Make Regular), then Set stats with its number beside it ("Configurable AATF
  rules" below says what they do).

  Every button and the number's box are 20 points tall (their own height, the draft's: the
  theme's controls are 18), the Set stats row in line with the buttons above it. The grid spans
  the list's frame, from its left edge to its right, as the draft's `1fr 1fr`: two halves 8
  points apart, egui's item spacing (118.5 each in the 245-point frame), each button as wide
  as its half, rows 3 apart. A label longer than its half is elided, its tooltip naming the
  tier. Columns as wide as their widest cell instead ended 50 points short of the frame, which
  the column's controls reach ("Player list" above), and "Make Goalkeeper", the official
  ruleset's widest, fits its half (105 of 118.5).

  They act on the selected player, so a team row leaves them disabled, their tooltip "These
  buttons act on a player: pick a player row". The Player menu's entries are disabled too,
  their tooltip "The Player menu acts on a player: pick a player row".
- **Select all similar players** (0.0.2-similar), a button right under the player list,
  above the quick actions' Make buttons and as wide as their grid, selects with the
  selected player every player who shares what its window asks, so a member edits a tier's
  players as one; its tooltip "Select the players like this one, to edit their stats
  together". A team row, or several players already
  selected, leaves it disabled, its tooltip "Select one player first". The window, titled
  `Select all similar players`, holds:
  - `Match <name> on:` above three checkboxes, all ticked when it opens, each with what it
    compares in brackets in the weak colour: `Position (registered)`, the registered
    position; `Cards (skills, COM playing styles)`, both sets; `Stats (ability stats)`, every
    ability stat, the ones Set stats writes. An unticked box leaves its fields out of the
    match. Height, weight, the weak foot, form, injury resistance, the playable positions,
    the playing style and the stronger foot and hand are never compared: a tier's players
    share their abilities and cards while their heights and feet differ;
  - `Look in`, two radio buttons: the player's team, by its name (the default), and `Every
    team`, since a cup save holds about 4,600 players, most of them on other teams;
  - `Select N players`, N counting him, and Cancel. When he alone matches, the button is
    disabled and reads `No other player matches`; with no box ticked, every player in the
    chosen teams matches.

  The window remembers nothing: each opening starts with the three boxes ticked and his
  team.
- **Several players selected.** Each selected row is filled as the selected row is. After
  `Every team`, the team selector moves to `All teams` and the filter is cleared, so every
  selected row is in the list; a category that leaves one of their teams out widens to
  `All`, as for a selection made elsewhere (`Every team` is every cup team, whatever the
  category). After Select the list scrolls to the player the window was opened on, as it does
  when the arrow keys move the selection, since among thousands of rows he can be far off
  screen; when he is in view already, nothing moves. Ctrl+click on a player row adds it to the selection or takes
  it out, a lone selected player included, so a selection can also be built without the
  window. Taking out all but one leaves that one selected as usual, and Ctrl+click on the
  last one does nothing. Any other way of selecting (a plain click on any row, Up or Down,
  a pick of another team in the team selector, the toggle's Gameplan, a jump from a list or
  a panel) ends the selection; picking All teams or their first player's own team keeps
  it, as it keeps a lone selected player.

  The view shows the selected players as one, titled `N players` (no id, no name), with the
  toggle's Appearance disabled, its tooltip "Appearance is one player's: select one row". It
  edits the Copy stats field set ("Feature inventory", Player operations) and the nation,
  which a manager may set for a whole roster at once:
  - a field every selected player shares shows its value, and an edit writes it to all of
    them as one undo step;
  - a number box they do not share is empty and locked, since it has no value to offer;
  - a combo, a toggle or a position's C B A they do not share shows no choice and stays
    live: a pick writes it to every selected player as one undo step. The wheel over such
    a combo does nothing, as it holds no choice to step from. A blank Nation's list opens
    on no row, and its typed keys and picks work as for one player, each opening of the
    list one undo step; Escape keeps the last pick, since no nation was held to put back.
    When their
    registered positions differ, no position is marked registered, and a click on a
    position's label still registers it for all of them;
  - a skill or COM style only some of them hold shows its checkbox's mixed mark, a bar in
    a box of the theme's warning colour, so it stands apart from a card they all hold, and
    stays live: a click takes the card from every selected player, the next click gives it to
    every one, each one undo step;
  - the fields outside the set (the name, the shirt name, the shirt number, the age, the
    captain) are empty and locked.

  Live AATF's marks and the Cards used badge are left out of the view, since each player's
  own count may differ; the list's rows keep their marks. The quick actions, Set all stats,
  Bump all stats and Ctrl+V act on every selected player, one undo step each, and Ctrl+C
  copies nothing. A Make the rules refuse for any one of them changes nobody, and its
  dialog's message starts with that player's name and team, since a selection made under
  `Every team` can hold dozens of players; with one player selected the message stays as
  it is. The Player menu's FPC entry and its two Generate items are disabled, their
  tooltip "Acts on one player: select one row", and Copy/swap stats opens on the first
  selected player. The unsaved changes list shows an edit to several players as one row per
  player, as it lists every edit.
- **The event logo.** While a save is open and the active ruleset carries a logo
  (`plans/aatf_rules.md` "The ruleset schema", the event's logo and page), the view draws it
  at its top right. With no save open it is not drawn, because it heads an open save's view
  and there is no view to head.

  It mirrors the sidebar's clover: its box is 28 points high as the clover is, its right edge
  14 points from the window's and its top 8 from the view's, as the clover's ink is from the
  left and top. The box is as wide as the picture's shape asks, up to 84 points (3:1, so a
  wide logo still reads); a picture wider than 3:1 is scaled to the 84 points and centred in
  the box's height (a 4:1 one is 84 × 21, 3.5 below the box's top).

  The picture is resampled once with Lanczos3 to the pixels its box takes at the window's
  scale, and again when the scale changes (the window moved to a screen of another scaling),
  not shrunk by the GPU as it is drawn: egui's linear sampling, with no mipmaps, skips source
  pixels past a halving, and DBC7's 78 × 84 logo drawn 28 high read pixelated at 100% scaling.
  It is resampled with its alpha premultiplied, not straight: a transparent pixel's color is
  whatever the file stored (black in nearly all of DBC7's 1,294), and a straight resample
  blends it into the edge as a dark fringe. The Ruleset editor's logo field draws it the same
  way.

  It is drawn over the toolbar band's end and moves nothing: no row is pushed down, no
  column narrowed. Where a logo is drawn the band ends as far left of it as the logo stands
  from the window's edge ("The toolbar"), so the bar never covers it; without one the band
  runs to the edge.

  With a page it is a link: the pointing-hand cursor, a click opening the page in the browser,
  and its tooltip the event (the ruleset's name), then a blank line, then "Click to open
  the event's page:" and the address on the next line. Without one its tooltip names the event
  alone. One look on both themes: an event's logo is made for any background. The picture is
  decoded once per ruleset, not per frame; one that fails to decode is not drawn (its bytes
  passed the load check, its pixels did not).
- **The toolbar**, a top panel holding egui's `MenuBar` (0.37) with the menu bar's own
  style, its buttons unframed, the band edge to edge over the view's margin. With an event
  logo drawn at the view's right, the band ends as far left of it as the logo stands from
  the window's edge, the two margins the same; the logo is then always drawn, because the
  band cannot reach it. The bar is one row and does not wrap: its contents fit in the band
  at the design width, with Live AATF on, `Show suggestions` shown and unsaved changes,
  and under that width the shell scales the whole UI down rather than lay a view out
  narrower (`spec/core/gui.md` "Shell layout"). The bar's pieces (the bar,
  its separator, a menu's button) are
  `studio_core`'s widgets rather than this tool's, so every tool's toolbar takes them when it
  is built (this is the first tool with a finished UI). A menu item with its shortcut is
  egui's own `Button::shortcut_text`, which every tool already shares through egui, not a
  `studio_core` wrapper that would only forward to it.

  Its contents, in order:
  - the `File`, `Edit`, `Player`, `Team` and `Savefile` menus, the last three greyed and
    never opening with no save open, since nothing in them acts without one; a separator;
  - the ruleset dropdown and Live AATF (with `Show suggestions` while it is on);
  - then `• unsaved changes`, in the link blue (`Visuals::hyperlink_color`, the blue of Live
    AATF's suggestion marks), not the weak grey, which hid the one piece saying the save
    differs from its file among the toolbar's quieter text; the blue also tells it is
    clickable (the changes list).

  `File` holds, from the top:
  - `Open…` (`Ctrl+O`, the picker), `Save` (`Ctrl+S`) and `Save as…` (`Ctrl+Shift+S`), the
    two writes dead with no save open;
  - under a separator, the heading *Open from Documents* over the discovered saves by
    version (with none found, the line "No PES saves were found in Documents.");
  - when there are any, under a separator, the heading *Recent files* over the recent saves;
  - under a separator, `Close save` (`Ctrl+W`), dead with no save open, and `Exit`
    (`Ctrl+Q`).

  When the menu would run past the window's bottom (many saves found and ten recent ones,
  in a window under about 700 points high, such as the 1280 × 691 a 1366 × 768 laptop opens
  at, or one resized down to 600), the
  part from *Open from Documents* down to the last recent save scrolls, so `Open…`, the
  writes, `Close save` and `Exit` stay on screen.

  The commands used on every save stand first, and the two headings say where each save
  comes from, so a discovered save's label is its version alone. They are labels, not
  buttons, in the weak colour, their text where the entries' text starts. Ctrl+Shift+S
  works while a text field holds the keyboard, as Ctrl+S does; Ctrl+W, like the other
  shortcuts, does not. `Close save` asks first when the save has unsaved changes, as an
  open does (the unsaved changes prompt), then shows the welcome panel, as at a start.
  `Exit` closes the window as its close button does, every tool asked first (`core/gui.md`
  "Closing the window"); it is there mostly so that Ctrl+Q, which closes the window from any
  tool, has a place in a menu.

  `Edit` is `Undo` (`Ctrl+Z`) and `Redo` (`Ctrl+Y`), each dead with nothing to
  undo or redo, then under a separator `Copy` (`Ctrl+C`) and `Paste` (`Ctrl+V`), which do
  what the two keys do, on the same target ("Ctrl+C and Ctrl+V" below). `Copy` is dead when
  Ctrl+C would copy nothing. `Paste` is dead only with no target: the window cannot read the
  clipboard before it asks for it, so `Paste` asks egui (`ViewportCommand::RequestPaste`),
  which hands the clipboard's text over as Ctrl+V does, and a copy of another kind changes
  nothing, as with Ctrl+V. A member who does not know the keys finds both in the menu.
  Each one's tooltip says what it will do, in the notices' words: Copy names its copy
  (`Copies /f/'s preset 1`), and Paste the copy's kind and the target (`Pastes the copied
  stats onto Y`, `Pastes the copied preset onto /f/'s preset 1`). Paste names the one kind
  the target takes (stats, Gameplan, preset, formation), not the copy itself, since the
  window cannot read the clipboard before the paste. With several players selected, Copy's
  tooltip says why it is dead, in the Player menu's words: "Acts on one player: select one row".
  On the Squad screen the two act on cells: Copy reads `Copies X's Speed`, and Paste `Pastes into
  the selected cells` (`cell` with one). While no cell is selected both are dead (`No cell is
  selected`), and Copy is dead on an empty cell of Cards held (`The active cell is empty`).

  The picker starts in the folder the last save was opened from, by whichever of the opens,
  remembered in the tool's settings (`last_folder`) across starts: a member who keeps his
  saves in a backup folder of his own is taken back there, where a start in the game's
  Documents folder for the sidebar's version sent him away from it each time. With none
  remembered, or the folder gone, it starts in the newest discovered save's folder, of
  whatever version.

  With no save open, the view under the toolbar is a welcome panel: the File menu's opens in
  the middle of the view, in a titled frame that looks like a dialog but has no backdrop, so
  the sidebar still switches tools (the Ruleset editor's start page is drawn the same way,
  `ruleset_editor.md` "Start page"). The panel draws its entries from the same lists as the
  menu, in the menu's order, so the two never disagree:
  - *Open…*, with `Ctrl+O`: the picker, as wide as the entries under it;
  - *Open from Documents*: each discovered save, labelled by its version, the newest of each
    version with its shortcut, its path in the tooltip; with none found, the line "No PES
    saves were found in Documents.";
  - *Recent files*: the recent saves, when there are any.

  When the Compiler handed over a patch for which no save is open (`plans/team_compiler/gui.md`
  "Row actions"), a line over them all asks for it: `Open the save to apply
  aesthetics_patch.toml to`. The next save opened, whichever it is, opens with the patch panel.

  Its headings are in the strong colour, not the menu's weak one, since the panel has no
  commands above them to stand back from; their text starts where the entries' text does.

  The **recent saves** are the last 10 saves opened or saved, newest first, kept in the
  tool's settings (`recent_files`) so that a start lists the saves of earlier runs, as the
  Ruleset editor's start page does. Each entry reads its version in brackets, then its folder
  and its file name (`[PES 2021] backups\EDIT00000000 - VGL26`), its full path in the
  tooltip: a save's name alone repeats across versions and backups, and its whole path does
  not fit. The version is stored with the path when the save is opened or saved, so a start
  reads no save to label it. A save opened or saved again moves to the front, and one that
  no longer exists is left out when the menu opens or the panel appears, but kept in the
  setting. Whether each exists is asked then, with the Documents search, not on every frame:
  a frame is drawn for every mouse move, and a path on a network share that has gone can take
  seconds to answer.

  With one menu open, the pointer entering another menu's button opens that one instead, as a
  menu bar does (`MenuBar` switches on hover).

  The dropdown and the Live AATF toggle keep their frames beside the unframed menus: a flat
  combo reads as a menu named for a ruleset, and an unframed toggle off reads as a label,
  and the toggle is how a manager finds the check.

  Menus group by what an entry acts on, not by what it opens:
  - the `Savefile` menu holds the whole save's work: the Comparator and Apply aesthetics patch
    first (each reads another file against the save, a second save or the Compiler's
    patch), a separator, Output rosters to TSV, Save formation pictures for a range of teams
    and Multi-team AATF, a separator, Fix database;
  - the `Team` menu ends with the team's files, Import / export team file (the interchange
    panel) and Save a picture of the formations.

  There is no Panels menu: that the Comparator, the patch and the interchange open as floating
  panels says nothing a member looks for them by.

  A floating panel first opens where the drafts' `.panel` stands: 620 points wide (the
  Comparator 570, "Comparator"), its top 90 below the window's and its right edge 1 inside the window's. That puts it over the views'
  right columns rather than the player list a member picks from while it is open (egui's own
  first place put the Comparator at the bottom left, over the list). After that it opens where
  the member leaves it, while the program runs. One floating panel is open at a time, as in
  the drafts: opening one closes the other, which would otherwise open on top of it.

  A menu item's shortcut is drawn right of its label in the weak colour
  (`Button::shortcut_text`): Bump all stats `Ctrl+B`, the Player menu's FPC entry `Ctrl+I`,
  Clear visual flags `Ctrl+F`.

  Set all stats and Bump all stats ask for their number on the sentence's own row, the
  field at the dialog's right edge, in line with Cancel under it, at least 12 points from
  the sentence (the draft's `.num-row`): a number field alone on the row under a sentence
  read as a second step. Their buttons say what they do, Set and Add, then Cancel. The field is the drafts' 52-point number box, as wide as the
  quick actions' and the boots and gloves dialog's, not egui's 40-point least widget width.

  **Copy/swap stats** is one Player menu entry, `Copy/swap stats…`, which opens a window of
  that name and not a dialog: non-modal, the view under it usable, dragged by its title bar,
  whose ✕ closes it as its Close button does (`core/gui.md` "Windows"), opening low in the middle, clear of the player list and of the Ability stats column (the
  draft's `drawCopyStats`). A dialog closed after one copy and covered the list; copying one
  player's stats onto several, the usual job, was a reopening per player.

  - Two rows, Source and Destination, by two columns, Team and Player: four dropdowns. Both
    rows start on the selected player, or on the selected team's first player while a team's
    page shows. A team dropdown changed takes that team's first player. A player reads as
    he does in the player list: place, registered position and name (`01 GK REINFORCE EINS`). Each
    Player dropdown is as wide as the longest player of every cup team in the open save, so
    the window keeps one width whichever team is picked.
  - Buttons Copy, Swap and Close. Copy and Swap are disabled while both rows name one
    player, their hover saying so ("The source and the destination are the same player").
    Neither closes the window. Each is one undo step and writes a line in the window
    ("Copied X's stats to Y.", "Swapped the stats of X and Y."), so a window that stays open
    shows what it did. Until the first, the line says what they move, more than the ratings
    a member copies for: `Copies height, weight, stats, positions, playing style, stronger
    foot and hand, skills and COM styles.`, or `… stronger foot, skills and COM styles.` on the
    versions before PES 2020, whose player records have no stronger hand. The line wraps under the grid rather than
    widening the window ("Window widths", `core/gui.md` "Other UI components"), and keeps
    the tallest height it has taken since the window opened, so a shorter result after the
    wrapped sentence does not move Copy and Swap from under the pointer.
  - While the window is open, the list's selection moving (a click, Up or Down, a team row
    giving its first player) sets the destination: the source is chosen once, the
    destination per copy. Ctrl+C and Ctrl+V work under it as they do without it.
  - The field set is the parity table's Copy player stats row, for Copy and for Swap.
- **Every action that writes a file or the clipboard publishes a notice**, in the form
  `core/gui.md` "Status bar" gives (the thing first, then what was done to it): Save and
  Save as (`<file> saved (the replaced file is kept once as <file>.bak)`, the brackets only
  when the write replaced a file: a Save as onto a new name reads `<file> saved`; Reload and
  Save's own notice is under "Writing a save while its game runs"), Output
  rosters to TSV, the two Generate actions and each team file export (`<file> written`, with
  its detail after: `(team 701 as a PES 2021 Texport)`), the Comparator's Export (`<file>
  written`, SE-GUI-13), an imported ruleset (`<label> imported.`; when it replaced earlier imports,
  `<label> imported, replacing <label> (<file>).`, several joined by ` and `, or `<label> imported,
  replacing the earlier import.` when the one it replaced had its own name and description), the
  Multi-team AATF and Live AATF copies, and Ctrl+C and Ctrl+V (below). The draft's
  `publishNotice` calls are the list; an action added later gets its notice with it.
- **No view draws the tool's name** (`core/gui.md` "Window title": the title bar carries it),
  **nor the open save's path**: the tool's `title_detail` gives it to the idle window title,
  in square brackets, and the toolbar keeps `• unsaved changes` alone, which never takes a
  second row.

  Each view's first line titles what it shows, `<id> <name>`: the player view's `70101 QUADS
  ONLY`, the team view's `701 /3/`, the id in the weak colour, as the list draws ids, and the
  name with its colours.

  The title's ink stands as far below the toolbar's band as the view's first row's ink is
  below its own (about 11 points each on the maintainer's screen), not close under the
  band. The upper gap is measured from the band's line, the bar's lower edge as the eye
  sees it, not from its buttons, which stand 4 points higher inside the band. The gaps are
  even in what the eye sees, not in boxes. A line box holds more room
  under the baseline than over the capitals, so equal box gaps of 7 read as 9 above and 11
  below. The gaps are evened in ink instead: the drafts set the title 2 lower, and the app,
  whose title sat low instead, takes a 6-point margin over it and room under it (11 and 11
  measured).
- **The player view** (the Stats screen): three columns side by side, every panel in them
  framed as the Appearance screen's groups are: a 1-point stroke in the frames' colour, the
  corners rounded as the widgets' are, the content 6 points inside. The frames span the pane,
  from 14 points after the player list's frame to 16 points before the window's right edge,
  so their outer edges line up with the Appearance and Gameplan screens' frames. The 14 are
  the list's 10-point bar strip and 4 more, so the list's 6-point scroll bar has 4 points on
  each side; the pane's own scroll bar stands in its right margin, 4 after the frames. With
  12 between the list's bar and the frames and 8 at the right, the left read as the much
  wider margin, and wider still (22) when the list was short enough to hide its bar. The
  columns stand 8 points apart, and the panels of one column 8 apart too. Skills and Ability
  stats take the width their content needs; General info takes the rest. The frames' top
  edges stand level with the player list's frame, as the Appearance screen's first groups'
  do, so a switch between the two screens moves no frame line. The three columns end on one
  line: each column's last frame runs down to the tallest column's bottom.

  The view's title line starts at the frames' left edge, where the Appearance screen's groups
  start. With the frame's stroke and margin and General info's 6-point inset, its labels stand
  35 points from the list's frame, room for Live AATF's marks left of them (at 36-point gaps
  centred in the pane they were clipped at its edge).

  At the 1280 × 780 window it fits the pane with no scrolling (the draft's check), and the pane
  is never narrower: a narrower window scales the whole UI down (`spec/core/gui.md` "Scaling
  with the width") and the player list keeps its 255 points, so the columns sit side by side
  at every size, each panel in its design's columns, with no wrap to keep.

  Column by column, each panel's title over its content:
  1. **General info**, its column taking the width Skills and Ability stats leave: the
     fields and their labels 6 in from the title, as the ability stats stand in from theirs
     (their cells' padding), so a panel's title heads its body, and the fields ending 12
     from the frame on the right, as the ability stats' boxes do. Main stats under it stands
     the same way.

     At the 1280 × 780 window that width is room for the longest pair label, "Injury
     resistance", 20 points from its box on each half, with the three columns on one row
     beside the 255-point list.

     The two panels split 4ccEditor's General Info by what a member looks for: General info
     says who the player is, Main stats what he plays with.

     General info:
     - Name, then Shirt name, each a row with its label on the left and its field on the right.
     - Then Shirt number and Age, a label-left pair on each of two halves at least 18 points
       apart (the first as wide as the label-left rows' label column, their 20-point gap and a
       box, so its box starts at the x those rows' fields start at; the second ending at the
       panel's right margin, the halves taking the room between). Each box is 54 points wide:
       on the first half at the half's right edge, on the second just after a label column as
       wide as the longest label any version gives the second halves of either panel (PES
       2021's "Conditioning" for Form, below), so the column keeps one width on every
       version, as the Ability stats' does; the two at the half's right edge. The labels start
       where the open save's own longest second-half label needs them (Conditioning on PES
       2021, Accuracy on every other version, 20 points further right), so they stand as near
       their boxes on every version, the room left of them empty, and every second-half label
       of both panels, Captain's included, starts at one x.
     - Then Nation, a combo of the open save's version's nations, each entry `ID - NAME`
       (`231 - SAN MARINO`, the game's own spelling, in its capitals), ordered by ID, so
       typing an ID's digits in it finds that nation, where the number box it replaces
       needed the ID looked up elsewhere. The list opens on the held nation, already in
       view rather than scrolled to from the top: there are over 200. While it is open, typed
       keys pick a nation and scroll to it, as in a browser's dropdown:
       - digits pick the first nation whose ID starts with them, so 2, 3 and 1 land on
         `231 - SAN MARINO`;
       - letters pick the first nation, by ID, whose name starts with them in any letter
         case, so S, A and N land there too (members rarely know the IDs); a space continues
         a name already begun, so `SOUTH S` passes `87 - SOUTH AFRICA` for `312 - SOUTH SUDAN`;
       - a second's pause, or a key of the other kind, starts a new run, and any other key
         does nothing;
       - one undo takes back every pick made while the list was open, however long the
         pauses between them;
       - Escape puts back the nation held when the list opened and closes it, leaving
         nothing new to undo, however long after the last pick it is pressed.

       Picking at once, not highlighting for Enter to confirm, keeps it one gesture: one
       opening of the list is one change, as in a browser's dropdown, so neither an undo nor
       Escape stops at a pick made along the way. An ID
       the version lacks shows as `ID - ?` and stays until another is picked.

       The nations are the game's, from each version's `common/etc/pesdb/Country.bin` (in
       `dt10`): a WESYS-wrapped zlib stream of records of 1,348 bytes up to PES 2018 and
       1,420 from PES 2019, each record's ID in bits 10 to 18 of its first four bytes (a
       9-bit ID, which the save holds in a 16-bit field) and its English name in its fourth
       70-byte language slot,
       from offset 288. The IDs never change between versions; the lists do (189 nations in
       PES 2015, 191 in 2016, 220 in 2017, 214 from 2018, when six were dropped), and so do
       a few names (`UNITED STATES` until PES 2017, `USA` after). The editor carries the
       seven lists, written by a script that reads the games' files once; it does not read
       them itself, so a save is edited the same without the game installed. They are the
       base game's lists, not the 4cc patch's own table, which renames or adds a few nations
       on PES 2015 to 2017 (EQUESTRIA, OFFSIDE): the cup no longer edits nations. A test
       holds the fixture saves' nation IDs to their version's list; the one they carry that
       their version lacks (23 on PES 2015 and 2016) is the case `ID - ?` exists for.

     **Main stats**, Captain in its title's row, then:
     - Captain stands in the title's row over the second half, its label where Weight's stands
       and its radio centred over Weight's box; its 18-point box overhangs the row by 1.5
       points above and below, so the title stands where a bare title does.
     - Height and Weight, Injury resistance and Form, then "Weak Foot: Usage" and "Accuracy"
       (the two sharing one label), pairs on General info's halves so every box of both panels
       lines up; the four small stats drawn at the game's numbers.
     - Then Stronger foot and Stronger hand (20+), each a two-choice toggle, Left | Right, its
       chosen side filled in the quiet grey of the positions' C (`#5a5a5a`), not the
       selection's blue: a foot or a hand is rarely what a member looks for, and the accent
       would pull the eye to it. The chosen side's word is in the strong text colour and the
       other side's in the normal text grey, so the chosen side reads white (the maintainer,
       2026-11-03).
     - Then Registered position, a combo whose entries name each position in full after its
       abbreviation (`AMF - Attacking Midfielder`, British spelling: Centre Back; the TSV
       output and Set player names to positions keep 4ccEditor's names, Center Back, as their
       parity requires), and Playing style.

     Name, Shirt name, Nation and these four rows share one label column, as wide as their
     longest label ("Registered position"), so every one of those fields starts at one x, and
     each ends flush with the second half's boxes, at the panel's right margin. Every row stands
     6 under the one above, within a block (Name and Shirt name; the pairs; Stronger foot to
     Playing style) and between blocks alike, so with every control 18 tall (the toggles too)
     the rows stand 24 apart, as the draft's `.gen` and `.pairs` gap them.

     Under that **Playable positions**: the 13 positions with C/B/A ratings in five rows by
     line of the pitch, each left wing to right wing (LWF CF SS RWF / LMF AMF RMF / CMF DMF /
     LB CB RB / GK, the midfield in two, GK alone below the others). Each row is centred in
     the panel, and each position's label centred over its ratings (over the B).

     Some members read the grid more easily another way, so a toggle under the title, as far
     below it as the other panels' first rows stand below theirs, picks one of three layouts:
     - **Pitch**, the rows above;
     - **Left**, the same rows starting at one left edge, the block they make still centred
       in the panel;
     - **List**, one position a row, front to back (CF SS LWF RWF AMF LMF RMF CMF DMF LB RB
       CB GK), its label at the left of a fixed-width cell and its ratings at the right, the
       column centred in the panel.

     The choice is a view setting (`positions_layout`, as `scroll_names` is), Pitch by
     default. It is set once and forgotten, so the held choice is filled in the quiet grey
     of the Stronger foot toggle's, not the selection's blue. Every layout shows whole at the
     default window. The grid takes its own layout's height, List's thirteen rows being the
     tallest, so Pitch and Left leave the panel shorter. Where another column is taller, the
     panel still runs down to the columns' common bottom, and the rows stand centred in the
     room under the toggle. A grid held at List's height in every layout kept the switch
     from moving anything, but where the panel's column is the tallest (a ruleset with
     fewer cards, such as DBC7, shortens Skills) it set the whole screen's height and left
     Pitch, the default most members keep, floating in empty room under every panel: a
     bottom that moves on the rare switch costs less.

     The registered position is outlined, its corners rounded as the widgets' are (every
     frame and field in the view is rounded; the theme's own radius, not a second one). The
     chosen rating is filled, so the three tell apart at a glance and an unrated position
     still shows its C:
     - A a deep green (`#129648`) under a white letter,
     - B the selection's blue,
     - C a grey square.

     The letters not chosen are drawn in the normal text colour, darker than a button's, so
     the chosen one stands out; lighter than a disabled letter's, so they do not read as off.
     That is the dark preset's contrast: in the light one the normal text is lighter than a
     button's, as with the unheld segments of the foot and hand toggles.

     A click on a position's label makes it the registered position, the same undoable edit
     as General info's combo, where the eye already is when choosing among the ratings.

     A field's label in these panels and in Ability stats is drawn in the normal text colour,
     as the checkboxes' labels are, not the weak one: the weak grey read too dark beside them.
     The label of a field the save's version does not store is the exception, here and on
     every screen of the editor: an ability stat (Tight Possession and Aggression before PES
     2020, among others), Stronger hand before PES 2020, the star before PES 2019, playing
     attitude before PES 2020, Dribbling motion where the version lacks it, a PES 2015 or 2016
     team's colours and Manager ID, and every other control drawn disabled with a `PES NN+`
     tooltip (the `Kit slots…` button is not one: it opens on every version, and outside PES
     2017 its window says the version stores no kit slots). Its label is dimmed with its
     disabled control, as a version-gated card's is, and carries the same tooltip, so the row
     reads as a field this game does not have rather than as one left to fill.
     A label and its field are never closer than 20 points, on the pairs, in the label-left
     rows and in Ability stats.
  2. **Skills**, the Cards used badge in its header, the version's skills (up to 41,
     version-gated) but the active ruleset's tricks or free cards, as checkboxes in two columns
     filled column by column. The columns stand 10 points apart, in every panel of cards: at 14
     the Skills column left General info too little room for Conditioning's label column, and
     the screen ran past the view's right edge.

     Under it **Tricks**, the skills the ruleset's `tricks` card group names, in the game's
     order, two columns filled the same way: a member weighs a skill against the card limit,
     while the ruleset's free trick allowance usually covers a trick, so the two read apart. A
     ruleset with no `tricks` group (VTL's) shows **Free cards** there instead: every skill one
     of its `free_cards` effects names, those free only for a tier, a position or the captain
     included, so a card does not move between panels when a player's tier changes. Neither
     panel shows when the ruleset names no such card: every skill then stays under Skills.

     Under them **COM playing styles**, the 7 in two columns whose second starts at the
     skills' second's x. Every cell is one line of one height, a version-gated card's disabled
     one as tall as an enabled one, so each row of the two columns shares one y (the draft's
     disabled cells were 2 points taller, and its second column ended 24 points lower).

     A skill's, COM style's or playing style's name, here and wherever one is named (the
     playing-style combo, the AATF rows, the Comparator, the changes lists, the team file
     dialog's notes and the Ruleset editor's summary), is its id's title case read as an
     English title, from one function in `pes_savefile`:
     - GK in capitals;
     - `&` for and;
     - in, on, the and to in lower case after the first word;
     - and `No. 10`.

     So the names read `GK Long Throw`, `Cut Behind & Turn`, `Fox in the Box` and
     `Classic No. 10` (the drafts' `cardName`), where the bare title case drew
     `Gk Long Throw` and `Classic No 10`.
  3. **Ability stats**, ~25 in one column in PES 2017's Edit screen's order on every version
     (PES 2020's Tight Possession and Aggression last), each label beside its number.
     Each stat is named as the save's PES version names it, from one per-version table in
     `pes_savefile` that every surface naming a stat reads (this view, the Squad screen, the AATF
     rows, the changes lists of the Comparator, the patch preview and the `diff` command, and a team
     import's notes), so a member reads the names his game
     shows. Every version's is read off its Edit screen (the drafts' `statLabel`): the ids'
     title case, but
     - PES 2015 to 2019: Header for `heading`;
     - PES 2015: Body Balance for `body_control` and Saving for `catching`;
     - PES 2016: Body Balance for `body_control`;
     - PES 2018: Strength On the Ball for `body_control`;
     - PES 2019: Unwavering Balance for `body_control` and GK Catch for `catching`;
     - PES 2020 and 2021: Offensive Awareness, Curl, Acceleration, Balance and Defensive
       Awareness for `attacking_prowess`, `swerve`, `explosive_power`, `body_control` and
       `defensive_prowess`, and GK Awareness, GK Catching, GK Clearing, GK Reflexes and GK
       Reach for `goalkeeping`, `catching`, `clearing`, `reflexes` and `coverage`.
     PES 2021's screen also calls Form Conditioning, and so does the Save editor on a PES 2021
     save, wherever it names Form: the Main stats panel, the Squad screen's column, the AATF
     rows' rule column and sentences, and the changes lists, `stat_name` giving the name. The
     second halves' label column of General info and Main stats is as wide as Conditioning on
     every version, so the panels do not change their layout from one save to another.

     The labels are left-aligned in one column starting at one x and the numbers in another,
     as General info's are. A short label such as Jump then stands far from its number, which
     the maintainer prefers to the ragged left edge right-aligned labels make. The labels'
     column is as wide as the widest name any version gives a stat, measured once in the
     body font over `stat_name`'s names for every version, so the column, and General info
     beside it, keep one width whichever save is open ("Window widths", `core/gui.md` "Other UI
     components"): sized by the open version's names, PES 2019's Unwavering Balance made it
     wider than on other versions.

  The three columns' titles share one line: Skills' row is as tall as its Cards used badge, so
  it starts 3 points above the columns' top, and the columns start 3 points lower than a bare
  title would. Every panel title of the view stands 6 points above the first thing drawn under
  it (a field's frame, a checkbox), the badge's lower half overlapping that gap: the spacing of
  the team view's titles, so the two views read alike.

  **Appearance** is a screen of its own (its contents below), laid out to show whole in the
  default window, where the collapsing section it was, under the columns, always scrolled.
  When a screen is taller than the pane, the pane's scroll bar floats over the view's right
  margin (egui 0.37's default `ScrollStyle::floating`, which takes no room), so nothing
  shifts when it appears and the view reserves no strip for it. A scenario or a text that
  says "the Appearance section, open" means the Appearance screen shown.

  The pane is one scroll area whatever row is picked, so its offset outlives a pick: choosing
  another player leaves the view where it was (clamped where the new view is shorter), and a
  member editing one part of Appearance player after player never scrolls back to it. A scroll
  area keyed by the player would reset it on every pick.
- **The view fills its pane**: the list and the quick actions under it take the pane's whole
  height, and the detail ends at the pane's bottom, with no margin below that would give the
  pane a scroll bar of its own.
- **Name and Shirt name.** Each label carries a count in brackets, `Name (28/46)`, that follows the
  field as typed: the name's bytes against the open save's field, the shirt name's letters
  against the 18 every version shows (PES 16's 16), so a longer name a PES 20/21 save holds
  reads `(20/18)`.

  The count says how near its limit the field is, the limit being the smaller of the shown
  maximum and the portable one below:
  - in the grey of a disabled card's label (`#5a5a5a`) under it,
  - in the warning amber on it,
  - in the error red past it.

  The field and its count carry one hover: past the portable limit below, its warning; else
  what counts (on PES 21 "Up to 61 bytes: one for a plain letter, two or more for an accented
  letter, and ten for a color code (typed as \x11c and eight hex digits).", "Up to 18 letters. Western European accents (é, ü, ñ) are fine, but other letters
  and symbols are not.").

  The save is where a member writes the names a tactical export carries to a cup of any
  version, so its Name and Shirt name fields follow `pes_savefile`'s portable limits
  (`spec/pes_savefile/operations.md` "Team TOML"):
  - **Name**: the open save's own field (61 bytes on PES 20/21, 46 before), so `(10/61)` on a PES
    21 save (a colour code counts ten, an accented letter two or more). A name past 46
    bytes, which only a PES 20/21 save holds, draws its field with an amber tint, its count red,
    and the hover "In PES 2019 and older the game cuts this name to «…»", the name as
    `crop_player_text` would cut it. A tint of the theme's warning colour, not a pale yellow
    fill: the theme is dark and its text light, which a pale fill would wash out.
  - **Shirt name**: 18 letters on every version but PES 16 (its field holds 16), so `(11/18)`. A
    shirt name the save already holds past 18 (PES 20/21 allow more) is kept, drawn with the
    same tint and the hover "PES 2019 and older show 18 letters of a shirt name (PES 2016 shows
    16)"; an edit may shorten it but not lengthen it, so it can be fixed a keystroke at a time.
  - Nothing more: a warning, never a block on Save, so editing a save stays frictionless.
  - What 4ccEditor's fields do besides storing, kept:
    - a name or shirt name edit sets the player's edited-player flag;
    - a shirt name, and the team's short name, are upper-cased as typed or pasted, whatever
      Shift and Caps Lock say (the game shows both in capitals);
    - Captain is a radio that makes this player's slot the team's captain and is not unticked
      by a second click (the captain belongs to the slot).

    4ccEditor's "Edited/created player" checkbox is not kept: the name and shirt name edits set
    the flag, and the Team menu's Set edited flag covers a team, which is what a member sets it
    for.
- **Contents 1:1 with 4ccEditor's tabs**, which are the parity contract, but for stronger
  hand. 4ccEditor draws it on its Appearance tab; the player view draws it in General info,
  beside the gameplay values it is one of. Star rating and playing attitude, which affect no play,
  stand on the Appearance screen, in its Presentation group.
  - **The numbers** are the game's, in 4ccEditor's ranges: abilities 40 to 99, form 1 to 8,
    injury resistance 1 to 3, weak foot usage and accuracy 1 to 4 (these four stored one
    lower), and the Presentation group's star 0 to 7 and playing attitude 0 to 3, each inside the
    field's bit width on every version. A value the save holds outside its range shows as
    stored and changes only when the member edits it: drawing a player never edits him (an egui
    number control clamps the value it draws unless told not to, which would mark him unsaved on
    sight).
  - **The cards' labels** (the skills', the Tricks or Free cards', the COM styles') and the
    Cards used badge's words are in the normal text colour, as the field labels (`Stronger
    foot`, the stats' `Ball Winning`), not the checkboxes' light grey: a card reads as a
    player's field, not a setting. A hovered card's label still brightens.
  - **The skills' Cards used badge** is the active ruleset's, the toolbar's ruleset dropdown's
    ("Configurable AATF rules"). It reads the player's own tier alone: the tier his stats,
    registered position and height match under that ruleset, as `check-aatf` recognizes it.
    It is not one badge per tier, which a member had to match to the player by eye. It reads
    `Cards used for Gold: 2 of 8`, the tier, the non-free cards and the limit in a chip (the
    draft's `.badge`: the widget fill, corners rounded 2, 4 points of margin across and none
    down), with no `cards` after the count, which the label before it already says. When no
    tier matches it reads `Cards used: No tier matches`, the reason after the colon.

    A special's choice that offers cards (VGL 27's captain: one card, or a COM style, or an A
    position) counts its cards in the limit while it is untaken or taken by a card, so a
    captain at 4 reads `of 5` before he uses it; once a COM style or an A position takes the
    choice, the limit is 4 again. The check resolves a choice only when an option is needed,
    so a limit without it showed the bonus only past the limit (a VGL 27 tester's report,
    2026-11-02).

    A tier check that fails on the player shows `Tier check failed: click to see
    why.` in the error colour in the badge's place, its click opening a dialog titled
    `The tier check failed` with the error. The AATF check never runs the two functions the
    badge asks (`player_tier`, then `card_limits`), so a member's edit that breaks only them
    would otherwise show nowhere.

    That error names a roster slot as the player list numbers it (`slot 04`). The quick
    actions' refusal `Cannot apply the tier` names a tier by its label (`Gold`), not by the
    ruleset's id. An id no tier of the ruleset carries is quoted as the id, the only name it
    has.

    The badge is computed on a worker thread, as the pitch's medal letters are, once per edit,
    player or ruleset, a new run starting only when none is in flight. Its two script calls
    each read the whole team under every candidate height system (a team no quota system
    takes runs every candidate's checks), and take 50 to 70 ms apiece on the maintainer's
    PES 2017 save in a release build. On the UI thread they made each wheel notch over a stat
    box cost over 100 ms, three times that under CPU load. Until the new badge lands the same
    player's kept one stays drawn, and another player's or ruleset's draws nothing.
  - **Appearance** (the draft's `appearanceTab`), top to bottom, each group framed and
    titled, 6 points under a title as on the Stats screen and 4 between groups. On both
    screens a group's content, its first column's labels and controls alike, stands 6 points
    in from the group's title, so the titles read as headings over it:
    - the ownership line, the "Edit aesthetics anyway" switch and its note, while the lock's
      setting is on: first, over everything they govern. While the lock holds, each group is
      dimmed whole: its frame, title and labels as well as its controls.
    - **Full Player Customization**, taking the row's room, with **Colors** (skin, iris, the
      two swatch rows' first squares in line, the squares 2 points apart) at its right.
    - **Strip style**: fifteen settings in three columns by five rows, every label one
      width and every field one width (the two ID boxes as wide as the dropdowns), thin
      lines in the frame's colour parting what belongs together:

      | | | |
      |---|---|---|
      | Boots ID | Sleeves | Inners |
      | Gloves ID (any player's, 0 = normal hands) | Socks | Undershorts |
      | Wrist taping | Wrist tape left | Wrist tape right |
      | Outfielder gloves | Gloves color | Ankle taping |
      | Spectacles | Spectacles color | Shirttail out |

      The lines: under the second row and under the third, across the three columns; under
      the fourth across the first two; between the columns on the first two rows; and at
      the third column's left on the last two. So the blocks are the IDs, sleeves and
      socks, inners and undershorts, the wrists' row, the gloves with their colour, the
      spectacles with theirs, and the two checkboxes.

      The four colours are dropdowns of the colours' names, not swatch rows: beside a
      dropdown a row of swatches read as one more choice of that dropdown. `Outfielder
      gloves` (4ccEditor's "Player gloves" checkbox) is a dropdown, `Off` or `Worn in
      winter`: a checkbox beside the colours read as one of them and did not say when the
      gloves show.
    - **Physique** at the left, its 14 sliders two a row, 82 points long (the suite's are
      110; at 110 Motion beside them wrapped two labels) on rows 34 points tall, which fill
      the group to the height of the two at its right. Its labels stand 6 points in from its
      title, as every group's content does, and the group is as wide as the draft draws it (a first
      build drew it 24 points narrower, Motion moving left with it); **Motion**
      at its right (hunching, arm movement, kick motions, gc1/gc2, two a row, Randomize
      under them; dribbling
      motion 20+), and **Edit flags** under Motion: the six flags in three columns (face,
      hair, physique over strip, motion, base copy), `Copy from ID` on a row under them.
    - **Presentation**, the pane's width, last: `Star rating` (19+, the name managers know it
      by) and `Playing attitude` (20+), one under the other, each with its note at its right:
      "How likely the player is to show up
      as the team's featured player in the pre-match screen." and "How temperamental the player is in cutscenes."
      A note beside its box needs no room of its own, which a note on the title's row took.
      Both are aesthetics, keys of the export (`plans/aesthetics_export/settings_toml.md`),
      so the group is under the lock.

    At the default window the screen shows whole, also with the lock's three lines drawn
    (38 points to spare then, measured on the draft). A second FPC finding, or a narrower
    window, scrolls it.

    Editable, as in 4ccEditor, unless the "Aesthetics from exports" setting is on; see
    "Read-only aesthetics" below.

    The motion fields' ranges are the version's measured ones (`pes_savefile`'s `motion_top`:
    a 1-based motion runs from 1 to its top plus one, a goal celebration from 0, OFF, to its
    top). **Randomize** sets every motion but the dribbling motion to a value drawn from 1 to
    its shown top, as one undoable edit. 4ccEditor's button (`main.cpp`, `IDB_MOTI_RAND`)
    also draws from 1 and leaves the dribbling motion alone, but caps by two fixed sets
    (PES 15 to 19: hunching 3, arm movement 8, corner kick 6, free kick 16, penalty 4,
    celebrations 122; PES 20+: 5, 10, 10, 20, 7, 162). These give a PES 15 player arm
    movements and celebrations that game does not have (its tops are 5 and 112) and never
    reach PES 18's and 19's last celebrations (127, 140); the measured tops do neither.
- **The team view**: `<id> <name>` as its title (above), in the body text's strong weight
  rather than a heading's size. Then one row holding:
  - the team's name (`Name`, a 140-point box: the title already says it is the team's),
  - short name (`Short name`), its box taking three characters (the game shows a three-letter abbreviation;
    every version stores it in 4 bytes, so a longer one typed would not reach the game as
    typed),
  - colours 1-2 (RGB, each colour's picker and its red, green and blue from 0 to 63 as the
    game's Create Colour editor shows them, `10 20 30`, each number padded to two places
    in the monospace face so the unit keeps one width while a colour is picked, with no R, G
    and B letters, which would make the row too wide for the Kit slots button at the default
    size; labelled `Color 1` and
    `Color 2`; `pes_savefile/operations.md` "Team TOML", the paragraph "Team colours stay
    three numbers"),
  - manager ID (17+) and stadium ID,
  - and a **Kit slots…** button opening the kit slot assignments in a dialog (rarely edited,
    so not a panel that pushes the tactics down; a version that stores none says so in it).
    Each slot's row holds its Number and its Bound team ID, the two words standing once as
    column heads over their boxes (in each row they repeated ten times). The bound id is the
    team's id, as Team ID and Manager ID show one, not the stored number (the id times 64),
    which no member reads anywhere else. Every box is one width, wide enough for six digits,
    so the rows line up and a box does not change width between a 3-digit and a 6-digit
    value. The grid spreads across the dialog's width, each value column centred under its
    head: packed to the left, it left most of the dialog empty on its right. The dialog's
    one button is Close, since a box changes the team as soon as a value is typed.

  The ids share the fields' row, not one of their own, because the Tactics editor below needs
  the height: with a heading-size title and the ids on a second row its last row ended about 5
  points past the 1280 x 800 window's pane.

  The row's units stand 8 points apart, egui's item spacing, as in every row of the drafts
  (the Name and Short name labels are units of their own, 8 from their boxes). A colour's label,
  picker and numbers (the numbers in the weak grey, the picker's swatch carrying the colour), or an
  id's label and its box, stand a space apart (3 points). The ids' grid cells are padded 4
  points on each side (so 12 before Manager ID, 8 between the ids), and each id's box is 46 wide
  (the draft's `.info-grid` number box; egui's is 40).

  A stroke line under the row sets the team's fields apart from the Tactics (the draft's
  `.sep`, 8 points from the boxes around it). It is drawn 11 points under the row's controls
  and 10.5 over the Tactics' first, since the draft's id cells pad their boxes and its Tactics
  bar is taller than its buttons.

  Then the Tactics editor (below), whose bench list shows the players only (12 for a 4cc
  team), not the 21 bench-order entries with 9 `(empty)`.
- Version-gated widgets render disabled with a tooltip ("PES 19+") rather than
  disappearing, so the UI stays spatially stable across versions.
- **Undo/redo** across all edits: the single biggest safety upgrade over
  4ccEditor. An undo entry holds the before and after of each model entry it changed (a
  `PlayerEntry`, a `TeamEntry`): the model is plain data, an entry is a few hundred bytes, and
  one mechanism serves every widget, since a widget edits a copy and reports only that it
  changed (`libs/team_widgets`' contract), not which field.

  One entry per gesture: changes from one widget merge into the open entry while a pointer
  button is held or a widget has keyboard focus, so a drag or a typed value is one undo step,
  not one per frame. A gesture ends when its widget loses the keyboard (a click on another
  control, a Tab), so a typed value and the click that follows are two steps even when one
  widget call reports both. Only a widget that takes typing (a text field, a number being
  typed) holds its gesture open while it keeps the keyboard. A button, checkbox, radio, rating
  cell or list row pressed with Space ends its gesture on that frame, so each press is its own
  step and Live AATF checks it without waiting for a Tab.

  A run of steps to one value (wheel notches, arrow presses, a stepper's clicks) merges into
  one entry: ten notches taking a stat from 60 to 70 undo in one press. The run ends:
  - at an edit of another value,
  - at Undo or Redo,
  - after a second with no step (a wheel spun in one go stays one entry; a value nudged again
    a while later is a new one),
  - and when the keyboard moves to another control, so a typed value and the click after it
    stay two entries.

  A run's value is what an entry's merge already keys on, the widget call that made the step,
  on one player or team. The Tactics tab's settings panel reports as one call, so a run there
  spans its sliders and toggles, which a member turning two of them within a second undoes
  together. Edits that are one step by themselves (Copy stats, an import, a dialog's Apply)
  never join a run.
- **Unsaved changes** are the difference from the file as opened or last saved, not the undo
  stack's length: undoing back to the saved state clears the dot. A player's dot covers his
  entry and his roster slot's shirt number.
- Keyboard shortcuts preserved where they earn their keep (Ctrl+S save, Ctrl+F
  clear visual flags, Ctrl+I FPC toggle). Ctrl+I acts on a player, so it does nothing on a
  team row, as the Player menu's entries are disabled there; Ctrl+F is a team operation and
  acts on the selected row's team.

  These, Ctrl+B, Undo and Redo (Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z) and Open's keys (Ctrl+O,
  Ctrl+5 to Ctrl+1) are held off only while a text field holds the keyboard (a number being
  typed is one: its own undo is the field's) or a dialog is open, as Ctrl+C and Ctrl+V are.
  Ctrl+S is held off by a dialog alone. A button, checkbox or rating cell reached with Tab
  keeps the keyboard after Space, and holding the shortcuts off there too left Undo dead until
  Escape, the Space's edit already settled.
- **Ctrl+C and Ctrl+V** copy and paste what was clicked last of three kinds, while no text
  field holds the keyboard (a text field keeps its own copy and paste) and, for Ctrl+C, no
  text drawn on screen is selected (the selection's copy is its text):
  - a player row copies his stats and pastes onto the selected player what Copy stats
    writes, with its rules;
  - a team row copies the team's Gameplan and pastes onto the selected team what a
    Gameplan-only import of the copied team's document writes, players by roster slot;
  - on the Tactics view, the preset selector copies the shown preset and the formation
    selector the shown formation, each pasting onto the one shown.

  On the Squad screen they copy and paste a cell's value instead ("The Squad screen", "Copy
  and paste").

  A list row means the selected row, which Up and Down move without a click, so Ctrl+V after
  Down pastes onto the next row, and so does a row reached with no click since the save
  opened. A preset or formation selector stays the target only while its team's row is
  selected: once the selection leaves that row, by a click or a key, for a player or another
  team, the selected row is the target again, and coming back to the team's row does not bring
  the selector back, so a paste never writes a tactics part that is not on screen. A paste of another
  kind does nothing; each paste is one undo step.

  A copy and a paste each publish a success notice naming what was copied or pasted, since a
  keyboard action that shows nothing leaves a member pressing it twice: `X's stats copied.`,
  `/x/'s Gameplan copied.`, `/x/'s preset 2 copied.`, `/x/'s preset 2 Kick-off formation
  copied.` (a formation's notice names its preset), and `<the same> pasted onto <the
  target>.`, a row's target by its name alone (`Y`, `/y/`) and a selector's in the copy's
  words (`/y/'s preset 3`). A paste that left out or capped something, as one from a save of
  another PES version can, says so in the same notice (`X's stats pasted onto Y; 3 values PES
  2017 does not store were left out.`): the import panel lists those before Apply, and a paste
  has no panel. The tail counts the import's notes: when every one is a key the target does
  not store it reads as above (`1 value PES 2017 does not store was left out.`), and with a
  capped, cropped or unencodable value among them `; 3 values were left out or changed to
  fit PES 2017.`, every notice ending with a full stop as the copy's does.

  The words that name a copy (`X's stats`, `/x/'s preset 2 Kick-off formation`) are also its
  clipboard text's first line, after `# Unlimited Tool Works: `, so a paste in another window
  names the copy from the text alone.

  The copy is text on the system clipboard, so it pastes into another window of the suite, or
  into the same window after another save was opened. The text is a Team TOML document
  holding only what was copied, under two comment lines: the first names it for a person
  ("# Unlimited Tool Works: SURNAME's stats"), the
  second its kind for the paste ("# copied: stats", "gameplan", "preset" or "formation"). A
  player's stats are his `[players.NN]` table's stats keys, a Gameplan the `[tactics]` table,
  a preset `[tactics.preset_1]` and a formation `[tactics.preset_1.formation_1]`, whichever
  preset or formation was shown: the copy keeps no place, and the paste goes onto the one
  shown. Ctrl+V reads the text the window is handed (it hears Ctrl+V only as a paste of the
  system clipboard's text), and writes that copy onto the target as one undo step; text that
  is not such a document, or is of another kind than the target, changes nothing.

  Team TOML, not the records' bytes, because two windows may hold saves of different PES
  versions: the document names its version and its import already converts the values, where
  a record's bytes fit one version alone. It is also the one text form the editor already
  reads and writes, so the copy needs no format of its own, and a member can paste it into a
  message or a file. A Gameplan, preset or formation copy is built from the team alone,
  without its players' tables, so a player whose record the document cannot hold (a stored
  playing style outside his version's list) does not stop his team's tactics from being
  copied; a stats copy needs the players and is not made then.
- In a number field being typed, **Up and Down** step the value by one, as a wheel notch
  does: the suite's rule for every whole-number box (`plans/core/gui.md` "The wheel over a
  value", the arrow keys' paragraph).
- Closing, or opening another save, with unsaved changes prompts: save, discard or cancel,
  over a table of what would be saved or lost, columns Item, Old value and New value. The
  table spans the prompt's width, the two value columns sharing its right part. The prompt is
  as wide as its widest row, up to nine tenths of the window, each row on one line, so a
  renamed player's long name reads in full without a sideways scroll; only a row wider than
  that scrolls. A thin line in the separators' stroke parts each row from the next, so a
  long row's values stay with its item. When the write behind Save is refused, the prompt
  stays up and the save unsaved, with the refusal's dialog over it, so the member can still
  cancel or discard.

  The table has one row per changed field against the file as opened or last saved (the dots'
  baseline, so an edit undone back is not listed), the players' rows first, then the teams'
  own fields. The players run in the All teams list's order, and an edited player on no cup
  team's roster, whom that list cannot place, comes after the rest, in ID order. A row is
  worded as the Comparator panel's are, in the views' terms: the item is the player's
  display name (or the team's name) and the field's label as the view draws it,
  the values as the view shows them. The table is computed when the prompt opens, not per
  frame; players through `pes_savefile`'s `compare_players`, teams through a team twin of it
  over the team, roster and tactics schemas.

  **A player moved in the list is one row** (0.0.2-undo; until it is built a move lists every
  field of every player it shifted). A move trades whole records between player ids, so
  compared id by id every field of each player differs, and the rows say nothing a member
  can read. The session therefore remembers, for each player id, whose record from the file
  it now holds, through every move, undo and redo, and forgets it when the save is written
  or another opened. The table then has one row for each group of players that traded slots
  among themselves: the item is the team's name, the label `Player order`, and the two values
  list the group's slots with the player on each, in the file and now, one slot per line
  (`04 SMITH` over `07 JONES`, beside `04 JONES` over `07 SMITH`), so the two read side by
  side and a long move makes the row taller, not wider. The players' own rows are compared against the record each one
  came from, so a moved player lists only what was edited on him, before or after the move.
  One row per group, not per player, because the players between the two ends of a drag only
  shifted by one slot, and a row each would bury the one move the member made. A group
  stands under the first team that rosters any of its players, which is its own team: the
  cup's teams share no player, and no other team is shown ("Only the cup's teams are
  shown" above).
- **An X on each row of the toolbar's list and of the close prompt's table** undoes that
  change alone (0.0.2-undo; the draft's `changesTable`). It ends the row, in the theme's error red, centred under the
  head `Undo`, which the header row adds after `New value`: the head tells it apart from an
  error mark. Its column stays at the list's right edge while a wide row scrolls sideways
  under it, so it never leaves the view: the X's and their head are drawn right of the
  sideways scroll area, inside the one that scrolls up and down, each on its row's line. At
  the row's start it would never leave the view either, but there it reads as an error mark.
  Its tooltip is "Undoes this change alone"; hovered, it is highlighted as a frameless button
  is (the draft's `button.frame0:hover`), so it reads as a button. It writes the row's old value back into its
  field as one undo step, so Undo brings the change back, and the list stays open, a row
  shorter. It is no step taken out of the undo stack: later
  steps may build on an earlier one, while a row is a field's difference from the file and
  already holds the value to write. On a `Player order` row the X puts the whole group back on
  their slots in the file, each player keeping the edits made on him.

  In the close prompt the X lets a member drop the one change they did not mean and save
  the rest, which before took a Cancel, a trip through the toolbar's list and a second close
  (0.0.2-promptx). The prompt stays open a row shorter, its answers unchanged. Its last row's
  X leaves nothing to save or lose, so the prompt goes on as it would for a save with no
  changes: the window closes, or the other save opens. Keeping it open over an empty table
  would ask a question with no stake, where Save and Discard do the same.
- The toolbar's `• unsaved changes` is a clickable label (Sense::click, the pointing-hand
  cursor, tooltip "Lists the changes since the save was opened or last saved"). A click opens
  a popup under it holding the close prompt's table (the same rows, computed when the popup
  opens, the table scrolling past 240 points) and none of the prompt's answers. The popup is
  as wide as its widest row, each row on one line as in the prompt, from 460 points up to
  the window's width less 8 points at each side, its whole box; only a row wider than that
  scrolls sideways (0.0.2-popwidth; until it is built the popup stops at 640 points and a
  long renamed player's row scrolls inside it). A click on a row's item switches to what the row
  names: its player, or its team for a team's own row or a `Player order` row (tooltip
  `Click to switch to this player` or `Click to switch to this team`). The list stays open,
  so a member can go through the changes one by one. The prompt's items take no click: the
  prompt covers the view a switch would show.

  The popup closes on a click outside it, Esc, a second click on the label, or any edit, undo
  or redo (its rows would otherwise go stale under it); the Edit menu's Undo is a click outside,
  so the label reopens the list one row shorter. A popup, not a window: the list is a glance
  at what Save would write, read and dismissed, where the panels hold results a member works
  against. Its left edge is the label's, slid left when it would pass the window's right
  edge, so a list wider than the room right of the label grows to the left, as far as 8
  points inside the window's left edge.

  In the table, the prompt's and the popup's alike, a colour's old and new values each draw a
  12-point swatch before its numbers, so the rows carry the colour typed rather than as text.
- Save to the game's own save while its PES runs asks first ("Writing a save while its game
  runs", below); any other file, and another version's game, ask nothing.
- An open save keeps its own version in everything the editor does: its codec, its
  widgets' gating, the PES folder its portraits are read from (the folder of the save's
  version, "Set PES path") and the game whose running it asks about before a write. The
  editor reads the sidebar's PES selector for nothing, so the selector is not drawn while
  the editor is shown (`plans/core/gui.md` "Sidebar" item 2). A member opening a PES 2017
  save beside a selector reading PES 2019 took the editor to be treating the save as PES
  2019's, and the status bar warning that said otherwise explained a control the editor had
  no use for; with nothing read from the selector, there is nothing left to warn about.

**The Squad screen.** A screen showing a whole team in one table, one
player per row and one stat or card per column, gives a view of the team at a glance and
lets a member edit several players' stats quickly, without opening each player. Its rows
and columns scroll, so a window larger than the default shows more of its columns, with
less sideways scrolling (`plans/core/gui.md` "Shell layout", "A window larger than the
default"). Its content, the title's line included, ends where the other three screens'
frames end, so the right margin stays the same when the screen changes. It is the screen toggle's fourth screen, `Squad`, named for what it shows, the
team's players, as the other three are; `Roster` would read as the Savefile menu's roster
sheet. On it the player list is hidden, since the table shows the same players: only the
Team selector stays, on the row of the screen toggle, and picks the team the table shows; it
lists no All teams there, since the table shows one team. It shows one team, not every player
of the save: under All teams the table would need the player list's team rows between teams,
which every key, block and sort would have to step over, and what a team holds once (its
captain, Live AATF's team-wide issues) would each need its team named.

- Switching to Squad sets the Team selector to the selected row's team: the selected
  player's team, or the selected team row.
- Switching back to Stats, Appearance or Gameplan sets the selector to All teams again if
  it showed All teams before Squad was picked. Otherwise it keeps the team the table
  showed last.

The draft is `docs/prototypes/tools/save_editor.js` (`squadView`).

- **Columns.** Every value of the Stats screen, under its group's heading in the Stats
  screen's order: General info, Main stats (its small stats at the game's numbers), Playable
  positions, Ability stats, Skills, the ruleset's Tricks or Free cards, COM playing styles. A
  value the save's version does not have gets no column, rather than a disabled one, since a
  column of dashes would take the room the table exists to save. The slot, the name and the
  registered position stay at the left, and the two heading rows at the top, while the rest
  scrolls both ways. The name is not edited here, but on Stats.
- **Headings** read upwards, so a column is only as wide as its values, and give their full
  name in a tooltip that opens at once, since a member scanning for a column cannot wait for
  egui's usual delay. A position's heading is its code, read across. Their row is as tall as
  the longest heading the save's version has, shown or not, so the Show row's boxes and the
  Cards toggle never move the table up or down.
- **Showing columns.** A Show row over the table's right end has a box per group, then All
  and None, then a Cards toggle: All, Owned or Short. Owned replaces the card groups' columns
  with each player's cards in order, the n-th card of every player in the n-th column, so
  they line up and each column is as wide as its widest card; it is for reading only. Short
  is Owned with each card's short name, one word in the name's capitals (AcroClear for
  Acrobatic Clear, ManMark for Man Marking), and its full name on hover, so more of a
  player's cards fit on screen. The short names are the editor's own, since the game has
  none; the draft's `CARD_SHORT` lists them. The boxes and the toggle are a tool setting, as
  the positions' layout is.
- **Cells.** A rating is its letter: A on green, B on the selection colour, C plain and weak,
  so the playable positions stand out. A card is a checkbox, Captain a radio (a team has
  one), Stronger foot and hand L or R.
- **The medal tier.** A player the active ruleset recognizes as a medal tier has his Pos
  cell outlined inside its edge in the tier's colour, with the outline and colours of a
  starter's badge on the pitch ("A starter's badge", below), which also frames a position. Any other tier, a ruleset that
  does not load, or none, gets no outline (SE-GUI-113).
- **Editing, as in a spreadsheet.** Arrows and Tab move, and Page Up and Page Down by seven
  rows; Shift with an arrow, Shift+click or a drag selects a block. Typing replaces the value,
  and Enter or a move writes it into every selected cell that takes it, as one undo step: 88
  typed over abilities and positions changes the abilities. A cell takes only a value its
  control on the Stats screen can set, so 120 over an ability changes nothing. A click
  elsewhere, a save and closing the window also write what was typed, which would otherwise be
  lost. Escape drops it. Space flips the selected cards to the opposite of the active cell's.
  A click on a selected card's box, with several cells selected, as a block or apart, sets
  every selected card to the opposite of the clicked one's, as one undo step, and keeps the
  selection.
  Enter or a double-click on Registered position or Playing style opens its list under the
  cell, which keeps its look, and the pick goes into the selected cells of that column.
- **Copy and paste.** On Squad, Ctrl+C copies the active cell's value, not the player's
  stats: the text the cell shows (88, A, L, a position's code), and 1 or 0 for a card's box
  and for the captain's mark, as plain text, so it pastes into a spreadsheet too. An empty cell of
  Cards held copies nothing. Ctrl+V writes the clipboard's text into every
  selected cell that takes it, as typing it with Enter does, as one undo step, without the
  spaces and line ends around it, since a cell copied in a spreadsheet comes with a line end; a text no
  selected cell takes changes nothing, a stats copy's among them. Each publishes its notice:
  `X's Speed copied.`, `88 pasted into 3 cells.` The number counts the selected cells that take
  the text, those already holding it included: a paste that changed nothing would otherwise
  look like a key that did not work.
- **Cells selected apart.** Ctrl+click on a cell adds it to the selected cells, or takes it
  out, as in a spreadsheet, and makes it the active cell, so cells in different rows and
  columns can be selected together. Ctrl+click on a row's number or name adds that row's
  cell in the active cell's column, so a value lands on players far apart in the roster
  without touching those between them. Typing with Enter, Space on a card, a list's pick
  and a click on a selected card's box write into every selected cell that takes it, as one
  undo step. Ctrl
  with a drag adds the dragged block. Shift with an arrow and Shift+click change only the
  block the active cell is in; the cells added apart stay. Enter keeps the selection; a plain
  click or drag, an arrow, Tab and the Team selector end it. The rows that hold a selected cell are the players selected together
  ("Several players selected" above): their number and name are filled, and leaving Squad
  keeps them selected in the player list; players selected together there come to Squad as
  their cells in the active cell's column. Squad shows one team, and its edits reach only the
  rows it shows: switching to it drops the selected players of other teams from the
  selection.
- **Clearing the selection.** A click on the table's empty space, below or beside the rows,
  writes what was typed and clears the selection: no cell is selected or active, and players
  selected together go back to one, the selected player staying the one whose row held the
  active cell. While nothing is selected, typing, Space, Enter, Ctrl+C and Ctrl+V do nothing;
  a cell's click selects that cell alone, with Ctrl or Shift held too, since there is nothing to
  add to or widen; and an arrow, Tab, Page Up or Page Down brings the active cell back where it
  was. Switching to Squad, picking another team in the Team selector or selecting a player
  outside the table ("The selected player", below) shows the active cell again, on the selected
  player's row.
- **The selected player.** Without players selected together, the active cell's row is the
  selected player: switching to Squad puts the active cell on his row (with several
  selected together, on the first one's), in the column it was in, and switching back
  shows the player whose row it was on. A player selected outside the table while it shows,
  by a click on a Live AATF row, or by an undo or a redo that moves him, takes the active cell
  to his row, which scrolls into view.
- **Sorting.** A heading's click sorts the rows by its column, greatest first (▼); a second
  click sorts smallest first (▲), a third goes back to the roster's order. Cards held sorts
  by how many. Ties keep the roster's order, and the sort moves no record. The registered
  position sorts in the game's order, goalkeeper smallest, since the codes' alphabet mixes
  defenders with forwards. The sorted column is faintly lighter from its heading down, its
  triangle upright under the heading, where every heading keeps room for it: a row of
  headings that grew with the click would move the table under the pointer.
  In a sorted table an edit or an undo can move the rows too. The active cell stays on its
  player, and so does each cell selected apart. A block is only the rows between its two
  corners, so when it would now cover other players it ends at the active cell, as it does
  at a heading's click: otherwise a second paste would write over players nobody selected.
- **Live AATF.** A cell whose value breaks the ruleset carries the rule's mark (error,
  warning or suggestion) faint behind its value, so the table keeps its size, and hovering
  the cell lists the rules. A rule on a whole group marks the cells that break it: the A and
  B ratings, or the held cards the rule counts. The skill cap counts tricks and no COM playing
  style; the card budget counts both. A rule no shown cell carries (a stat total, a name's colours, a
  hidden group's rule, a fielded position) marks the name, at its cell's right end. A
  team-wide issue (a tier count, a height quota) has no cell: the dock lists it first, as on
  the other screens, and stays under the table on this one.

Improvements policy: each of the above exists to remove a real friction point
(finding players, reordering, fear of misclicks). No animations-for-the-sake-of-it.

---

## Writing a save while its game runs

The command line's half is built: `spec/save_editor.md` "CLI", the bullet "Writing a save",
and SE-CLI-03. What follows is the window's.

A save can be written while its own version's PES runs. PES writes the save it holds over
the file when the member leaves Edit mode. PES 2021 does so even with nothing changed there, and
PES 2017 only after a change, even one undone again; the other versions were not measured. The rule
is one for all of them, because a member told "if you changed anything" could lose a write on PES
2021. So:
- a write made while Edit mode is open can be lost then, unless Edit mode's **Load** (Data
  Management > Load) reads it in first;
- a write made with Edit mode closed stands, and opening Edit mode reads it in without
  restarting the game (seen on PES 2017; on PES 2021 the check used Load after reopening Edit
  mode).

The tool therefore tells the member, before writing, how to keep the write rather than
refusing. We do not refuse, as the first rule did on the belief that the game writes its save
back when it exits: that made a member close the whole game for every edit, which Load makes
unnecessary. A PES reads and writes only its own save: `EDIT00000000` (`EDIT.bin` on PES 15) in
its folder under `Documents\KONAMI` (the files `pes_savefile::discover_savefiles` finds for its
version, one per account where the version keeps account folders). So only a write to that file is checked: a
write to any other file, or while only a PES of another version runs, asks nothing, since no
game ever writes that file.

- **The window.** Save, Save as… and the unsaved-changes prompt's Save, writing the game's own
  save while its PES runs, first show a dialog naming the game: `If the game's Edit mode is open, leave it
  first: Reload and Save reads the game's changes and adds yours.` Its
  buttons are Reload and Save, and Cancel, which writes nothing (and, under the
  unsaved-changes prompt, keeps that prompt open). The dialog stays open while the member
  leaves Edit mode.

  Reload and Save reads the file it writes, the game's own save, holding whatever the game
  wrote when Edit mode was left, writes onto it each field the member changed in this editor,
  then writes the result. Under Save that file is the one open. Under Save as… from another
  file onto the game's save, it is the game's save: what the other file held beyond the fields
  changed here does not come along. The fields are the unsaved changes, the ones the
  unsaved-changes prompt lists: each record compared field by field with the file as opened
  or last written, a move replayed as the same trade of records. Not the undo history's
  entries: an entry made before an earlier write is already in the file, and replayed it
  would put back a field the game changed since. A field changed both in game and here takes this editor's value, since the member
  is saving here. A shirt number changed here is the player's, not his roster place's: when the
  game moved him to another place on the team, the number goes with him. When the game took him
  off the team, Reload and Save writes nothing, because written by place the number would go to
  whoever holds that place now. Its `Save refused` message names the player's and the team's IDs
  and the file read again, and the two ways on: undo the number change here, or put him on that
  team in the game's Edit mode. There is no plain Save beside it: reading the file again changes nothing
  when the game wrote nothing, and keeps the game's changes when it did, those written before
  this Save included (Edit mode left while the save was open here), which a plain Save would
  write over. Nor does the dialog send the member to Data Management > Load: a step in the
  game that nobody follows, which also drops the Edit-mode changes the game holds.

  The window then shows the file as written, the game's changes included, and the notice
  reads `<file> read again and saved with your changes`, then Save's `(the replaced file is
  kept once as <file>.bak)` when the write replaced a file. When the file read again holds what this editor last opened or wrote, the
  game wrote nothing, and the undo history stays as after any Save. When the game changed
  it, the history is cleared: an undo restores whole records, and an entry older than the
  game's changes would write its record back over them.
- **An open save that a compile changed.** A compile writes the players' looks into the save, which
  may be open here. So with no game running, Save first checks whether the open file was written
  since this editor read or wrote it, by the file's write time and size. If it was, Save reads it
  again and adds the unsaved changes, as Reload and Save does and with its notice. It does not
  write the save as it was opened, because that would put the old looks back without a word. Nor
  does it ask, because every other answer loses one side's changes. Save as onto another file still
  replaces that file whole.
- **The command line**, which cannot ask, takes `--edit-mode-closed`, the member's word that
  Edit mode is closed. That is the one state that keeps the write with no step in game after
  it, a step a run from a script or a launcher cannot remind the member of
  (`spec/save_editor.md` "CLI", "Writing a save").
- The Compiler's savefile step follows the same rule (`spec/team_compiler/pipeline.md`
  "Savefile update").
- Scenarios: SE-GUI-21 and SE-GUI-117 (the Acceptance section).

---

## Tactics editor

Full parity with 4ccEditor's Tactics tab, drawn in the team view under the team's fields:
- preset selector (1/2/3; the wheel steps it, and the formation selector, as it steps the
  style toggles, wrapping round at their ends) with fluid checkbox;
- the three sliders (support range, defensive line, compactness) and the two numbers in
  attack and defence (stored 1 to 3, `spec/pes_savefile/operations.md`, each a three-choice
  toggle, Few | Medium | Many, rather than a three-step slider whose number a member had to
  hover to read). From PES 2017 on the game's own game plan no longer shows the two numbers
  (`spec/pes_savefile/model.md` "Player/team/tactics model"), and the cups' managers hold
  that the game reads them only while the team's automatic attack and defence levels are
  on. On a PES 17 to 21 save the toggles are therefore labelled **Auto attack level** and
  **Auto defence level** wherever the label shows (the toggle, the unsaved changes list, the
  comparator, a picture's settings column), as the unofficial 4ccEditor labels the same
  bytes there (`Auto Atk. level:`, `Auto Def. level:`); PES 15 and 16 keep Numbers in
  attack and Numbers in defence. On PES 17 to 21 the two toggles are drawn disabled, their stored choice
  drawn as a disabled button is (its box and its dimmed label) rather than on the
  selection's blue faded, which would read as a control still live:
  - with the tooltip "Not editable in the game from PES 2017 on" unless the active ruleset
    allows illegal formations ("Illegal formations" below): a member of a cup on the stock
    game cannot give his team a value the game would never let him pick, while a cup that
    already edits past the game's menus keeps them;
  - otherwise with the tooltip "Used only while Attack/defence levels is on, in Automatic
    settings" while that flag (Automatic settings below) is off, since the game would not
    read the value; switching the flag on enables them at once.

  The managers' reading is not proven: the PES 2017 study found the game plan menu still
  wiring both numbers but not the match code that reads any slider (the spec section above), so
  the labels and the second lock follow the managers until a study says otherwise. Only the
  two toggles are disabled: a pasted or imported preset (a preset pasted or copied from
  another, a Gameplan pasted from another team, an imported Team TOML) still carries its
  numbers, and the AATF check says nothing about them, since the toggles' lock is all a cup
  needs: it stops the one route a member takes on purpose;
- formation settings toggles (attacking styles, attacking area, build up, positioning,
  defensive styles, containment area, pressuring), named as the game names them;
- advanced instructions (2 attack + 2 defense, with target player where applicable);
- set-piece takers (FK long/short/2, CK L/R, PK), captain;
- auto flags (substitution, offside trap, atk/def levels, preset change);
- the three formations per preset, starting eleven and bench order.

The interaction layer is rebuilt around direct manipulation (this is where the
Win32 original hurt the most):

- **The pitch is the editor**: an egui painter canvas draws the formation;
  players are **dragged** to reposition (x/y), with position labels and snapping.
  4ccEditor's per-slot dropdown + coordinate fields remain as a detail popover on
  click, not the primary interface.

  The popover's header is the starter's name and `player <n>` (his roster slot counted from
  1). Under it stand the position dropdown, with no label (its abbreviations say what it
  holds), and Make GK beside it at its own width, the two filling the popover's width. The
  popover's top-right corner sits on the marker's bottom-left corner as it stood at the click,
  and there it stays while his X and Y change, so the fields' arrows stay under the pointer
  rather than moving off with the marker. A press outside the popover closes it, as Close
  does.

  X (5 to 99) and Y (4 to 47: the game's movable range, `aatf_rules.md` "The illegal
  formation check", clause 2, which a drop's snap keeps to as well; 0 to 104 and 0 to 48, the
  whole stored grid, under a ruleset that allows illegal formations, "Illegal formations"
  below) are steppers: the number with an arrow either side, `⏴` stepping it down
  by one and `⏵` up, each click one edit, clamped into the range (a stored spot past it steps
  back in), each arrow disabled at its end of the range and both for the keeper.

  The arrows take clicks, never the keyboard's focus, as a system spinner's do: Tab goes from
  X to Y, and a focused number steps with the arrow keys, by the suite's rule. A nudge by
  one is a click there, where a drag of egui's `DragValue`, which has no arrows of its own,
  overshoots it.
  The number and its two arrows are joined into one box as wide as the number box was (52
  points: each arrow 12, the number 28, room for `104`), so the popover is no wider
  (`slotPopover`'s `num`, the draft's `.spin`).

  The position dropdown lists only the positions his spot offers, as the game's Select
  Position menu does: the two of the drop rule below ("A pitch player dropped on another"), his
  own first when the spot offers neither (an odd save's). A change of his X or Y applies the
  same rule, as one step of a drag does, so a Y typed into another band changes his position
  with it. Under a ruleset that allows illegal formations the dropdown lists every outfield
  position and an X or Y change keeps his position ("Illegal formations" below).

  The editor is **one grid** of three columns (the settings, 422 points; the pitch, 322 with
  its border; the assignments, the rest) and three rows, so every panel lines up with its
  neighbours rather than wrapping on its own. The panels stand 8 points apart, as on the
  Appearance screen, where 6 was too tight:
  1. The **preset bar** (Preset 1/2/3, Fluid formation, then its Copy/swap menu) level with
     the **formation bar** (Kick-off / In-possession / Out-of-possession and theirs), which
     spans the pitch's column and the next: the formations and their menu need more than the
     pitch's width.

     While the shown preset's Fluid formation is off (PES 2015 has no switch, so always), the
     formation selector is disabled and on Kick-off, Kick-off drawn as a disabled button
     rather than on the selection's blue, as the stored choice of a disabled numbers toggle is
     ("Tactics editor"'s second bullet), its hover `Formations 2 and 3 are used only while
     Fluid formation is on`. The game fields the other two only while it is on, so
     editing them there edits nothing a match uses, and switching Fluid formation off moves
     the view back to Kick-off. While it is enabled, its hover is `The game uses formations 2
     and 3 only while the preset's fluid formation is on`, so a member editing the other two
     learns the rule before switching it off locks them.

     It locks even when the other two differ from Kick-off: the view is the manager's and
     copies the game's, and an organizer looking for formations hidden there finds them in the
     formation pictures ("Formation pictures" below, after 0.0.1), a quicker check across
     teams than the view. Their Copy/swap menu stays, a copy into them being how a member
     prepares them before switching it on.
  2. **Formation settings**, the pitch and **Player assignments**, the two panels exactly as
     tall as the pitch (386 points with its border) and level with it. The pitch's border, the
     lineup lists' frames and the player list's rows frame round their corners by 2 points,
     as every framed panel does (egui's group frame, the drafts' `.group`), the turf clipped
     to the border's inner curve.

     Formation settings runs row by row, each offensive setting beside its defensive pair
     (Attacking styles beside Defensive styles, Build up beside Containment area, Attacking
     area beside Pressuring, Positioning beside Defensive line, Support range beside Compactness,
     Numbers in attack beside Numbers in defence: the original's arrangement). Every row is
     the same height, the panel's free height shared among them. Each label stands over its
     control, every control in a box 24 points tall, so a toggle's centre is level with a
     slider's and every label stands the same distance above its control. The settings column
     is as narrow as the widest toggle choice allows ("Frontline Press.", two such choices a
     half).

     Player assignments lists the set-piece takers, the captain and **Join the attack** as
     three rows, one per joining player, all three one picker (below). Each label stands 4
     points under the button above it, which leaves 3 of the panel's height free at its
     bottom. Player assignments and Advanced instructions start 6 points under their titles,
     as Formation settings does.
  3. **Advanced instructions** over **Automatic settings** in the settings column, beside the
     **starting eleven and bench** lists, which span the other two columns, each list half of
     them (twelve 18-point rows, padded 4 points top and bottom: the eleven with a row to spare,
     which the bench uses for its twelfth player), the two sides' bottoms level.

     A row's position (the formation's for a starter, the registered one on the bench) is
     drawn in its group's colour, the pitch badge's (below, "A marker"), so a list reads as the
     pitch does at a glance. A name is never drawn in its position's colour, but in the text
     colour, or in its own colour codes' colours (`names`, "`libs/team_widgets`" below).

     Advanced instructions is one grid: the headers Attack and Defence over their columns,
     each instruction's number (1, 2) beside its two combos, each target under its combo.
     Automatic settings is one grid of two columns of 24-point rows (Substitution beside
     Preset change, Offside trap beside Attack/defence levels), its panel grown to the lists'
     bottom.

     Substitution is a combo naming the game's choices in the game's words. Measured in game:
     OFF 0, Very Late 1, Flexible 2 on PES 15, 16 and 21, Very Early 3 on PES 21. Every
     version's screen lists the same four in that order (looked at on PES 15, 16, 17, 18, 19,
     20 and 21; the words are read off PES 2017's), so each version's stored values are read
     as PES 21's and the combo offers the four. A stored value outside them is shown as its number, so the combo
     never misreports the save.

  The grid is laid out at the design width. A narrower window scales the whole UI with its
  width (`spec/core/gui.md` "Scaling with the width") rather than rearranging it, so the grid
  has no narrow fallback. A shorter window scrolls the team view to reach its last row rather
  than squeezing it in.

  After 0.0.2, a remembered view setting picks the grid's **arrangement**: this one, or
  4ccEditor's, which some members know better (the formation settings below the pitch or
  left of it, drafted from 4ccEditor's own screen). Each arrangement is a fixed grid with its
  own draft and its own layout tests. The panels are never moved or resized freely: a free
  arrangement leaves no layout to check against a draft, and each panel, drawn today for one
  width, would have to reflow at any width, the pitch included.
- **The pitch looks like the selected game's own formation screen** (Edit, Teams, a team,
  Game Plan, Team Sheet/Edit Position), each starter shown as the game shows him, by his
  portrait, read from the selected game's `download/` CPKs when that folder is found and holds
  one.

  Each version draws its own screen's pitch (the open save's version, the game the member
  checks the formation in, even where the sidebar names another), since the versions' pitches
  differ (PES 2017's has seven bands to PES 2021's eleven, darker turf, a coarser grain and
  smaller boxes and circle) and a member checks a formation against his own game. Measured so
  far: PES 2017 (0.0.1's version) and PES 2021. PES 2019's (VGL 27's version) is PES 2021's:
  on 229 captures of its Formation screen, the markers taken out by a per-pixel median of
  the turf, it has the eleven equal bands, turf within two of PES 2021's on each channel
  (dark `#2f5a1f`), the halfway line on row 192, the penalty box 159 by 66, the goal area 22
  deep and a circle of radius 37.5, so it draws PES 2021's as it is. PES 2018's is PES
  2017's: on two half-size pictures of its Formation screen the pitch is 320 by 382, seven
  bands with their edges on PES 2017's rows within a pixel, the halfway line on row 191 and
  PES 2017's two greens (`#1f4b17` exactly, `#2b5c23` to its `#2c5d24`), so it draws PES
  2017's as it is. PES 2020's is taken as PES 2021's, unmeasured. PES 2015's and PES 2016's
  are screens of their own (another shape, other lines and markers: worklog, the
  after-0.0.2 list) and come after 0.0.2; until then both draw PES 2017's, the nearer of the
  two built (PES 2016 shares its seven bands, row scale and boxes).

  The reference is each screen's own pitch texture and the screen, which draws that texture at
  two thirds of its size (mean luma difference 1.7 of 255 to a 1280 x 720 capture of PES
  2021's, 2.2 to the maintainer's screenshot of PES 2017's). The texture is the 480 x 576 pitch
  with faint lines in the atlas of `common/menu/general/gamePlan.bin`: PES 2021's in
  `Data/dt11_x64.cpk`, which the 4cc patch does not replace; PES 2017's in
  `Data/dt11_win.cpk`, whose copy in the 4cc patch's `download/4cc_01_db.cpk` has the same
  pitch pixels.

  The canvas is drawn at that scale, 320 x 384 on every version (PES 2017's screen shows 382
  rows of it, its last two being the texture's padding). It is painted from these measurements
  rather than from the texture, which is Konami's and which a member without that game does
  not have:
  - **Turf**: horizontal bands, dark at both ends, with the texture's grain (a fixed noise
    of the given luma deviation), painted at the texture's size, 480 x 576, and drawn at two
    thirds with linear sampling as the screen draws the texture: the scaling softens the
    grain as the game's is (PES 2017's on screen: 4.4 on the maintainer's screenshot, 4.3
    predicted from its texture), where the same noise painted per canvas pixel looks
    coarser:

    | | PES 2017 | PES 2021 |
    |---|---|---|
    | Bands | 7: the inner five 53.3 tall, the top one 58, the bottom one 59.3; the middle one light, centred on the halfway line | 11 equal |
    | Dark, light | `#1f4b17`, `#2c5d24` | `#2d571d`, `#35602a` |
    | Grain | 6.8 | 3.5 |

  - **Lines**: white at 20% opacity, 2 px wide (canvas y and lengths to the line's centre);
    no touchlines and no spots (the textures have none). The halfway line; the centre
    circle; each penalty box, centred; each goal area, centred; each penalty arc, about the
    penalty spot, drawn outside the box:

    | | PES 2017 | PES 2021 |
    |---|---|---|
    | Goal lines, halfway line | canvas y 0 and 382, 191 | 0 and 384, 192 |
    | Centre circle radius | 29 | 37 |
    | Penalty box, wide by deep | 130 by 52.3 | 160 by 66 |
    | Goal area, wide by deep | 62 by 15.7 | 74 by 22 |
    | Penalty arc: radius, spot from the goal line | 28.5, 38 | 36, 44 |

  - **A slot's spot** is its marker's badge centre, at (12.8 + 2.827 x, 363.8 - 6.793 y) on
    the canvas: x 0 to 104 across the width, the halfway line (canvas y 192) at y 25.3, the
    attack end up. This is the screen's own mapping, fitted on the ten outfield slots of /3/
    (the 4chan Cup save) within half a pixel, and PES 2017's (twenty badges of two
    screenshots, each within 0.06 of a whole stored y). A drop snaps through the same
    mapping.

    The keeper's marker is drawn where the screen draws him, badge centre at canvas
    (159.5, 358.5) on both (PES 2021's goal-area line, 7.5 above PES 2017's), not through the
    mapping, which would put his stored spot 15 px higher. That stored spot is (52, 3) in
    every one of the PES 2021 save's 1,890 formations, and the editor never moves it.

  When the PES folder is set, the game's own pitch texture replaces the painted turf and
  lines, read from the install's `gamePlan.bin` as the placeholder portrait is (a `download`
  CPK's copy winning) through the `apk` crate (`libs/apk.md`, which says where each version
  keeps it), and drawn at two thirds as the screen draws it. That is PES 2017 to 2021: PES
  2015's and PES 2016's textures come with their own screens, since under PES 2017's
  markers their other shapes would put the markers off their lines. The painted pitch stays
  for every other case, as the placeholder's drawing does. The texture is read once per PES
  folder and version, not each time the window comes back as the portraits are, since no
  export replaces it. A formation picture
  carries the game's pixels too, as the screenshots members already post of their
  formations do. A picture saved without the pitch's grain is painted in flat bands, since
  the game's texture has its grain.
  - **A marker**, top to bottom: the portrait, the whole 128 x 128 texture drawn 50 x 50
    standing on the badge (the cup's portraits carry their own padding and any ribbon); the
    badge, 50 x 14 under the 50-point portrait, `#242b2d`, corners 2, the position's
    abbreviation at its left in its group's colour (forwards `#ff2c77`, midfielders
    `#57e42b`, defenders `#00d2ff`, keeper `#ffde00`) and his overall at its right in white,
    both at 11.5 pt and 2 in from their ends as the game's ink is (measured on a 720p
    capture), a medal's outline round it (both below, "A starter's badge"). At 11.5 the
    widest pair, a three-letter position and an overall of 100 or more (`CMF 109`), measures
    44 and leaves about 2 between them; where the two come close their colours tell them
    apart. The badge is not widened for it: a wider badge stood off the portrait's edges.

    The name is drawn in its colour codes' colours (white where it has none: the screen draws
    them as its lists do), 13 px below the badge's centre, centred, or from the badge's left
    edge and cut to the badge's width when wider. A wider name scrolls as the game's does
    (measured on four names over 30 s captures): every 13.5 s it scrolls left at 40 px/s
    through one loop, its width plus a 16 px gap after which its start follows, so it ends
    where it began, and holds still the rest of the period. A name that fits never moves.

    A **Scroll** checkbox right of the formations' Copy/swap, on by default and
    remembered in the tool's settings as Live AATF is, holds every wider name still at its
    badge's left when off (a view setting, not an edit: no undo entry, no unsaved dot). Its
    hover: "Scroll long names on the pitch, as the game does. Off,
    they stand still, cut short." (the label was `Scroll names`; the bar needed the room).

    A **Portraits** checkbox stands at its right, on by default and remembered the same way.
    Off, a player is his position badge and name alone, where they stand with the portrait:
    eleven portraits hide the shape a manager is trying to read. Its hover: "Show the
    players' portraits on the pitch. Off, the formation's shape is easier to see." With the
    portraits off the captain's mark stands on the badge's top edge at the badge's left end,
    and Live AATF's cross stands on the badge too, centred, its lower ends touching it, where
    both would otherwise float over the turf. The corner brackets (a selected marker's, an
    armed role's candidates', a drop's target) frame the badge then, their upright arms
    shortened to its height, and a marker takes clicks and drops from its badge's top down:
    a portrait not drawn would take a click meant for the badge above it, and brackets
    around it would frame empty turf. The badges stay where they stand with the portraits.
    Each
    name's period starts when the pitch first shows it, still first. The game staggers names by
    a rule not established (two names 2.1 s apart); the editor's start together when the team
    view opens, until the game's delays are measured (a worklog step after 0.0.2).

    The captain's mark, a white rounded box with a black "C", 12 x 11, outlined 1 px in the
    badge's colour (`#242b2d`, as the game's: on a light portrait the white box would
    otherwise have no edge), sits 5 px above the badge over the portrait, its outline 1 px
    inside the badge's left edge (measured on a 720p capture).

    A starter whose portrait the editor cannot show, for any reason, shows a placeholder in
    its place, drawn as a portrait. The reasons are none in the CPKs, one that
    does not decode, a folder, list or CPK that cannot be read, no PES folder set, or one still
    being read, which would otherwise draw nothing and then the portrait. The placeholder looks
    like the selected game's `common/render/symbol/blank/player-dummy.png`, a 128 x 128 PNG in
    one of three versions (PES 2015; PES 2016-2018; PES 2019-2021), but it is the suite's own
    drawing of each: an SVG in `resources/portraits/`, drawn from simple shapes in the game's
    colours and proportions (not traced), rendered by a script to the 128 x 128 PNG the binary
    embeds. They are drawn, not copied, because the suite ships Konami material only to make
    files the games read.

    When the PES folder is set, the game's own `player-dummy.png` replaces the drawing, read
    from the install: a `download` CPK's copy if one holds it (a later CPK winning, as for
    portraits), else the base CPK that holds it in every version (`dt15.cpk` in PES 2015,
    `dt15_win.cpk` in 2016 and 2017, `dt15_x64.cpk` from 2018, in the install's `Data`
    folder; a census of the seven installs, 2026-11-21). It is read only when a portrait the
    pitch or a picture asks for turns out absent or undecodable, and at most once per folder
    and version, a range of pictures included. A team usually has a portrait for every
    player, so reading a base CPK's table up front would be work for nothing. The drawing
    stays for every other case: no PES folder, a PES folder that cannot be read, a file not
    found or not decoded, and the moments before the game's copy is read. A `download` list
    or CPK that cannot be read still leaves the base CPK's copy, which is what the game
    shows then.

    Markers are drawn from the top of the canvas down, a lower marker covering the one above
    as the game's do (the keeper's portrait over a centre-back's badge), the dragged one last;
    a press or a drop hits the marker drawn on top.
  - **Portraits** come from the selected game (the sidebar's PES and the "PES folder"
    setting): the CPKs its `download/DpFileList.bin` lists, a later CPK's portrait winning
    as in game, at the path the Compiler writes portraits to (`player_<id>.dds` up to
    PES 2018, `<id>.dds` from PES 2019; a WESYS-wrapped DDS unwrapped). The list and the
    CPKs' tables are read, and the shown team's portraits decoded, off the UI thread.

    They follow the game's CPKs through the session: each time UTW's window comes back into
    focus, or the Save editor is shown again after another tool, the list and the tables are
    read again, so a member who compiles a portrait (or copies in a facepack) and comes back
    sees the new one. The old one stays shown until the new one is read. Iterating on a
    portrait this way is one of the reasons the editor shows them; read once per PES folder,
    the old ones stayed until UTW restarted.

    A folder, list or CPK that cannot be read leaves every marker with the placeholder, the
    reason logged. A listed CPK that is missing counts as one that cannot be read: the game
    then loads none of `download/`'s CPKs (the Compiler's `dpfilelist_cpk_missing`), so
    portraits from the others would show what the game does not.

    The DpFileList reader is `cpk`'s and the portrait path `pes_savefile`'s, shared with the
    Compiler, so the editor finds a portrait wherever the compiler put it.
  - **The screen's selection marks** are reused for the editor's states: the open popover's
    marker gets the selected player's corner brackets (`#14fbff`), and every marker the armed
    assignment mode can take gets the candidates' (`#ff4e7f`), each a 50 x 50 box of corners
    around the portrait. A join member while join mode is armed has its badge filled
    `#005c80`.
  - **The formation's name** sits in the pitch's bottom-left corner as the screen writes it
    (`3-3-1-3`): the ten outfield slots counted by the row of the playable positions grid
    their position belongs to, back to front, an empty row left out: LB CB RB, then DMF CMF,
    then LMF AMF RMF, then LWF CF SS RWF. The keeper never counts and the spot plays no part.
    Read off PES 2021's screen on four teams' eight formations (an AMF given CMF at his own
    spot turns `3-3-1-3` into `3-4-3`; DMF DMF CMF LMF RMF SS CF reads `3-3-2-2`, the wide
    midfielders with the AMF, not the CMF). The grid's rows and the name are one table, so the
    two cannot disagree. It names the shown formation of the shown preset: a slot's position
    change updates it, a drop's included (the pitch-drop bullet below).

    The label is white, its digits 15 pt tall at the pitch's scale, its ink 7 pt in from the
    pitch's left edge and its bottom 6 pt up from the bottom edge (measured on the 720p
    capture), drawn after the markers so a low marker never covers it.

    The typeface need not be the game's, but the stroke must match the game's label, about 3 px
    on its 15 px digits. The label is in the body font's semibold
    (`resources/fonts/RobotoFlex-Semibold.ttf`, Roboto Flex cut at weight 600 and the
    regular's optical size, SIL OFL 1.1 as the regular). That is a font family of its own (the
    semibold, then the body chain's fallbacks), at 20.5 pt (digits 15.2 pt tall), the text
    placed 6.5 pt in for the face's 0.6 pt left bearing.

    We use Semibold, not Bold, because egui's dark-mode text alpha (`2c - c²`) thickens
    strokes: drawn so, Selawik Semibold's verticals measured 2.97 px against the game's 3.01
    and Bold's 3.41. Roboto Flex's semibold stem is 3% wider than Selawik's, so about 3.05
    drawn (inferred from the outlines, not measured on a render). It is the one text in the
    suite not in the regular weight. The formation pictures (worklog 8.33, after 0.0.1) carry
    it in every cell.
  - **Set PES path**: the portraits are read from the PES folder of the open save's
    version, whatever the sidebar's selector holds: the common settings resolve a folder
    for any version (`plans/core/gui.md` "Settings menu": the main row's `**`, or the
    version's own row), and a PES 2017 save drawn with PES 2019's portraits, or with none,
    because another tool last targeted PES 2019 was wrong. While that folder fails the exe
    check for the save's version (`plans/core/gui.md` "Live exe check", the same function
    asked about the save's version: no folder, no PES exe in it, or another version's
    exe), a `Set PES path` button stands in the pitch's bottom-right corner, in the room the bottom penalty
    box leaves: centred between the box's right line (its outer edge) and the pitch's right
    edge, its bottom as far from the pitch's bottom edge as its sides are from those two.

    It is drawn selected, in the selection blue with its label in the selection's text
    colour, as the Compiler's Upgrade DpFileList button is, so it reads as a button and not
    as a notice: a plain button's grey fill reads as a patch of the grass, and a grey outline
    around it still read as a message. Its side padding is 2 points, not a button's 4, so it
    fits PES 2018-2021's corner: their box is 160 points wide, PES 2017's
    130, which leaves 79 points beside it against 94. The margins are about 9 points on PES
    2017 and 1.5 on PES 2018-2021 (the label 72 points at the body font).

    Its tooltip reads `The players' portraits are read from the PES <year> folder`, the
    year the save's (`PES 2017`), then what the check found, as the selector's tooltip
    words it. The portraits come from the PES folder, and a member who never reads the
    readme would see only placeholders and take them for the editor's best. With the
    selector not drawn in the editor, this button is the one place the editor says the
    folder is wrong.

    The button shows for another version's exe too: that folder gives the wrong game's
    portraits or none. It asks the shell's check, never one of its own, so the selector, in
    a tool that draws it for the same version, cannot disagree with it, and it is gone as
    soon as the check passes.

    It opens `rfd`'s native folder picker and stores the pick as the running-PES notice's Fix
    PES path stores its folder (`plans/core/gui.md` "Settings menu", one function), for the
    save's version: `pes_folder_path` with the version's year written `20**` when the
    folder's own name holds it, or that version's own row once any version has one. The
    check runs again and the portraits are read from the new folder.

    It is a widget placed over the pitch after the markers, as the formation's name is drawn
    after them, not painted on the pitch, so the formation pictures never carry it.
- **Lineup by drag-and-drop**: the starting XI and bench are drag lists, and every drop
  swaps two players: a row dropped on a row of its own list exchanges the two (the bench
  as the eleven: the game's own game plan swaps two bench players picked one after the
  other, and a drop that shifted the rows between would be the one list behaving
  unlike the others), and
  **dragging a bench player onto a pitch player swaps them** (and vice versa). While a
  drag is held over a row, that row, the one the drop replaces, is outlined in the
  selection colour (the draft's `.dragover`), so a member sees whom the drop swaps out.
  The arrow-button ordering UI is gone.
- **Click-to-assign roles**: "players to join attack" (and other
  pick-N-players settings) are set by clicking players on the pitch in an
  assignment mode; the three dropdowns are gone.
  - Join the attack shows its three players as three rows (`Unassigned` where fewer join), and
    any row arms the one join mode, all three highlighted, in which pitch clicks add and
    remove up to three.
  - Set-piece takers get the same treatment with a role palette.
  - So does an advanced instruction's target: its chip under the instruction arms a mode in
    which one pitch click writes the clicked starter and disarms, the chip enabled only while
    the instruction takes one of ours.

  No note explains the armed mode: the highlighted chip and the candidates' corner brackets on
  the pitch say it.
- Copy/swap preset and copy/swap formation are two small menus, on the preset bar and the
  formation bar, each acting on the selected preset or formation: a copy to, then a swap
  with, each of the other two ("Copy to 2", "Copy to 3", "Swap with 2", "Swap with 3" from
  preset 1; "Copy to In-possession" and so on for a formation), four entries rather than the
  nine pairs of 4ccEditor's menu tree (its 18-item menu is not kept).
- **A starter's badge shows his overall and his medal tier**, as the game's shows the
  overall. The overall is his per-position overall at his slot's position (the formula the
  pitch drop's rule uses, below), so a position change on the popover or a swap redraws it;
  it equals every PES 2017 overall read (162) and is within 2 of the game's on PES 2021 (108
  of 201 read there equal), the precision the drop's paragraph states.

  A player the active ruleset recognizes as a medal tier (the tier ids `gold`, `silver`,
  `bronze` every ruleset shares) gets a 1.5-point outline inside the badge's edge in the
  tier's colour:
  - gold `#cc9900` (the tier's name colour),
  - silver `#c0c0c0`,
  - bronze `#8c4a20` (far darker than the metal's `#cd7f32`, which a thin outline let pass for
    gold: on an outline this thin the tiers' colours must differ plainly).

  Any other tier, a ruleset that does not load, or none, gets no outline. An outline, not the
  badge filled in the metal: on the three metals the position colours read at a contrast of
  1.0 to 2.4 and white at 1.8 to 3.1. Join mode's fill (`#005c80`) replaces the dark one under
  the outline while armed.

  The medals are read off the drawing thread (23 script calls, about 95 ms on a PES 2021
  team), so the outlines appear a moment after a team or ruleset is picked. An edit re-reads
  them too, since a tier may test where a player is fielded (`fielded_only_at`), but the
  badges keep the team's last outlines until the new reading lands: dropping them all
  meanwhile made every outline blink at each drag on the pitch.
- **Formation pictures.** Built after 0.0.1, which ships without them.

  **One team.** The Team menu's "Save a picture of the formations…" writes one PNG of the
  selected row's team through a dialog of the tool's own, not rfd's save-file dialog, since a
  native dialog cannot hold the checkbox the range dialog has too. The dialog holds:
  - the folder last used (the tool's `formation_pictures_folder` setting, which the range
    dialog shares) with Browse for rfd's folder picker; until a member picks one it is the
    setting's default, `formations`, a relative path that starts from the program's folder
    as the Compiler's folder settings do;
  - the file name `<name>.png` filled in: the team's name less the characters a file name
    cannot hold (`f.png` for /f/), or its id when nothing is left. A range writes the same
    names, so a team's picture has one name whichever dialog wrote it;
  - the checkbox "With each preset's settings beside its row", which leaves the file name as
    it is: a member needs one kind of picture, so after a change of mind the new kind replaces
    the old one in the folder. It is unticked at first and remembered as the folder is, shared by both dialogs, since a
    member who wants the settings in a picture wants them in the next one too;
  - the checkbox "Portraits", which starts as the formation bar's Portraits is each time the
    dialog opens. A change here is this picture's alone and is never written back to the
    bar's setting: a member who keeps portraits off and wants them in one picture finds them
    still off afterwards. Its hover: "Draw the players' portraits in the picture. Off, the
    formation's shape is easier to see.";
  - and the checkbox "Without the pitch's grain (smaller file)", unticked by default and
    remembered as the folder is, shared by both dialogs. The grain is noise, which PNG cannot
    compress, so a picture without it is smaller, which matters when a cup's worth is
    shared. Its hover: "Paint the pitch in flat bands, without its grain. The picture looks
    plainer and its file is smaller, which helps when sharing many." (how much smaller is
    measured when the pictures are built; the hover claims no figure).

  Labels and fields sit on one grid, every field starting at one x. A name already in the
  folder shows before Save: the File name box takes the warning fill (the visuals'
  `extreme_bg_color` drawn a quarter toward the theme's warning colour, as General info's name too long
  for its field) and the hover
  `Already in the folder: Save replaces it.`. The folder is looked in when the name or the
  folder changes, never per frame. Save then replaces the file with no question, as the range
  dialog does; the picture is written and a success notice names it
  (`<file> written to <folder>`),
  with an Open folder action.

  **The picture.** The whole picture stands on the theme's panel colour. At its top are the
  team's name in its colour codes' colours, its id and the save's version (a folder of
  pictures from several saves would otherwise not say which game each came from). Then one
  row per preset, labelled "Preset n",
  with "Fluid On" or "Fluid Off" under it in the text colour (PES 2016 on), with or without the
  settings. Each cell is the pitch as the view paints it at its own 320 x 384, the formation's
  name in its corner, with none of the view's states (no drag, corners or join fill, a wider
  name held still at the badge's left), and no Live AATF crosses: most teams of a range have
  no check held, and a team's picture reads the same whichever dialog wrote it.

  The columns are the three formations under their names. A preset with fluid formation off
  draws its Kick-off formation alone, the room beside it empty, unless one of its other two
  has a shape of its own. Then it draws all three, as a fluid preset does, since a team can
  hide formations there and switch Fluid formation on in a match, and the picture is the
  organizers' check (PES 2015, with no switch, draws Kick-off alone). A formation has
  Kick-off's shape when its stored spots pair one to one with Kick-off's, each within 3 on
  both axes, whoever stands on them and whatever position they are labelled with. We compare
  shapes, not whole formations, because some teams hide a copy of Kick-off with a few players
  traded (45 of the 1,276 hidden formations in a PES 2021 cup save), and drawing it would
  show three copies of one shape as if the team hid another. The leeway of 3 covers copies
  with a spot or two nudged (/kfg/'s VGL 27 preset 1, its forwards 2 further up and its two
  CMFs 3 apart sideways), which read as Kick-off's shape on the picture. A real second shape
  moves more: the nearest in the PES 2020 and 2021 cup saves moves five spots by up to 8.
  The other two are drawn
  at 60% opacity over the background (darker on the dark theme, paler on the light, receding
  either way), so they read as unused, perhaps left there forgotten by the manager, rather
  than as a fluid set. A team whose every row draws one formation gets one column and no
  column heads (a lone "Kick-off" would name a switch the team never makes).

  With the settings, a 240 point column at the grid's right lists each preset's settings level
  with its row, in the Tactics editor's order: the Formation settings' offensive then
  defensive half, the Advanced instructions (PES 2017 on). Each target stands on a line of its
  own under its instruction, at the value's x after `↳` (the symbols font's), where on the
  instruction's line after an arrow a name had only the room the instruction left.

  A label is in the text colour and its value strong at 120 points, values named as the
  editor's controls name them, full length. The column holds the widest fixed value
  (Attacking Full-Backs) with a few points to spare, and a target's name longer than that is
  cut with an ellipsis, rather than every picture widened for the few long names (up to 282
  points among the sample saves' players) and left with empty room on the right.

  The team's Automatic settings, which no preset owns, are one line under the grid. The pitch
  painter is one function the view and the picture share, taking the formation it paints.

  **A range of teams.** The Savefile menu's "Save formation pictures for a range of teams…"
  writes one such picture per team whose id lies between two teams picked in combo boxes on
  one row, `Teams`, the first, `to`, the last. It picks them as Multi-team AATF picks its range:
  - the save's teams, each its id and name as Multi-team AATF's pickers show them, the
    save's first and last by default, not typed ids, which a member would have to look up;
  - the right end lists only the teams from the left one on and follows the left one when it
    passes it, so the range is never reversed.

  The row ends in the count ("4 teams"), right-aligned where the folder row's Browse ends.
  Under it stand the folder row with Browse, the one-team dialog's three boxes, and after them
  the file-name line, which names the first team's file whatever the boxes say. Its labels
  and fields sit on one grid. An existing file is replaced, the file-name line saying so.

  The dialog then turns into the run's progress ("Writing 2 of 4: /f/ (718)", a ProgressBar,
  Stop, which keeps the pictures written so far) and then its result ("4 pictures written
  to:", or "Stopped after 2 of 4 pictures, written to:", the folder on the line
  under it, then Open folder and Close). The folder has a line of its own because the dialog
  keeps its width through the run, and a long folder would otherwise break the sentence
  wherever it wraps. The run is the tool's own, so it reports in its view, not the status bar. The teams' portraits are read
  before each picture, as the view reads them, so a cell never shows the placeholder where the
  view shows a face.

  **Drawing the picture.** egui's Painter draws to the screen only, so the picture is painted
  in an egui context of its own that is never shown, by the view's own paint functions (the
  pitch painter among them), at one pixel per point, with the portraits loaded into that
  context as textures. epaint tessellates the frame's shapes into triangles, as it does for
  the screen, and a small rasterizer of our own, the `epaint_raster` lib crate, fills them
  into an `image::RgbaImage`, sampling the textures the frame used (the font atlas and the
  portraits), which is then written as a PNG. The rasterizer is a crate, not a module of the
  tool, so that test builds compile it optimized while the tool's own code stays quick to
  rebuild for each of its mutants: unoptimized, one picture took over a second to
  rasterize, paid again by every mutant whose tests write one. egui's own font code shapes and draws the text from the view's fonts, `↳`
  included, so a picture's text is the view's. We do not draw through a target that both the
  `Painter` and an `RgbaImage` implement: that is a second painter for every shape kind, kept
  in step with the first by hand, and its text would need `ab_glyph`, which egui 0.37 no
  longer uses, so a new dependency. Nor do we crop screenshots: the view would flicker
  through every formation.
- Formation edits participate in undo/redo like everything else.

What the controls write, where the draft and 4ccEditor's tab (`tab_four_dlg_proc`) could differ:

- **An advanced instruction's list** is the version's stored table in its stored order (the
  game's own list), split by side as the game's Game Plan splits it: an Attack combo lists the
  attacking instructions, a Defence combo the defending ones (Swarm the Box, Deep Defensive
  Line, Gegenpress, Tight Marking, Counter Target, and Wing-Back from PES 2018; the Rigged
  Wiki's Tactical pages for PES 2017, 2019 and 2021, Konami's PES 2019 manual counting 9 and
  6; every version's stored table lists the attacking ones first). One list for both would
  offer a slot what the game cannot put there. The side is `pes_savefile`'s (`Instruction`,
  beside `takes_player`), the one place the rule lives.

  Each list is less Tight Marking: it marks an opponent, which a member sets in a match, and
  Edit mode does not offer it (4ccEditor's lists leave it out for that reason). A record that
  holds it, or an instruction of the other side, shows it as the current choice.

  Under a ruleset that allows illegal formations ("Illegal formations" below) the side split
  goes: every combo, Attack and Defence alike, lists every instruction of the version's table
  in stored order, less Tight Marking, since the Whack Patch's Edit mode puts any instruction
  on any slot (an attacking one in a Defence slot, one instruction in all four). The same
  instruction twice is never refused, under any ruleset.

  The target-player pick is enabled only for the instructions that take one of ours, Counter
  Target, Defensive and Anchoring (`pes_savefile`'s `Instruction::takes_player`, the one place
  the rule lives). What a change of instruction does to the target:
  - Picking one of those three from an instruction that takes none sets the target to none
    (255), so a byte the game never read as a target does not show up as one.
  - Picking between two of them keeps the target.
  - Picking an instruction that takes none puts back the target byte the file held when opened
    or last saved (the unsaved-changes baseline), not 255. The game reads no target there and
    writes its own byte (0 under 2,303 of the 2,445 unassigned entries of the maintainer's PES
    2017 save, 255 under 123), so a fixed 255 left a change no row could show after a round
    trip back to the instruction as opened ("No target -> No target").

  Counter Target takes an outfield player, since PES 2019's picker lists the ten outfield
  players only and shows a keeper stored as the target as OFF (`spec/pes_savefile/model.md`
  "What PES 2019's Edit mode shows of a written team"). While its target is being picked, the
  keeper is no candidate: he gets no corner brackets, and a click on him does nothing. A Counter Target whose target is
  the keeper, written by another tool or made the keeper since, shows Unassigned, and the file
  keeps its byte. Defensive and Anchoring offer every starter: what the game offers for those
  two is not measured yet.

  Under an instruction that takes none of ours the disabled target shows no player of ours:
  "An opponent" under a held Tight Marking (its byte is the opposing formation's slot), "No
  target" under the rest (the game reads no target there).
- **Players to join the attack stay packed**: removing one moves the later ones up, as
  4ccEditor's three combos keep them (an empty first entry clears the rest), so the record
  never holds a gap.
- **The goalkeeper's slot is fixed**: its marker is not dragged and its position, X and Y are
  not edited, as 4ccEditor locks them (the game's Edit mode does not move the keeper). Make GK
  swaps the selected starter with the keeper in the starting eleven only; the formation's
  slots stay. On the keeper himself Make GK is disabled, its tooltip "He is the goalkeeper
  already".
- **A preset copy or swap moves the whole preset**, man marking included (4ccEditor's preset
  holds no man marking, so its copy leaves the target's): the game's own copy preset is how
  members bring a match's man marking into a team (DECISIONS 2026-10-12), so the copy carries
  it. A formation copy or swap moves the eleven slots' position, X and Y within the shown
  preset; the starting eleven is the team's and stays.
- **A pitch player dropped on another** swaps the two on the pitch: their two slots exchange
  position, X and Y in the shown formation of the shown preset alone, each player staying in
  his slot, as the game's drag does in Team Sheet/Edit Position (a save written after one
  changed only those two slots of that one formation). The keeper is never a target, his
  slot's position and spot being fixed. The game's other swap, selecting one starter and then
  the other, exchanges the two players in the starting eleven, so it reaches every formation of
  every preset; the editor's is an XI row dropped on another row or on a pitch marker, or a
  pitch marker dropped on an XI row.

  One released on the grass moves to the snapped drop point, his position set by the rule
  below, and one released off the pitch stays where he was. The snap holds an outfielder at y 4
  or above: rows 0 to 3 are the keeper's area alone (no other position's rectangle, below,
  reaches them), and the game keeps a held outfielder at y 4 however low the pointer goes (PES
  2017, checked in game; PES 2016's code tries the spot's neighbour y + 1, then leaves him
  where he was), so a marker dragged below it stands, and lands, on y 4.

  The game also changes the position of a dragged player (an AMF dragged lower becomes a DMF),
  but not by fixed areas of the pitch. The same spot gives different positions depending on
  who is dragged and where his teammates stand (a dragged LMF reads AMF at a spot where a
  dragged CMF reads LMF; the LMF turns CMF about 11.5 short of the nearest CMF, wherever that
  CMF stands), and the area the screen lights while he is held is not where his position
  changes. A rule fitted to scans would guess, and its wrong guesses would set positions
  silently, so the rule is read from the game's code: PES 2016's executable, the last one that
  is not packed, then checked in PES 2021, where it reproduces the four scans and the Select
  Position menu.

  Each position has an area of the pitch, its rectangle in each of PES 2016's two tables (the
  second widens the first to the pitch's edges, x 0 and 104 and y 48), a point inside either
  counting; CF's starts at stored y 40, confirmed in PES 2021. Below, "rectangle" means that
  area. A dropped point offers two positions:
  - the band's default (the first of CB, CMF, SS whose rectangle holds the point);
  - and the first free one of LB, RB, DMF, LMF, RMF, AMF, LWF, RWF, CF, CB, SS holding it,
    where a central position is always free and a wide one (LB, RB, LMF, RMF, LWF, RWF) only
    while no other slot of the formation holds it.

  He keeps his current position when it is one of the two (or the point offers neither);
  otherwise he takes the one his own per-position overall rates higher, the default on a tie.
  So a point inside his position's rectangle does not always keep it: a second LMF dragged
  within LMF's rectangle is offered CMF alone, the other LMF holding the wide one. His
  teammates' spots never enter it. A slot whose roster row has no overalls (an empty slot)
  keeps his position: no overall, no pick.

  The overall is PES 2016's formula on every version, no other version's being read. PES
  2021's differs from it by up to 2 (93 of 201 points read in game differ, 12 of them by 2),
  so where the two candidates' overalls are within 2 the editor's pick can differ from the
  game's.

  The formula is `pes_savefile`'s, on its player model (a player's abilities and positions and
  a position in, the overall out): twenty abilities weighted per position, the position's
  bonus (registered, A, B; C none), and at the registered position, unless it is GK, a blend
  with the first nineteen abilities' mean through a lookup table, clamped to 40-109. The two
  keeper terms are each the mean of a few keeper abilities, and one term is the mean of body
  control and physical contact. PES 2015 stores no clearing, reflexes, coverage or physical
  contact, so its means take the ones it stores rather than counting the missing ones as 0,
  which would sink every PES 2015 keeper (one keeper ability at 0 takes a 70 keeper to the
  floor of 40).

  Its weights, bonuses and lookup are PES 2016's tables, a measurement hand-written by the
  lead. Which ability each weight reads is inferred from its profile (the code reads them
  unnamed), except for three rows the profile left open, which in-game checks settled
  (below). One function serves the drop's rule and the badge's number; the host hands
  `team_widgets` each starter's thirteen per-position overalls in his `RosterRow`, since the
  widgets read no player record.

  PES 2017, the game DBC7 plays, follows both exactly: ten rectangle edges crossed by six
  players dragged in its Lineup/Edit Position (CF's y 40 among them) fall where PES 2016's
  tables put them, and the formula gives every one of 162 overalls read there (27 players,
  nine positions; registered, A, B and C), so its drag is the rule as it stands. The first
  150 could not tell apart which abilities three rows read, so four players were set up
  three times with those abilities far apart and read in game (2026-11-17). Of the readings
  tried (each row reading any of the four abilities, or either pair's mean), one alone gives
  all twelve overalls:
  - the row weighing DMF 12 reads swerve, not kicking power;
  - the row weighing SS 6 reads kicking power, not swerve;
  - the row weighing DMF 13 reads the mean of body control and physical contact, rounded
    down, not body control alone.

  The profile's first reading missed those twelve by up to 7.

  A dragged lineup row is drawn with the point first pressed under the pointer, as the browser
  draws the draft's (egui alone would centre it on the pointer; SE-GUI-65). A lineup row
  released on the grass does nothing, as in the draft: a row moves players between the lists,
  never on the pitch.

  While a dragged starter is held over another, that one carries the selected player's corner
  brackets (`#14fbff`), drawn over everything, and the dragged marker goes to 35% opacity over
  him, so a drag meant only to move a player shows the swap before the release and can be
  steered off it onto the grass. The dragged marker's own spot is never the target: the drop
  hits the marker drawn on top among the others, so the mark and the release always agree.
  A row of the starting eleven or the bench held over a pitch player marks him with the same
  brackets, so the swap shows before the release there too. Where markers overlap, the
  marked one is the top one, which the drop lands on. Unlike a pitch drag's, this mark also
  falls on the keeper, and under a ruleset that allows illegal formations, since a row's
  drop swaps whoever it lands on. A starter's row held over
  his own marker marks no one, since its drop changes nothing.
- **A held starter** moves a whole stored unit at a time (2.8 points across, 6.8 down),
  standing where a release would put him, and the point of his marker first pressed stays
  under the pointer: the press's offset from his badge centre is kept for the whole drag, so
  a press on his portrait or name does not jump his badge onto the pointer.

  At each step his badge shows the position a release there gives him and his overall at it:
  the drop rule above at his spot, from the position he had when picked up, never from the one
  shown a step earlier. So moving him back restores it (a CF dragged down to AMF and back up is
  a CF again, as in PES 2017; ruled from the step before, he passed SS's rows on the way back
  and stayed an SS). Over a teammate the badge shows the teammate's position, which a release
  there gives him (the game's badge does the same). The release writes the spot and that
  position, one undoable edit, and only a release commits one: a CF released as an AMF and
  dragged back up is a CF again where his overall rates CF over SS, while one released in
  SS's rows stays an SS in CF's area, SS being offered there.

  While he is held, the pitch outside the areas of the positions he is rated A or B at is
  darkened to 40% (the turf and its lines; the markers are drawn over it), as the game lights
  it. Each lit area is its position's rectangle in the first table, its edges half a unit out
  from its rows through the spot mapping, a row at the table's edge (x 5 or 99, y 47) reaching
  the canvas' edge. The darkening is painted as the cells the lit edges cut the canvas into,
  each filled once when no lit rectangle holds it, so overlapping rectangles (a band's and a
  smaller area inside it) never darken twice.

  A player rated A or B nowhere (a blank team's placeholder, whose list is all C, his
  registered position included) lights nothing, so the whole pitch is darkened, as PES 2019's
  Edit Position screen shows him. Only a held marker with no ratings at all (an empty roster
  slot, or a host that reads none) darkens nothing.

  These are the PES 2021 screen's edges within 1.5 points but for CF's lower one, which the
  screen draws at y 40.7 where the table's row starts at 40. The editor draws the table's, y
  39.5, where a CF stops being offered, since the screen's own geometry for that edge is not
  read. The lit area says where he is rated, not where his position changes: the rule decides
  that, from every position's area and his overalls.
- **Illegal formations**: a cup that plays a PES 2017 exe patched to keep any formation (the
  Whack Patch; 4cc Autumn 26 and DBC7) lets its members field what the game's own drag cannot
  make, a CB outside his position's area or an LMF up among the forwards. Its ruleset says so
  (`universal.illegal_formations`, `plans/aatf_rules.md`). Under the active ruleset's flag the
  pitch sets a starter's spot and his position apart, as 4ccEditor-1's Tactics tab does (a
  drag sets X and Y alone, `scale_static_proc`'s `WM_MOUSEMOVE` and `WM_LBUTTONUP`; its
  dropdown, `tab_four_dlg_proc`'s `IDC_TACT_PLPOS`, the position alone):
  - A held starter's badge shows his own position and his overall at it at every step on the
    grass, over a teammate too.
  - A release on the grass writes his spot alone, over a teammate as anywhere else: the
    patched game keeps two starters on one spot or a unit apart (worklog cv14g), so a drop on
    a teammate lands beside or on him, with no corner brackets or fading while held there.
    Only that marker-on-marker swap goes: two starters are still exchanged by dropping one XI
    row on the other, or a marker on an XI row, and a bench row dropped on a marker still
    swaps him in, as with the flag off.
  - The snap holds an outfielder anywhere in the stored rows, 0 to 48, the keeper's rows
    included, as 4ccEditor-1's fields allow.
  - The popover's dropdown lists every outfield position, whatever his spot, and its X and Y
    keep his position.

  The keeper's slot stays fixed and Make GK unchanged. The darkening while he is held stays,
  since where he is rated is still worth seeing when his position no longer follows it.

  With the flag off (every other ruleset) the pitch keeps the game's rule above: a member of a
  cup on the stock exe cannot make an illegal formation by accident, which is why the flag is
  the cup's, in its ruleset, and not a setting each member would have to find. Switching the
  ruleset changes nothing stored, only how the next edit behaves; the host hands
  `team_widgets` the flag with the tactics' other inputs, the widgets reading no ruleset.

  The patched game keeps an outfielder below y 4: a save holding CBs at y 0 and y 2, two CMFs
  on one spot and two SSs a unit apart showed them so in Edit mode's Team Sheet, and the save
  the game wrote afterwards held the same values.
- **A starter swapped with a bench player** hands the bench player every set-piece role, the
  joining of the attack and every preset's instruction targets the starter held; the captain
  stays who he was, as in 4ccEditor.

Version quirks (advanced-instruction ranges differ 17 vs 18+) are enforced by the
`pes_savefile` model, not the UI. A `.4cct` imports into any version `TeamToml::apply`'s
version rule admits (`spec/pes_savefile/operations.md` "Team TOML"), not only into 16-18 as
4ccEditor's did.

## `libs/team_widgets`

The tactics editor above, the skill/COM/playstyle pickers of the player view, and the AATF
violations list are not this tool's alone: the [Team creator](team_creator.md) shows the same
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

  A `check-aatf` line is the `aatf_violation` finding (`spec/save_editor.md` "Messages"), its `rule` the name in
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

## Full Player Customization (FPC)

FPC is the 4cc system for fielding **FBMs (Full Body Models)**, custom models that replace
the player's entire body; the system and its presets are specified with `libs/fpc`
([spec](../spec/libs/fpc.md)).

The editor's side of this, ported from `fpc.cpp`, is a per-player toggle and a team-wide
on/off that apply `libs/fpc`'s FPC enable/disable presets (their fields are listed in the
[libs/fpc spec](../spec/libs/fpc.md)). The strip settings that break or bend hiding (inners,
undershorts, taping, the gloves checkbox) are reported by its interference rules in the
Appearance section, not cleared. The same presets serve the
[Compiler's](team_compiler/README.md) per-player-folder `fpc_on`/`fpc_off` marker
files, so the editor's toggle and the compiler's markers cannot drift apart.

- **The hide IDs are a common setting.** Any boots or gloves ID the game has no model for
  hides the body; 55 and 11 are the 4cc convention, not a game fact. So the two IDs are
  common settings (`fpc_hide_boots_id`, `fpc_hide_gloves_id`, defaults 55 and 11; core plan
  "Settings menu"), and `libs/fpc`'s hide preset takes them as an `fpc::HideIds` value rather
  than reading constants.

  The editor's Hide default body, Show default body, Ctrl+I, the Team menu's two entries
  and the classifier (`is_fpc_player`) read the setting, and so do the
  compiler's `fpc_on` marker and its default-ID rule. One setting, not one per tool: a
  compiler writing 60 for a marker and an editor reading only 55 as hidden would show every
  compiled FPC player as "The default body is currently shown".

  A hide ID is valid in the stock band only, boots 1 to 100 and gloves 11 to 100: above 100
  the compiler allocates its per-team blocks (an ID there would be another player's real
  model), and gloves 1 to 10 are the goalkeepers' real gloves. Whether an ID in the band
  exists in a given game is the member's knowledge, as it is for 55 today.

  Changing the setting does not rewrite a save: a player hidden with the old ID reads "The
  default body is currently shown" afterwards, and Show default body leaves his ID alone (it is
  no longer the hide ID); the help says so.

- **A model's own IDs are kept.** The wiki's hide list reads "Boots 55 (or any other
  nonexistent boots ID), or your FBM's custom boots if it uses that", and the compiler keeps a
  `settings.toml`'s own `boots_id` over the marker's (TC-BIN-29). So the editor writes a
  preset's boots or gloves ID only where the record holds 0 or the hide preset's ID, and keeps
  any other: hiding turns 0 into 55 and keeps 627, showing turns 55 into 0 and keeps 627
  (55 standing for the configured hide ID, above).

  4ccEditor's `enable_fpc_invis_for_player` and `disable_fpc_invis_for_player` do the same.
  On PES 15 to 17 they also set the Custom skin when hiding. Hide default body does not,
  since the wiki's full hide sets no skin and the Custom skin is its partial hide's setting
  (both tools' Show default body give such a player the Light skin back, so the two
  converge).
- **Hide and Show, not a checkbox.** A player hidden by his model's own boots ID reads as not
  hidden to `is_fpc_player`, which sees only the save (the hide ID or a custom skin),
  so a checkbox drawn from it would stay unticked after a click and could never show him
  again. The Appearance section draws the classifier's reading ("The default body is currently
  hidden" or "The default body is currently shown") with two actions, Hide default body and
  Show default body. Ctrl+I shows a player the classifier reads as hidden and hides any other,
  and the Team menu's `Hide default body (Enable FPC)` and `Show default body (Disable FPC)`
  are the same two actions over the team. The Player menu has one entry, on Ctrl+I, whose
  label is the one of those two it will do, by the classifier's reading of the selected
  player: `Toggle FPC settings` did not say which way it would go. The brackets name the
  cup's word for it beside the plain one, since a member looks for either.
- **The findings are catalog codes.** `fpc::check`'s codes are rows of the tool's message
  catalog (`fpc_inners_break_hiding`, `fpc_undershorts_break_hiding`, `fpc_taping_shows_pieces`,
  `fpc_gloves_checkbox_winter_gloves`), so the section's text and the help's Messages topic
  are one; they join the spec's Messages table when this phase closes. The fifth,
  `fpc_custom_skin_on_non_fpc`, is no row: the save's classifier counts a custom skin as
  hidden, so the editor never meets it, and only the compiler, which classifies by the
  folder's marker, can.

---

## Read-only aesthetics

A player's aesthetics are owned by the team's export: `settings.toml`, `ingame_face.toml` and
the models decide them. On every engine the Compiler resolves them into an **aesthetics
patch** (format in "Aesthetics patch" of the [Savefile plan](pes_savefile/operations.md)),
and the save editor applies the patch. Hand-editing the same fields here would create the
two-sources problem: the next patch silently overwrites the hand edit, or the hand edit
silently diverges from the DLC.

That holds for a cup whose looks this suite's Compiler builds. A cup whose save is the
looks' home (DBC7: PES 17, compiled with the old tooling) edits them in the save as 4ccEditor
did. So the lock is a setting of the Save editor's section, **"Aesthetics from exports"**
(`aesthetics_from_exports`), **off by default**. Off, every aesthetics path below edits as
4ccEditor's did, with no ownership line and no switch drawn. On, the editor **does not edit
aesthetics** but through the switch:

- The Appearance screen renders its values disabled, with one
  line of explanation ("The team's export owns the aesthetics, so edit its `settings.toml`
  (or its `ingame_face.toml`, for the face, hair and iris), recompile, then apply the patch", and
  a link to the apply action).
- The same lock covers every other aesthetics write path: the team operations that write
  appearance fields (set boots/gloves IDs for everyone, hide/show the team's default body, clear visual
  flags, the FPC toggle), Fix database (it clears the same flags), the aesthetics section of
  Team TOML and legacy squad imports (the section checkbox is disabled, gameplay and tactics
  import as before).

  Copy and Swap stats need no lock: they never move a look, the free-kick motion included. A
  roster drag is not a look's edit: it moves a whole player to another slot, his looks with
  him, and the next patch writes each id's looks from its export.
- **Apply aesthetics patch** is the one aesthetics write open by default:
  1. open a patch;
  2. the version must match the save and the allocation scheme the suite's (refused
     otherwise, save untouched);
  3. the comparator's preview lists every player the patch will change with old → new;
  4. applied through the undo pipeline;
  5. saved only when the user saves.

  A team the save lacks is reported and skipped; the rest applies.

  The panel (the Savefile menu's entry, and the ownership line's link) holds `Open patch…`,
  then the file's name with the teams it writes and their players, and `Apply`. A refusal is
  the CLI's sentence (`<path>: the patch is for PES 2021, the save is PES 2017`) in the error
  colour; each skipped team or player is a warning line (`Team 714 /co/ is not in this save:
  its players are skipped.`).

  The preview is the open save as it stands against the patch applied to a copy of it, laid
  out as the unsaved-changes table: the columns Item, Old value and New value, the item the
  player's display name and the field's label in the views' terms (`TAKUMI · Free kick`), the
  values in monospace, the item's click selecting the player (its tooltip `Click to switch to
  this player`).

  The preview is recomputed when the save changes (an edit once it has settled, an undo,
  another save opened), not frozen at Open. A drag or a text edit in flight keeps the last
  preview drawn, since recomputing it every frame would slow the edit, and Apply recomputes a
  preview so held before it writes, never a list an edit since made stale. So after Apply the
  list is empty and `Applied. The changes stay unsaved until you click Save.` stands in its place until
  the next change or Save, which make it untrue. A patch whose values the save already holds lists nothing and says so, and
  Apply is disabled whenever the list is empty. An undo of the Apply brings the list back.

  Patches apply cleanly in sequence: a midcup patch carries only the teams it recompiled and
  only the fields their compile resolved.
- **Unlock: "Edit aesthetics anyway"**, a switch in the Appearance section, drawn only while the
  setting is on, off at every start of the tool. Turning it on re-enables all the paths above
  for the session, with the note that a later patch might overwrite whatever is edited by hand. The
  note stands at the switch's right, so that nothing under them moves when it shows.

  It exists for the cases the rule does not cover (a team with no export, a cup-night fix when
  recompiling is not an option), and it is a session switch rather than a second setting so
  that a machine set to "Aesthetics from exports" cannot quietly stay unlocked.

  The setting is off by default because the cup the suite serves first (DBC7) keeps its looks
  in the save. Its row in the settings menu carries the tooltip "On when the cup's looks are
  compiled from exports: the save's aesthetics are then read-only, behind Edit aesthetics
  anyway on the Appearance screen."

Gameplay data (stats, skills, positions), team data and tactics are unaffected: they were never
the compiler's, and the savefile builder edits them as before.

---

## Comparator (gameplay + aesthetics)

What exists of this is in `spec/save_editor.md` "Comparator (gameplay + aesthetics)".

The panel over the spec's `diff` report:

- Load a second save (same version); the panel lists per-team, per-player
  differences. The Second save dropdown lists the game's own save of the open save's
  version (`pes_savefile::discover_savefiles`), then the recent saves of that version
  (`recent_files`, newest first), each once and the open save left out, each entry its folder
  and file name (`backups\EDIT00000000 - VGL26`) with its full path in the tooltip; then,
  under a separator, `Browse…`, which opens the file picker for any other file. A save picked
  through it stays in the list while it is picked. The version comes from what each source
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

## Aesthetics transplant

Built after Release 0.1.0 (0.2.0 or later); 0.0.1 and 0.1.0 ship without it.

A team's looks copied from a save into the team's export, the files the Compiler compiles
from, never into a save: aesthetics live in the exports, and a look written into a save is one the
next compile overwrites.

Midcupping's save-to-save transplant is not kept, in the window or on the command line. Its one
remaining use, a team with no export, is served by generating the export from the save
("Interchange formats in the UI", `settings.toml` generation) and editing it there.

- Pick a donor save, then one of its teams by name (a combo that also takes typing).
- The team's roster as checkboxes, one per filled slot, `NN name` (the slot, 01-23, and the
  display name): the roster slot is what identifies a player, as it names his folder in the
  export (its folder name's number, or a root `players.txt`); shirt numbers are free text and
  identify nobody.
- The target is that team's own export in the exports folder, found the way the Compiler
  finds a team's export; each checked slot's player folder in it. Cross-team copies are out of
  scope (a member copies the TOML files by hand). A missing export or a checked slot with no
  folder refuses the whole run before anything is written, naming what is missing.
- Each target folder's `settings.toml` and `ingame_face.toml` are updated in place through
  `toml_edit` (only the keys the donor's look carries are written; comments and every other key
  stay); the keys and values are the ones Generate settings.toml and Generate in-game face
  write for the same player. A missing `settings.toml`, and an `ingame_face.toml` that is only
  the empty marker, are written whole as Generate writes them, comments included. A missing
  `ingame_face.toml` is not created, since the file marks the folder as wearing the in-game
  face, which the save cannot say: a face-model player's folder would lose its face. A donor
  value past its key's range refuses the update of the file holding that key, shown in the
  preview, as Generate refuses its file; a file holding no such value is still updated.
- **Preview before writing**: every file listed with the keys it changes, old → new, so a wrong
  team or slot is visible before it does damage.
- Not under "Read-only aesthetics": writing the export is where a look is meant to change.

---

## Interchange formats in the UI

The formats themselves are specified in the [Savefile plan](pes_savefile/README.md);
the editor exposes them as:

- **Team TOML export/import** per team (the `.4ccs`/`.4cct` successor: complete
  team + tactics + players including full aesthetics and ingame-face data).
  Export writes the command line's `export-toml` text for the selected team, and, as the
  command line does, refuses a destination that is the open save itself (a Team TOML written
  over it would lose it); the same refusal guards the Texport export.

  Import goes onto the team selected in the editor and offers the same section choices as
  4ccEditor's squad load (gameplay / aesthetics / tactics), and applies cross-version
  conversion with a warning list when the file's version differs. The dialog tells a picked
  file's format by its extension, upper or lower case (`CO.TOML` reads as `co.toml` does):
  `.toml` a Team TOML, `.4ccs` a squad file, `.4cct` a tactics file, any other name a
  Texport.

  The window's sentences and labels are in the normal text colour, that of the Skills
  panel's labels, not the weak grey, which read too dark across a whole window of them. The
  weak grey stays on what a table's reader skips past: the slot and place numbers, the arrow
  and the shirt number of `Who gets which record`, and the `(empty slot)` placeholder.

  A picked file that names the team it was exported from (a Team TOML's `[team] id`, a
  Texport's or a `.4cct`'s team) puts a button under the `Import into` line when that team is
  not the target: `Select the team with this file's ID (<id> <name>)`, the save's name for that
  ID, so the label says why the button is there. It has a row of its own because, on the
  line, a long team name pushed the line past the window's width. Its click selects that team's row, as a row
  click of the unsaved changes list does (the selector moved to it unless it reads All teams,
  the filter cleared), so the import goes onto it, and the line then names it. An organizer
  importing a cup's files so lands each on its own team without finding it in the list. On a
  save without that ID the button reads `Select the team with this file's ID (<id>)`,
  disabled, its tooltip `The save has no team <id>`; a file naming no team (a `.4ccs`), or
  naming the target, draws none.

  The sections split the file as the squad load does, so a file that loads with 4ccEditor's
  choices loads the same here (`editor.h` `PlayerImport`, read 2026-10-21):
  - names, shirt names and shirt numbers go with aesthetics (its `PlayerImport` copies them
    under `importAes`), not with gameplay as the comparator's scopes have them, and so do
    nationality, age, every motion and the base-copy flag and id;
  - height, weight and stronger hand go with gameplay.

  Three departures: the squad load copies the free-kick motion with the stats, and here it goes
  with aesthetics, with the other motions, since it is an `[appearance.motion]` key of the
  export's `settings.toml` like them (the aesthetics lock then guards it too); it copies
  star and playing attitude with the stats, which here go with aesthetics, keys of
  `[appearance.presentation]`, since they affect no play; and it copies the edited-player flag
  with the stats, which here goes with aesthetics, beside the names it gates: on PES 2019 a
  stored name shows only with the flag set, so a file's clear flag imported with the stats
  alone would hide the names the target keeps. The file's
  `[team]` keys, which the squad file never carried, split: the name, short name, manager and
  stadium, with their edit flags, go with gameplay; the two team colours, the kit slots and
  the strip flag go with aesthetics, the team's look.

  A shirt number past the target's range (420 on PES 2017, whose field ends at 255) is not a
  refusal: the import writes the range's end and lists the change among its notes, since one
  out-of-range number is no reason to keep the rest of the aesthetics section out.

  A refusal that comes from a chosen section's keys (a team name too long, with gameplay) is
  drawn under the section choices
  with Apply disabled, the choices still drawn, since unticking that section is how the member
  imports the rest. Only a `.4ccs` with more records than the target's roster is refused
  whatever the choices, drawn alone. An import that would change nothing (the team's own file,
  or one applied already) draws Apply disabled and `The team already holds every value of the
  chosen sections.`, as the patch panel's empty list says so, rather than recording an edit
  that changes nothing.

  The section boxes read Stats, Aesthetics and Gameplan, the cup's own words for the gameplay
  and tactics sections (the comparator's Gameplay scope and the command line's `--gameplay`
  split the fields differently and keep their name). Apply ends their row, at its right edge,
  above the notes. Once applied, `Applied <file>. The changes stay unsaved until you click
  Save.` stands under it until the next change or Save; before that no line says so, since
  nothing has changed yet (the patch panel says it after Apply too).

  The warning list draws one heading per note code, saying what happened to what is listed
  under it, with the save's version: `Skipped: the team has no player in these places`,
  `Left out: PES 2020 has no place for these`, `Turned off: PES 2020 lacks these`,
  `Shortened to fit PES 2020` and `Changed to fit PES 2020`, in that order, from a whole
  player skipped to a value changed. The last says Changed, not Lowered, because a value the
  version lacks can be replaced by a higher one: on PES 2021, the skin White (0) becomes Light (1).
  The code's text from the catalog (its when and its
  effect, the Messages topic's words, written for any team file rather than for
  `import-toml`) is the heading's tooltip, not a paragraph: drawn above each code's groups,
  it read as a note on the group before it, and repeated what the heading and its groups
  say. The code's groups stand indented under its heading.

  A group is one key in words (its last part as the views name it: a stat at the save's
  version, a skill by its card name, a motion, an edit flag and a preset's instructions with
  what they belong to: `Manager ID`, `Tight Possession`, `Dribbling motion`,
  `Preset 1 attacking instructions`) with its number of players. It lists each player's place,
  name and what the note carries (an instruction's or a style's name, a changed value's
  `19 → 0`, a text value as the views spell it, `Custom → Light`, never with its TOML
  quotes, and a shortened name as the game will show it, `→ PARTY HA`). A team key's group lists nothing, its notes' details following its subject on
  its one line (`Preset 1 attacking instructions: Wing-Back`, spelled as the tactics picker
  spells it), since a tactics key's note is
  the only place the instruction it writes off is named (the drafts' `ixWarningGroups`).

  An edit flag a team file of another version holds and the save's version lacks is left out,
  and noted only when it is set: a flag set to false marks nothing as
  edited, so leaving it out loses nothing. This covers a player's base copy flag, which
  only PES 2015 to 2018 saves store, and the team's strip and stadium flags.

  The console's line, with its code and key path
  (`Warning import_key_not_in_version (path=players.03.positions.stronger_hand)`), is the CLI's form, not
  the dialog's words.
- **Legacy import**: `.4ccs` and `.4cct` open through the same import dialog,
  read-only. A squad file goes back onto the team it was exported from: a player who copies
  no one's face holds his own id, which carries that team's number, and the import takes the
  ids as they are. Imported onto another team, those players would copy the source team's
  faces, as with 4ccEditor's import, but no cup imports a squad file that way.
- **Picking the file**: the import's file dialog has two filters, "Team files" (`.toml`,
  `.4ccs`, `.4cct`, `.ted`) and "All files", and opens on the first. On a PES 2015-2017 save
  "All files" comes first, since those games name a Texport `TEXPORT0000000N`, with no
  extension, and "Team files" hid it until the member switched filters. On PES 2018-2021,
  whose Texports are `.ted`, "Team files" comes first.

  Not a pattern for files without an extension: Windows' dialog matches nothing with `*.` and
  shows a filter's patterns in its name (measured 2026-10-30), and a `TEXPORT*` pattern is not
  something `rfd`'s filters, extensions alone, can say. The save files beside a Texport then
  show too; one picked by mistake is refused with the panel's sentence (`<name>: the
  container's description is not "Team Export Data" (a save's is "Edit Data")`), nothing
  changed.
- **Texport import/export** (export is new; PES itself can import the file). The cup events
  take a team's tactics as a Texport until they accept Team TOML files, so both exports
  stay.

  Export writes PES 17-21 files from `Texport::new`'s templates and the open save
  (`plans/pes_savefile/operations.md` "Texport (read + write)"). On a PES 2015-2016 save it
  is disabled, its tooltip saying `The editor cannot write a PES 2015 or 2016 Texport`.

  A Team TOML's Save dialog suggests the team's name less its slashes (`/f/` gives
  `f.toml`; a name in another script stays, `きらら.toml`), a file a member recognizes in a
  folder, where `<id>.toml` made them look the ID up. A name left empty, or holding a
  character a file name cannot hold (`\ / : * ? " < > |`), gives way to the short name, and
  that one, failing the same, to the ID. The command line's `export-toml` writes where
  `--out` says and its `--all` keeps `<id>.toml`, which sorts as the teams list does.

  A Texport's Save dialog suggests `<short name>.ted` on 18-21. On 17 it suggests the name the game
  reads from the save's folder: `TEXPORT` and an eight-digit hexadecimal number in upper
  case, no extension (`TEXPORT0000000A` follows `TEXPORT00000009`; real cup folders hold
  `TEXPORT0000000D` and `TEXPORT00000013`), the first number from `00000000` that folder
  lacks, so the dialog opens on a name that writes over nothing. A decimal count would suggest
  `TEXPORT00000010` after `00000009`, a name the game reads as number 16.

  The game's own import, measured on PES 2017 and PES 2019, differs in two ways the panel keeps:
  - the game offers only the Texport's own team as the target, where the panel imports onto
    the selected team;
  - and the game writes into the save the team name a team bin in the DLC (a binary file the
    game loads from a CPK in its download folder) gives the target's id, whatever the file and
    the save named the team, where the panel writes the file's. On PES 2017, `/gsg/` imported
    onto a team the save names `/fgog/` and the bin `VGL 17` leaves `VGL 17`. On PES 2019,
    `/z/` imported onto a team the save names `/q/` and the bin `/a/` leaves `/a/`, and clears
    the team's "name edited" flag.

  So organizers retype each name (`/gsg/`) after importing the cup's Texports in game; PES 2015,
  2016, 2018, 2020 and 2021 likely do the same, unconfirmed (worklog 8.9k5 k5g). Editing that bin, which
  would spare them, is future work with no plan yet.
- **Aesthetics patch apply**: see "Read-only aesthetics"; the patch is written by the
  Compiler, never by the editor.
- **`settings.toml` generation**: per player folder, for migrating a team to the
  [Compiler](team_compiler/README.md)'s compile-time aesthetics (written to the savefile
  through the aesthetics patch). Uses the shared authorable `PlayerSettings` subset;
  boots/gloves IDs are emitted only when they name a stock model (1 to 100), since custom IDs
  are compiler-assigned from models/links, not export settings. Full Team TOML remains a
  full-fidelity save interchange.

  Name handling: the editor generates without a folder, so it writes the save's strings
  (`name = true` is the Export upgrader's rule). In particular a name carrying colour codes
  is always emitted as the explicit string, so the next compile preserves the codes.

  The face, hair and iris keys are not in it. A second action, **Generate in-game face**,
  writes them into the folder's `ingame_face.toml`, since the save cannot say which players
  wear the in-game face: the cup keeps every "modified face" flag off, the game choosing the
  face folder whenever one exists for the id (`spec/aesthetics_export/player_folders.md`
  "`ingame_face` marker"), so the member who knows the folder picks (SE-GUI-33, 34).

  Both are Player-menu items on the selected player, each a dialog with the folder (typed or
  picked, never guessed: the save does not know which export or folder name a player has), the
  file's text as it will be written, and Write. A `settings.toml` already in the folder is
  updated in place (`update_toml`: its comments and layout kept, the values the record's, a
  `star_rating` with a minus kept when the record holds its number),
  since user-facing TOML is edited, never regenerated. `ingame_face.toml` is written whole,
  its values all the record's and its comments the template's, so there is nothing of the
  member's to keep. A `settings.toml` there that does not parse is shown as the error and
  nothing is written, rather than replaced by the template. A value the record holds past
  its key's widest range (a PES 16 cup save's `goal_celebration_2` 183) refuses only the
  file that holds the key, shown as that dialog's error; the other file is generated as
  usual, since a value it does not hold cannot make it wrong.

---

## Configurable AATF rules

What exists of this is in `spec/save_editor.md` "Configurable AATF rules".

What this editor adds on top of the lib:

- **`check-aatf --rules` takes an embedded ruleset too.** `--rules dbc7` checks against the
  embedded DBC7 ruleset, by the stem the `aatf_ruleset` setting already stores: a value naming
  an existing file is that file, else an embedded ruleset's stem is that ruleset, else the
  value is refused (exit 2) with the embedded stems listed. Without it a check against a
  built-in ruleset had to go through the settings file or a copy of the ruleset written out
  (DBC7's organizer, checking the DBC6 save, 2026-10-31).
- **Multi-team AATF's dialog is 900 points wide and its rows wrap.** At 640, the width every
  other dialog keeps, a row's sentence ran past the list and was cut off (a `BracketQuota` row
  of the GigaHeight system, and a height row's players). 900 is as wide as the window's
  960-point minimum leaves room for; the list is the dialog's content width (874), and every
  row, a sentence as a height row's players, wraps under its own column, the rule's name
  keeping its own.
- **Multi-team AATF counts the teams under each system.** One line above the list, and the
  same line first in its copied text, gives how many of the checked teams were read under
  each medal system and each height system of the ruleset, so an organizer sees a cup's mix
  without counting. The systems come in the ruleset's order, a system no team was read under
  left out, the two kinds after each other with a ` · ` between them (DBC6's 47 teams under
  DBC7: "Medal systems: GGG 4, GGSS 21, GSSSS 20, SSSSSS 1 · Height systems: Height 8,
  Manlet 14, Universal 11, GigaHeight 14"; team 868 matches no medal system and counts toward
  none).

  One line rather than one per kind: the list below is what the dialog is for, and the counts
  fit the dialog's width. The check reports the systems each team was read under (`aatf`'s
  team result), not the list's rows, which name a system only when something is off. A kind
  with one system or none is left out (the official ruleset, with no medal systems, shows
  its Green and Red counts alone), and with neither kind the line is gone. Draft:
  `save_editor.js` `multiAatfCounts`; scenario SE-GUI-51.
- **Multi-team AATF's range starts on one team, never reverses, and is checked once it
  rests**: built (`spec/save_editor.md` "Multi-team AATF"). The pictures' range below pairs
  its ends the same way, keeping the whole save as its default, since its run starts only on
  Save pictures.
- **The ruleset dropdown** (`spec/save_editor.md` "Configurable AATF rules" for what is
  built): the wheel over the closed combo (`core/gui.md` "The wheel over a value") steps the
  rulesets alone, never running `Import rules file…`, which is a command rather than a value.
- **Quick actions.** Under the player list, in two columns (the draft's `quickActions`):
  - one button per tier of the active ruleset, the medal tiers on the left and the others on
    the right, each in its order ("Editing UI": Make Gold / Silver / Bronze, then Goalkeeper /
    Regular under the official one), each `aatf::apply_tier` on the selected player as one
    undoable edit;
  - then Set stats with its number, the Player menu's Set all stats in one click (40 to 99).

  An `apply_tier` that fails (`CheckError`) leaves the player as he was and shows the error in
  the refusal dialog.
- **Live AATF.** A toolbar toggle, off by default and remembered in the tool's settings
  (`live_aatf`), for a member who has built the team and is now making it legal.

  On, a panel docked at the bottom of the view lists the violations of the team the view is
  editing (the selected row's team, else the selector's), errors first:
  - the team's own first under `Team-wide issues` (a formation or a tier count is the team's
    first concern, ahead of any one player's; every list of a team's issues, Multi-team AATF's
    and its copied text included, puts them first);
  - then grouped per player under a line naming him;
  - then, while **Show suggestions** is on, under a `Suggestions` heading, the team's unused
    allowances (`Unused` rows, `only 4 of 5 cards used`).

  A player's row tooltip is `Click to switch to this player`. A `Fielded position` row's is
  `Click to show him on the team's pitch` (its click opens his team's row on the preset it
  names, the cross on his marker: the issue is where he stands in the tactics, not his
  record). A team-wide row has none (it selects nothing, and its group's heading already says
  what it is).

  Show suggestions is a checkbox right of the toggle, drawn only while Live AATF is on, off by
  default and remembered (`live_suggestions`). On, the check asks for the suggestions, so a
  player whose list mark is blue has his reason in the dock. Off, no blue mark is drawn
  anywhere: a suggestion is no failure, and most players of a cup team have an allowance
  unused (in the PES 17 sample under the official rules, most of the two checked teams'
  players, for their free tricks), so unasked they would tint the whole list.

  In each of the two parts (the violations, then the suggestions) the players' groups stand in
  two columns, the starting eleven's on the left and the bench's on the right, each in
  roster-slot order, and the team's own rows span both columns above them: a player's rows are
  short and the dock spans the view's width, so one column left most of it empty. Multi-team
  AATF keeps one column: its report reads team by team, and its rows were just widened to read
  whole.

  A row under the pointer, here, in Multi-team AATF and in the comparator, is outlined in the
  hovered widget's stroke (1 point, gray 150 in the dark theme), never filled. A fill under a
  row's coloured words left an error's red rule name at 2.4:1 on egui's hover grey (1.9:1 on
  the selection blue the draft had), where the outline leaves it the 5:1 it has at rest.

  **Copy to clipboard**, Multi-team AATF's button, stands left of the dock's pop-out icon and,
  in the window, under its close button at the count line's right end. It writes the list as
  it shows, as Multi-team AATF's copy words a team: a line naming the ruleset as that copy
  does, the team and its error and warning counts, then the team's groups, then under
  `Suggestions` the suggestions while Show suggestions is on (a member who wants them out
  switches them off). A team that passes reads `All clean` there, as the list does.

  The button is never greyed out: before a list is held it copies the line the panel shows
  (`Checking <team>…`, or `No team is open.`), and after a failed check its message as the
  list words it. A notice `Live AATF list of <id> <name> copied.` says the copy was done
  (`Live AATF list copied.` with no team open).

  **Its own window**: the pop-out icon at the header's right end (the icon font's arrow out of
  a square, U+E5DE, Phosphor's arrow-square-out; tooltip
  `Open Live AATF in a window of its own`) moves the list into an `egui::Window` over the
  view, and the dock is gone until it comes back.

  Right of the icon, in the corner the window's close button holds in the window, the dock
  has a close button of its own, drawn as egui draws a window's (the same cross, size and
  stroke) and spaced from the icon as the window's is from its dock icon, with the same
  tooltip and effect: `Turn Live AATF off`, as the toolbar toggle does. It is one way to put
  the list away wherever it stands, where the dock alone had none but the toolbar's toggle, a
  long way from it. The dock's chevron only collapses it.

  The window's title is `Live AATF`, its title bar holding left of the close button the dock
  icon (the arrow into a square, U+E5DF, Phosphor's arrow-square-in; `Put Live AATF back in
  its panel`), which puts the list back, while the close button (`Turn Live AATF off`) turns
  Live AATF off as the toolbar toggle does. Under the title stand the dock's count line and
  checking mark, then the same rows in the same well, the players' groups in one column in
  roster order as Multi-team AATF lists them. The rule's column is 140 points (the longest
  rule name, `Weak Foot Accuracy`, draws about 114) where the dock's is 190: the window first
  opens 460 × 360 at the view's bottom right, where the dock stood and away from the floating
  panels' top-right spot, narrower than the dock, so two columns would wrap every sentence.

  It is moved by its title and resized from its edges, as the floating panels are, and
  remembered between sessions as in the window or in the dock (`live_window`, a tool setting
  beside `live_aatf`), so turning Live AATF on again opens it where it was. A member keeps it
  open beside the player and the tactics they are fixing. An embedded window, not one of the
  desktop's own (egui's viewports): it needs no second native window, moves with Studio's, and
  works wherever Studio does. A native window comes after 0.0.2 (worklog), without
  always-on-top, which is desktop-wide, so a member just moves it off the main window.

  The header reads `N issues · <ruleset>`, counting errors and warnings, or
  `<team> passes <ruleset> with no issues.` once neither is left, the list then reading
  `All clean` (Multi-team AATF's word) above any suggestions. Clicking a row selects that
  player (a `FieldedNotA` row selects his team's row instead, the named preset shown on the
  first of its formations that carries the cross, since the pitch its mark is on is the team
  view's).

  The team is re-checked after every edit to it, undo and redo included, and when another team
  is opened, so the list shrinks as the member fixes it. One team's check takes about 56 ms in
  a release build, nearly all of it the script's own work (`spec/aatf_rules.md` "The host"),
  more than a frame. So it runs on a worker, on the ruleset the window loaded, once the edit
  settles (a drag released, a field committed), and the list keeps the previous result, marked
  as checking, until the new one arrives. A result checked under another ruleset than the
  active one is dropped instead (the list reads as before any result), since its rows word
  findings the active ruleset never produced.

  The panel is the log panel widget's frame (its chevron collapses it to the header, its
  divider resizes it), its rows in the log's well (the extreme fill, the stroke, 6 × 2 points
  of margin), the body 150 points high when the panel first opens (the drafts'
  `LIVE.height`): lower than the log's 180, since the views above it need the height more
  than a compile's output does. At the bottom, not at a side: the player list holds the left
  and the views need their width (the player view's three columns), and a bottom strip is
  where the Compiler's log already sits.

  The toggle is drawn as a button, framed, its label a play sign (`▶`, U+25B6, from the
  suite's symbols font the marks' glyphs come from) then `Live AATF` whether on or off, filled
  in the accent colour when on: the fill says on, and a check mark beside the label read as on
  even while it was off. egui's toggle value is a selectable label, which off reads as a label
  beside the menus, and the toggle is how a manager finds the check at all.

  While it is on, its result also marks the editor itself, so a manager sees what to fix
  where they fix it:
  - **The player list** marks each listed player of the checked team, at the row's right end
    after its unsaved-changes dot:
    - a cross (`✖`, U+2716) in the error colour on a player with an Error-severity row;
    - else a check mark (`✔`, U+2714; warnings and suggestions are not failures, as
      `check-aatf`'s exit code counts them), in the warning amber when one of his rows is a
      Warning, in the link blue when his rows are suggestions alone, in the success colour
      when he has none.

    Both glyphs are the suite's symbols font's. Its tooltip is the player's rows as the dock
    counts them, a zero count left out (`2 errors, 1 warning`, `1 suggestion`), and
    `No issues` when he has none. Players of other teams, with All teams picked, carry none: they
    are not checked. The team's own rows (no slot) mark the team's row the same way.
  - **The field a row is about** gets a mark when its player is selected (the pitch's, when
    his team's row is: the pitch is the team view's), for the highest severity among its
    rows:
    - a cross (`✖`) in the error colour for an Error,
    - a warning sign (`⚠`, U+26A0) in the warning amber for a Warning,
    - a circled i (`ⓘ`, U+24D8) in the link blue for suggestions alone.

    All three are the symbols font's (`ⓘ` drawn for it in the warning sign's stroke and
    height, so the two read as one family; a plain `!` and `i` were too slight to see). Not
    the list's check marks: on a field a check would read as "this field passes", which a
    field with a row does not. Every mark is drawn in an 11-point box, the widest glyph's (the
    warning sign, 10.6 at 12.5), its glyph centred, so a column's marks line up by their
    centres.

    The mark's box stands left of the field's label, 2 points from its text, drawn outside the
    label's box over the margin before it, so no label moves or wraps (after the label, the
    Registered position and `Weak Foot: Usage` labels wrapped to a second line) and the marks
    of a column of labels line up whatever the labels' lengths:
    - General info's and Main stats' labels;
    - an ability stat's at its label cell's left edge instead (over the cell's padding), where
      the column's left-aligned labels start, so the stats' marks share one column.

    A row about a panel as a whole marks the panel's header. On Playable positions, the
    Tricks or Free cards panel and COM playing styles, the mark stands 2 points right of the
    title's text: a title stands 7 inside its frame, so a mark left of it would fall on the
    frame line, and in the first column past the pane's edge.

    On Skills, the Cards used badge has no mark of its own: its rows and the skills' share one
    mark (the highest severity of both, both in its tooltip). It stands after the header's
    last item, 8 points after it as the row's next item would stand, since right of the title
    it would overlap the badge, and before the badge it would shift the badge whenever it
    showed. The first column's label marks stand in the room the panels' inset leaves before
    the labels ("The player view").

    The fields:
    - the Height box for `Height`;
    - the Age, Weight, Form, Injury resistance and weak foot fields for theirs;
    - the stat for `Stat`;
    - the name for `NameColor`;
    - the registered position for `RegisteredNotA` and `PositionRange`;
    - the positions grid for `BRating`, `GkSecondA` and `APositions`;
    - the player's spot on the named preset's Tactics pitch for `FieldedNotA`. It is drawn
      while the team view shows that preset, on each formation the preset fields that puts
      him at the violation's `position`: a fluid preset fields all three, and its others may
      field him legally; a preset not fluid fields its kick-off one alone, so its other two
      carry no cross. It is an X over his whole portrait, its two strokes in the severity's
      colour inside a thin black outline that keeps it seen over a red portrait, where a
      field's glyph beside the badge was barely seen, and painted after every marker, since a
      marker drawn later can cover his portrait with its own;
    - the playing style for `PlayingStyleRange`;
    - the skills for `SkillCardCap`;
    - the COM styles for `ComStyleCap`;
    - the skills or the COM styles for `RequiredCard` by its card's kind;
    - the Skills header for `Cards` and `MinCards` (the Cards used badge's), which no one
      field causes: `Cards`' budget counts every card kind and the extra A positions,
      `MinCards`' count the non-free skills and the extra A positions;
    - and for a suggestion (`Unused`), the field of its allowance: the Skills header for the
      cards, the positions grid for the A positions, the `Weak Foot: Usage` box for the weak
      foot's usage and the `Accuracy` box for its accuracy (the rules file's `weak_foot` word
      reports the two as rows of their own), the Injury resistance field, the Height field for
      the height (a player below his `up_to` bracket's top could be taller), the COM styles
      for `com`, the Tricks or Free cards panel for the tricks and the free cards, and the
      skills for any other card group.

    A field several rows are about carries one mark, its tooltip their lines as the dock shows
    them, one per line. One function maps a kind to its field, a match with an arm per kind (a
    new kind does not compile past it). The kinds about no single field (`NoTier`,
    `StatTotal`, `Special`, `Custom`, `RosterOrder`) mark the player's row alone, and the
    team-level ones the team's. A field the view does not show (the Appearance section closed,
    another preset's pitch) carries its mark when shown.
  - While a check is in flight the marks keep the previous result, as the list does, and
    like it drop a result checked under another ruleset. A check that fails (a script error
    in the rules file) clears every mark: the dock shows the failure, and a mark from an older
    result would claim a check that no longer ran.

---

## Build order and verification

The build is split across three phases (see the
[core plan](core/development_plan.md#development-plan)):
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

The draft is the third arrangement (step 0.0.1s, "Editing UI"): no tabs, a team row per team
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

---

## Acceptance

What exists of this is in `spec/save_editor.md` "Acceptance", whose rules (format, the fixture
saves, a team or player named by its id in them) these scenarios follow; IDs continue the
spec's numbering.

**Phase 8 scope.** Phase 8 delivers the view and the `session/` wiring only it drives (undo,
selection, recent files, the FPC toggle, AATF quick actions), in the five slices of "Build
order and verification".

What a scenario observes is:
- what a frame draws, through the headless harness (the frame's AccessKit nodes, a click or a
  drag as pointer frames, keyboard shortcuts as key events; a color, which no AccessKit node
  carries, is read back from the view state the frame paints from);
- the file written by Save;
- and the session's model.

`manual` marks only what needs a display, a native dialog or a running game. "The save" is
the fixture save of the version named, PES 21 unless the scenario says otherwise, copied under
the test's own folder; save discovery is pointed at a Documents folder under that folder,
never the developer's.

An operation's outcome in the file is its own specification's where one exists (a patch's,
`SE-PAT`; a tier's values, `spec/aatf_rules.md` `apply_tier`; a Team TOML's, the CLI's
export); these scenarios observe that the view reaches the same operation and shows its
result. The operations with no command, which the spec's Phase 5 scope left to the view (the
quick actions, the player and team operations, the tactics copies, the Texport and legacy
imports, generation), get theirs here.

```
SE-GUI-01  GIVEN the save
           WHEN it is opened from the view (Open, or its entry in the discovered-saves list)
           THEN the team selector lists its teams and All teams, the player list shows each player's
                place in the roster, position and name with the name's color codes rendered as colors under
                its team's row, and the player view's first line is the selected player's id
                and name, its color codes rendered as colors, over his General info fields
SE-GUI-02  GIVEN the PES 17 save open on team 701
           WHEN a name, shirt name or id of a player of another team is typed in the filter box
           THEN the list shows the matching players across all teams, matched on the
                color-code-free display name, and selecting one shows him
SE-GUI-102 GIVEN the PES 2021 save open on All teams
           WHEN `820` is typed in the filter box
           THEN the list holds team 820's row and its whole squad, and no player of another
                team (not 74820, not 78201); WHEN `8200` is typed THEN team 820's row and its
                players 01 to 09; WHEN `82005` is typed THEN team 820's row and its player 05
                alone; WHEN `2001` is typed THEN no row for player 72001 or 82001
SE-GUI-46  GIVEN the PES 17 save open on team 701, All teams picked in the team selector
           WHEN part of team 718's name that none of its players' names, shirt names or ids
                holds is typed in the filter box
           THEN team 718's row heads every one of its players; WHEN that row is double-clicked
                THEN the selector shows team 718, the filter box is empty, the list holds team
                718 alone and its row is selected; a team row's tooltip reads `Double-click to
                filter to this team`
SE-GUI-03  GIVEN the save open
           WHEN a player's ability value is edited in the player view
           THEN his list entry carries the unsaved-changes dot, the file is unchanged until Save
                (Ctrl+S or the File menu's Save), and after Save the reopened file holds the
                value with the dot gone
SE-GUI-04  GIVEN two edits made in order
           WHEN Undo is invoked (the Edit menu's Undo or Ctrl+Z), then Redo (its Redo or
                Ctrl+Y)
           THEN the second edit's field returns to its earlier value and the first's stays,
                then the second is reapplied; the file changes only on Save; GIVEN nothing
                to undo THEN the Edit menu's Undo is disabled, and its Redo with nothing to
                redo
SE-GUI-05  GIVEN the save open with unsaved changes
           WHEN the window is closed, or another save opened
           THEN a prompt offers to save, discard or cancel over a table of the changes, one
                row per changed field (GIVEN a player's Height and Speed edited and a third
                field edited then undone THEN two rows, each naming him and the field with its
                old and new value as the view shows them); cancel leaves the session as it
                was; save writes the edits to the open file, then closes or opens the other
                save; discard closes or opens it and the open file is unchanged; GIVEN the
                Compiler's view active when the window is closed THEN the close waits,
                the Save editor becomes the active view and shows the same prompt;
                GIVEN the write behind Save refused THEN the prompt stays up and the save
                unsaved, the refusal's dialog over the prompt, its OK clickable;
                the prompt holds its heading, the table and the three answers, no other
                line; the players' rows come first, a player on no cup team's roster
                after the others and those in ID order, then the teams' rows; a colour's
                old and new values each draw their swatch before their numbers; a row's item
                takes no click; GIVEN a 52-letter name's row THEN that row is one line
                and the prompt at least as wide; GIVEN a 150-letter name's row THEN the
                prompt is nine tenths of the window wide and the table scrolls sideways
SE-GUI-73  GIVEN the save open and team 701's player on slot 04 dragged onto slot 07
           WHEN the unsaved changes list or the close prompt is opened
           THEN the move is one row, item team 701's name, label `Player order`, its old value
                the slots 04 to 07 with the players the file has on them and its new value
                the same slots with the players now on them, one slot per line and the
                row as high as its slots, and no player has a row;
                GIVEN the moved player's Height then edited THEN the list holds that row
                and his one Height row, old and new values his own; GIVEN both undone THEN
                the list is empty; GIVEN a player's Height edited, then that player dragged
                to another slot, then the drag undone THEN the list holds the Height row
                alone, under the player it was edited on;
                GIVEN a second, separate pair of the team swapped THEN the list holds two
                `Player order` rows; GIVEN the save written THEN the list is empty and a
                later move's row compares against the written order
SE-GUI-74  GIVEN the unsaved changes list open with a player's Height row, a team's Support
           range row and a `Player order` row
           WHEN the X at the end of the Height row is clicked
           THEN the player's Height is the file's again, the list stays open without that
                row, and one Undo sets the Height back to the edited value; the same for the
                Support range row; GIVEN the X of the `Player order` row clicked THEN every
                player of that group is back on his place in the file, an edit made on one of
                them after the move still his; GIVEN the
                last row's X clicked THEN the list closes and the save is clean; GIVEN a
                row wider than the list, the list scrolled sideways to its end THEN every
                X stands where it stood, at the list's right edge; every X is drawn in the
                error red, centred under the header row's `Undo`, in the list and the close
                prompt alike, with a frameless button's hover fill behind it under the
                pointer and none otherwise; GIVEN the close prompt open over the same three
                rows WHEN the
                Height row's X is clicked THEN the prompt stays open over the other two,
                its items take no click, and Cancel then Undo sets the Height back to the
                edited value; GIVEN the prompt's last row's X clicked THEN the prompt goes
                on as for a clean save: the window closes, or the other save opens, and
                the file is unchanged
SE-GUI-43  GIVEN the save open with a player's Height and Speed edited and team 701's colour 1
           edited
           WHEN the toolbar's `• unsaved changes` is clicked
           THEN a popup under it lists SE-GUI-05's table (three rows: the two fields named
                with the player, old and new values as the view shows them, and the colour
                whose old and new values each draw their swatch before their numbers) and none of
                the prompt's save, discard and cancel; a click outside it, Esc, a second click
                on the label or another edit closes it; GIVEN the Edit menu's Undo chosen
                THEN it closes and a click on the label reopens it two rows long; a thin
                line parts each row from the next; GIVEN the Height row's item clicked THEN
                the player view shows that player and the list stays open; GIVEN the colour
                row's item clicked THEN the team view shows team 701; GIVEN the pointer over the label THEN it is the pointing
                hand, the tooltip `Lists the changes since the save was opened or last
                saved`; GIVEN team 701's 23 players' heights edited THEN the popup's rows stop
                at 240 points and scroll; GIVEN a 52-letter name whose row is wider than
                the room right of the label THEN the popup is as wide as that row, its right
                edge 8 points inside the window's and its left edge left of the label, and
                nothing scrolls sideways; GIVEN the window narrower than that row THEN the
                popup spans the window less 8 points at each side and its table scrolls
                sideways
SE-GUI-06  GIVEN a PES 17 save
           WHEN the player view is drawn, its Appearance section open
           THEN the stronger hand control (General info) and the star and playing attitude
                controls (Appearance's Presentation group) are disabled with a tooltip naming the
                first version that has them, in the same place as on a PES 21 save, where they
                are enabled; GIVEN a PES 21 save, the aesthetics editable THEN Copy from ID's
                Base copy flag is disabled in place, its tooltip `PES 15 to 18 only`
SE-GUI-07  GIVEN the save open with "Aesthetics from exports" on
           WHEN the Appearance screen is drawn
           THEN its values, the Presentation group's included, are disabled with the line
                saying the team's export owns them and the patch step; WHEN "Edit aesthetics anyway" is switched on THEN they are editable, and the
                switch is off again at the next start of the tool
SE-GUI-08  GIVEN the save open on a team
           WHEN player 02 is dragged above player 01 in the list
           THEN the list shows the new order, and after Save slot 01 still holds player
                `team id × 100 + 01`, whose record (name, stats, appearance but the face and
                hair) is the one player 02 had, and the other way round; the roster's ids and shirt numbers are as they
                were, and the AATF check reports no `RosterOrder` error for the team; GIVEN
                All teams picked THEN the same drag has the same outcome, and WHEN player 02 is
                dropped on a row of the next team instead THEN nothing moves; WHEN the drag is
                undone, then redone, or put back with the X on its `Player order` row THEN
                the moved player stays selected, in whichever slot the step puts him; GIVEN
                players selected together when the step runs THEN each of them stays
                selected, in whichever slot the step puts him
SE-GUI-09  GIVEN the official ruleset active
           WHEN Make Gold is clicked on a player
           THEN his fields hold the Gold tier's values as `aatf::apply_tier` sets them
                (`spec/aatf_rules.md`), as one undoable edit, and check-aatf then reports no
                violation of the Gold tier's targets for him; GIVEN the VTL11 ruleset active
                (bundled, `aatf/rulesets/vtl11.rhai`) THEN the quick actions are Make Gold,
                Silver, Regular and Buffed in that order, no Bronze or Goalkeeper, and Make
                Silver sets VTL11's Silver values (rate 89, not the official 92); WHEN 85 is
                typed into Set stats' number and Set stats clicked THEN every ability stat the
                version has reads 85 and weak foot, form and injury resistance are unchanged,
                as one undoable edit, and a typed 120 settles at 99 (the number is 40 to 99)
SE-GUI-10  GIVEN the save open and a team's row clicked
           WHEN the team view is drawn
           THEN its title is the team's ID and name, then come its name, short name and
                colors, the manager and stadium IDs and a `Kit slots…` button, the slots
                themselves left to its dialog; WHEN `ltz` is typed as the short name THEN the
                team holds LTZ, one undoable edit; WHEN its name, a color or the manager ID
                is edited and the save saved THEN the reopened file holds the values;
                GIVEN #FF8000 picked as color 1 THEN the
                reopened team's color 1 is (63, 32, 0) and the team view shows it as
                `63 32  0`, its row's first swatch that color; GIVEN a color stored as (32,
                20, 30) THEN its picker's R, G and B fields read 32, 20 and 30; WHEN 33 is
                typed in its R field THEN the stored red is 33, the other two unchanged
SE-GUI-11  GIVEN a player without FPC, his Appearance section open, and the aesthetics
                editable (the setting off, or on with "Edit aesthetics anyway" switched on)
           WHEN Ctrl+I, or Hide default body, is used
           THEN his record carries the hide preset's values and the Appearance section reads
                "The default body is currently hidden"; Ctrl+I again, or Show default body, gives him the show preset's; GIVEN a player
                whose boots ID is 627 THEN hiding keeps 627; Hide default body (Enable FPC) applies the
                hide preset to every player of the team; a strip setting that breaks hiding is
                listed in the Appearance section as an interference finding
SE-GUI-12  GIVEN the team view's Tactics on preset 1, and /vg/ League 27, which does not allow
                illegal formations, the active ruleset
           WHEN a pitch player is dragged to another spot
           THEN the slot's position is the drop point after snapping, undoable, and the saved
                file holds it; WHEN a bench player is dragged onto a pitch player THEN the two
                swap; WHEN a pitch player is dropped on another on Kick-off THEN the two slots'
                positions and spots are exchanged in preset 1's Kick-off alone, the starting
                eleven, the other two formations and presets 2 and 3 unchanged; WHEN an XI row
                is dropped on another THEN the two players are exchanged in the starting
                eleven, every formation unchanged; WHEN a set-piece role is assigned from the palette THEN the taker field
                holds that player; WHEN "players to join attack" is in its assignment mode and
                two pitch players are clicked THEN those two are the setting's players
SE-GUI-112 GIVEN the PES 21 save's team 701 (/3/) on preset 1, Defence 1 set to Counter
                Target and its target picked: the starter of formation slot 5
           WHEN he is made the keeper
           THEN the target reads Unassigned, and the saved file still holds his index there;
                WHEN the target is picked again THEN every pitch player but the keeper
                carries the candidates' corner brackets, and a click on the keeper leaves the
                target Unassigned and the pick armed; GIVEN Attack 1 set to Defensive THEN
                the keeper carries them too, and a click on him makes him its target
SE-GUI-42  GIVEN the PES 21 save's team 718 (/f/) on preset 1's Kick-off, that formation and
                its LMF PARTY HARD's overalls and ratings (LMF A and LWF A) set from the
                draft's PES 21 sample save (the fixture's teams carry a fresh save's
                defaults), PARTY HARD at (20, 26), and /vg/ League 27, which does not allow
                illegal formations, the active ruleset (for the PES 17 save's team below
                too)
           WHEN he is pressed on his portrait and held
           THEN the pitch outside x up to 20.5 from y 15.5 up is darkened, and moving the pointer
                moves his marker a whole unit at a time, the pressed point of his portrait
                under the pointer within a unit; WHEN he is held at (30, 26) THEN his badge
                reads AMF; WHEN he is then released at (19, 20) THEN his slot holds (19, 20)
                and LMF, one undoable edit; WHEN his popover is opened at (20, 26) THEN its
                Position combo lists CMF and LMF alone, and WHEN its Y is set to 36 THEN he is
                an LWF; GIVEN the PES 17 save's team 702 (/a/), its CF COWBOY BEBOP (70223,
                rated SS A and CF A) at (40, 45) WHEN he is held at (42, 30), clear of his
                teammates' markers, THEN his badge reads AMF, and WHEN he is held back at
                (40, 45) without a release THEN it reads CF; WHEN he is released at (42, 30)
                THEN he is an AMF, and WHEN he is then dragged to (40, 45) THEN he is a CF;
                WHEN he is instead released at (42, 30), then at (42, 37) (an SS), then
                dragged to (40, 45) THEN he stays an SS; WHEN an outfielder is held with the
                pointer below the pitch THEN his badge stands on y 4, and WHEN he is released
                on the grass there THEN his slot holds y 4; WHEN his popover is opened at y 4
                THEN its Y's ⏴ is disabled; WHEN he is held with the pointer above the
                pitch, left of it and right of it THEN his badge stands on y 47, x 5 and
                x 99, and WHEN he is released on the grass at each THEN his slot holds it;
                WHEN his popover is opened at (99, 47) THEN its X's ⏵ and its Y's ⏵ are
                disabled, and at x 5 its X's ⏴; GIVEN a slot stored at x 2 WHEN its popover's
                X's ⏵ is clicked THEN it holds x 5; GIVEN a slot stored at x 110 or 200 (a
                hand-edited save) WHEN its popover is open THEN its X reads the stored value
                and drawing it changes nothing
SE-GUI-45  GIVEN the PES 17 save's team 702 (/a/) on preset 1's Kick-off, its CF COWBOY BEBOP
                (70223) at (40, 45), and DBC7, which allows illegal formations, the active
                ruleset
           WHEN he is held at (42, 30), clear of his teammates' markers
           THEN his badge reads CF, and WHEN he is released there THEN his slot holds (42, 30)
                and CF, one undoable edit; WHEN he is held with the pointer below the pitch
                THEN his badge stands on y 0, and WHEN he is released on the grass there THEN
                his slot holds y 0; WHEN his popover is then opened THEN its Position combo
                lists the twelve outfield positions, CB to CF, and its Y's ⏴ is disabled, and
                WHEN its Y's ⏵ is clicked THEN his slot holds y 1; WHEN LB is picked THEN his
                slot holds LB, its X and y 1 unchanged, and WHEN its Y is then set to 36 and
                its X to 60 THEN his slot holds LB at (60, 36); WHEN he is
                held over the SS's marker at (64, 42) THEN his badge reads LB at full opacity
                and the SS carries no corner brackets, and WHEN he is released there THEN his slot
                holds LB at (64, 42) and the SS's slot is unchanged; WHEN the active ruleset is then switched to
                /vg/ League 27, which does not allow them, and he is held at (42, 30) THEN
                his badge reads AMF, as in SE-GUI-42, and his slot is as he left it; GIVEN
                DBC7 again and a slot at x 104, the grid's end, WHEN its popover's X has the
                keyboard and Up is pressed THEN the slot still holds x 104
SE-GUI-71  GIVEN the PES 17 save's team view on Tactics, and /vg/ League 27, which does not
                allow illegal formations, the active ruleset
           WHEN Formation settings is drawn
           THEN the two numbers are labelled Auto attack level and Auto defence level, their
                choices disabled, the stored one still shown as picked, a click or a wheel
                step over them changes nothing, and their tooltip reads "Not editable in the
                game from PES 2017 on", whether Automatic settings' Attack/defence levels is
                on or off; the same with no ruleset active, and on a PES 21 save; WHEN the
                active ruleset is DBC7, which allows them, and Attack/defence levels is off
                THEN the choices are disabled with the tooltip "Used only while
                Attack/defence levels is on, in Automatic settings"; WHEN Attack/defence
                levels is then switched on THEN the choices are enabled: a click on Many of
                Auto attack level stores 3 and the unsaved changes list names the change
                "Auto attack level"; GIVEN a PES 16 save under /vg/ League 27 THEN the two are
                labelled Numbers in attack and Numbers in defence and their choices are
                enabled
SE-GUI-13  GIVEN the save open and a second save of the same version picked in the comparator
           WHEN the panel is drawn
           THEN it lists, per team and per player, the differences `diff <picked> <open>`
                reports (the open save with its unsaved edits, in the list and in the
                export), each row under the label its field's view draws it with and with
                its values as that view shows them (a field no view shows is named in words
                from the report's name, its stored values kept, but an edit flag's, which
                read on or off); the All / Gameplay / Aesthetics toggles and the team filter
                narrow them; Export writes the text `diff <picked> <open>` prints for the
                toggled scope, whatever the team filter; clicking a row of a player the open
                save rosters selects that player (one only in the picked save, or on no
                roster, is listed and not clickable); each player's rows stand under the
                head `Player <id> - <number> - <name>`, the id and hyphens in the weak colour;
                each row draws its label, the picked save's value and the open save's in
                three columns, at 4, 202 and 410 points from the row's left, under one head
                row `Item`, `Picked save`, `Open save`, and no arrow; a value wider than its
                column is cut with an ellipsis, and its row's hover then holds the whole row's
                text above the click hint; dragged to its narrowest, the window keeps the
                three heads whole, `Open save` ending at the row's right inset, and each value
                too wide for its column cut with an ellipsis; a comparison with no field row
                (players in one save alone) paints no head row;
           GIVEN a save of another version picked THEN it is refused naming both versions;
           GIVEN the game's own save of the open save's version and recent saves of that version and
                of another, the open save among them WHEN the Second save list opens THEN it lists
                `(pick a save)`, the game's save, then the recent saves of that version, newest first,
                each once and the open save left out, each as its folder and file name hovering its
                full path, then `Browse…` under a separator, which picks any other file; the list
                is built when it opens and kept until it closes, so a save written meanwhile is
                listed the next time; a click on a listed save picks and compares it, the one
                already picked included, and a click on `(pick a save)` changes nothing; the wheel
                over the closed dropdown steps through `(pick a save)` and the saves, stopping at
                both ends, each step acting as a click on the row it lands on; the closed dropdown
                is at least as wide as
                `(pick a save)` and `Browse…`; with nothing picked the
                panel reads `Pick a save of the same version to compare against.`, and a picked
                file that does not open shows its error in that line's place;
           GIVEN team 734 picked in the team filter WHEN another save is opened THEN the
                filter reads All teams; WHEN the same path is picked again after the file changed on
                disk THEN the panel lists the new differences; WHEN Export writes diff.txt
                THEN the panel reads `<path> written` and the status bar's notice
                `diff.txt written`, and WHEN it names a folder that does not
                exist THEN a dialog titled `Cannot export the differences` names the path
SE-GUI-14  GIVEN (after Release 0.1.0) the transplant panel, a donor save, one of its teams and
                that team's export in the exports folder, slots 03 and 07 checked
           WHEN Preview, then Apply
           THEN the preview lists the two folders' settings.toml and, where a folder holds
                one, its ingame_face.toml, with each changing key old → new, and Apply writes
                exactly those keys, the files' other keys and comments untouched; GIVEN a checked slot with no folder in the export
                THEN the run is refused naming the slot, and nothing is written
SE-GUI-15  GIVEN the PES 17 save open and no ruleset imported
           WHEN the toolbar's ruleset dropdown is opened
           THEN it stands left of the Live AATF toggle, whether Live AATF is on or off, and
                lists the built-in rulesets by their descriptions, then `Import rules file…`
                under a separator, and no toolbar menu holds an entry that opens an AATF panel
                (the Savefile menu's Multi-team AATF…, SE-GUI-41, opens a report dialog over a
                range of teams); WHEN another
                ruleset is picked THEN the quick actions and the Cards used badge are that
                ruleset's on the next frame, Live AATF's list drops the old ruleset's rows on
                it and shows the new ruleset's when its check returns (SE-GUI-32 for the setting it
                writes); WHEN the wheel turns over the closed dropdown THEN it
                steps between the rulesets and never runs Import rules file…; WHEN Import rules
                file… picks a file the loader refuses THEN a dialog lists its findings, each
                with its line and column or key path, nothing is copied and the list is as it
                was; WHEN it picks a clean file named like no built-in THEN the file is copied
                into the data folder's `rules/`, listed under a separator with an × after its
                text, a button named `Remove <text>` (a description longer than any built-in's
                ends before the ×), and picked;
                WHEN a file of the same name and description is imported again THEN it
                replaces the earlier import with no question, the notice reading `<label>
                imported, replacing the earlier import.`, and one row remains; WHEN any other
                file whose name or description an earlier import has is imported THEN the
                notice names each import it replaced, `<label> imported, replacing <label>
                (<file>).`, several joined by ` and `; WHEN a file named like a
                built-in is imported THEN it is refused naming the built-in; WHEN the imported
                row's × is clicked and the confirmation accepted THEN its copy is deleted, its
                row gone, and the ruleset is the first built-in; GIVEN no data folder WHEN a
                clean file is imported THEN it is refused, saying there is no data folder to
                keep its copy in, and the ruleset is unchanged; GIVEN no save open THEN the
                dropdown stands there all the same, on the ruleset in use
SE-GUI-41  GIVEN the PES 17 save open under the official ruleset
           WHEN the Savefile menu's Multi-team AATF… is used
           THEN a dialog titled `Multi-team AATF (<ruleset>)` holds on one row the range's two
                combo boxes, the save's first team picked in both, and lists, under `N teams
                checked, M with issues`, every team under its id and name, its players' rows
                as Live AATF's dock words them and no suggestion, `All clean` under a team
                with none; WHEN the range is narrowed to one team THEN that team alone is
                listed; WHEN Copy to clipboard is clicked THEN the clipboard holds the list as
                plain text, its first line the ruleset, the range and the counts, then the
                team's id and name after a `>`, its `Team-wide issues` line first, then each
                player's line (or `All clean`), indented two spaces, and each row's severity,
                rule and sentence four, and the notice reads `Results of N teams copied.`;
                WHEN the first
                end is moved past the last THEN the last end follows it, and the last end's
                list starts at the first end's team; WHEN an end changes THEN the list is
                checked again only once the ends have rested 500 ms, dimmed and marked
                checking until then; WHEN another ruleset is picked THEN the old one's rows
                and summary are not drawn and Copy to clipboard is disabled until the new
                one's check returns; GIVEN a PES 21 save whose team 703's record comes before
                702's THEN the list and the range's combos run in id order, 702 above 703
SE-GUI-51  GIVEN DBC6's save (`EDIT00000000_DBC6`) open under DBC7, Multi-team AATF open
           WHEN the range is set to 851 to 897
           THEN the line above the list reads `Medal systems: GGG 4, GGSS 21, GSSSS 20,
                SSSSSS 1 · Height systems: Height 8, Manlet 14, Universal 11, GigaHeight 14`,
                and the copied text's first line is the same; WHEN the range is narrowed to
                857 THEN it reads `Medal systems: GGSS 1 · Height systems: Manlet 1`; WHEN the
                ruleset is the official one THEN the line holds the height systems alone
SE-GUI-52  GIVEN the PES 17 save open on All teams, team 701's (/3/) last player row selected and no
                control holding the keyboard
           WHEN Down is pressed
           THEN team 702's (/a/) row is selected and the detail shows its team view; WHEN Up
                is pressed THEN 701's last player is selected again; GIVEN 701's team row, the
                list's first, selected WHEN Up is pressed THEN nothing moves; GIVEN a player's
                Height field holding the keyboard WHEN Down is pressed THEN the selection
                stays; WHEN Down is pressed on a row below the list's view THEN the list
                scrolls so the selected row shows, and no widget holds the keyboard after a
                press that moved the selection; GIVEN All teams's last row selected WHEN Down is
                pressed THEN nothing moves; GIVEN the Bump all stats dialog,
                the unsaved-changes list or team 701's slot popover open, or a pointer button
                held on a row, WHEN Down is pressed THEN the selection stays and the dialog,
                list or popover stays open; WHEN the button is released, or PgDn selects a
                player row from the slot popover, THEN Down walks one row again
SE-GUI-53  GIVEN the PES 17 save open on All teams with team 718's player 05 selected
           WHEN PgDn is pressed
           THEN the next team's row is selected, and each PgDn after it the next one's,
                the last team row stopping it; WHEN PgUp is pressed on a player THEN his own
                team's row is selected, and on a team row the one above it; GIVEN a filter
                several teams match THEN the same; GIVEN team 718 picked and its player 01
                selected WHEN PgDn is pressed four times THEN 08, 15, 22 and 23 are selected,
                the last row stopping it, and PgUp twice then selects 16 and 09
SE-GUI-103 GIVEN the PES 2021 save open on All teams, the list scrolled to its top and the
                first team's row selected
           WHEN PgDn is pressed
           THEN the second team's row stands at the list's top edge, on the frame that
                draws it selected; WHEN PgUp is pressed THEN the first team's row stands
                there again; GIVEN the last team's row selected by PgDn THEN the list is
                scrolled to its end, the row as high as that lets it; GIVEN PgDn held over
                many teams THEN every frame draws the selected row at the list's top edge;
                GIVEN Down pressed on a list's last shown row THEN the frame that draws
                the next row selected shows it whole at the list's bottom edge; GIVEN one
                team picked, its first player selected and the row seven below out of
                sight WHEN PgDn is pressed THEN that row is drawn whole at the list's bottom
                edge, the list scrolled no further
SE-GUI-54  GIVEN a player selected
           WHEN "abc" is typed into his shirt name, and into his team's short name
           THEN the records hold "ABC"
SE-GUI-55  GIVEN a stat at 60 and the Live AATF check on
           WHEN ten wheel notches take it to 70 in one go
           THEN one Undo puts back 60; GIVEN a notch on another stat between two notches
                THEN they are two entries; GIVEN a rating cell focused by Tab WHEN Space is
                pressed THEN the next frame's check reads the new rating with no other key;
                GIVEN a digit typed into the Height field THEN no check starts while the
                field holds the keyboard, and once Escape lets it go the next frame's does
SE-GUI-56  GIVEN player A's row clicked, Ctrl+C pressed, then player B's row selected (by a
           click, or by Down from A's row)
           WHEN Ctrl+V is pressed
           THEN B's record holds what Copy stats from A writes, and one Undo restores B;
                the status bar's notice reads `A's stats copied.` after the copy and `A's
                stats pasted onto B.` after the paste, and likewise a Gameplan's, a preset's
                and a formation's, the formation's naming its preset;
                GIVEN team 701's row copied and team 702's row selected WHEN Ctrl+V is
                pressed THEN 702 holds what a Gameplan-only import of 701's document
                writes; GIVEN preset 1 copied from its selector and preset 2 shown WHEN
                Ctrl+V is pressed THEN preset 2 equals preset 1, and likewise a formation;
                GIVEN a preset copied WHEN a player row is selected and Ctrl+V pressed
                THEN nothing changes; each Ctrl+C puts on the system clipboard a text whose
                first line names what it copied in the notice's words (`# Unlimited Tool
                Works: <name>'s stats`, `… <team>'s Gameplan`, `… <team>'s preset 2`, `…
                <team>'s preset 2 Kick-off formation`;
                SE-GUI-72 has the rest of the text), the last control pressed
                choosing it, the locked formation selector included, a pointer moved with no
                press not; GIVEN preset 2 pressed on team 701's row, then another team's row
                or a player row selected, then 701's row again THEN Ctrl+C copies 701's
                Gameplan; GIVEN team 705's row, whose bench's last nine hold 255 where the
                game writes its own order, copied and pasted onto itself THEN no undo
                entry is pushed and the save stays clean;
                GIVEN the list's filter box holding the keyboard THEN Ctrl+V and Ctrl+C are
                the field's own: no record is written and the clipboard keeps A's stats;
                GIVEN a label's text selected by a drag WHEN Ctrl+C is pressed THEN the
                clipboard holds that text alone, not the selected row's copy; GIVEN
                player A's row selected THEN the Edit menu reads Undo and Redo, then Copy
                and Paste under a separator, and WHEN its Copy is chosen, then player
                B's row selected and its Paste chosen THEN the clipboard, B's record and
                both notices are as with Ctrl+C and Ctrl+V, Copy's tooltip reading `Copies
                A's stats` and Paste's `Pastes the copied stats onto B`, and with preset 1
                of team /f/ the target `Copies /f/'s preset 1` and `Pastes the copied preset
                onto /f/'s preset 1`; GIVEN a player the export refuses selected THEN the Edit menu's
                Copy is disabled
SE-GUI-72  GIVEN a copy made in one Save editor window (a player's stats, a team's Gameplan, a
                preset or a formation) and a second window with another save open, of the
                same PES version or another
           WHEN the same kind of target is selected there and Ctrl+V is pressed
           THEN the target holds what importing the copied part from a Team TOML file of the
                first save writes, as one undo step; the system clipboard's text after each
                Ctrl+C is a Team TOML document under two comment lines, the first naming what
                was copied and the second its kind; GIVEN another save opened in the same
                window after Ctrl+C WHEN Ctrl+V is pressed THEN the copy is pasted there too;
                GIVEN the copy's text handed back with Windows' line ends (CRLF) WHEN Ctrl+V
                is pressed THEN it writes what the copy as copied writes, its notice the same;
                GIVEN a clipboard holding an image, text that is no such document, or a copy
                of another kind than the target WHEN Ctrl+V is pressed THEN nothing changes
                and no undo entry is pushed; GIVEN a team one of whose players stores a
                playing style outside the version's list WHEN Ctrl+C is pressed on its team
                row, on a preset and on a formation THEN each puts its copy on the clipboard;
                WHEN a PES 21 player's stats are pasted onto a PES 17 player THEN the notice
                reads `<A>'s stats pasted onto <B>; <n> values PES 2017 does not store were
                left out.`, n the number of keys PES 17 lacks, and WHEN a Gameplan holding an
                instruction PES 17 lacks is pasted THEN its notice ends `1 value was left out
                or changed to fit PES 2017.`
SE-GUI-57  GIVEN a player's Height field being typed in
           WHEN Up is pressed once
           THEN the value is one more; a drag over the field moves it as before
SE-GUI-58  GIVEN a team's Tactics view
           WHEN the wheel turns one notch over the preset selector on 3, or over the
                formation selector on Out-of-possession
           THEN it shows 1, or Kick-off: one step, round past the end
SE-GUI-59  GIVEN a team's lineup list and a row dragged
           WHEN the drag is held over another starter's row
           THEN that row alone is outlined in the selection colour; released off the
                list, no row is; WHEN a bench row is held over a pitch player THEN that
                player alone carries the selected player's corner brackets, and WHEN it
                moves onto the grass THEN no one does; WHEN a starter's row is held over
                his own marker THEN no one does
SE-GUI-60  GIVEN a PES 19 save under the VGL 27 ruleset and a captain whose cards are under
                his tier's limit, using no COM style or A position past it (the tester's
                VGL27 Friendlies save reproduces it by hand)
           WHEN his Skills panel shows
           THEN the Cards used badge's limit counts the captain's choice card; WHEN a COM
                style past the tier's takes the choice THEN the limit drops by one
SE-GUI-61  GIVEN a player's Stronger foot toggle
           WHEN it draws
           THEN the chosen side's word is in the strong text colour and the other
                side's in the normal text grey
SE-GUI-63  GIVEN the PES 17 save open on team 734 under the official rules, Live AATF on, the
                check returned
           THEN the list opens with `Team 734 <name>`, each player's group's head reads
                `Player <id> - <number> - <name>`, `Player <id>` and the hyphens in the weak
                colour and the number and name in the strong text, a coded name in its codes' colours, and
                `Team-wide issues` is in the strong text; WHEN the dock's Copy to clipboard is
                pressed THEN the system clipboard holds the list as text, its first line naming
                the ruleset, team 734 and its error and warning counts, and a notice says so;
                WHEN Show suggestions is on and it is pressed again THEN the text ends with
                `Suggestions` and their groups, and WHEN it is turned off before the next
                check returns THEN the copied text holds no suggestion; GIVEN Live AATF in its
                window THEN the button stands at the count line's right end; GIVEN a team that
                passes THEN the list reads `All clean`, the button is not greyed out and the
                copied text is the header line and `All clean`; GIVEN Show suggestions off
                THEN no suggestion is drawn, and on THEN the list ends with `Suggestions`,
                then each player's head and his `Unused` rows (73410's `Unused: 4 of 5 non-free
                cards used` first), their rule name in the normal text colour; GIVEN no
                check returned yet THEN the button is not greyed out and the copied text is
                `Checking /lit/…`, and with All teams picked and nothing selected `No team is
                open.`, the notice `Live AATF list copied.`; GIVEN a ruleset whose check fails on team 743 THEN the
                list holds the failure line and no `All clean`
SE-GUI-64  GIVEN the save open on a team, no drag held
           WHEN the pointer is over a player row's name
           THEN the cursor is the pointing hand; GIVEN a filter typed THEN it is the arrow
                (the mark of a held drag's drop place is SE-GUI-75's)
SE-GUI-65  GIVEN the Tactics view, a Starting eleven row pressed 20 points right of its centre
           WHEN it is dragged
           THEN the dragged row is drawn with that point under the pointer, not its centre
SE-GUI-69  GIVEN a team's player list, row 03 pressed 20 points right of its name's start
           WHEN it is dragged 30 points right and 40 down
           THEN the row's handle, place, position and name are drawn 30 points right and 40
                below where they stood, on top of the list, in the colours the row has at rest
                (selected when it is one of a selected group), and its place in the list is
                blank; GIVEN the wheel turned while it is held, until its row leaves the view
                THEN they stay under the pointer, every other row in view is drawn, and a
                release on a teammate's row moves the player there; GIVEN the wheel turned
                between the press and the move THEN the pressed row is the one that follows
                the pointer; WHEN Esc is pressed while it is held THEN nothing follows the
                pointer and the row stands in its place, no player moved; WHEN it is released
                outside the list THEN nothing follows the pointer from that frame on; GIVEN a
                filter typed THEN a press and the same move draw nothing there
SE-GUI-75  GIVEN a team's player list and row 02 held dragged
           WHEN the pointer is over row 06
           THEN a line 2 points thick in the selection colour is drawn across row 06's lower
                edge, a serif at each end, and no row is outlined; WHEN the pointer is over
                row 01 instead THEN the line is across row 01's upper edge; the list draws
                one line at most, also with the pointer on the edge two rows share, and the
                next row's background, a selected row's or a team row's, covers none of
                it; GIVEN the pointer over his own row or
                another team's row THEN no line is drawn; GIVEN the drag released outside
                the list THEN no line is left; GIVEN row 05 held on the edge it shares with
                row 06 THEN the line is across row 06's lower edge, and WHEN released there
                THEN 05's player stands on place 06 and 06's on place 05
SE-GUI-76  GIVEN SE-AATF-09's save open, Live AATF on, 4cc Spring 26 the active ruleset
           WHEN team 701's row is selected
           THEN the Live AATF list holds a warning reading `Preset 1, Kick-off: illegal
                formation.` and then the LB's name with `is outside the area a starter can be
                moved in`; WHEN the LB is dragged on the Tactics pitch to (12, 10) THEN the
                warning is gone; WHEN DBC7 is picked instead THEN the list holds no such
                warning; GIVEN a PES 21 save with the same set THEN none under any ruleset
SE-GUI-77  GIVEN a save holding, beside the cup's teams, a team with id 300 whose roster
                holds players no cup team has, and a player on no roster at all
           WHEN the save is opened
           THEN the team selector lists the cup's teams and not team 300; under All teams
                the list holds no row of team 300, of its players or of the player on
                no roster; a filter typed as team 300's name, then as one of its
                players' names, lists nothing; Multi-team AATF's range offers no team
                300 and its report has none; Fix database changes nothing of team 300
                or its players; GIVEN a cup player's Height edited and the save
                written THEN team 300's record, its players' records and the
                unrostered player's are byte for byte what the opened save held; WHEN
                Output rosters to TSV runs THEN the sheet has no line of team 300; GIVEN
                a second copy of the save in which team 300's name, one of its players'
                Height and a cup player's Height differ, picked in the comparator THEN
                its rows hold the cup player's Height alone
SE-GUI-78  GIVEN the save open on player A of team 701
           WHEN the Player menu's Copy/swap stats… is clicked
           THEN a window titled Copy/swap stats opens with Source and Destination both on A,
                Copy and Swap disabled and their hover saying the two are the same player,
                the line `Copies height, weight, stats, …` under the grid, wrapped at the
                grid's width when longer and naming the stronger hand only on a PES 2020 or
                2021 save (the earlier games' saves store none), and the view under it still
                takes clicks; WHEN the window is closed and opened again THEN Copy, the
                window's height and the line's are as at its first opening; WHEN the
                Source's player dropdown is set to B and Copy is clicked THEN A holds B's
                field set, the window is still open, as wide as before with Copy where it
                was, and its line reads
                `Copied B's stats to A.`, and one Undo restores A; WHEN player C's row is
                then clicked in the list THEN the Destination is C, and a second Copy writes C without the window reopened;
                WHEN Swap is clicked THEN B and C hold each other's field set as one undo
                step; WHEN a team dropdown is changed THEN its player dropdown shows that
                team's first player; GIVEN a team's page shown WHEN the entry is clicked
                THEN both rows start on the team's first player; WHEN the title bar is
                dragged THEN the window moves and stays where it is dropped; WHEN another
                save is opened THEN the window closes
SE-GUI-79  GIVEN a save open with an edit made
           WHEN Ctrl+S is pressed
           THEN the status bar's notice reads `<the save's file name> saved (the replaced
                file is kept once as <file name>.bak)`, in the success colour; WHEN Save
                as… writes a save THEN `<file name> saved`, with the same `.bak` detail
                when it replaced a file; WHEN Output rosters to TSV, a Team TOML export, a
                Texport export and each Generate action each write their file THEN each
                publishes `<file> written` with its detail, and the Comparator's Export
                `<file> written`; none reads `Wrote`, and each is a Success notice;
                WHEN a ruleset is imported THEN the notice reads `<label> imported.`
SE-GUI-80  GIVEN team 718 /f/ selected in the interchange panel
           WHEN Team TOML's export is clicked
           THEN the Save dialog suggests `f.toml`; GIVEN a team named `/きらら/` THEN
                `きらら.toml`; GIVEN a team named `/wh?/` with the short name `WHQ` THEN
                `WHQ.toml`; GIVEN that team with an empty short name THEN `<its id>.toml`
SE-GUI-81  GIVEN a team's Tactics page, a starter's name wider than his badge
           WHEN the formation bar is drawn
           THEN it ends with two checkboxes, Scroll and Portraits, both ticked, each with
                its hover; WHEN Portraits is unticked THEN the pitch draws no portrait,
                each badge and name stands where it stood, the captain's mark stands on
                his badge's top edge at its left end and a Live AATF cross stands on its
                badge, and no undo entry or unsaved mark follows; WHEN a starter is
                selected THEN the corner brackets frame his badge, their upright arms its
                height; GIVEN two starters stacked so the lower one's portrait would
                cover the upper one's badge WHEN that badge is clicked THEN the upper
                starter is selected; WHEN a dragged starter or a bench row is held over
                that badge THEN the drop's brackets frame the badge, and WHEN released
                there THEN it swaps with the upper starter;
                GIVEN the editor restarted THEN Portraits is still unticked
SE-GUI-111 GIVEN a team's Tactics page showing a starter's portrait, then a CPK holding another
                one for him copied into the PES folder's download/ and listed
           WHEN UTW's window comes back into focus, or the Save editor is shown again after
                another tool
           THEN the new portrait replaces the old one, which stays shown until the new one is read
SE-GUI-82  GIVEN the save open on team 718's player 05
           WHEN the detail is drawn
           THEN its title row starts at the pane's left with a three-way toggle, Stats on,
                then the ID and name, a separator under the row, and no Appearance section
                under the columns; WHEN Appearance is pressed THEN the Appearance screen
                shows, the toggle where it stood, and no undo entry or unsaved mark follows;
                WHEN player 07's row is clicked THEN Appearance still shows, for 07; WHEN
                Gameplan is pressed THEN team 718's row is selected and the team view shows,
                Gameplan on, the Tactics bars' first choices 12 points under its fields' row
                with no separator between them; WHEN Stats is pressed THEN player 07 is selected and the Stats
                screen shows; GIVEN team 701's row selected with none of its players shown
                since the save opened WHEN Appearance is pressed THEN 701's first player is
                selected on the Appearance screen; WHEN the save is opened again THEN Stats
                is on, and Appearance pressed on team 718's row selects its first filled
                slot, not player 07; and no team row reads `[click for gameplan]`
SE-GUI-83  GIVEN a cup save open on All teams
           WHEN the team selector is opened
           THEN its first entry reads `All teams`, the teams scroll in any dropdown list's
                height, and under them and a separator stand four radio buttons inside the
                popup, All ticked, 4cc, VGL, Invitational; WHEN VGL is ticked
                THEN the dropdown stays open and lists `VGL teams` and teams 781 to 850
                alone, the player list holds those teams' rows and players alone, and the
                selection is the list's first player; WHEN 4cc is ticked THEN teams 701 to
                780 are listed under `4cc teams`, Backup 9 (780) among them; GIVEN team 781
                picked WHEN Invitational is ticked THEN the selector reads
                `Invitational teams`; WHEN All is ticked THEN it reads `All teams`; GIVEN
                the editor restarted THEN the category is still ticked (`team_category` in
                the tool's settings); and the Comparator's team filter reads `All teams` and lists
                every cup team whatever the category; GIVEN VGL ticked WHEN the unsaved
                changes list's row of a change to team 701 is clicked THEN All is ticked and
                701's row is selected and shown; the same for a player of 701 and for the
                import window's `Select the team with this file's ID` on a file of 701
SE-GUI-84  GIVEN a PES 2021 save open at the default window, the lock's setting off, a
                player's Appearance screen shown
           WHEN it is drawn
           THEN its groups stand in this order: Full Player Customization with Colors at
                its right; Strip style; Physique with Motion at its right and Edit flags
                under Motion; Presentation, each note at its box's right; each group's title
                stands 6 points above the first row under it, as on the Stats screen; five
                frames in a row draw no toolkit warning over it; the pane has no
                scroll bar; Strip style's fifteen settings stand in the plan's three
                columns by five rows, every field one width; the four colours are
                dropdowns, the gloves' and the spectacles' naming White, Black, Red, Blue,
                Yellow, Green, Pink and Turquoise;
                `Outfielder gloves` is a dropdown of `Off` and `Worn in winter`, and
                picking `Worn in winter` writes what ticking Player gloves wrote; Edit
                flags' six boxes stand three a row over `Copy from ID`; GIVEN the lock's
                setting on THEN the ownership line and the switch stand above Full Player
                Customization and the pane still has no scroll bar
SE-GUI-85  GIVEN a PES 2021 save open at the default window, a player's Stats screen shown,
                the `positions_layout` setting absent
           WHEN it is drawn
           THEN the toggle under Playable positions reads `Pitch`, `Left`, `List`, Pitch
                held; WHEN Left is pressed THEN the five rows' first labels share one left
                x and the block's centre is the panel's (within 1 point); WHEN List is
                pressed THEN the 13 labels stand one a row in the order CF SS LWF RWF AMF
                LMF RMF CMF DMF LB RB CB GK, their lefts equal, each position's ratings at
                its label's right; the pane has no scroll bar in any of the three; in each,
                a rating not chosen draws its letter in the normal text colour, darker than
                a button's; WHEN the editor restarts THEN List is still held; GIVEN the
                DBC7 ruleset WHEN Pitch is pressed THEN the three columns' frames end
                higher than under List, on Ability stats' frame's bottom, 10 points under
                its last number box
SE-GUI-86  GIVEN the save open on team 718 /f/, `formation_pictures_folder` absent, the
                formation bar's Portraits ticked
           WHEN Team, `Save a picture of the formations…` is pressed
           THEN a dialog of that title holds, on one grid, `Folder` with the program's
                folder's `formations` and `Browse…`, `File name` with `f.png`; under
                them `With each preset's settings beside its row` unticked, `Portraits`
                ticked, `Without the pitch's grain (smaller file)` unticked, then Save and
                Cancel; ticking the first leaves the name `f.png`; WHEN Portraits is unticked and Save pressed THEN
                `formations/f.png` is written (the folder created), the notice reads
                `f.png written to <folder>` with Open folder, and the bar's
                `portraits` setting is still on; GIVEN the dialog opened again THEN
                Portraits is ticked and the File name box has the warning fill and the
                hover `Already in the folder: Save replaces it.`; WHEN the name is changed
                to one not in the folder THEN the fill and hover go; WHEN it is changed back
                and Save pressed THEN no question asks and the file is written again; GIVEN
                `f.png` put in the folder while the dialog is open THEN the box gets no fill
                until the folder or the name changes or the dialog opens again; GIVEN the
                grain box and the settings box ticked and the editor restarted THEN the dialog opens with both
                ticked, the name `f.png`
SE-GUI-87  GIVEN the save open, the picture of a team whose every preset draws Kick-off
                alone (Fluid formation off, the other two of Kick-off's shape), and
                of a team with a preset whose Fluid formation is on
           WHEN each is written without the settings
           THEN the first is one column of three pitches, 32 + 96 + 320 points wide and
                32 + 30 + 3 x 384 + 2 x 12 high, with no column heads; the second is
                three columns (32 + 96 + 3 x 320 + 2 x 12 wide), headed `Kick-off`,
                `In-possession`, `Out-of-possession`, 22 points higher; each row is
                labelled `Preset n` with `Fluid On` or `Fluid Off` under it; the title holds
                the team's name in its colour codes' colours, its id and `PES 2021`; a
                fluid-off row whose other two formations differ from Kick-off draws all
                three, the two at 60% opacity over the background; a turf pixel of a cell
                is the view's turf colour at that point, its grain included; GIVEN the
                grain box ticked THEN the turf pixels of one band, away from the lines and
                markers, are one colour, and the file is smaller than the grained one;
                GIVEN the PES 2015 save THEN no row has a Fluid line, and every row draws
                Kick-off alone; GIVEN a fluid-off preset whose other two hold Kick-off's
                spots with two players traded, one spot relabelled from DMF to CMF, THEN
                its row draws Kick-off alone; GIVEN one spot of them moved 3 across and 3
                down THEN still alone, and moved 4 down THEN all three
SE-GUI-88  GIVEN the PES 2021 save, a team whose presets hold an advanced instruction that
                takes a player, with its target set
           WHEN its picture is written with the settings
           THEN it is 12 + 240 points wider and 30 higher than without; beside each row
                stand `Formation settings`, the offensive half then the defensive half,
                then `Advanced instructions` with `Attack 1`, `Attack 2`, `Defence 1`,
                `Defence 2`, each value named as the Tactics editor's control names it
                (`Counter Attack`, at full length); the target stands on a line of its own
                after `↳`; a value wider than the column ends in `…`; under the grid one
                line holds `Automatic settings` and its four pairs; GIVEN the PES 2016 save
                THEN no `Advanced instructions` and three Automatic pairs
SE-GUI-110 GIVEN the PES 2021 save open on a team, the PES folder's `dt11_x64.cpk` holding the
                game's pitch texture
           WHEN the Tactics screen is shown
           THEN once the texture is read the pitch is the game's, with its own lines and none
                painted over them; GIVEN a `download` CPK holding another copy THEN that one is
                drawn; GIVEN no PES folder, a folder without the texture, or a PES 2016 save
                THEN the pitch is the painted one; WHEN the team's picture is written THEN its
                pitches are the game's too; GIVEN the grain box ticked THEN they are painted in
                flat bands; WHEN a range of pictures is written THEN the texture is read once
SE-GUI-89  GIVEN a cup save open
           WHEN Savefile, `Save formation pictures for a range of teams…` is pressed
           THEN its dialog holds `Teams`, a combo with the save's first cup team, `to`, a
                combo with its last and `N teams` at the row's right end, the folder row,
                the three boxes and the file-name line naming the first team's file, the
                settings box ticked when it was ticked in the one-team dialog;
                the right combo lists only the teams from the left one on, and picking a
                left one past it moves the right one to the left's team; the dialog keeps
                its width when the settings box flips, the file-name line naming the same file
                in both states; WHEN Save pictures is pressed on a
                range of three teams THEN it reads `Writing 1 of 3: <name> (<id>)` over a
                progress bar with Stop, then `3 pictures written to:` over a
                line `<folder>`, with Open folder and Close, and the folder holds one PNG per
                team; WHEN Stop is pressed after the first picture THEN it reads `Stopped
                after 1 of 3 pictures, written to:` over `<folder>`, and the folder holds
                that one picture
SE-DIF-07  GIVEN SE-GUI-77's save and its second copy
           WHEN diff is run, and with --json
           THEN the report holds the cup player's Height row and nothing of team 300, of
                its player or of the player on no roster
SE-DIF-08  GIVEN two PES 21 saves in which player 70101's abilities edit flag is clear in the
                first and set in the second, every other byte equal
           WHEN diff is run
           THEN the report's one row is his `Edited abilities`, 0 → 1, the values the save
                stores and not the views' off and on; the exit code is 0
SE-TOML-10 GIVEN SE-GUI-77's save
           WHEN export-toml --all-teams --out-dir is run
           THEN the folder holds one <id>.toml per cup team and no 300.toml; WHEN
                export-toml --team 300 is run THEN team 300's file is written
SE-TOML-11 GIVEN a PES 21 save holding no cup team, every team's id under 701
           WHEN export-toml --all-teams --out-dir is run
           THEN it is refused with `the save holds no cup team (ids 701 to 920)`, exits 2
                and creates no folder
SE-GUI-70  GIVEN a PES 17 save open on a player
           WHEN Abilities shows
           THEN the labels `Tight Possession` and `Aggression` paint the colour the label of
                a card PES 17 lacks paints (`Through Passing`'s), which is not the normal
                text colour, a hover on either shows `PES 20+`, and `Speed`'s label paints
                the normal colour; GIVEN a PES 21 save
                THEN `Tight Possession` and `Aggression` paint the normal text colour
SE-GUI-66  GIVEN the PES 17 save open on a player whose own tier, Regular, allows 3 non-free
               cards, 3 of them ticked
           WHEN Abilities shows
           THEN the Skills header reads `Cards used for` and the chip `Regular: 3 of 3`;
               `Cards used for` and the skills' labels (`Heel Trick`) paint the normal
               text colour, `Stronger foot`'s; WHEN a fourth non-free card is ticked THEN the
               chip reads `Regular: 4 of 3` in the error colour
SE-GUI-62  GIVEN the PES 17 save open on a player, the keyboard moved by Tab to a rating cell
                of his Playable positions and Space pressed on it (the rating stepped)
           WHEN Ctrl+Z is pressed, the cell still holding the keyboard
           THEN the rating is back as it was and Undo is disabled; WHEN Ctrl+Y THEN the
                step is back; GIVEN instead his Name field holding the keyboard after a
                letter typed THEN Ctrl+Z leaves the editor's undo history as it was
SE-GUI-16  GIVEN the save open on a team
           WHEN Team TOML export, then import on another team with only the Stats section
                chosen, runs from the interchange dialog
           THEN the file written equals the CLI's export, and the import changes only the
                gameplay fields (the team's colours, kits and every motion staying the
                target's), with a warning list when the file's version differs; GIVEN a PES 19
                save on team 701 (/3/) and team 714's file with a 200-letter team name THEN
                the lib's refusal is drawn under the choices Stats, Aesthetics and Gameplan,
                in the error colour, Apply disabled, until Stats is unticked; GIVEN the
                exported file picked as `CO.TOML` THEN the dialog reads it as a Team TOML
SE-GUI-104 GIVEN a PES 19 save open on team 701 (/3/) and team 714's (/co/) Team TOML picked in
                the interchange dialog
           WHEN `Select the team with this file's ID (714 /co/)` under the `Import into` line
                is clicked
           THEN team 714's row is selected, the line reads `Import into /co/ (714)` with no
                button, and Apply writes 714, 701 untouched; GIVEN the file's `[team] id`
                set to one the save lacks THEN the button is disabled, its tooltip naming
                the ID; GIVEN a `.4ccs` picked THEN no button
SE-GUI-67  GIVEN a PES 19 save open on team 701 (/3/) and team 714's (/co/) Team TOML picked in
                the interchange dialog
           WHEN team 713 (/cm/) is selected before Apply
           THEN the dialog reads `Import into /cm/ (713)` and Apply writes 713, 701 untouched;
                WHEN instead Aesthetics is unticked and a 701 player renamed THEN Apply writes
                the file's stats and the new name stays; WHEN instead Aesthetics is unticked
                and another save opened THEN the dialog stays open with the file picked, and
                Apply writes it onto the new save; WHEN instead "Aesthetics from exports" is
                turned on THEN Apply writes no aesthetics, and once "Edit aesthetics anyway"
                is on, Apply writes them; WHEN 713's file is picked after the first was
                applied THEN the first's `Applied` line goes, and Apply writes 713's file
                onto 701 and reads `Applied cm.toml. The changes stay unsaved until you
                click Save.`, which no line said before Apply
SE-GUI-68  GIVEN a PES 17 save open on team 714 (/co/)
           WHEN team 714's Team TOML from a PES 21 save, its preset 1 attacking instructions
                holding Wing-Back, which PES 17 lacks, is picked; then the PES 19 squad file
                `pes19_squad.4ccs`; and, on a PES 21 save's team 701, whose players fill slots
                01 to 23, a file naming players 24 and 25
           THEN the first's notes hold the line `Preset 1 attacking instructions: Wing-Back`;
                the second's group `Goal celebration 1 motion · 23 players`, opened, lists
                each player's slot, name and value change (`01`, his name, `127 → 122`); the
                third's notes are one group, `Empty roster slot · 2 players`; each group stands
                under its code's heading, the headings but Skipped's naming the save's version,
                coming in the order `Skipped: …`, `Left out: …`, `Turned off: …`, `Shortened to fit …`,
                `Changed to fit …`, whatever order the file gives them, each heading's hover
                the catalog's text for its code; a note wider than the panel wraps, the panel
                keeping its width; GIVEN a PES 19 save
                and a PES 21 file whose player has a custom skin colour and cheek type 6, over
                PES 19's 5 THEN the changed values read as the views spell them, `Custom →
                Light` and `6 → 0`
SE-GUI-17  GIVEN a `.4ccs` or `.4cct` file, or a Texport
           WHEN it is opened through the import dialog
           THEN its sections import as the Team TOML import does, read-only for the legacy
                formats; WHEN Texport export runs on a team of a PES 17-21 save THEN the file
                written is a Texport of the save's version (on PES 17 under the first
                `TEXPORT0000000N` the save's folder lacks) that the import dialog reads back
                to the same team values; GIVEN a PES 15 or 16 save THEN the export is
                disabled, its tooltip naming the missing template; GIVEN `pes19_squad.4ccs`
                (23 player records) picked on a PES 19 team with 22 rostered players THEN it
                is refused alone, `pes19_squad.4ccs: 23 player records; the target team has
                22 rostered players`, with no section choice and no Apply
SE-GUI-18  GIVEN an aesthetics patch of the save's version
           WHEN Apply aesthetics patch is used
           THEN the preview lists every player it changes with old and new values, Apply is
                one undoable edit, and a patch of another version is refused with the save
                untouched, its sentence (`<path>: the patch is for PES 2021, the save is PES
                2017`) in the error colour; GIVEN the patch also naming team 999 (/zz/), which
                the save lacks, THEN `Team 999 /zz/ is not in this save: its players are
                skipped.` stands in the warning colour above the rest's preview; GIVEN a file
                that cannot be read, or is not TOML, THEN its path and the reader's or the
                parser's error are drawn, no Apply, the save untouched; WHEN a row's item is
                clicked THEN that row's player is selected (71405's row: 71405, not 71403)
                and the selector moves to his team; WHEN another save is opened, or an edit
                gives a player the patch's value, THEN the preview follows it; WHEN an edit
                follows Apply THEN the `Applied` line gives way to the preview (`The save
                already holds every value this patch writes.`); GIVEN an edit still in flight,
                the pointer held, THEN the preview drawn stays, and Apply recomputes it first,
                the edit kept and the patch's values on it
SE-GUI-19  GIVEN a player with name color codes
           WHEN settings.toml generation runs on his folder from the view
           THEN the file holds the explicit name string with its codes (never `name = true`,
                the Export upgrader's folder-matching rule)
SE-GUI-33  GIVEN a player whose record has hair length 5 and iris 7
           WHEN settings.toml generation, then Generate in-game face, run on his folder from
                the view
           THEN settings.toml holds no face, hair or iris key, and ingame_face.toml holds
                iris_color = "blue", [hair] length = 5 and every other key the save's version holds;
           GIVEN the PES 16 save's player 73105, whose goal_celebration_2 is 183, past every
                range, WHEN Generate in-game face, then Generate settings.toml THEN
                ingame_face.toml is written, his record's, and the settings.toml dialog shows
                `appearance.motion.goal_celebration_2: 183 is outside 0 to 162` with Write
                disabled; GIVEN him with that value valid and a lip size stored 15, past -7
                to 7, the other way round, the in-game face dialog showing
                `face.lip_size: 8 is outside -7 to 7`
SE-GUI-34  manual  GIVEN a PES 19 player whose record has a non-default in-game face (long red
                         hair, green iris, a slider moved), his settings.toml and
                         ingame_face.toml the view generated from it, then his record changed
                         to another non-default look (short blond hair, blue iris), the
                         folder compiled and its patch applied to the save
                   WHEN he is opened in PES 19's Edit mode
                   THEN he has the generated look (long red hair, green iris), neither the
                        changed record's nor the default face
SE-GUI-20  withdrawn: no save is stripped, so no Strip again window opens (step 8.36b)
SE-GUI-21  manual  GIVEN the game's own save open while its game runs, a player renamed in its Edit
                        mode and Edit mode left, and another player's stats changed in this editor
                   WHEN Save is clicked
                   THEN a dialog naming the game says to leave Edit mode first, its buttons
                        Reload and Save and Cancel; Cancel leaves the file unchanged; Reload and
                        Save writes a file holding both changes, which shows in game without a
                        restart once Edit mode is opened; GIVEN one field changed both in game
                        and here THEN the file holds this editor's value; GIVEN two players
                        selected together and the game trading one of them to another team while
                        the dialog waits THEN after Reload and Save the next edit through the
                        selection reaches the players their slots now hold
SE-GUI-117 GIVEN a save open with one player's height changed and no game running, and the boots
                 of that player and of another written into the file by a compile
           WHEN Ctrl+S is pressed
           THEN the file holds both boots and the height, the view shows them, and the notice
                says the file was read again; WHEN the height is changed again and Ctrl+S
                pressed THEN the notice is a plain Save's; GIVEN the file deleted instead THEN
                Save writes it anew; GIVEN the game's own save, written by the game since it was
                opened here, WHEN Save is clicked while the game runs THEN SE-GUI-21's question
                shows and nothing is written
SE-GUI-22  GIVEN the save open with "Aesthetics from exports" on and "Edit aesthetics
                anyway" off (every start of the tool)
           WHEN the Appearance section (open), the team operations menu, the Savefile menu
                and the import dialog are drawn
           THEN the FPC toggle and the team-wide FPC switch, the boots and gloves assignment,
                Clear visual flags, Fix database and the imports' aesthetics section
                are disabled, each with the ownership line as its tooltip, while Apply
                aesthetics patch is enabled; WHEN the ownership line's link is clicked, on a
                PES 17 save too, THEN the patch panel opens
SE-GUI-23  GIVEN the save open on a team and the aesthetics editable (the setting off, or on
                with "Edit aesthetics anyway" switched on)
           WHEN a team operation runs from its menu (Set edited flag, Set boots and gloves for
                everyone in incremental mode, Set player names to positions, Clear visual flags,
                the last also by Ctrl+F)
           THEN every player of the team carries the operation's values, as one undoable edit,
                and the saved file holds them
SE-GUI-35  GIVEN the save open with "Aesthetics from exports" off (the default)
           WHEN the Appearance section (open), the team operations menu, the Savefile menu
                and the import dialog are drawn
           THEN no ownership line and no "Edit aesthetics anyway" switch are drawn, every
                path SE-GUI-22 names is enabled, and an Appearance edit lands in the record
                as an ability edit does; GIVEN the setting switched on in the settings menu
                THEN the next frame draws the switch, off, and the paths disabled
SE-GUI-24  GIVEN the save open on a player
           WHEN Set all stats to N, Bump all stats by N, or Copy or Swap in the Copy/swap
                stats window runs from the player operations
           THEN his ability values are the operation's result (Set and Bump kept within 40 to
                99, weak foot, form and injury untouched; Copy and Swap over the parity row's
                field set, positions, skills and COM styles included), as one undoable edit,
                and the saved file holds them; WHEN Bump all stats is opened again THEN its
                field holds the last N used
SE-GUI-25  GIVEN the team view's Tactics on preset 1
           WHEN the preset bar's Copy/swap, which lists Copy to 2, Copy to 3, Swap with 2 and
                Swap with 3, runs Copy to 2, then the formation bar's, on Kick-off, runs Swap
                with In-possession
           THEN preset 2 equals preset 1 before the swap, the two formations are exchanged, each
                as one undoable edit
SE-GUI-90  GIVEN SE-GUI-26's three discovered saves, a PES 21 save in another folder opened in
                 an earlier run (the `recent_files` setting), and no save open
           WHEN the view is drawn
           THEN the welcome panel in the middle of the view, titled "Save editor", lists the
                three saves by version, the first PES 21 one with Ctrl+1 beside it and the PES
                19 one with Ctrl+9, under Open… with Ctrl+O and the heading Open from
                Documents, then under the heading Recent files the save opened in an earlier
                run, labelled `[PES 2021] <its folder>\<its file name>`; each heading's text
                starts where the entries' text does; no modal layer is up; WHEN the PES 19
                entry is clicked THEN that save opens and the panel is gone; GIVEN no save
                discovered and none opened THEN the panel reads "No PES saves were found in
                Documents." under Open from Documents; GIVEN the earlier run's save deleted
                THEN no Recent files heading
SE-GUI-91  GIVEN the PES 2021 save on /gd/ (722), its player 10 selected (LB; 12 and 17 share
                 his ability stats and cards as RBs, 13 his ability stats alone, 19 all
                 three)
           WHEN Select all similar players is clicked
           THEN its window shows Position, Cards and Stats ticked and /gd/ chosen, its button
                `Select 2 players`; WHEN Position is unticked THEN `Select 4 players`; WHEN
                Cards is unticked too THEN `Select 5 players`; WHEN Every team is chosen THEN
                the count adds every other team's player with his ability stats; WHEN the
                three are ticked again on /gd/ and Select is clicked THEN rows 10 and 19 are
                filled and the view is titled `2 players`, and the list has not moved; WHEN
                row 10 is clicked, the window opened again, Every team chosen and Select
                clicked THEN the selector reads All teams and the list has scrolled just far
                enough to show row 10, which stands at the list's bottom edge
SE-GUI-92  GIVEN /gd/'s players 10, 12, 17 and 19 selected together
           WHEN the view is drawn
           THEN it is titled `4 players`, the toggle's Appearance disabled; Height reads 175
                and Speed 82, both editable; the Name and Shirt name boxes are empty and
                locked; the Registered position combo, the Stronger foot toggle and the LB
                and RB ratings show no choice and stay enabled; no position cell is marked
                registered; no AATF mark and no Cards used badge are drawn; a skill or COM
                playing style only some of the four hold shows its checkbox's mixed mark and
                stays enabled, while one all four hold is ticked; WHEN such a card is clicked
                THEN none of the four holds it, and the next click gives it to every one,
                each one Undo; WHEN Speed is set
                to 85 THEN all four read 85, the unsaved changes list shows four Speed rows,
                and one Undo puts all four back to 82, the four still selected; WHEN the
                Stronger foot's Left is clicked, then LB's label THEN all four are
                left-footed and registered LB, and two Undos put each one's own back;
                GIVEN player 19's nation changed first, WHEN the four are selected THEN
                Nation shows no choice and stays enabled, and a nation picked in its list is
                all four's, one Undo putting each one's own back; GIVEN player 19's Height
                changed to 181 first, WHEN the four are selected THEN Height is empty and
                locked, and WHEN that change is undone THEN Height reads 175 again,
                editable; GIVEN 10, 12 and 17 selected, WHEN 19's row (Height 181) is
                Ctrl+clicked THEN Height is empty and locked in that click's own frame;
                GIVEN the four differing on the stronger hand alone, WHEN they are selected
                THEN the Stronger hand toggle shows no choice and stays enabled while every
                other field shows the first one's value; WHEN Make Gold is pointed
                at THEN its hover reads `Give the 4 players the Gold tier's values from the
                AATF rules in use`, and WHEN it is clicked THEN each of the four holds the Gold
                tier's values for his own data, one Undo putting all four back; GIVEN an
                imported rules file whose Silver tier fails for player 12, WHEN Make Silver
                is clicked THEN none of the four changes, Undo has nothing to undo, and the
                `Cannot apply the tier` dialog shows the error, its message starting with
                player 12's name and /gd/; WHEN Set stats is clicked
                with 70 beside it THEN every ability stat of the four reads 70, one Undo;
                WHEN the Player menu's Set all stats opens THEN its line reads `Set all of
                the 4 players' ability stats to`, and its Set sets the four, one Undo; WHEN
                Bump all stats' Add button adds 2 THEN each one's stats are his own plus 2,
                one Undo (neither dialog has an OK);
                WHEN the Edit menu is opened over a stats copy THEN Paste's hover reads
                `Pastes the copied stats onto 4 players`; WHEN Ctrl+V pastes a stats copy
                THEN all four hold the copied stats, the notice ending `pasted onto 4
                players.`, one Undo; WHEN Ctrl+C is pressed THEN nothing is copied, and the Edit
                menu's Copy is disabled, its hover saying to select one row
SE-GUI-93  GIVEN /gd/'s player 10 selected
           WHEN player 12's row is Ctrl+clicked
           THEN rows 10 and 12 are filled and the view is titled `2 players`; WHEN row 10 is
                Ctrl+clicked THEN player 12 alone is selected, his own view shown; WHEN row 13
                is Ctrl+clicked and then row 19 clicked THEN player 19 alone is selected; WHEN
                Select all similar players is hovered with 12 and 13 selected THEN it is
                disabled, its tooltip "Select one player first"
SE-GUI-94  GIVEN the save open on All teams, /gd/'s player 72205 selected on his Stats screen
           WHEN the screen toggle's Squad is clicked
           THEN the player list is gone; the Team selector stands on the toggle's row, reads
                /gd/ and lists no All teams; the table shows /gd/'s 23 players in roster
                order; the toggle's four buttons stand where they stood on Stats; WHEN /f/ is
                picked in the selector and Stats is clicked THEN the selector reads All teams;
                GIVEN 72205 selected again, WHEN Squad and then Gameplan is clicked THEN
                Gameplan shows /gd/'s screen, /gd/'s row selected; WHEN Squad and then
                Appearance is clicked THEN Appearance shows 72205's; GIVEN the selector on /e/ instead, its player 71701 selected, WHEN Squad is
                clicked, /f/ picked and Stats clicked THEN the selector reads /f/
SE-GUI-95  GIVEN the save open on /gd/, the official ruleset picked
           WHEN Squad is drawn
           THEN the slot, the name and Pos (the registered position) stand left of the group headings General info,
                Main stats, Playable positions, Ability stats, Skills, Tricks and COM playing
                styles, in that order; Scissors Feint is a column of Tricks, not of Skills; Ability
                stats has a Tight Possession and an Aggression column and Main stats a
                Stronger hand column; the Speed heading reads upwards and CB's across; WHEN
                the pointer rests on the Speed heading THEN its tooltip `Speed` shows at once,
                with no hover delay, and on CB's `Centre Back`; 72203's row reads his own
                values in the columns' order, Form, Injury Resistance and the weak foot's two
                as the game numbers them, and the Captain radio is on in the captain's row
                alone; WHEN the table is scrolled to its right
                and bottom ends THEN the slot, name and Pos columns and both heading rows are
                drawn where they were, and the headings' row stays as tall as the tallest
                upward heading of the whole table, whichever part is in view; at every frame
                of a scroll a heading keeps its place over its column's cells; the names
                stand at the Name column's left padding, one wider than the cell cut at its
                right padding; Weak Foot Accuracy's column, its heading upwards, is as narrow
                as its values with their padding, not as wide as its heading across; the
                groups' edges and the frozen columns' right edge end at the last row's bottom
                when the rows end above the view's; GIVEN the PES 15 save instead THEN there
                is no Tight Possession, Aggression, Physical Contact, Clearing, Reflexes,
                Coverage or Stronger hand column; GIVEN a window wider and taller than the
                default THEN the table's left and right edges each move out by half the
                extra width and its bottom down by the extra height, while the Team selector
                and the toggle stay where they stand at the default size; at either size the
                table's right edge stands 14 points before the window's, where the other
                screens' frames end
SE-GUI-96  GIVEN Squad on /gd/, the official ruleset picked, player 72203 holding Heading and
                 Scissors Feint and 72207 Heading alone
           WHEN the Show row's Ability stats is unticked
           THEN the Ability stats heading and its columns are gone; WHEN None is clicked THEN
                only the slot, name and Pos columns are left; WHEN All is clicked THEN every
                group is shown; WHEN the Cards
                toggle is set to Owned THEN the Skills, Tricks and COM playing styles
                columns give way to two Cards held columns, 72203's row reading Heading then
                Scissors Feint, 72207's Heading in the first, every other row empty; WHEN it
                is set to Short THEN 72203's row reads Heading then Scissors, and hovering
                Scissors shows Scissors Feint; after each of these clicks the first row's top
                stands where it did; WHEN a
                held card is clicked and Space pressed THEN nothing changes; WHEN the view is
                built again from the tool's settings THEN the toggle still reads Short; GIVEN
                72203 holding only Heading and the COM playing style Trickster, and the toggle
                on Owned, WHEN Skills is unticked THEN his row reads Trickster alone; GIVEN the
                dbc7 ruleset, which sets no cards apart, THEN the Show row has no Tricks and
                no Free cards box; GIVEN a window wider than the default THEN the Show row
                ends where the line under the title does, and the table starts below it
SE-GUI-97  GIVEN Squad on /gd/, 72210's Speed set to 90 and 72204's to 70
           WHEN the Speed heading is clicked
           THEN 72210's row is first and 72204's last, the 21 others between them in roster
                order, the heading's triangle pointing down and the column lighter than its
                neighbours; WHEN it is clicked again THEN 72204's row is first, 72210's last,
                the triangle pointing up; WHEN it is clicked a third time THEN the rows are in
                roster order and no triangle is drawn; and the session's roster order is
                unchanged and no unsaved change is listed; GIVEN 72210's Speed the active cell
                WHEN the table is sorted by Speed THEN his Speed is still the active cell; GIVEN
                72210's Weight 100 and the others' 99 WHEN the Weight heading is clicked THEN
                72210's row is first; GIVEN 72210 a GK, 72204 a CB and 72203 an AMF WHEN the
                table is sorted by Pos, smallest first, THEN their rows stand in that order;
                WHEN any other heading is clicked THEN the table is sorted by its own column,
                the ability stat Heading's and the card Heading's included; GIVEN the table
                sorted by Stronger hand WHEN a PES 15 save, which has no such column, is opened
                and Squad clicked THEN the rows are in roster order and no triangle is drawn;
                GIVEN SE-GUI-96's held cards and the Cards toggle on Owned WHEN
                the first Cards held heading is clicked THEN 72203's row is first and 72207's
                second
SE-GUI-98  GIVEN Squad on /gd/
           WHEN 72202's GK rating is clicked, 72203's Offensive Awareness Shift+clicked, 88
                typed and Enter pressed
           THEN the three players' Offensive Awareness read 88 and every rating in the block C,
                the unsaved changes list shows three rows, and one Undo puts all three back to
                77; WHEN the same block gets A typed and Enter THEN every rating in the block
                reads A and the Offensive Awareness cells keep their values; WHEN 99 is typed
                and Escape pressed, or 120 typed and Enter pressed over the same block, THEN
                nothing changes; WHEN 72205's Speed is clicked, 66 typed and Down pressed THEN 72205's
                Speed reads 66 and 72206's Speed is the active cell
SE-GUI-99  GIVEN Squad on /gd/, 72201 the captain, 72203 holding Heading
           WHEN 72201's Heading cell is clicked, 72203's Shift+clicked and Space pressed
           THEN neither holds Heading; WHEN Space is pressed again THEN both hold it, each
                press one undo step; WHEN 72201's Heading box is clicked THEN none of 72201,
                72202 and 72203 holds it, as one undo step, and their three cells stay
                selected; WHEN 72205's Captain cell is clicked THEN its radio is
                filled and 72201's empty, the team's captain is roster slot 4 (counting from
                0), and one Undo makes 72201 the captain again
SE-GUI-100 GIVEN Squad on /gd/
           WHEN 72202's Pos cell is clicked, 72203's Shift+clicked and Enter pressed
           THEN a list of the 13 positions opens at 72203's cell; WHEN LB is picked THEN the
                three Pos cells read LB, as one undo step; WHEN 72204's Playing style cell is
                double-clicked THEN its list of playing styles opens there
SE-GUI-101 GIVEN Squad on /gd/, the official ruleset picked, Live AATF on and its first check
                 returned (every /gd/ player is registered CB with no position rated A)
           WHEN the table is drawn
           THEN each of the 23 Pos cells carries the error's mark behind its value, its
                tooltip naming Registered position; the names of the eleven starters, 72201 to
                72211, carry the error's mark at the cell's right end, for Fielded position,
                which no column shows, and the other twelve names none; the dock lists the
                team-wide issues (Tier count, Height quota, Goalkeepers) first and no cell
                carries them; every column is as wide, and every row as tall, as with Live
                AATF off; WHEN 72215's CB rating is set to A and the check returns THEN his Pos
                cell carries no mark
SE-GUI-108 GIVEN Squad on /gd/, 72203 holding Heading
           WHEN 72203's Offensive Awareness is clicked, then 72206's and 72210's names
                Ctrl+clicked
           THEN those three rows' number and name are filled and no other row's, and their
                Offensive Awareness cells are the selected ones, 72210's the active one; WHEN 88
                is typed and Enter pressed THEN the three read 88 and 72204's and 72205's still
                77, one Undo putting the three back to 77, and the three stay selected; WHEN Up
                is pressed THEN 72209's Offensive Awareness alone is selected; GIVEN 72203's
                Offensive Awareness clicked, WHEN 72206's Speed and then 72201's Heading (the ability) are
                Ctrl+clicked THEN those three cells are the selected ones and no other, 72201's
                Heading the active one, and WHEN 72206's Speed is Ctrl+clicked again THEN it is
                no longer selected and 72206's row not filled; GIVEN 72203's, 72206's and
                72210's Heading cells selected apart, WHEN 72210's Heading box is clicked THEN
                all three hold Heading, one Undo putting each one's own back; WHEN 72215's Speed
                is clicked THEN no row is filled and 72215's Speed alone is selected; GIVEN the
                save on All teams, /gd/'s 72210 and 72212 and /e/'s 71701 selected together on
                Stats, WHEN Squad is clicked THEN the selector reads /gd/, 72210's and 72212's
                rows are filled and the active cell is on 72210's row; WHEN Stats is clicked
                THEN the selector reads All teams and the view is titled `2 players`; GIVEN
                72203's Speed the active cell, WHEN 72206's number is clicked THEN 72206 is
                selected and his Speed is the active cell, and WHEN his Pos is clicked THEN his
                Pos is; GIVEN 72203's, 72206's and 72210's Offensive Awareness selected, 72210's
                the active cell, WHEN Shift+Right is pressed THEN 72210's cell in the next column
                is selected too, 72203's and 72206's Offensive Awareness stay selected, and their
                cells in the next column do not; GIVEN 72203's Age clicked WHEN the pointer is
                dragged with Ctrl held from 72206's Age to 72208's Nation THEN 72203's Age and the block from 72206's Age to 72208's Nation
                are selected, and WHEN the pointer is then dragged without Ctrl from 72204's Age
                to 72205's Age THEN those two alone are selected
SE-GUI-114 GIVEN Squad on /gd/
           WHEN an arrow is pressed at the table's edge with a block or cells selected apart
                THEN the selection shrinks to the active cell and the cells apart end, Up on
                the first row and Right on the last column alike; WHEN Shift+Up is pressed
                with cells apart THEN the block takes in the row above and the cells apart
                stay, and a plain Up then ends them; WHEN a block is dragged and a cell
                Ctrl+clicked after it THEN the clicked cell is active and the block's cells
                stay selected apart; WHEN a cell is Shift+clicked with cells apart THEN they
                stay selected and the clicked cell is selected with them; WHEN text is typed
                and Enter pressed with cells apart in different columns THEN each takes the
                text in its own column and each row's other column keeps its value; WHEN a
                third cell, on a row already holding one, is Ctrl+clicked and a value entered
                THEN all three take it, and one Undo takes all three back
SE-GUI-115 GIVEN Squad on /gd/, 72203's Finishing alone set to 88 and its cell clicked
           WHEN Ctrl+C is pressed
           THEN the system clipboard holds `88` alone and a notice says that his Finishing was
                copied; WHEN 72205's Finishing is clicked, 72207's Speed and 72208's CB rating
                Ctrl+clicked and Ctrl+V pressed THEN the two stats read 88, the rating keeps
                its letter, the notice reads `88 pasted into 2 cells.` and one Undo takes both
                back; WHEN Ctrl+V is pressed twice THEN the second paste gives the same notice
                and no undo step; WHEN the text handed back is `88` and a line end THEN it is
                pasted as `88`; WHEN it is a player's stats copied on the Stats screen, or
                `120`, THEN nothing changes and no notice shows; GIVEN 72203 holding Heading, his
                Heading cell clicked and copied THEN the text is `1`, and pasted onto 72204's
                Heading it gives him the card; GIVEN the Cards toggle on Short THEN a card's
                cell copies its short name, a paste onto it changes nothing, and an empty cell
                copies nothing, the Edit menu's Copy dead on it (`The active cell is empty`);
                GIVEN 72203's Finishing clicked THEN the Edit menu's Copy and Paste do what the
                two keys do, Copy's tooltip naming his Finishing and Paste's reading `Pastes
                into the selected cell`, or `cells` with two selected; GIVEN the empty space
                clicked THEN Ctrl+C and Ctrl+V do nothing and both entries are dead, their
                tooltips reading `No cell is selected`
SE-GUI-116 GIVEN Squad on /gd/, 72206's Finishing 80, 72203's 75 and 72209's 70, more than any
                other's but 72210's, the table sorted by Finishing and the three cells selected
                as a block from 72206's to 72209's
           WHEN 60 is pasted
           THEN the three read 60 and 72209's cell alone is selected, so a second paste reaches
                him alone; GIVEN his 61 and a block from his Speed to 72203's, in the row
                below, WHEN an undo gives him 60 again, which puts 72206 between the two, THEN
                72203's Speed alone is selected; GIVEN 72203's Finishing 80, 72207's 76, 72205's
                75 and 72209's 70 selected as a block WHEN 90 is pasted, which changes the order
                of the two in the middle, THEN the block stays and a second paste reaches the
                same four
SE-GUI-109 GIVEN Squad on /gd/ in roster order, 72203's Finishing clicked
           WHEN Down is pressed
           THEN 72204's Finishing is the active cell and 72204 the selected player; WHEN Right
                and Tab are pressed, then Left and Shift+Tab, THEN the active cell moves two
                columns right and comes back; WHEN Shift+Down is pressed twice and Shift+Right
                once THEN the selected cells are 72204's, 72205's and 72206's in those two
                columns; WHEN Up is pressed THEN 72205's cell alone is selected; WHEN 72208's
                Finishing is clicked and 72210's Shift+clicked, or the pointer dragged from the
                one to the other, THEN the Finishing cells of 72208, 72209 and 72210 are
                selected; WHEN the Finishing heading is clicked THEN 72210's cell alone is
                selected; WHEN PageDown is pressed THEN another player is selected and the
                active cell is in his row; GIVEN 72203's Finishing clicked and 72206's and
                72210's names Ctrl+clicked, WHEN the table's horizontal scroll bar is pressed
                THEN the three rows stay filled; WHEN 88 is typed and the empty space below the
                rows clicked THEN the three Finishing cells read 88, no cell is drawn selected or
                active, no row is filled and 72210 is the selected player; WHEN 99 is typed,
                or Enter or Shift+Enter pressed, THEN nothing changes; WHEN Down is pressed THEN
                72210's Finishing is the active cell again, alone selected; GIVEN 72203's Heading card clicked and
                the empty space clicked, WHEN Space is pressed THEN his Heading is unchanged,
                and WHEN Tab is pressed THEN his Heading is the active cell again; GIVEN the
                empty space clicked, WHEN Stats and then Squad are clicked THEN the active cell
                is drawn again; GIVEN 72210 moved to another row, his Finishing clicked and the
                empty space clicked, WHEN the move is undone THEN his Finishing is the active
                cell again, on the row he went back to; GIVEN the empty space clicked, WHEN
                72206's Finishing is Ctrl+clicked, or Shift+clicked, THEN it alone is selected;
                GIVEN the empty space clicked, WHEN 72206's Heading box is Ctrl+clicked, or
                Shift+clicked, THEN its cell alone is selected and the card unchanged; GIVEN the
                last row's Pos list open over the empty space, WHEN LB is clicked in it THEN LB is
                written and the Pos cell stays active; GIVEN every group hidden by the Show
                row's None and 72203's Pos clicked, WHEN the space right of Pos is clicked THEN
                no cell is drawn selected
SE-GUI-113 GIVEN the PES 17 save open on team 734 under the official rules, on Squad
           WHEN the table is drawn once the players' medal tiers are read
           THEN the Pos cell of each player the rules read as gold, silver or bronze is
                outlined inside its edge in that tier's colour, and no other Pos cell is; WHEN
                the Speed heading is clicked THEN each outline stays on its player's row
SE-GUI-26  GIVEN two PES 21 saves and one PES 19 save under the test's Documents folder, the
                 PES 19 one the newest, no folder remembered from an earlier open, and one of
                 the three opened earlier in the session
           WHEN the File menu is drawn
           THEN it reads Open… with Ctrl+O, Save with Ctrl+S and Save as… with Ctrl+Shift+S,
                the two disabled while no save is open; then, under a separator, the weak
                heading Open from Documents over the three discovered saves, each labelled
                by its version alone, the first PES 21 one with Ctrl+1 beside it and the
                PES 19 one with Ctrl+9; then, under a separator, the weak heading Recent
                files over the recent save, labelled with its version in brackets, its
                folder and its file name (`[PES 2021] <folder>\<file name>`); then, under a
                separator, Close save with Ctrl+W, disabled, and Exit with Ctrl+Q; and no
                other separator; GIVEN no save opened earlier THEN no Recent files heading
                and its separator; GIVEN no save discovered THEN the weak line `No PES saves
                were found in Documents.` stands under its heading; GIVEN two
                recent saves WHEN the older is clicked THEN it opens and stands first under
                Recent files; GIVEN thirteen discovered saves and ten recent ones in a
                1280 × 600 window WHEN the File menu is opened THEN Open…, Close save and Exit
                stand inside the window, and scrolling the menu brings the oldest recent save
                into view while they stay where they are, and in a window the whole menu fits it
                opens with no scroll bar and no shortcut moves as it opens; WHEN the menu is
                closed and Ctrl+9 is pressed
                THEN the PES 19 save opens, and WHEN Ctrl+7 is pressed (no PES 17 save found)
                THEN the file picker opens; WHEN Ctrl+Shift+9 is pressed, or Ctrl+9 while the
                Name field holds the keyboard, THEN nothing opens and no prompt shows; WHEN
                the menu's Open… is used THEN the picker starts in the PES 19 save's
                folder, the newest discovered one's, whatever the selector holds, and with
                no save discovered, in no folder; WHEN a save is then opened from
                `<test folder>/backups` and Open… is used again THEN the picker starts
                in `<test folder>/backups`, and still does after the editor is started again
                from the same settings, and WHEN that folder no longer exists THEN in the
                newest discovered save's again; WHEN Save as… writes a new
                path THEN the file replaced, if any, is kept once as its .bak; with the save's
                own PES running, Save of a save opened from another path, and Save as… to a
                new path outside the game's save folder, write with no question, while the game's own save as the new path gets SE-GUI-21's question
                first, its Reload and Save reading that save and writing it, the opened file
                unchanged; WHEN Ctrl+Shift+S
                is pressed with a save open, the Name field holding the keyboard, THEN the
                Save as… picker opens
SE-GUI-105 GIVEN the PES 2021 save open with one unsaved edit
           WHEN Close save is clicked in the File menu
           THEN the unsaved changes prompt shows; WHEN it discards THEN the welcome panel
                shows and Undo is disabled; GIVEN the save open with no unsaved edit WHEN
                Ctrl+W is pressed THEN the welcome panel shows at once, no prompt; WHEN
                Ctrl+W is pressed while the Name field holds the keyboard THEN the save stays
                open; WHEN Exit is clicked THEN the window's close is requested, as by its
                close button
SE-GUI-106 GIVEN the PES 2021 save open, a player holding nation 135 selected
           WHEN the view is drawn
           THEN the Nation combo reads `135 - USA` on the Name field's span (`135 - UNITED
                STATES` on the PES 2017 save; a held 100, which PES 2021 lacks, reads `100 -
                ?`); WHEN the list is opened THEN it lists the version's nations by ID, the
                held row in view on the first frame it draws; WHEN 231 is typed in the open
                list THEN `231 - SAN MARINO` is picked and scrolled into view, and one Undo puts
                135 back; WHEN `san` is typed instead THEN 231 is picked the same; WHEN `South
                S` is typed THEN 312 is picked; WHEN a pause of over a second parts two digits
                THEN the second starts a new ID, and one Undo after the list closes still puts
                135 back; WHEN `23 1` is typed THEN 231 is picked, a space ignored in an ID;
                WHEN `-ital` is typed THEN 215 is picked, a character that is no letter,
                digit or space ignored; WHEN Down is pressed in the open list, then 231 typed
                and Enter
                pressed THEN 231 stays picked; WHEN 231 is typed and Escape pressed, at once or
                over a second later THEN the list closes, the player holds 135 and Undo has
                nothing new to take back
SE-GUI-107 GIVEN SE-TOML-11's save
           WHEN it is opened
           THEN the status bar's warning reads `This save holds no cup team (ids 701 to
                920).`; WHEN the PES 21 fixture save is opened instead THEN no notice shows
SE-GUI-27  GIVEN the save open
           WHEN Output rosters to TSV runs
           THEN the file written holds, for every cup team, its name on a line of its own, then one
                tab-separated row per player (number, name, registered position, Finishing as
                the rating, captain mark, height, playing style, skills, COM styles), as
                4ccEditor's output does; WHEN
                Fix database is chosen THEN it runs with no question, as one undo step, and
                the notice names what it changed, each repair that changed a record
                (`Database fixed: base copies repaired, visual and strip flags cleared, kit
                slots reset` on a PES 17 save needing all four; `Database fixed: visual flags
                cleared` on one repaired before and edited since); Ctrl+Z restores every
                record it changed; WHEN it is chosen again
                THEN it changes nothing, adds no undo step, and the notice reads `Database
                already fixed.`; GIVEN a PES 21 save whose
                player 70101 has 70102 as his base copy WHEN the repair runs THEN 70102 is
                still his base copy, since PES 21's record has no base-copy flag to read
SE-GUI-28  withdrawn: the editor reads the selector for nothing, so no
           version warning shows (0.0.2-sel)
SE-GUI-29  manual  GIVEN a Texport written by SE-GUI-17's export from a PES 17 save, and (after
           0.0.1) from a PES 18, 19, 20 and 21 save
           WHEN it is imported through the game's own team import, in that version
           THEN the game accepts it and the imported team shows the exported squad and its
                players' names
SE-GUI-30  GIVEN the PES 17 save open on a team with violations under the active ruleset
           WHEN Live AATF is switched on
           THEN the docked panel reads `Checking <team>…` until the first check returns, then
                lists the team's violations under `N issues · <ruleset>`, its `Team-wide
                issues` group above every player's, a player's row's tooltip `Click to switch
                to this player`, a `FieldedNotA` row's `Click to show him on the team's pitch` and a
                team-wide row's none, and clicking a row
                selects that player (a `FieldedNotA` row his team's row, the named preset
                shown on a formation carrying the cross), a click on a team-wide row
                selecting nothing; WHEN an edit fixes one of them THEN the list stays,
                marked `checking…`, until the check returns, its row then gone and N one less,
                and an undo brings it back; WHEN another team is opened, or another ruleset
                picked in the toolbar's dropdown, THEN the list and N are that team's, or that
                ruleset's; the panel checks
                the selected row's team (a player's or a team row's own, another team's
                when the filter lists it), else the selector's (with All teams picked and nothing
                selected: `No team is open.`);
                GIVEN the PES 15 save with a team that passes THEN the header reads `<team>
                passes <ruleset> with no issues.`, and WHEN an edit breaks a rule and the last one is
                fixed THEN it reads so again; WHEN the tool is reopened THEN Live AATF is
                still on
SE-GUI-47  GIVEN the PES 17 save open on team 718 under DBC7, Live AATF on, one bench player's
                Speed raised one past his Regular tier's target, the check returned
           THEN the starting eleven's players with rows stand in the dock's left column and the
                bench player's in its right, each under the line naming him, both columns from
                the same top (718 has no rows of its own under DBC7: where a team has some, they
                stand above both columns at the full width, which `team_widgets`' tests pin)
SE-GUI-48  GIVEN SE-GUI-47's save, team, edit and check, the list in the dock
           WHEN the pop-out icon at the dock header's right end is clicked
           THEN the dock is gone and a window titled `Live AATF` holds the dock's count line
                and the same rows, the players' groups in one column in roster order (the
                bench player 71801's, slot 0, above the starter 71808's, slot 7),
                its dock icon left of its close button, where it stays the frames after a
                touch on the window; WHEN a row of 71801's group is clicked in the window THEN
                71801 (718's slot 0) is selected; WHEN the dock icon is clicked THEN the
                window is gone and the dock is back with its two columns; WHEN the list is
                popped out again and the window's close button clicked THEN Live AATF is off
                (the toolbar's button unfilled, no list, no marks), and WHEN it is turned on
                again THEN the list opens in the window, `live_window` read back from the
                settings
SE-GUI-49  GIVEN SE-GUI-48's save, team, edit and check, the list in the dock
           WHEN the close button right of the dock header's pop-out icon is clicked
           THEN Live AATF is off (the toolbar's button unfilled, no list, no marks), and WHEN
                it is turned on again THEN the list opens in the dock, `live_window` still off;
                the dock's close button is the window's in size and stroke, and stands right of
                the pop-out icon by the window's spacing between its dock icon and close button
SE-GUI-50  GIVEN the PES 17 save open on team 718 in the team view, the sidebar's selector on
                PES 2021 with a folder that passes its check, and the exe check reporting
                that PES 2017's folder does not exist
           WHEN the view is drawn
           THEN a `Set PES path` button stands in the pitch's bottom-right corner, its
                left edge as far from the bottom penalty box's right line as its right edge is
                from the pitch's right edge and its bottom from the pitch's bottom, within half
                a point, its tooltip names PES 2017, and every starter's portrait is the
                placeholder; WHEN the check reports PES 2017's folder holding `PES2017.exe`
                THEN the button is gone and the portraits are read from that folder, not
                from PES 2021's; WHEN it reports `PES2019.exe` there instead THEN it is
                back; WHEN it is clicked and the folder picker returns
                `<test folder>/Pro Evolution Soccer 2017` THEN the common settings'
                `pes_folder_path` reads `<test folder>/Pro Evolution Soccer 20**`, and the
                selector's setting is still PES 2021. Manual: the click opens the native
                folder picker. (The check itself, a folder's listing on a change and on the
                window's focus, is the shell's, ST-SIDE-03.)
SE-GUI-36  GIVEN SE-GUI-30's save and team, Live AATF on and its first check returned, one
                 player of the team breaking the Height rule alone and another breaking none
           WHEN the view is drawn
           THEN the toolbar's Live AATF is a button whose label holds the play sign, the list
                shows a cross beside the first player and a check mark beside the second; WHEN
                the first is selected THEN a cross stands beside the Height box, its tooltip
                the dock's line for that violation, and no other field carries one; WHEN an edit fixes the
                height and the check returns THEN both marks are a check mark and the cross
                beside the box is gone; WHEN Live AATF is switched off THEN no mark is drawn;
                WHEN another ruleset is picked THEN the old ruleset's result marks no row and
                crosses no field, and once the new one's check returns its marks are drawn
SE-GUI-37  GIVEN the PES 17 save open on team 701
           WHEN the list is drawn
           THEN a team row heads the team's players, naming 701 and the team with its colours
                1-2 as swatches; WHEN it is clicked THEN the detail shows the team view (its
                name, short name, colours, manager and stadium ids, the Kit slots… button, the
                Tactics), and the quick actions and the Player menu's entries are disabled, the
                Make buttons' tooltip "These buttons act on a player: pick a player row";
                WHEN the team's short name is edited THEN the team row carries the unsaved dot
                and none of its players does; WHEN the team row is dragged onto a player row
                THEN nothing moves; WHEN a player row is clicked THEN the player's Stats
                screen shows, its title's row his id then his name, under it General info,
                Skills and Ability stats side by side left to right at the 1280 × 780 window,
                their tops level; and no view draws "Save editor"
SE-GUI-38  GIVEN the save, player 70101's name set to the colour code `\x11cff0000ff` then `AB`,
                and his shirt name to 20 letters, before it is opened
           WHEN he is selected
           THEN the Name label reads "Name (12/61)", its count in the theme's quiet count grey (`#5a5a5a`, a
                disabled card label's, on the dark theme; `#9f9f9f` on the light one), and the Shirt
                name label "Shirt name (20/18)", the shirt field tinted with the warning colour, its count
                in the error colour, and its hover the "PES 2019
                and older show 18 letters" sentence; WHEN a letter is deleted from the shirt
                name THEN it reads "Shirt name (19/18)", still tinted, and a letter typed after it is
                refused; WHEN another is deleted THEN "(18/18)" is in the warning colour and the
                field untinted, and at "(17/18)" the count is in that grey; WHEN 47 bytes are typed as his name THEN "Name (47/61)", tinted, its hover
                the cut PES 2019 makes; GIVEN the PES 16 save THEN a player's Shirt name label's
                limit is 16 and its Name label's 46
SE-GUI-39  GIVEN the PES 21 save with team 718's preset 1, team 722's three presets and team
                701's Kick-off set to the formations of the draft's PES 21 sample save (the
                fixture's teams carry a fresh save's default formations), open on team 718
                (/f/), its Tactics on preset 1, fluid formation on
           WHEN Kick-off, In possession and Out of possession are shown in turn
           THEN the pitch's bottom-left corner reads `3-3-2-2`, `3-3-4` and `3-4-2-1`, as the
                game's formation screen does; WHEN team 722 (/gd/) is shown THEN its presets 1, 2
                and 3 read `4-2-1-3`, `4-3-1-2` and `4-3-2-1`; WHEN team 701 (/3/) is shown THEN
                it reads `3-3-1-3`, and WHEN its AMF's position is changed to CMF THEN `3-4-3`,
                and WHEN he is dragged to another spot instead THEN `3-3-1-3` still
SE-GUI-40  GIVEN the PES 21 save open on a player whose registered position is not SS
           WHEN the SS label of his Playable positions is clicked
           THEN his registered position is SS (General info's combo reads it, the SS cell is
                outlined) as one undoable edit, his ratings unchanged; WHEN Undo is invoked
                THEN the earlier position is back
SE-GUI-31  GIVEN the common settings' FPC hide IDs set to 60 (boots) and 12 (gloves), "Edit
                aesthetics anyway" switched on, and the player's Appearance screen open
           WHEN Hide default body is used on a player whose boots and gloves IDs are 0
           THEN his record holds boots 60 and gloves 12 and Appearance reads "The default body is currently hidden";
                WHEN Show default body is used THEN both are 0 again; GIVEN a player whose boots ID is
                55 THEN Appearance reads "The default body is currently shown"; WHEN Ctrl+I, the Player menu's
                FPC entry or the Team menu's Hide default body (Enable FPC) and Show default
                body (Disable FPC) run THEN they write and clear 60 and 12 the same; the
                Player menu's entry reads Hide default body (Enable FPC) on a player whose
                body is shown and Show default body (Disable FPC) on one whose body is
                hidden, and a player holding 55 and 11 keeps them
SE-GUI-32  GIVEN the save open and VTL11 picked in the toolbar's ruleset dropdown (SE-GUI-15)
           WHEN the tool is closed and reopened
           THEN the `aatf_ruleset` setting reads `vtl11`, the tool's other keys unchanged, the
                dropdown shows VTL11's description and the quick actions are VTL11's
                (SE-GUI-09), the settings menu's Save editor section holds no rules file row,
                and `check-aatf` run without `--rules` checks against VTL11; GIVEN the setting
                naming an imported file no longer in the data folder's `rules/` THEN at start
                the ruleset is the first built-in one and a warning notice says so, and no
                quick action, badge or list shows a load error; GIVEN it naming an imported
                file still there (Cup Rules) THEN at start the dropdown shows Cup Rules with
                no notice, and opened it lists the built-ins, then Cup Rules and its remove
                row, then Import rules file…
SE-GUI-44  GIVEN a save open and DBC7, which carries a logo and a page, the active ruleset
           WHEN the view is drawn at the 1280-wide window
           THEN the logo stands 28 points high, its right edge 14 points from the window's
                and its top 8 from the view's, and every other widget stands where it does
                under the same ruleset without a logo; its tooltip reads DBC7's name, a blank line, "Click to
                open the event's page:" and its page, each on its line, and a click
                opens the page; the toolbar's band, the panel's fill with a line under it,
                runs from the view's left edge to 14 points left of the logo, and with Live
                AATF on, Show suggestions shown and unsaved changes the bar's last widget
                ends inside the band; GIVEN a ruleset without a logo THEN nothing is drawn
                there and the band runs to the view's right edge
SE-AATF-08 GIVEN SE-AATF-03's save and the command started from a folder holding no file
                named `vgl27`
           WHEN check-aatf is run with --rules vgl27, then with --rules nosuch, then with
                --rules naming by its path a file called `vgl27` that is SE-AATF-07's
                official ruleset
           THEN the first prints SE-AATF-03's VGL27 violation; the second checks nothing,
                exits 2 and its error names `nosuch` and every embedded ruleset's stem; the
                third checks against the file: the VGL27 violation is not printed
SE-AATF-09 GIVEN a PES 17 save whose team 701 has, in preset 1's Kick-off set, its LB at
                (2, 10), and whose team 702 has the same in preset 1's In-possession set
                with Fluid formation off
           WHEN check-aatf is run with --rules spring26, then with --rules dbc7
           THEN the first prints one warning on team 701 starting `Preset 1, Kick-off: illegal
                formation.` and naming the LB by name, none on team 702 for it, and exits 0
                when no team has an error; the second prints no such warning; GIVEN a PES 19
                save whose team 701 has the same Kick-off set WHEN check-aatf is run with
                --rules spring26 THEN it prints the same warning on team 701
SE-AATF-10 GIVEN SE-GUI-77's save, team 300 holding an error-severity violation and
                the cup's teams none
           WHEN check-aatf is run with no --teams, then with --teams 300
           THEN the first prints nothing of team 300 and exits 0; the second prints
                team 300's violation and exits 1
SE-TL-06   GIVEN SE-TOML-11's save
           WHEN export-teams-list --yes is run
           THEN it is refused with `the save holds no cup team (ids 701 to 920)`, exits 2,
                and teams_list.txt is neither read nor written
SE-AATF-11 GIVEN SE-TOML-11's save
           WHEN check-aatf is run with no --teams, then with --teams 101
           THEN the first is refused with `the save holds no cup team (ids 701 to 920)` and
                exits 2; the second checks team 101 and is not refused
SE-REP-01  GIVEN a repro bundle (`plans/core/architecture.md` "Repro bundles") whose journal
                opens the save, sets player 70101's Height from the value the save holds to
                another and writes the save, the save so written its kept output
           WHEN `save-editor replay` is run on it
           THEN it prints that the write matches and exits 0
SE-REP-02  GIVEN SE-REP-01's bundle with the Height step taken out of its journal
           WHEN `save-editor replay` is run on it
           THEN it prints that the write differs, naming player 70101's Height with the
                replayed value and the written one, and exits 1
SE-REP-03  GIVEN SE-REP-01's bundle with the Height step's old value one above the value the
                save holds
           WHEN `save-editor replay` is run on it
           THEN it stops at that step, printing its line, the value the save holds and the
                one the step expected; it compares no write and exits 1
SE-REP-04  GIVEN SE-REP-01's bundle whose journal writes the save to the same path a second
                time after the Height step, the second write its kept output
           WHEN `save-editor replay` is run on it
           THEN it prints the first write as replaced by a later one and not compared, the
                second as matching, and exits 0
SE-REP-05  GIVEN SE-REP-01's bundle recorded by another Studio version
           WHEN `save-editor replay` is run on it
           THEN it prints both versions, replays the bundle as in SE-REP-01 and exits 0
SE-REP-06  GIVEN a file that is not a zip, then SE-REP-01's bundle with one byte of its kept
                input changed
           WHEN `save-editor replay` is run on each
           THEN each prints why it is not a bundle it can replay (not a zip; the input's
                bytes do not match the journal's SHA-256), replays nothing and exits 2
SE-REP-07  GIVEN SE-REP-01's steps kept as an earlier session (`plans/core/architecture.md`
                "Repro bundles", "Earlier sessions are kept on disk"), its save opened and
                written as decrypted sections and salt, once for a save of each version the
                tests hold
           WHEN `save-editor replay` is run on the bundle holding it
           THEN each save rebuilds to the journal's SHA-256 and the write matches; GIVEN one
                byte of a decrypted section changed THEN it prints that the rebuilt save does
                not match its SHA-256, replays nothing and exits 2
SE-REP-08  GIVEN SE-REP-07's earlier session as the bundle a report keeps under `sessions/`,
                for a save of each version the tests hold, and a folder that does not exist
           WHEN `save-editor unpack-session` is run on the bundle and the folder
           THEN the folder holds `inputs/0-<name>` and `outputs/0-<name>`, `<name>` the
                save's file name, each byte for byte the save the session opened or wrote,
                and it exits 0; GIVEN one byte of a decrypted section
                changed, the folder already holding a file, or a file that is not a zip
                as the bundle, THEN it prints why, writes nothing and exits 2
```

The full-look patch's `apply-patch` scenarios (SE-PAT-07 to 11) moved to
`spec/save_editor.md` "Acceptance" (worklog 8.36c).
