# Unlimited Tool Works: Save editor plan: Interchange formats

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Interchange formats in the UI

The formats themselves are specified in the [Savefile plan](../pes_savefile/README.md);
the editor exposes them as:

- **Team TOML export/import** per team (the `.4ccs`/`.4cct` successor: complete
  team + tactics + players including full aesthetics and ingame-face data).
  Export writes the command line's `export-toml` text for the selected team, and, as the
  command line does, refuses a destination that is the open save itself (a Team TOML written
  over it would lose it); the same refusal guards the Texport export.

  Import goes onto the team selected in the editor and offers the same section choices as
  4ccEditor's squad load (gameplay / aesthetics / tactics), and applies cross-version
  conversion, with a warning list when a value of the file does not fit the save. The dialog
  tells a picked file's format by its extension, upper or lower case (`CO.TOML` reads as
  `co.toml` does): `.toml` a Team TOML, `.4ccs` a squad file, `.4cct` a tactics file, any
  other name a Texport.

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
  stadium, with their edit flags, and the rivals go with gameplay; the two team colours, the
  banners, the kit slots and the strip flag go with aesthetics, the team's look.

  A shirt number past the target's range (420 on PES 2017, whose field ends at 255) is not a
  refusal: the import writes the range's end and lists the change among its notes, since one
  out-of-range number is no reason to keep the rest of the aesthetics section out.

  A refusal that comes from a chosen section's keys (a team name too long, with gameplay) is
  drawn under the section choices
  with Apply disabled, the choices still drawn, since unticking that section is how the member
  imports the rest. Two kinds of file are refused whatever the choices, the refusal drawn alone: one
  that cannot be read, such as a Team TOML with a rival past the highest team ID, and a `.4ccs` with
  more records than the target's roster. An import that would change nothing (the team's own file,
  or one applied already) draws Apply disabled and `The team already holds every value of the
  chosen sections.`, as the patch panel's empty list says so, rather than recording an edit
  that changes nothing. When such an import has notes, the file holds values that the team does
  not, so the line reads `The team already holds every value it can take from the chosen
  sections.`

  The section boxes read Stats, Aesthetics and Gameplan, the cup's own words for the gameplay
  and tactics sections (the comparator's Gameplay scope and the command line's `--gameplay`
  split the fields differently and keep their name). Apply ends their row, at its right edge,
  above the notes. Once applied, `Applied <file>. The changes stay unsaved until you click
  Save.` stands under it until the next change or Save. It also goes while no section is ticked,
  and while one is ticked that was left out of the Apply and would change the team or be refused,
  since the line would read as if that one had been applied.
  Before Apply no line says so, since nothing has changed yet (the patch panel says it after
  Apply too). An import that puts back what the save's file holds can leave nothing unsaved:
  the line that the team already holds every value then stands there.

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

  A group is one key in words, with its number of players. The words are the field's label on
  its screen or in the table of changes (`Hair length`, `Skin`), a stat's name at the save's
  version (`Tight Possession`), a skill's card name, or a motion, an edit flag or a preset's key
  with what it belongs to (`Dribbling motion`, `Preset 1 fluid formation`,
  `Preset 1 attacking instructions`). A key that no screen labels reads as its last part
  (`Kit slots`). The group lists each player's place,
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
  (`spec/pes_savefile/operations.md` "Texport (read + write)"). On a PES 2015-2016 save it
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

  The game's own import, measured on PES 2017, 2019 and 2021, differs in two ways the panel keeps:
  - the game offers only the Texport's own team as the target (PES 2020 and 2021 import onto it
    without asking), where the panel imports onto the selected team;
  - and the game writes into the save the team name a team bin in the DLC (a binary file the
    game loads from a CPK in its download folder) gives the target's id, whatever the file and
    the save named the team, where the panel writes the file's. On PES 2017, `/gsg/` imported
    onto a team the save names `/fgog/` and the bin `VGL 17` leaves `VGL 17`. On PES 2019,
    `/z/` imported onto a team the save names `/q/` and the bin `/a/` leaves `/a/`, and clears
    the team's "name edited" flag. PES 2021 does both too: with a cup's DLC in place, `UTW FILE`
    imported onto team 701, which the save names `UTW SAVE`, leaves `/3/`.

  So organizers retype each name (`/gsg/`) after importing the cup's Texports in game; PES 2015,
  2016, 2018 and 2020 likely do the same, unconfirmed (worklog 8.9k5 k5g). Editing that bin, which
  would spare them, is future work with no plan yet.
- **Aesthetics patch apply**: see `aesthetics.md` "Read-only aesthetics"; the patch is written by the
  Compiler, never by the editor.
- **`settings.toml` generation**: per player folder, for migrating a team to the
  [Compiler](../team_compiler/README.md)'s compile-time aesthetics (written to the savefile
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
  file's text as it will be written, each line whole in an area that scrolls sideways, and Write,
  disabled until the folder is one that exists,
  its tooltip saying why (`Choose a folder first`, `This folder does not exist`). A write that
  fails keeps the dialog open with the reason under the buttons, until another folder is
  chosen. A `settings.toml` already in the folder is
  updated in place (`update_toml`: its comments and layout kept, the values the record's, a
  key the file shows only commented out set on that line, a `star_rating` with a minus kept
  when the record holds its number),
  since user-facing TOML is edited, never regenerated. `ingame_face.toml` is written whole,
  its values all the record's and its comments the template's, so there is nothing of the
  member's to keep. A `settings.toml` there that does not parse is shown as the error and
  nothing is written, rather than replaced by the template. A value the record holds past
  its key's widest range (a PES 16 cup save's `goal_celebration_2` 183) refuses only the
  file that holds the key, shown as that dialog's error; the other file is generated as
  usual, since a value it does not hold cannot make it wrong.
