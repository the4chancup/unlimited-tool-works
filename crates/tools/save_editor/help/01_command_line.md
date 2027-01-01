The Save editor's batch commands run from a terminal opened in the folder that holds `UTW.exe`.
`<save>` is the `EDIT00000000` file of your PES save folder (`EDIT.bin` on PES 2015), or a copy
of it.

```text
.\UTW save-editor export-toml <save> --team <id> --out <file>
.\UTW save-editor export-toml <save> --all-teams --out-dir <folder>
.\UTW save-editor import-toml <team.toml> --base <save> --out <save> [--edit-mode-closed]
.\UTW save-editor import-texports <folder> --base <save> --out <save> [--gameplan]
    [--edit-mode-closed]
.\UTW save-editor apply-patch <aesthetics_patch.toml> --base <save> --out <save>
    [--edit-mode-closed]
.\UTW save-editor diff <first save> <second save> [--aesthetics | --gameplay] [--json]
.\UTW save-editor check-aatf <save> [--teams <list>] [--rules <file|name>]
.\UTW save-editor export-teams-list <save> [--yes]
.\UTW save-editor unpack-session <session zip> <folder>
```

**Writing a save**

`--base` is the save a command reads and `--out` the one it writes, which can be the same file. The
file that was at `--out` is kept beside it as `<file>.bak`.

When `--out` is the game's own save (`EDIT00000000`, `EDIT.bin` on PES 2015, in its folder under
`Documents\KONAMI`) and the game is running, close its Edit mode and add `--edit-mode-closed`:
leaving Edit mode can write the game's own copy over the save. The next time you
open Edit mode it reads the new save, with no need to restart the game. Writing to any other file needs
no flag.

**Teams as Team TOML files**

`export-toml` writes everything the save holds about a team: names, colors, tactics and players.
`--all-teams` writes every cup team (IDs 701 to 920) to a file of its own.

`import-toml` writes such a file onto the team its `[team] id` names. What the file leaves out stays as
the save has it, so one holding only `[team] id` and `[players.03] name = "Snuffy"` renames one player.
Files from another PES version are converted, and each value that had to change is listed.

**`import-texports`**

It imports all the team files that managers exported from the game (Texports) in one go. Put them in a
folder, or in subfolders of it, under any name. Each file goes onto the team of the save that has the
same ID, even when their names differ. With `--gameplan` only the tactics are imported, and the players,
names and looks stay as the save has them.

Files that can't be imported are left out and listed with the reason. When several files are of the same
team, none of them is imported: take the wrong ones out of the folder and run the command again. Files
from another PES version are converted, and each value that had to change is listed.

**`apply-patch`**

It applies the `aesthetics_patch.toml` the Compiler writes, which holds the compiled players' looks,
motions, and boots and gloves IDs.

**`diff`**

It lists what differs between two saves of the same PES version, for the players of the cup teams.
`--aesthetics` shows only the players' looks, and `--gameplay` only the rest. `--json` is for scripts to
read.

**`check-aatf`**

It checks the cup teams, or those of `--teams` (`701,705-710`), against the rules picked on the Save
editor's toolbar. `--rules` names other ones: a rules file, or a built-in ruleset (`dbc7`, `vgl27`).

**`export-teams-list`**

It adds the save's cup teams named like `/co/` to `teams_list.txt` in the data folder, where the
Compiler looks up the teams' IDs. Without `--yes` it only prints what would change.

**`unpack-session`**

Problem reports saved with Include earlier sessions ticked hold each of those sessions as a zip in
their `sessions/` folder. Extract the zip you want from the report first, then give it to
`unpack-session`. The files the session read go into `<folder>/inputs/`, and those it wrote into
`<folder>/outputs/`.

**Exit codes**

- 0 when the command did its work;
- 1 when it did, and reported an error;
- 2 when it was refused and nothing was written;
- 3 when a write failed.
