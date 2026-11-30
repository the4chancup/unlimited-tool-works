The Compiler also runs without its window, from a terminal opened in the folder that holds
`UTW.exe`:

```text
UTW compiler check [exports-root] [--export <path>]...
UTW compiler compile [exports-root] [--mode normal|test|sideload] [--export <path>]... [--no-deploy] [--edit-mode-closed]
UTW compiler upgrade-dpfl [--yes]
```

`check` reads your exports and reports what it finds, without writing anything. `compile`
reports the same findings, plus the few only a build can find (a model that fails to convert,
for one), and builds the CPK `<cpk_name>.cpk`, named by the `cpk_name` setting, in the output
folder (`output/` beside `UTW.exe` unless you changed the `output_folder_path` setting).

While either command runs in a terminal window, a line under the findings counts the exports
done, and, while `compile` builds, the parts built so far. When a compile ends, one line sums
it up: the files written, the exports and folders left out, and the folders with errors.

The CPK is written in full before it replaces the previous one, so `<cpk_name>.cpk` is never
half-written. A run that finds nothing to compile, with no file in the `overrides` folder
(see **The `overrides` folder** in What goes in an export), writes nothing and leaves the
previous CPK as it was. If a file of an export changes
while `compile` runs (someone saves over it, or replaces the archive), the run stops with the
line `source_changed_during_run` naming the file. It writes nothing, leaves the previous CPK in
place and ends with exit code 3: run it again.

**Which exports a run reads**

Both commands read every export in the exports folder from the settings (`exports/` beside
`UTW.exe` unless you changed it). To use another folder for one run, give its path as
`exports-root`; the setting is not changed. The `exports/` folder beside `UTW.exe` is created
for you when it is missing, and so is any relative path in the `exports_folder_path` setting.
An absolute `exports_folder_path`, or an `exports-root`, must already exist, or the command
stops before anything runs and tells you so. An exports folder with no export in it is
reported as `no_exports_found`, naming the folder, and nothing is checked or compiled.

An export can be a folder, a `.zip` or a `.7z`, read where it is: nothing is extracted. An
archive that cannot be read (damaged, password-protected, holding a file whose path leads
outside it, or holding two files whose names differ only in case or Unicode form) is reported
as `export_extract_failed` and left out of the run. A folder whose name ends in `.upgrading` is
not an export: an upgrade that did not finish left it there. Both commands report it as the
warning `export_upgrade_unfinished`, naming it. Remove it, then upgrade the old export again.

When two exports of a run are for the same team (an old `co Full Spring` folder left
beside a new `co Full Summer.zip`), both commands skip each of them with the error
`duplicate_aesthetics_export`, naming the team's ID and the exports, and the other teams are
still built. Remove the one that should not be used, or disable it with an empty file named
`NO_USE` at its root.

`--export <path>` limits the run to one export: a folder, a `.zip` or a `.7z`, which does not
have to be inside the exports folder. Repeat it to name several exports. A path that does not
exist, or a file that is not a `.zip` or `.7z`, stops the command before anything runs.

A relative path typed in the terminal is taken from the folder the terminal is in.

**Building without installing, and install errors**

`--no-deploy` builds the CPK into the output folder without installing it into the game, and
says where it is with the line `Info deploy_skipped_by_flag (path=...)`. It cannot be combined
with `--mode test` or `--mode sideload`.

Without `--no-deploy`, these lines say why the CPK could not be installed, and name the path in
the output folder where it was left instead (`output=...`), `pes_version_mismatch` aside:

- `pes_folder_not_found`: `pes_folder_path` does not name a folder that exists. Set it to the
  folder PES is installed in.
- `pes_version_mismatch`, a warning: the game folder holds no `PES20NN.exe` of the version you
  compile for. Check `pes_version` and `pes_folder_path`. The CPK is still installed.
- `dpfilelist_outdated`: the game's `DpFileList.bin` is an older list that does not have the
  CPK, so the game would not load it. The compile stops before compiling anything.
  `UTW compiler upgrade-dpfl` installs the cup's official list, which has it; then
  compile again.
- `cpk_name_unlisted`: neither the game's `DpFileList.bin` nor the cup's official list has a
  CPK's name, so the game would not load it. The compile stops before compiling anything.
  Change each CPK name the line names to one the list has, in the setting that holds it
  (`cpk_name`, `bins_cpk_name` or `refs_cpk_name`), then compile again.
- `deploy_target_unwritable`: the `download` folder, or the old CPK in it, cannot be written,
  usually because the game is installed under `Program Files`. Run Unlimited Tool Works as
  administrator and compile again.
- `old_cpk_locked`: the old CPK could not be replaced, most likely because PES is running. Close
  PES and compile again.

Two warnings about the game's `DpFileList.bin` do not stop the install. `dpfilelist_not_official`
says the list is not the cup's official one, although it has every CPK of this run. The line
names the entries it is missing, the entries the official list does not have, or says that the
order differs. `dpfilelist_cpk_missing` names CPKs the list has that are not in the `download`
folder, in which case the game loads none of the CPKs there. Both lines name
`UTW compiler upgrade-dpfl`, which installs the official list.

A game folder with no `DpFileList.bin` in its `download` folder is the error
`dpfilelist_missing`, and the CPK is left in the output folder the same way.

**`upgrade-dpfl`**

`upgrade-dpfl` installs the cup's official `DpFileList.bin` in the `download` folder of the game
folder (the `pes_folder_path` setting). It asks no question. Without `--yes` it writes
nothing and only prints, one line each, what `--yes` would do, then
`dpfilelist_upgrade_planned`, which names the command to run with `--yes`. With `--yes` it does
those things in this order, printing each line once it is done:

- `dpfilelist_cpk_renamed` (`from=...`, `to=...`): a CPK of an older DLC renamed to the official
  name of its kind, so the game still loads it under the official list. CPKs of one kind keep
  their order: `4cc_40_faces.cpk` and `4cc_45_uniform.cpk` become `4cc_41_teams.cpk` and
  `4cc_42_teams.cpk`, `4cc_30_stadiums0.cpk` becomes `4cc_20_stadiums.cpk`. One already under an
  official name moves too when a file before it in the list takes that name, and a CPK is never
  renamed over a file that is already there.
- `dpfilelist_placeholder_written` (`cpk=...`): the empty placeholder CPK written for a CPK of
  the official list that is not in the folder, since the game loads none of the CPKs there when
  one it lists is missing. A file that is there is never overwritten.
- `dpfilelist_replaced` (`path=...`): the list replaced by the official one. Your old list is
  kept beside it as `DpFileList.bin.bak` (`backup=...`), replacing an older backup. An old
  list that cannot be read as a list is replaced the same way, the line saying why
  (`unreadable=...`), and nothing is renamed. A folder with no list gets the official one, and
  no backup.
- `dpfilelist_cpk_dropped`, a warning (`cpk=...`, `size=...`): a CPK of your old list that the
  official list does not have and that could not be renamed (no official name of its kind left
  for it, a name not of the `4cc_NN_kind.cpk` shape, or its new name taken by another file). The
  game no longer loads it. The command never deletes a CPK. The line gives the file's size (no
  size when the file is not there), and removing it is up to you.

When the list already is the official one and every CPK it names is in the folder, the only
line is `dpfilelist_up_to_date`, and nothing is written.

`upgrade-dpfl` refuses to run (exit code 2) when `pes_folder_path` or the `download` folder in
it is not a folder. Set `pes_folder_path` to the folder PES is installed in. If it already is,
create the `download` folder in it.

When a file cannot be renamed or written (PES is running and holds the CPK, or the folder needs
administrator rights), `upgrade-dpfl` stops with exit code 3, naming the file. What it did
before stays done, and the list is replaced last, so the game keeps your old list until the end.
Close PES, or run Unlimited Tool Works as administrator, and run the command again to finish. A
CPK it already renamed is not renamed again.

**`--mode sideload`**

`--mode sideload` is for trying a change in a running game. Instead of a CPK, `compile` writes
what the CPK would hold as loose files in the `livecpk` folder of the game folder (the
`pes_folder_path` setting), replacing everything that was there, for FoxDen (PES 2018 to 2021)
or Sider (PES 2017) to load while the game runs. The folder is replaced only once the whole
compile is written. A compile that fails, or writes nothing, leaves it as it was. Nothing is
installed into the game's `download` folder, so a missing `DpFileList.bin` is only a warning.
`--mode sideload` is refused for PES 2015 and 2016, which nothing can sideload into, and when
`pes_folder_path` does not name a folder.

**`--mode test`**

`--mode test` shows what the compiler made of each export. Instead of a CPK, `compile` writes
what it made as loose files in the `test_output` folder of the output folder, one folder per
export, named as the export is (an archive's with its extension). Each file goes in the folder
of the export it came from: a player's models unpacked from their packages beside his converted
textures, a kit's files in its kit folder. The bins go in `test_output/_bins`, at the paths they
have in a CPK. Nothing is installed into the game, and the `overrides` folder is not applied,
since its files are not an export's. The folder is replaced only once the whole compile is
written. A compile that fails, or writes nothing, leaves it as it was.

**`multicpk_mode`**

The `multicpk_mode` setting is for the cup maintainers building the whole cup's DLC. With it on,
`compile` writes several CPKs instead of `<cpk_name>.cpk`. The teams go into the numbered CPKs
the cup's official `DpFileList.bin` has for the `teams_cpk_name` setting (`teams` gives
`4cc_41_teams.cpk` to `4cc_45_teams.cpk`, filled in that order), whole teams in the order of the
exports. A CPK takes teams until the next one would make it larger than `cpk_part_max_size`
bytes (3 GiB unless you changed it), and that team starts the next CPK. A team is never split
between two CPKs. Every numbered CPK the teams do not need is written as the empty placeholder
CPK, so a CPK left from an earlier, bigger compile does not stay behind. The files the compiler
builds for every team (team colors, kit colors, kit configs) and the files of the `overrides`
folder go into the CPK named by the `bins_cpk_name` setting (`4cc_08_bins.cpk`).

Every CPK of the compile is installed into the game's `download` folder, or none is. The game's
`DpFileList.bin` must have all of them (a list without the `teams` CPKs is one
`dpfilelist_outdated` line naming them). When one cannot be installed (PES holds it open, or the
folder cannot be written), the old CPKs stay as they were and every CPK of the compile is left
in the output folder (`output=...` names the folder). With `--no-deploy` every CPK is left in
the output folder, with one `deploy_skipped_by_flag` line each, the bins CPK first.
`--mode test` and `--mode sideload` write their loose files as they do without it.

These lines stop a multi-CPK compile with exit code 3. No CPK is written, and the ones in the
output folder stay as they were:

- `cpk_slots_exhausted` (`export=...`, `stem=...`, `slots=...`, `cap=...`): the teams do not fit
  in the numbered CPKs the official list has, at `cpk_part_max_size` each. The line names the
  first export left without room and how many CPKs the list has. Raise `cpk_part_max_size`, or
  ask for a list with more of them.
- `cpk_team_exceeds_cap` (`export=...`, `size=...`, `cap=...`): one team alone is larger than
  `cpk_part_max_size`, and a team is never split. Raise `cpk_part_max_size`.

Without `multicpk_mode`, the compile's one CPK is never split. When `<cpk_name>.cpk` is larger
than `cpk_part_max_size`, the warning `cpk_size_over_limit` (`cpk=...`, `size=...`, `cap=...`) says so. The game loads it
as it is and the CPK is written whole, but the cup DLC's repository cannot hold a file that
large.

**Compressed `.dds` files on PES 2015 to 2017**

For PES 2015 to 2017, the `dds_compression` setting zlib-compresses every `.dds` file `compile`
writes, the way the game's own compressed files are. The game reads such a file as it reads a
plain one, and the DLC gets smaller. A `.dds` of the export that is already compressed this way,
in a format the version reads, is written as it is. The setting is `auto` unless you changed it:
`auto` compresses when `multicpk_mode` is on and not otherwise, `true` always compresses and
`false` never does. PES 2018 to 2021 ignore it, since their textures are `.ftex` files.

**Exit codes**

When a command ends, its exit code tells a script how it went:

| Code | Meaning |
|---|---|
| 0 | Finished cleanly. Warnings and notes may have been reported. |
| 1 | Finished, but with an error reported, for example because something of an export was left out, or kept because `pass_through` is on, or the CPK could not be installed into the game and was left in the output folder. |
| 2 | The command line or a setting is wrong, for example a `cpk_name` that is not a valid file name. Nothing ran. |
| 3 | The run stopped early, for example because the teams list cannot be read or the output folder cannot be written. |

### The aesthetics patch and your save

Every `compile` that builds players also writes `aesthetics_patch.toml` in the output folder,
whatever the PES version. It holds each compiled player's look:

- his appearance and motions, taken from his `settings.toml` and `ingame_face.toml` (a key
  neither file sets gets the game's default);
- the IDs of the boots and gloves he was compiled with;
- only for an export whose root holds the `write_names` marker file, his name and shirt name.

A `settings.toml` or `ingame_face.toml` the run cannot read leaves his look and his IDs out of
the patch, so the save keeps what it has for him. The cup's official save is built with that
file: the cup maintainer compiles the exports and hands over the CPKs and the patch, and the
save builder applies the patch with `UTW save-editor apply-patch`.

`compile` also applies the patch to your own save, so what you just built shows in your
game, but only when the game will load what the run installed: after a CPK was installed
into the game's `download` folder, and in `--mode sideload`. It is not applied with
`--no-deploy`, in `--mode test`, after an install that failed and left the CPK in the
output folder, or when `dpfilelist_cpk_missing` warns that the game will run without the
`download` folder's CPKs at all.

The `savefile_path` setting says which save is yours. `auto`, the default, looks for it
under `Documents\KONAMI` for the PES version you compile for, and picks the save written
last when the game has more than one account folder (the note `savefile_autodetected`
names it). Give a path yourself to use another save, a cup's template save for one.

While that PES version is running, the game writes the save it holds over the file when you
leave its Edit mode after changing anything there, so a save written while Edit mode is open
is lost then unless Edit mode's Load reads it in first. `compile` therefore writes the save
while the game runs only when you add `--edit-mode-closed`, which says you have closed Edit
mode. Without it, the save step is skipped with the warning `savefile_skipped_pes_running`,
which names the game and the flag: close Edit mode, then compile again with
`--edit-mode-closed`. The save is then written, and opening Edit mode reads it in without
restarting the game. A PES of another version running does not count.

When the save is written, the one you had is kept beside it with `.bak` added to its name
(`EDIT00000000.bak`). A save that cannot be read, is for a PES version other than the one
compiled for, or cannot take the patch or be written (`savefile_invalid`,
`savefile_write_failed`) stops the run with exit code 3. The new CPKs come out of the game
again and are left in the output folder, and the CPKs the game had go back in. In
`--mode sideload` the same findings are errors instead: the exit code is 1 and the new
`livecpk` files stay in place. When no save is found at all, that is only the warning
`savefile_missing`, which names the patch file and the command that applies it by hand (a
`savefile_path` naming a folder is `savefile_invalid` instead).
