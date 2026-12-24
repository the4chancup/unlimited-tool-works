# Unlimited Tool Works: Savefile plan: Operations

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Save-to-save operations

What exists of this is in `spec/pes_savefile/operations.md` "Save-to-save operations".

**The comparator's scope follows the stats/aesthetics rule** (`plans/aesthetics_export/settings_toml.md`,
the star and attitude paragraph): a row is gameplay when its field affects play, and
aesthetics otherwise. `PlayerDiff::scope` today follows the compare script's byte slice (the
appearance block), which leaves three aesthetics on the gameplay side: the motions, the star
rating and playing attitude, which the export carries. They become aesthetics rows, in
`diff` and in the Save editor's Comparator alike; the appearance block's fields stay
aesthetics.

## Interchange formats

### Team TOML (new, replaces `.4ccs`/`.4cct`)

What exists of this is in `spec/pes_savefile/operations.md` "Team TOML". Planned on top of it:

**The settings a Team TOML still misses.** Everything the crate models survives the trip from a Texport through a Team TOML, but for what is left
out on purpose (the bench's last nine places, the shirt numbers of empty roster slots, bits no version uses). Three things that teams set in game
are not modelled, so a team brought into another save keeps what the slot held before:

- **Auto Lineup Select** (PES 17 and later): `auto_lineup_select` in `[tactics]`, after `switch_preset_tactics`. The game has two choices, Unedited
  and By Ability (`spec/pes_savefile/model.md` "The tactics record"), so the key is true for By Ability and false for Unedited.
- **The three rivals**: `rivals = [701, 702, 0]` in `[team]`, by team ID, 0 for Off. No save read holds a rival 0, so the number is free.
- **The four banner texts**: `banners = ["ALPHA", "", "", ""]` in `[team]`, 15 bytes each at most, the longest in any save read.

An import that changes the rivals or the banners also sets the game's edited flag for them, and each banner's number is written with its text, as the
game does (`spec/pes_savefile/model.md` "The team record"). The flags get no key: an import that leaves the values as they are leaves the flags too.

We add no key for the stadium's settings (goal nets, turf and the like), the emblem, the nationality, the callname, the stadium name, the partner
images, the manager's record or a player's commentary name, because nearly every team of the real cup saves leaves them at their default. The kit
slots belong to the aesthetics half.

**For 0.0.1: the bench is twelve, and the comments read as sentences.** A 4cc team has 23
players, and players past 23 are not supported (the Save editor's bench list shows 12 for a 4cc
team), so `bench_order` lists the first 12 of the record's 21 entries: the bench. The other nine
name no player of a 4cc team, and a member reading the file cannot tell them from the bench.
The game itself writes them as the roster slots the starting eleven and the bench leave out, in
ascending order (team 893 of a PES 2017 cup save: 23 to 31; some saves hold 255 there instead).

An import of a 12-entry `bench_order` writes those 12 and fills the nine as the game does: the
roster slots from 0 that neither `starting_eleven` nor the 12 name, ascending, as many as fit.
An array of another length is refused (`bench_order` holds 12 roster slots).

Before `[tactics.preset_1.formation_1]` a comment says how a formation's players are read: the
first entry is the player `starting_eleven` names first, and so on (`starting_eleven` and the
other roster-slot arrays count from 0, so slot 0 is `[players.01]`).

Every comment the export writes reads as a plain description for a member editing the file:

- no stored-byte jargon ("0-3 stored" is "0 to 3");
- no inverted phrasing ("shirt number, the roster's" is "shirt number");
- versions spelled as the appearance comments spell them ("PES 17 and later", "PES 17 only");
- nothing a member cannot act on ("the record's own field").

Where a comment cannot say what a value means in plain words, it says where the value comes
from ("as the game stores it").

**A written team name shows.** An import whose `[team] name` renames the team also sets the
team's name flag (`[team.edit_flags] name`), whatever the file says. The game shows a team's
stored name only with that flag set, and otherwise falls back to its slot's own label: on PES
2014, /gd/ imported onto team 853 showed as "Invitational 3" in game (2026-11-22), since
/gd/'s file carried `name = false`. The flag in a file describes the save it came from, where
the name may have been the slot's own; in the save it lands in, the name is the import's. With
a `name` key the file's flag is not read, and a `name` equal to the team's leaves the flag as
it is. We do not set the flag whenever `name` is present, because every export carries
`name`: a team's own file, which must change nothing (SE-GUI-17), would set its flag, and an
export imported back would no longer give the same save. Nor do we let the
file's flag decide when the names are equal: a second import of the same file would then
clear the flag the first one set. It is the team's twin of "a written name sets the
edited-player flag" (`spec/pes_savefile/operations.md`, the aesthetics patch). On PES 2015 to
2021 it follows from that rule and from PES 2014, not from a check in game yet.

**A written player name shows.** A player section whose `name` or `shirt_name` differs from the
player's stored one also sets his edited-player flag (`[players.NN.edit_flags] player`), and
with either key present the file's own `player` flag is not read. On PES 2019 a player's stored
names show only with that flag set, PLACEHOLDER otherwise (`spec/pes_savefile/model.md`, "What
the player's edit flags gate in game"), and a cup save's placeholder players hold it clear, so
a rename that left the flag clear would write a name the game never shows. The Save editor's
import carries the flag in the Aesthetics section, with the names (`plans/save_editor/interchange.md`,
the import's sections). Equal names leave the flag as it is, for the team's reasons above.

A team imported with 0.0.2, which wrote the file's flag, may keep it clear: importing the same
file again renames nothing, so the flag stays as it is. Renaming the team once, in the game or
by importing a file whose name differs, sets it.

**Roster order.** Export from a team that breaks 4cc's roster order (slot `NN` holding a player
other than `team id × 100 + NN`: `roster_order_breaks`, `plans/aatf_rules.md` "The host")
writes the slot as the save holds it, with a note on that slot's header line naming the player
it holds and the one the rule puts there ("holds player 80423, not 80403: an import writes
this record to slot 03, so it may no longer match 80423's aesthetics export").

A Team TOML lands players by slot, so the record leaves its id behind, and the aesthetics
export, which names players by id, no longer matches it. The note is how a member learns that
before applying the file. `apply` adds no note: the file holds no ids.

Measured 2026-10-22 (worklog 8.9): no current cup save breaks the rule; five older PES 16 saves
break it in 13 to 25 teams each.

**The manager id follows the team, as the base copy id follows the player.** An import
writes a `manager_id` equal to the file's `[team] id` as the target team's own id, as it
already does for a `base_copy_id` equal to the file's own player id. In a member's PES 2021
save (2026-11-12) every team's manager id is its own team id, and a file exported from team
876 and imported onto 886 left both naming coach 876. A `manager_id` that differs from the
file's team id is written as it is: it names a coach the member chose.

Two teams sharing one coach record is a fault PES 2017 does not show as one, while PES 2019
refuses the save (`spec/pes_savefile/codec.md`). In a PES 2017 save (2026-11-17), teams 701 and
702 both named record 701. Every pre-match and Edit screen drew both teams whole, with no blank,
error or crash. But team 701 lined up with team 702's saved starting eleven, its own players
standing in 702's slots and 702's captain slot, while 702 kept its own. So the game plan a match uses is found through the manager id, the last team
naming it winning (inferred from the one pair seen). An import that left a team naming
another's coach would quietly change that team's lineup, which is why the rule holds. The
maintainer's PES 2017 save holds a swap, /k/ (732) and Invitational 12 (862) each naming the
other's record; what a swap shows in game is not measured.

**Star rating and playing attitude move into `[players.NN.appearance]`.** They are
aesthetics (the rule above), so the Team TOML carries them where it carries the export's
keys, in the embedded table `[players.NN.appearance.presentation]` (`star_rating`,
`playing_attitude`, the stored values as the other appearance keys are), and no longer
beside the stats. The new key is `star_rating`, the name managers know, not the old
`star`. The old place is not read: until 1.0 the formats change without a migration, so a
file written before 0.0.2, which holds `star` and `playing_attitude` beside the stats, is
refused as any file with a key the import does not know is (`TeamTomlError::UnknownKey`),
and the member exports the team again or deletes the two lines.

**The rest of the numbers read as the screens show them.** 0.0.2 wrote form, injury
resistance, weak foot and the roster slots as the game shows them, because a manager
editing the file gets wrong a number unlike the one on screen
(`spec/pes_savefile/operations.md` "Team TOML", its goals). Two kinds of value read as
the save stores them, and follow the same rule:

- **`[tactics.auto] substitution`** is built, written as the name of the Gameplan
  screen's choice (the same goals).
- **A field whose every value has a name in the game's editor** is written as its name, as
  the appearance keys whose values are words already are (`sleeves = "short"`). They are
  `skin_color`, `iris_color`, `wrist_tape_color_left` and `wrist_tape_color_right`,
  `spectacles` and `spectacles_color`, `gloves_color`, `eyebrow_style`,
  `hair.accessory_color` and `hair.pes15_type`. Each name is its comment's words in
  lower case, joined by `_`, without a note in brackets or anything from a `;` on
  (`"dark_brown"`, `"rectangle_half_frame"`, and `"none"` from `0 none (skinhead,
  special)`). `hair.pes15_length` stays a number, though each of its values has a name:
  its values start at 1, while a label is stored as its place in the list, counted from 0.
  The 6-bit colour channels of the hair, eyebrows and facial hair stay numbers, since the
  game's editor gives them as numbers, 0 to 63, as their comments say. `skin_color` and
  the five strip keys are `settings.toml`'s and the other four `ingame_face.toml`'s; the
  Team TOML and the aesthetics patch hold both files' keys, so they change with them. As
  with the label keys those files already had, the Team TOML's stored ranges write a
  stored value past the names as its number, and its import takes a number as the save
  stores it.

The Save editor shows each of these values in the game's own words, as it shows the
formation settings' choices: Auto Substitution's four as PES 2017's Gameplan screen writes
them, OFF, Very Late, Flexible and Very Early. The named appearance values keep the names
they show today until an in-game check reads the game's own for each, and then show those.
So a file's name and the screen's words are two columns of one table in `pes_savefile`'s
model, never one made from the other by a casing rule: the game's capitals follow no rule
("OFF" beside "Very Late").

**Team colours stay three numbers from 0 to 63**, red, green and blue (`color_1 = [10, 20,
30]`), as the save stores them, because that is how the game shows them: its Team Colour
screen opens the same Create Colour editor as the strips', with R, G and B sliders from 0
to 63. The Save editor follows, as above: beside a team colour's
swatch it shows the three numbers, `10 20 30`, where it shows a hex colour today, and
so does its table of changes. Its colour picker's R, G and B fields read and take the
same 0 to 63 (`libs/color_tools.md`, the popup), and the field keeps the nearest colour the
save holds, as it does today. We write the game's
numbers, not a hex colour, because a hex colour is a number the game shows nowhere, so a
manager who reads a colour off the game's editor and types it into the file would have to
convert it.

Until 1.0 the formats change without a migration. An old Team TOML still imports, since
each of its numbers is a number as the save stores it. A `settings.toml` or `ingame_face.toml`
holding one of the old numbers is refused as the wrong type, and the comment beside the key
names its values. The Export upgrader writes the names, since it writes through the same
emitter.

The sample Team TOML in the Save editor's draft (`"pes17/718"` in `save_editor.js`) and
`aatf`'s `sample/team.toml` are exported again once both land. The work lands as two
slices, one per kind above. Each one's tests round-trip a stored value through every name
and through a number past them, and show that a Team TOML's old numbers are read as stored;
the appearance slice's tests also show a number in either export file refused.

### Texport (read + write)

What exists of this is in `spec/pes_savefile/operations.md` "Texport (read + write)". Planned
on top of it:

**Writing PES 2017.** `Texport::new` writes a PES 2017 file from templates and the open save,
as it writes 18-21, rather than by editing a real 5.6 MB file the app would have to ship. Ten
real files measured (2026-10-30) put everything but the team's records and emblem in a fixed
layout. The payload, 5,578,704 bytes, is zero but:

- `0x00..0x30`, the header template (`17`, `0x50`, `0x551f80`, `0x27d8`, `4`, `4`, then `0x0c`
  at `0x24`), then 32 bytes written zero: they differ in every real file, no digest of the
  payload tried matches them, and the game imports a file with them zeroed and its records
  changed;
- the emblem block, `0x50..0x10050`, written zero: the save holds no emblem image (a cup
  team's comes from the CPK, and PES 2017 goes on showing it after the import), and a real export
  of a team without one is zero there;
- `01 00 00 00` at `0x10050`;
- the records where the reader finds them: the team record at `0x10054`, the coach block at
  `0x10234`, the roster at `0x1028C`, the tactics at `0x10330`, and each filled roster slot's
  player from `0x510840` at the player record's stride, each the open save's own record
  bytes with the codec's fields written over them ("The records are the save's", below);
- the 8-byte tail `04 00 00 00 01 00 00 00`.

The container:

- the PES 2017 key;
- the description `Team Export Data 01` with the team's name at `0x80` (the number differs
  between real files, and the game lists the name);
- a 320 x 176 PNG thumbnail: the 4cc clover, the suite's own (`resources/thumbnails/`,
  rendered by a script from its SVG, whose shapes are the clover's
  `resources/symbols/f100-4cc-clover-ring.svg` and `f101-4cc-clover-leaves.svg`). The game's
  own (equal in all ten files: PES 2017's logo over a Team Export shield) is not shipped,
  since the suite ships Konami material only to make files the games read. The container's
  digests cover whatever PNG it holds: PES 2017 imports a file carrying the clover, but its
  list shows its own stock picture for every file, so the thumbnail is never seen in game;
- the identifier's 64 per-file bytes zero, then `TEXPORT` (the game imports a file with them
  zeroed);
- the writer's serial, which `new` takes from the caller (the open save's,
  `EditFile::serial`) and ignores on 18-21.

PES 2015 and 2016 stay `NoTemplate`: no file of theirs was studied for a writer, and no cup
asks for one.

**The records are the save's** (17-21): built, in `spec/pes_savefile/operations.md`
"Texport (read + write)", the paragraph "A written file's records are the save's".

### Aesthetics patch (new)

What exists of this is in `spec/pes_savefile/operations.md` "Aesthetics patch (new)" (the
format and `apply` on every engine, `interchange/aesthetics_patch`'s types, the compiler's
production of the file).

Still open:

- **The in-game checks of 8.36d**: that a compiled look shows on a player whose edit flags
  are clear. The patch leaves them as the save holds them, so if one is needed it is set,
  as a compiler-owned value.

## Player section population (Phase 19, DB generator)

The savefile half of the [DB generator](../db_generator.md), specified here and implemented in
that phase. From PES 19 the game writes a fresh `EDIT00000000` from the database with the
player count declared and **no player records**, so the day-0 save has to be given its
placeholder players before anyone (the game included) can edit them. The scripts do it with a
hex editor; here it is one operation:

```rust
/// Writes one base player per (team, slot) into the player section, ids `team*100 + 1..=n`
/// in team order, and sets the count. `overwrite = false` refuses a section that already holds
/// records (the day-0 save of a cup that was hand-populated is not to be flattened by accident).
pub fn populate_players(
    file: &mut EditFile,
    teams: &[TeamId],
    per_team: u8,
    base: &PlayerEntry,
    overwrite: bool,
) -> Result<usize, PopulateError>;
```

Rules:

- `base` is the version's **base player**, the `PlayerEntry` the scripts' EDIT-layout
  templates decode to (`Player_Edit_Base_NN.bin` + `PlayerAppearance_Base_16.bin` assembled as
  `player_edit.py` does; committed as a fixture with its provenance).
- The operation patches only `id` and `base_copy_id` (the record's own id copy,
  `base_copy_id == id` meaning "unset"), and from Phase 5 the appearance block's player id,
  set to `id` as real saves hold it.
- `per_team` is capped at the version's roster width.
- The payload's player section grows to `teams × per_team` records through `EditFile`, the
  one place player records are added, since `to_bytes` otherwise keeps the file's own record
  count and order.
- On 15–18 the operation is allowed but pointless (their fresh saves carry the players) and
  says so through a finding.

The PES 20 fixture is the day-0 save of a database these scripts generated, so populating a
copy with its player section stripped must reproduce it byte for byte.

---
