# Unlimited Tool Works: Save editor spec: Acceptance

Part of the [Save editor spec](README.md).

## Acceptance

Format and rules: `CONTRIBUTING.md` "Testing". IDs are never reused; later phases append.

**Phase 5 scope.** Phase 5 delivers the tool crate's settings, CLI and operations wiring, and
`libs/aatf`. The view is Phase 8's, so these scenarios are what the CLI shows: stdout, the exit
code, and the files written (a save's decrypted payload, a Team TOML, a CPK's tables read back
with the `cpk` crate). The operations with no command (editing, tactics, the FPC toggle, AATF
quick actions, generation, Texport, the legacy imports) get their scenarios with the view.

`libs/aatf` is a lib: its rulesets' fixtures are its spec (AATF rules spec, "Development phase
and verification"), and `check-aatf` is its one scenario surface here.

Test data: the fixture saves are `pes_savefile`'s (`tests/fixtures/`, one real save per
version, rebuilt from the slices held there), a team or player named by its id in that save.
The cup saves with known violations and the rules files are `libs/aatf`'s fixtures.

**CLI**

```
SE-CLI-01  GIVEN the PES 21 fixture save, a Team TOML of one of its teams, and an existing file
           at --out
           WHEN import-toml writes --out, then again with --out equal to --base
           THEN each time <out>.bak holds the file the write replaced, and the exit code is 0
SE-CLI-02  withdrawn: restated as SE-CLI-03, the save written while its game runs
           when the command is given --edit-mode-closed (step 8.9l5a)
SE-CLI-03  GIVEN a running PES of the save's version (the tests' running-PES probe)
           WHEN import-toml or apply-patch is run on that save
           THEN with --out the game's own save and no --edit-mode-closed, nothing is written,
                the exit code is 2 and the message names the game and the flag; with the
                flag, --out is written as with no game running; with --out another file, or
                with only a PES of another version running, the command writes without the
                flag
SE-CLI-04  GIVEN a save whose .bak is given as --base
           WHEN import-toml is run with --out the save, however the .bak's path is written; then
                with that save gone; then with the save there again and a copy of the .bak as
                --base, under another name or in another folder
           THEN the first run writes nothing, names the .bak and exits 2; the second writes
                --out, the .bak stays as it was, and the exit code is 0; the third writes --out,
                the .bak then holds the save it replaced, and the exit code is 0
```

**Read back in the game.** Each version that a release calls supported has one of these, checked
before that release (`RUNBOOK.md` "Before a tool phase").

```
SE-GAME-01 manual  GIVEN a copy of a PES 2017 save, onto which import-toml has written a Team TOML that sets
                every value of the team, its tactics and four of its players apart from the save's
           WHEN that save is opened in the game's Edit mode
           THEN every row that shows one of these values shows it as the file names it
SE-GAME-02 manual  GIVEN SE-GAME-01's file and save, made for PES 2019
           WHEN that save is opened in the game's Edit mode
           THEN every row that shows one of these values shows it as the file names it
SE-GAME-03 manual  GIVEN SE-GAME-01's file and save, made for PES 2021
           WHEN that save is opened in the game's Edit mode
           THEN every row that shows one of these values shows it as the file names it
```

**Team TOML**

```
SE-TOML-01 GIVEN the PES 21 fixture save
           WHEN a team is exported with export-toml --team and the file imported back with
                import-toml into a new --out
           THEN the --out save's decrypted payload equals the fixture's
SE-TOML-02 GIVEN the PES 21 fixture save
           WHEN export-toml --all-teams --out-dir is run into a folder holding an older <id>.toml
                of a team the save holds
           THEN the folder holds one <id>.toml per team of the save, the older one replaced, each
                headed by the save's version and its team's id; the first, the replaced one and
                the last parse as a Team TOML of their team (all 220 is a minute of parsing in a
                test build, and the format's own tests cover the parse)
SE-TOML-03 GIVEN the PES 21 fixture save
           WHEN export-toml names a --team the save lacks, or both --team and --all-teams
           THEN it is refused with exit code 2 and no file is written
SE-TOML-04 GIVEN a Team TOML whose only content is [team] id, [players.03] name and one key of
                [players.03.appearance.physique], for a team whose slot 3 is rostered
           WHEN it is imported into the PES 21 fixture save
           THEN slot 3 of that team carries the name and the key's value, his edited-player flag
                is set since his name changed, and every other byte of the payload, the
                player's other appearance fields included, is unchanged; WHEN one whose only
                content is [team] id and [tactics] switch_preset_tactics = true is imported
                into the PES 19 fixture save, for a team with the setting off, THEN that
                setting is on and every other byte of the payload is unchanged; WHEN one whose
                only content is [team] id, rivals and banners and [tactics] auto_lineup_select =
                true is imported into the PES 21 fixture save, for a team with no rival, no
                banner and the setting off, THEN the team holds what the document says, the
                game's edited flags of its rivals and banners are set, the number of each banner
                with a text is its place, 0 to 3, and every other byte of the payload is unchanged
SE-TOML-05 GIVEN a Team TOML, exported from the PES 21 fixture save, of a team both fixture
                saves hold, one of whose players has a goal celebration and a shirt number
                above PES 18's top
           WHEN it is imported into the PES 18 fixture save
           THEN the --out save holds the team as converted for PES 18 (both written at the
                top) with every other byte unchanged, each converted or dropped value is
                printed as a note line (an edit flag PES 18 lacks, set to false, is dropped
                with none), and the exit code is 0; WHEN --out names a folder THEN the exit code
                is 3 and no note line is printed
SE-TOML-06 GIVEN a Team TOML with a player name longer than the target version's name field
           WHEN it is imported
           THEN it exits 0, --out holds the name cut to the field at whole characters and
                colour codes, and an import_text_cropped warning names the player's key and
                the cut name as the game shows it (colour codes left out)
SE-TOML-07 withdrawn: no save is stripped, and Team TOML has no `stripped` key (step 8.36b)
SE-TOML-08 GIVEN a Team TOML whose [team] id the PES 21 fixture save lacks
           WHEN it is imported
           THEN it is refused naming the team, with exit code 2, and --out is not written;
                GIVEN one for a team of that save, whose manager_id is another team's there or belongs to no manager,
                THEN it is refused the same way, naming both teams or the team and the ID
SE-TOML-09 GIVEN a copy of the PES 21 fixture save
           WHEN export-toml --team 714 is run with --out naming that copy
           THEN it is refused with exit code 2, and the copy is unchanged
```

**Aesthetics patch**

```
SE-PAT-01  GIVEN the PES 21 fixture save and a PES 21 aesthetics patch for one of its teams
                whose entry for a player holds his names and his [appearance] (his whole
                look, two motions changed)
           WHEN apply-patch is run
           THEN the player carries the patch's names and look, every other
                byte of the payload is unchanged, the summary lists the team as applied, and the
                exit code is 0
SE-PAT-02  GIVEN a PES 21 patch for two teams, the second absent from the save
           WHEN apply-patch is run
           THEN the first team is applied, the second listed as skipped: not in save, --out is
                written, and the exit code is 1
SE-PAT-03  GIVEN a patch whose pes_version differs from the save's, and one whose
                allocation_scheme_version differs from the suite's
           WHEN apply-patch is run with each
           THEN each is refused naming the mismatch, with exit code 2, and --out is not written
SE-PAT-04  withdrawn: no save is stripped (step 8.36b)
SE-PAT-05  GIVEN the PES 21 fixture save and a PES 21 patch for one of its teams whose every
                player id the save lacks
           WHEN apply-patch is run
           THEN each player is listed as skipped: not in save, the team is not listed as
                applied, and the exit code is 1
SE-PAT-06  GIVEN SE-PAT-01's save and patch, and an --out that cannot be written (a folder of
                that name)
           WHEN apply-patch is run
           THEN it fails naming --out, with exit code 3, and no team is listed as applied
```

**A folder of Texports**

```
SE-TED-01  GIVEN a PES 2017 and a PES 2021 save, and for each a folder with one Texport of its version beside
                a subfolder with a second one, of two teams whose players and tactics differ from
                the save's
           WHEN import-texports is run on the folder
           THEN --out holds each file's players, tactics and team name on the team the file
                names, every other team is as in --base, a texport_imported line names each team
                with its file, in the order of the team IDs, and the exit code is 0
SE-TED-02  GIVEN SE-TED-01's folders
           WHEN import-texports is run with --gameplan
           THEN the two teams' tactics are the files', and their names, players' values, shirt
                numbers and looks stay those of --base
SE-TED-03  GIVEN a PES 2017 save and a folder with two PES 2017 Texports of different teams, one named
                `notes` and one `TEXPORT00000000 maydave o`, a readme and a save
           WHEN import-texports is run on it
           THEN both Texports are imported, a texport_other_file warning names the readme and
                another the save, and the exit code is 0
SE-TED-04  GIVEN a folder with a good Texport and one bad file at a time: a Texport of a team the save
                lacks; a `.ted` cut short; a zip named `TEXPORT00000006.zip`; and a folder with
                that zip alone
           WHEN import-texports is run on each
           THEN the good Texport, where there is one, is imported, --out is written, an error
                line names the bad file (texport_team_not_in_save with its team,
                texport_not_imported for the `.ted` and the zip), and the exit code is 1
SE-TED-05  GIVEN a folder with two different Texports of one team, each named `TEXPORT00000000` in a
                subfolder of its own, and one of another team
           WHEN import-texports is run on it
           THEN the team with two is as in --base, a texport_team_twice error names both files
                by their paths from the folder, the other team is imported, and the exit code
                is 1
SE-TED-06  GIVEN a folder with a Texport whose manager is another team's in the save, one whose
                manager the save lacks, and one whose manager is its own team's
           WHEN import-texports is run on it, then with --gameplan
           THEN the first run leaves the first two files' teams as in --base, each with a
                texport_not_imported error that names the manager, imports the third and
                exits 1; the second imports the three files' tactics and exits 0
SE-TED-07  GIVEN a PES 2021 save and a folder with two PES 2019 Texports, whose managers the save has, each
                holding a value that PES 2021 lacks, one of them two; and a PES 2017 save and a folder with a
                PES 2021 Texport whose tactics hold an instruction and a setting that PES 2017 lacks
           WHEN import-texports is run on each, on the second with --gameplan
           THEN every Texport is imported, each value changed or left out has a note that names its
                file, and the exit code is 0
SE-TED-08  GIVEN an empty folder; one with only a readme; a path that does not exist; the path of a
                Texport itself
           WHEN import-texports is run on each
           THEN it is refused naming the path, with no warning, nothing is written, and the exit
                code is 2
SE-TED-09  GIVEN a folder whose one Texport is of a team the save lacks, and a --base with a .bak beside it
           WHEN import-texports is run with --out equal to --base, then with --out a new file
           THEN the first run leaves the save and its .bak byte for byte as they were, the second
                writes a save whose teams and players are those of --base, and both exit 1
SE-TED-10  GIVEN a running PES of the save's version, and --out its own save
           WHEN import-texports is run without --edit-mode-closed, then with it
           THEN the first run writes nothing and exits 2, naming the game and the flag, and the
                second writes --out
```

**Diff**

```
SE-DIF-01  GIVEN two PES 21 saves where one player's boots ID and one ability stat differ, and a
                player is only in the second
           WHEN diff is run, then with --aesthetics, then with --gameplay
           THEN the first lists both fields as old → new, the second only the boots ID, the
                third only the stat, each run also listing the player only in the second;
                every exit code is 0
SE-DIF-02  GIVEN the same saves
           WHEN diff --json is run
           THEN stdout parses as JSON carrying the same rows and the player only in one save
SE-DIF-03  GIVEN a PES 21 and a PES 19 save
           WHEN diff is run
           THEN it is refused naming both versions, with exit code 2
SE-DIF-04  withdrawn: restated as SE-DIF-05, the appearance id an ordinary row (step 8.36b)
SE-DIF-05  GIVEN two PES 21 saves in which player 70101's appearance id is 70101 in the first
                and -1 in the second, every other byte equal
           WHEN diff is run, and with --json
           THEN the report holds his AppearanceId row, 70101 → 4294967295 (the game's -1 as
                the save stores it), and the JSON's player object has no stripped key
SE-DIF-06  GIVEN two PES 17 saves in which player 73401's heading is 77 in the first and 80 in
                the second, every other byte equal
           WHEN diff is run, and with --json
           THEN the text row names the field Header, as PES 2017's view does, 77 → 80; the
                JSON row keeps the schema's name, Heading
```

**AATF**

```
SE-AATF-01 GIVEN a cup save with known error-severity violations, a team-level one (a tier
                count) among them, and a clean one, with no --rules and no rules file
                configured (the official ruleset); and one whose only violations are
                warning-severity under a rules file that has warnings (the official file with
                one special's severity a warning: the official ruleset itself has none since
                2026-10-22)
           WHEN check-aatf is run on each
           THEN the first prints each violation with its team and, for a player's, the
                player, and exits 1; the second prints its warnings and exits 0; the third
                prints none and exits 0
SE-AATF-02 GIVEN the save with error-severity violations in two teams
           WHEN check-aatf --teams names one of them, then both, and again naming a team id the
                save lacks, alone or beside one it holds
           THEN the first prints only that team's violations, and the exit code is 1; the
                second prints both teams' (704's and 718's), in team id order, exit code 1;
                the others are refused naming the missing id, with exit code 2, printing
                nothing
SE-AATF-03 GIVEN a rules file that fails load-time validation, and the VGL27 ruleset with a save
                whose team breaks a VGL27 rule the official ruleset does not have
           WHEN check-aatf --rules is run with each, and with no --rules and the settings'
                aatf_ruleset naming the embedded vgl27
           THEN the first is refused with its validation findings (line or key path) and exit
                code 2; the second and the third print that violation, which a run with neither
                does not, printing the official ruleset's own instead (team 701's quota of
                its Red height system, which VGL27 does not have)
SE-AATF-04 GIVEN the VGL27 ruleset and save of SE-AATF-03, a copy of the ruleset in the data
                directory's rules/, and the command started from another directory
           WHEN check-aatf is run with aatf_ruleset naming the copy's file name, and again
                naming a copy that is not there
           THEN the first prints SE-AATF-03's VGL27 violation; the second prints the warning
                line aatf_ruleset_gone naming the official ruleset and checks against it
SE-AATF-05 GIVEN SE-AATF-02's save, with error-severity violations in two cup teams and a team
                outside 701 to 920 that would break the same rules
           WHEN check-aatf is run without --teams
           THEN both cup teams' violations are printed, in team id order, none of the other
                team's, and the exit code is 1
SE-AATF-06 GIVEN a rules file that passes load-time validation but whose check fails on one
                cup team, and a later cup team with a violation
           WHEN check-aatf is run with it
           THEN the first team is the error line aatf_check_failed, the later team's violation
                is still printed, and the exit code is 1
SE-AATF-07 GIVEN the settings' aatf_ruleset naming the embedded vgl27 and the official ruleset
                written to a file given by --rules
           WHEN check-aatf is run on SE-AATF-03's save
           THEN the --rules file is the one checked: the VGL27 violation is not printed
```

**Teams list**

```
SE-TL-01   GIVEN a data/teams_list.txt and the PES 21 fixture save with a team name missing from
                the list and one listed under another ID
           WHEN export-teams-list is run, then with --yes
           THEN the first prints the added and overridden rows and leaves the file unchanged;
                the second writes them, the save's ID winning; both exit 0
SE-TL-02   GIVEN a save whose team names would give two teams one ID in the merged list
           WHEN export-teams-list --yes is run
           THEN the colliding change is listed as unresolved and not written, the other
                changes are, and the exit code is 1
SE-TL-03   GIVEN an unwritable data directory
           WHEN export-teams-list --yes is run
           THEN teams_list_read_only is reported, nothing is written, and the exit code is 1
SE-TL-04   GIVEN a save holding two teams whose names fold to one (the PES 21 fixture's two
                /4ccg/)
           WHEN export-teams-list --yes is run
           THEN the first in record order is merged, the other is listed as
                teams_list_name_duplicate naming the team kept and is not written, and the
                exit code is 1
SE-TL-05   GIVEN a data directory whose teams_list.txt cannot be read (a folder of that name)
           WHEN export-teams-list --yes is run
           THEN it is refused naming teams_list.txt, nothing is merged or written, and the exit
                code is 2
```

**8.36c scope.** `apply-patch` with the full-look patch (`spec/pes_savefile/operations.md`
"Aesthetics patch (new)"): an entry's `[appearance]`, `boots_id`, `gloves_id` and
`base_copy_id`, on every engine. In these scenarios:

- "A player" is one of the fixture save's cup players.
- 7511 and 101334 are copied ids real cup saves hold.
- An entry's `[appearance]` holds every key its version holds, as the compiler writes it,
  unless the scenario says otherwise.

```
SE-PAT-07  GIVEN the PES 21 fixture save, a player whose record holds appearance id -1 and
                 base copy 7511, and a PES 21 patch whose entry for him holds an [appearance]
                 setting skin_color = "olive" and every other key at its default, boots_id = 643 and
                 gloves_id = 0
           WHEN apply-patch is run
           THEN his appearance block and motions hold the entry's values (the bits no key
                covers at the games' values), his boots 643 and gloves 0, his appearance id and
                base-copy id his own id; every other byte of the payload is unchanged, and the
                exit code is 0
SE-PAT-08  GIVEN the PES 18 fixture save, a player whose record holds base copy 7511 with the
                 base-copy flag set, and a patch whose entry for him holds an [appearance] and
                 base_copy_id = 101334; and, apart, the same with no base_copy_id
           WHEN apply-patch is run on each
           THEN the first gives him base copy 101334, the flag still set; the second his own
                id as base copy, the flag clear
SE-PAT-09  GIVEN the PES 21 fixture save, a player whose record holds base copy 7511 and a
                 look no template default matches, and a patch whose entry for him holds
                 boots_id = 643 and no [appearance]
           WHEN apply-patch is run
           THEN his boots are 643 and the rest of his record, base copy and appearance id
                included, is unchanged
SE-PAT-10  GIVEN the PES 17 and PES 16 fixture saves, a player of each whose record holds base
                 copy 7511 with the base-copy flag set (PES 17's also appearance id -1), and
                 for each a patch of its version whose entry for him holds an [appearance]
                 setting skin_color = "olive" and boots_id = 625
           WHEN apply-patch is run on each
           THEN each save's player carries the entry's look and boots 625, his base copy his
                own id with the flag clear, and PES 17's appearance id his own id; each exit
                code is 0
SE-PAT-11  GIVEN SE-PAT-07's save and patch with boots_id = 16384 (past the field's 14 bits),
                 and apart with the [appearance]'s skin_color a name it does not list, its
                 skin_color removed, and a dribbling key added (a PES 20 and 21 key) in a PES
                 19 patch for the PES 19 fixture save
           WHEN apply-patch is run with each
           THEN each is refused naming the player and the key, with exit code 2, and --out is
                not written
SE-PAT-12  GIVEN SE-PAT-05's patch, a save with a .bak beside it, and --out naming --base
           WHEN apply-patch is run
           THEN the players are listed as skipped, the exit code is 1, and the save and its
                .bak are left byte for byte as they were (a write would change nothing but turn
                the .bak over, losing the previous backup)
SE-PAT-13  GIVEN a PES 19 patch writing a name to one player and a shirt name to another, both
                with the edited-player flag clear in the PES 19 fixture save
           WHEN apply-patch is run
           THEN both players' edited-player flag is set (on PES 2019 a name shows in game only
                with it), and their other edit flags are as the save held them
SE-PAT-14  GIVEN the PES 17, PES 18 and PES 21 fixture saves, and for each a patch of its
                 version with four entries, each holding an [appearance]: base_copy_id = 7511 and
                 boots_id = 0; base_copy_id = 7511 and no boots_id, for a player whose record
                 holds boots 0; base_copy_id = 7511 and boots_id = 12; and boots_id = 0 with no
                 base_copy_id
           WHEN apply-patch is run on each
           THEN on PES 17 the first two players' boots are 61, since boots 0 leaves a player who
                copies one of the game's own barefoot; on PES 18 and PES 21 they are 0, which
                shows the copied player's boots there; on all three the third's are 12 and the
                fourth's 0, and all four keep gloves 0
```
