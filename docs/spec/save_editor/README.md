# Unlimited Tool Works: Save editor spec

The AATF rules are in [a file of their own](aatf.md), and so are the scenarios of
[Acceptance](acceptance.md).

## Background: 4ccEditor

4ccEditor (`Tools_4cc/4ccEditor`, the official repository's `origin/master`; its Autumn 26
edition, 2026-10-20, merged the Tactics tab and Texport import from the fork in
`Tools_4cc/4ccEditor-1`) is a raw Win32 C++ application that edits PES save files
(`EDIT00000000`, `EDIT.bin` on PES 2015) for PES 2015–2021.

The local `master` carries two of the maintainer's own experiments upstream does not have (the
"Make everyone else Messi" team action, out of scope), so read the official code through
`origin/master`.

Its codebase breaks down as:

| Component | Files | Size | Fate in the Rust port |
|-----------|-------|------|----------------------|
| Per-version save codecs | `pes15.cpp` … `pes20.cpp` | ~190KB | **Collapsed** into schema tables + one codec engine (`pes_savefile`) |
| Data model | `editor.h` (`player_entry` ~100 fields, `team_entry` incl. tactics) | ~30KB | Ported to `pes_savefile`; derives replace manual boilerplate |
| AATF rules tool | `aatf.cpp` | ~28KB | Ported as configurable rules (see below) |
| Comparator | `comparator.cpp` | ~22KB | Ported, merged with Midcupping's aesthetics diff |
| Misc tools | `fpc.cpp`, `data_util.cpp` | ~12KB | Ported (FPC invisibility; the bit engine goes into `pes_savefile`) |
| Crypto interface | `crypt.h/cpp` + `libpesXcrypter.dll` | external | **Replaced** by native Rust crypto in `pes_savefile` |

Portability is good: half the C++ is Win32 UI that gets replaced rather than
ported, and portable crypto reference implementations already exist. The codecs, the data
model, the bit engine and the crypto are built in `pes_savefile`
([spec](../pes_savefile/README.md)); the editor's own parts are the work below.

## Background: Midcupping

Midcupping (`Tools_4cc/Midcupping`) is a set of six standalone Python scripts
(PES 15/16/17 variants of two tools) used mid-cup, when re-running full exports
is too heavy:

- **`transplant-aesthetics-*.py`**: copies player appearance data (boots/gloves
  IDs, physique, strip style, ingame face) from a donor save into a base save,
  by player ID, ID pair, team, or team range; optionally in-place.
- **`compare-saves-*.py`**: diffs two saves aesthetically: per player, decodes
  boots/gloves/face IDs, taping, glasses, sleeves, inners, socks, undershorts,
  shirttail, winter gloves, skin color, plus a normalized hash of the ingame-face
  block, and prints what changed.

The second is absorbed into the save editor as the `diff` command and the comparator panel (the
operation lives in `pes_savefile`, "Save-to-save operations" in the [Savefile
spec](../pes_savefile/operations.md)). The first is not: aesthetics live in the exports now, so a
look copied into a save is overwritten by the next compile. Its successor copies a donor save's
looks into the team's export instead (after Release 0.1.0, "Aesthetics transplant" in the [Save
editor plan](../../plans/save_editor/aesthetics.md)).

---

## Feature inventory (the parity contract)

Everything 4ccEditor can do, with its fate in the port. This is the checklist the
implementation is measured against.

### Team operations

| 4ccEditor | Fate |
|-----------|------|
| Save squad (`.4ccs`) | Replaced by **Team TOML export** (full-fidelity, human-readable; see the [Savefile spec](../pes_savefile/README.md)) |

### Database operations

| 4ccEditor | Fate |
|-----------|------|
| AATF: current team / select teams | Kept (rules become configurable; see below) |
| Compare EDITs | Kept, merged with Midcupping's aesthetics diff (see "Comparator") |
| - | **Export teams list** (new): the open save's team names and IDs for 701–920 (in-game names are the `/xx/` names) merged into `data/teams_list.txt` through the same reconciliation the updater uses; added / kept / overridden shown for review, savefile wins conflicts, a change behind an unresolved conflict is dropped and the rest applied, never a blind overwrite (see the [Compiler spec](../team_compiler/pipeline.md), "Resolved decisions", "Teams list"). Lives here because this tool owns the open savefile |

### New (from Midcupping)

| Feature | Notes |
|---------|-------|
| Aesthetics transplant | Not carried over as a save-to-save copy; its successor writes the team's export, after Release 0.1.0 ("Aesthetics transplant" in the [Save editor plan](../../plans/save_editor/aesthetics.md)) |
| Aesthetics diff | Part of the merged comparator |

### New (from the Compiler)

| Feature | Notes |
|---------|-------|
| Apply aesthetics patch | The compiler's `aesthetics_patch.toml` → current save: on every engine the route by which a compiled team's whole look reaches the official save. Each entry's `[appearance]` (the resolved look, motions included), `boots_id`/`gloves_id` and `base_copy_id`, and the resolved `name`/`shirt_name` entries (only from exports carrying the `write_names` marker). See "Read-only aesthetics" in the [Save editor plan](../../plans/save_editor/aesthetics.md) |

---

## Crate layout

The Save editor follows the standard tool-crate skeleton (core spec, "Tool crates") and elaborates
below it. The organizing principle: **`pes_savefile` owns every byte and every operation on the
model; this crate owns the session (the file that is open) and the command line over it.** If a
function here could be called without an egui context and without a `Session`, it belongs in the
lib.

```
crates/tools/save_editor/src/
├── lib.rs              # Tool (StudioTool impl) — wiring only
├── settings.rs         # editor settings (aatf_ruleset, live_aatf, aesthetics_from_exports,
│                       #   scroll_names)
├── cli.rs              # the subcommands of "CLI" below; runs libs/aatf's rules over the
│                       #   session's teams and maps the results to messages
├── messages.rs         # message catalog (the codes of "Messages" below)
├── session/mod.rs      # Session: the open EditFile and the operations the commands run
├── diff.rs             # the comparator's report (finding lines, and one JSON document for --json)
├── events.rs           # a command's findings stream and the worst severity among them
└── teams_list.rs       # the teams list as export-teams-list sees it
```

Placement rules:

- **No savefile bytes, offsets, or version `match`es in this crate.** Version gating in widgets asks
  the schema (`schema.has(PlayerField::Star)`), never `version >= 19`.
- **`session/` is egui-free.** It is the unit-testable heart of the tool and is what the CLI
  subcommands drive (and the window will, through its undo stack), so the CLI and GUI cannot
  diverge.
- The AATF *engine* (rules-file loading, Rhai evaluation) lives in `libs/aatf`; `check-aatf` here
  only feeds it the session's teams and renders the results.

---

## Comparator (gameplay + aesthetics)

The `diff` command is the merge of 4ccEditor's `comparator.cpp` with Midcupping's
`compare-saves-*.py` (the panel is Phase 8's):

- It takes a second save (the same version) and lists the differences of the cup teams' players.
- The two scopes are `PlayerDiff::scope()`'s (`DiffScope`, "Save-to-save operations" in the
  [Savefile spec](../pes_savefile/operations.md)); the lists below are the two references' rows,
  each a subset of ours.
- **Gameplay scope** (from 4ccEditor): names, IDs, basics (age/height/weight),
  every ability stat, playstyle, positions and ratings, COM styles, all skills,
  with old → new values.
- **Aesthetics scope** (from Midcupping): boots/gloves/face IDs, taping, glasses,
  sleeves, inners, socks, undershorts, shirttail, winter gloves, skin color, and
  the normalized ingame-face fingerprint (catches "the face was edited" without
  decoding every facial parameter), and the appearance block's player id.
- `--aesthetics` and `--gameplay` keep one scope; the report prints as one finding line
  per row, or as one JSON document with `--json`.

---

## CLI

The batch surface for the operations that came from scripts (Midcupping existed as
Python scripts precisely because GUIs can't be looped):

```
UTW save-editor export-toml ./EDIT00000000 --team 701 -o ./aaa.toml   # single-team full-fidelity Team TOML dump
UTW save-editor export-toml ./EDIT00000000 --all-teams --out-dir ./teams
UTW save-editor import-toml ./aaa.toml --base ./EDIT00000000 --out ./EDIT_new   # patch the base save
UTW save-editor apply-patch ./aesthetics_patch.toml --base ./EDIT00000000 --out ./EDIT_new   # the compiler's patch
UTW save-editor import-texports ./tactics --base ./EDIT00000000 --out ./EDIT_new              # every team file of the folder
UTW save-editor import-texports ./tactics --base ./EDIT00000000 --out ./EDIT_new --gameplan   # the tactics alone
UTW save-editor diff ./a_save ./b_save [--aesthetics | --gameplay] [--json]
UTW save-editor check-aatf ./EDIT00000000 [--teams 701,705-710] [--rules ./vgl27.4ccrules | --rules dbc7]
UTW save-editor export-teams-list ./EDIT00000000 [--yes]     # merge the save's team names/IDs into data/teams_list.txt
```

Rules every command shares:

- **Exit codes**, the Compiler's meanings:
  - 0 done;
  - 1 done with an error reported (a patch's team the save lacks, a Texport left out, an AATF error);
  - 2 refused before anything was written (a bad argument, a version mismatch, an unreadable
    file, a team or player the save lacks, a manager that another team has or the save lacks);
  - 3 a write failed (what was already written stands).
- **Writing a save.** A command that writes a save reads its source save (`--base`) and
  writes `--out`, which may be the same path; an existing output save is first copied to
  `<file>.bak` (one level, as every save does). There is no implicit base save and no command
  creates a whole EDIT. While there is a save at `--out`, a `--base` that is its `.bak` is refused,
  because the write would replace that backup with the save at `--out`. An import run twice from the
  same backup would then lose it, and start the second time from the save that the first run replaced.

  While the PES of that save's version is running (the source save's version, read before
  anything is written) and `--out` is that version's own save — `EDIT00000000` (`EDIT.bin`
  on PES 15) in its folder under `Documents\KONAMI`, the shape discovery finds, under any
  root — a command that writes a save writes only when given
  `--edit-mode-closed`, the member's word that the game's Edit mode is closed. The game can write
  the save it holds over the file when the member leaves Edit mode (PES 2021 even with nothing
  changed there, once a player's screens were opened). So a write made while Edit mode is open can be lost then unless Edit mode's Load reads it
  in first, while one made with it closed stands and opening Edit mode reads it in without
  restarting the game. Closed is the state the flag asks for: the only one that keeps the write
  with no step in game after it.

  Without the flag the command writes nothing and exits 2, its message naming the game and the
  flag. Not a warning followed by the write: a write made while Edit mode is open can be lost
  without a word, and the warning would come after it.

  A running PES of another version needs no flag, because a game only ever writes its own
  version's save; a write to any other file needs none either, the game writing back only its
  own save. Refusing on the version alone would refuse every edit of a copy for no protection.
  The compiler's savefile step follows the same rule (`spec/team_compiler/pipeline.md`,
  `savefile_skipped_pes_running`).

The commands:

- `export-toml` requires an explicit source EDIT and either `--team <id>` with `-o`/`--out <file>`,
  or `--all-teams` with `--out-dir <directory>` for one file per cup team of the save (ids 701
  to 920; `plans/save_editor/editing_ui.md` "Only the cup's teams are shown"), named
  `<id>.toml`. These forms are mutually exclusive; there is no implicit current-team selection.
  An existing TOML is replaced, with no backup. A `--team` the save lacks is refused, and so is
  an `--out` naming the input save itself (exit 2, nothing written): the no-backup rule is for a
  Team TOML, and replacing the save with one would lose it.
- `import-toml` requires the Team TOML, `--base <EDIT>`, and `--out <EDIT>`. It imports onto
  the team the document's `id` names, preserving unmodeled save data, and prints each import
  note (a converted or dropped value) on its own line. The file's sections are its selection: a
  section left out of the file is untouched, so the CLI has no section flags. A document with no
  `id`, or one the save lacks, is refused.
- `apply-patch` takes the patch, `--base <EDIT>` and `--out <EDIT>` exactly like `import-toml`.
  The patch holds, on every engine, compiled players' whole looks (the `[appearance]` entry, boots
  and gloves IDs, `base_copy_id`, and a `write_names` export's names:
  `spec/pes_savefile/operations.md` "Aesthetics patch (new)").

  It refuses a version or allocation-scheme mismatch before touching anything, prints the
  per-team summary (applied / skipped: not in save), and is the batch form of the GUI action.
  The savefile builder can apply a night's patches in one script. A team is listed as applied
  only when at least one of its players was written: a team the save holds whose patch players
  it all lacks prints only their skips.

  A skipped team or player is an error (exit 1) and the rest is written. A save holding none of
  the patch's players, with `--out` naming `--base`, is not rewritten, so its `.bak` stays the
  previous backup (SE-PAT-12).

  Like every command that writes a save (`import-toml`'s notes), its lines are printed once
  `--out` is written, or once that in-place write is skipped: a write that fails prints only
  its failure (exit 3), never a line saying what was written.

  The read-only lock is a GUI guard; a CLI command that writes aesthetics (an `import-toml`
  whose file holds aesthetics) is explicit by nature and is not gated.
- `import-texports` takes a folder, `--base <EDIT>` and `--out <EDIT>`, and brings in the Texports that a cup's managers sent, all at
  once. The organizer would otherwise import them one by one, in the window or in the game.
  - **The folder is read with its subfolders, at any depth, and files are told by what they hold.** PES 2015 to 2017 give every Texport the same
    kind of name (`TEXPORT00000000`), so the files of several managers fit in one folder only when they are renamed or kept in a
    subfolder each. Real folders hold names such as `TEXPORT00000000 maydave o`, which no rule on names would find.
  - **Each file goes onto the team whose ID it holds**, as the game's own import does. The window imports onto the selected team
    instead, because there the member has one file in hand.
  - **What is taken** is the whole file, its team name included, or with `--gameplan` only what the window's Gameplan box takes. A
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
    - the file, or a subfolder, cannot be opened. Whatever its name, nobody can tell what it holds. Links to folders
      count as such, and aren't followed: one that leads back to a folder above it would never end;
    - the save cannot take one of its values: a manager that another team has or that the save lacks, for example. Files are
      imported in the order of their team IDs, each checked against the save as the ones before it left it. With `--gameplan` the
      manager is not read, so such a file goes in;
    - the file is no Texport although its name says so: it ends in `.ted` or starts with `TEXPORT`, whatever the case. That is
      how a file cut short, or one still zipped, shows.
  - **Other files that are no Texport get a warning** and leave the exit code at 0: folders hold readmes, screenshots and saves too.
  - **Folders where every file and subfolder can be read and no file is a Texport, or is named as one,** are refused (exit 2) in one sentence that takes the place of the warnings,
    and nothing is written. So is a path that is no folder. Folders whose only Texports cannot be read are not refused: each file
    gets its error, and the exit code is 1.

  Once the save is written, it prints one line for each team imported, in the order of their IDs and with its file, then the notes, then
  the files left out, those with a warning among them. Notes and files left out are in the order of the files' paths. As with
  `apply-patch`, when no team was imported and `--out` is `--base`, the save is not written again, so its `.bak` stays the previous
  backup.
- `diff` prints the comparator's report to stdout, replacing the Midcupping compare scripts:
  the cup teams' players paired by id, each changed field as old → new, then the players only in one save
  (human-readable by default, `--json` for tooling). `--aesthetics` and `--gameplay` keep one
  scope. Saves of two versions are refused. Differences are its output, not an error: exit 0.
- `check-aatf` runs the active ruleset (`--rules`, else the one the `aatf_ruleset` setting
  names) over the cup teams the save holds (701-920, or `--teams`) and prints each violation
  with its team and, for a player's, the player. An error-severity violation makes the exit
  code 1, a warning alone leaves it 0. A rules file that fails load-time validation is refused
  with its findings (line or key path), so `check-aatf` doubles as the CLI's rules validation.

  Each violation is one finding line, `aatf_violation`, at the violation's severity:
  - the team;
  - the player for a player's violation, as the window's rows head him (`player=71802 - 10 - Bob`, his id,
    shirt number and name); for a roster slot holding another player than its own, the one who belongs there too
    when he is in the team (`expected`);
  - the rule named in words (`rule=Fielded position`);
  - and what is wrong, the sentence the window's AATF rows print (`problem=Attacking Prowess
    82, over the 77 the rules allow`; `spec/aatf_rules.md` "Hints at a valid value").

  The rules file's spellings (`FieldedNotA`, `attacking_prowess`) are for the program alone. A
  height row's sentence is followed by each of its players' lines after `; `, as the window
  draws them under it (`problem=... where its quota is 10; At 185: Stack Bros. (189),
  HELLOHELL; At 180: Let's Ghost`). Teams are printed in id order, each team's lines in the
  order its check returns them.

  Suggestions are not printed: the CLI has no "Show suggestions" toggle, and an unused
  allowance is not something to fix. A team whose check fails (a bug in the logic or in a
  custom check) is an `aatf_check_failed` error line and the other teams are still checked.
  `--teams` takes ids and inclusive ranges (`701,705-710`); an id the save lacks is refused
  (exit 2).

  The setting resolves as the window resolves it: an embedded ruleset's stem, else a copy of
  that file name in the data directory's `rules/` that loads, else the first embedded ruleset,
  Autumn 26, with the warning line `aatf_ruleset_gone` (a copy deleted or edited until it no
  longer loads; the check still runs).

  `--rules`, a command-line path, is relative to the current directory. When no file has that
  name, it is an embedded ruleset's stem, the name the `aatf_ruleset` setting stores
  (`--rules dbc7`), and a value that is neither is refused (exit 2) with every embedded stem
  listed. A file of that name wins over the stem.
- `export-teams-list` prints the merge summary (added / kept / overridden / unresolved) and stops
  unless `--yes` is given; a change behind an unresolved conflict is dropped, as for the updater
  merge (`spec/libs/teams_list.md`). An unwritable data directory reports `teams_list_read_only` and
  writes nothing (exit 1).

  The save's list is its slash-wrapped names with a cup id (701-920), colour codes stripped. A
  later team folding to an earlier one's name (the fold is case-insensitive; a real PES 21 cup
  save holds `/4ccg/` twice) is left out and reported as `teams_list_name_duplicate` (exit 1),
  since the list holds a name once and the save, not the list, is where the clash is fixed.

AATF quick actions (`apply_tier`), the FPC toggle, the two Generate actions (`settings.toml`
and in-game face), the export of a Texport and the legacy imports have no command: they are GUI actions (Phase 8), and generation's batch form is
the Export upgrader's (Phase 6).

---

## Messages

Every finding a command reports is a `Message` carrying one of these codes; an `Error` finding
makes the command's exit code 1.

The catalog is `crates/tools/save_editor/src/messages.rs`, whose order this table keeps. The
console prints the code with its context fields (the parenthesized names). `import-texports`, which reads many files, puts a
`file` field before the others of each import note.

All findings are run-wide and kept: a command works on one save, and a finding that drops
something says so with its own code.

| Code | Severity | When | Effect |
|------|----------|------|--------|
| `team_exported` | Info | `export-toml` wrote one team's file (`team`, `path`) | informational; goes on |
| `import_key_not_in_version` | Warning | an import: in a team file of another version, a key the save's version does not store, an edit flag only when set (one set to false is dropped with no note); dropped (`path`) | warns and goes on |
| `import_value_not_encodable` | Warning | an import: a value the save's version cannot store, an instruction or a playing style it lacks; written as off, a playing style as None (`path`, `label`) | warns and goes on |
| `import_value_capped` | Warning | an import: a shirt number above the save's version's highest, or, in a team file of another version, a face type above its cap, a motion above its last, or a skin colour it lacks; written as `to` (`path`, `from`, `to`) | warns and goes on |
| `import_slot_empty` | Warning | an import: a `[players.NN]` whose roster slot is empty; skipped (`slot`) | warns and goes on |
| `import_text_cropped` | Warning | an import: a name or shirt name longer than the save's field; cut to it at whole characters and colour codes (`path`; `cropped`, the cut text as the game shows it, colour codes left out) | warns and goes on |
| `patch_team_applied` | Info | `apply-patch`: the save holds the team and at least one of its patch players was written (`team`); a team whose players the save all lacks is not listed | informational; goes on |
| `patch_team_not_in_save` | Error | `apply-patch`: the save has no team with this id; its players were not looked at (`team`) | the rest is written (a save holding none of the patch's players is not rewritten in place); exit 1 |
| `patch_player_not_in_save` | Error | `apply-patch`: the save has no player with this id (`player`) | the rest is written (a save holding none of the patch's players is not rewritten in place); exit 1 |
| `texport_imported` | Info | `import-texports`: the file was imported onto its team (`team`, `file`) | informational; goes on |
| `texport_team_not_in_save` | Error | `import-texports`: the save has no team with the file's ID (`team`, `file`) | the file is left out, the rest is written (a save with no team imported is not rewritten in place); exit 1 |
| `texport_team_twice` | Error | `import-texports`: several files name one team, and none of them is imported (`team`, `files`) | as above |
| `texport_not_imported` | Error | `import-texports`: the file or subfolder cannot be opened, or the file is named as a Texport and cannot be read as one, or cannot be written into this save (`file`, `error`) | as above, with all that such a subfolder holds |
| `texport_other_file` | Warning | `import-texports`: a file that is no Texport (`file`) | passed over; goes on |
| `player_diff` | Info | `diff`: one field of a player in both saves, old to new (`player`, `field`, `old`, `new`) | the report's rows; differences are the output, exit 0 |
| `player_only_in` | Info | `diff`: a player in one save alone (`player`, `save`: `first` or `second`) | informational; goes on |
| `teams_list_added` | Info | `export-teams-list`: a team in the save that the list lacked, appended or put into a placeholder's slot (`team`, `name`) | merged; written only with `--yes` |
| `teams_list_overridden` | Info | `export-teams-list`: a name in both whose id becomes the save's (`name`, `old`, `new`) | merged; written only with `--yes` |
| `teams_list_unresolved` | Error | `export-teams-list`: a change dropped because two teams would then share one id in the merged list (`team`, `name`) | the other changes written with `--yes`; exit 1 |
| `teams_list_name_duplicate` | Error | `export-teams-list`: a team of the save left out because an earlier team has the same name, upper and lower case aside, and the list can hold a name once (`team`, `name`, `kept`) | the team is left out; exit 1 |
| `teams_list_kept` | Info | `export-teams-list`: the working rows that ended unchanged (`count`) | informational; goes on |
| `teams_list_written` | Info | `export-teams-list`: the merged list was written (`path`) | informational; goes on |
| `teams_list_not_written` | Info | `export-teams-list` without `--yes`: the summary only, the file untouched (`path`) | nothing is written |
| `teams_list_read_only` | Error | `export-teams-list --yes`: the file could not be written into the data folder, because none is chosen yet or it cannot be written to (`path`, `error`) | nothing is written; exit 1 |
| `aatf_violation` | the violation's (Error or Warning) | `check-aatf`: one rule the team breaks under the ruleset (`team`; `player` for a player's violation; `expected`, the team's player who belongs in a roster slot holding another; `rule`, the rule's name in words; `problem`, what is wrong) | printed; an error-severity violation makes the exit code 1 |
| `aatf_check_failed` | Error | `check-aatf`: the ruleset's check itself failed on the team, so the team has no result (`team`, `error`) | the other teams are still checked; exit 1 |
| `aatf_ruleset_gone` | Warning | `check-aatf` without `--rules`: the `aatf_ruleset` setting names a ruleset that is gone from the data folder or no longer loads (`ruleset`, `used`) | the first embedded ruleset, which the line names, is checked instead |
