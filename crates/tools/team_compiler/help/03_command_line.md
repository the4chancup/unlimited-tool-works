The Compiler runs from a terminal opened in the folder that holds `UTW.exe`:

```text
.\UTW compiler check [exports-root] [--export <path>]...
.\UTW compiler compile [exports-root] [--mode normal|test|sideload] [--export <path>]...
    [--no-deploy] [--edit-mode-closed]
.\UTW compiler upgrade-dpfl [--yes]
```

`check` reports what is wrong in your exports and writes nothing. `compile` also builds them into
a CPK and installs it into the game's `download` folder. The CPK you had is kept until the new one
is complete.

**Which exports a run reads**

Both commands read every export in the exports folder of the settings, or in `exports-root` when you
give one. `--export` limits the run to one export, which can be anywhere, and can be repeated. The CPK
`compile` builds then holds those exports alone.

To leave an export out, add an empty file named `NO_USE` at its root. A folder named `unused` in
the exports folder is skipped too.

**`--mode` and `--no-deploy`**

- `--no-deploy` leaves the CPK in the output folder.
- `--mode sideload` is for trying a change while the game runs. It writes loose files into the game's
  `livecpk` folder, replacing what was there, for FoxDen (PES 2018 to 2021) or Sider (PES 2017) to
  load.
- `--mode test` shows what the compiler made of each export, as loose files in the output folder's
  `test_output`.

**`upgrade-dpfl`**

It installs the cup's official `DpFileList.bin`, the list of the CPKs the game loads. Without `--yes`
it only prints what it would do:

- rename the CPKs of an older DLC to their official names;
- write an empty CPK for each one the list has and the folder does not, because the game loads none
  of them when one is missing;
- replace the list, keeping yours as `DpFileList.bin.bak`.

CPKs that the official list has no place for are named, and the game no longer loads them.

**The aesthetics patch and your save**

`compile` also writes `aesthetics_patch.toml` in the output folder. It holds what the game keeps in
the save and not in the CPKs: each player's appearance and motions, from his `settings.toml` and
`ingame_face.toml`, the ID his `.copy` link names, and the IDs of his boots and gloves. An empty
file named `write_names` at an export's root adds the players' names.

After an install, or with `--mode sideload`, the patch is applied to your save, and the save you
had is kept beside it with `.bak` added to its name (`EDIT00000000.bak`, or `EDIT.bin.bak` on PES
2015). To apply it to another save, use `.\UTW save-editor apply-patch`. When no save is found, the
window's log says so in a line that ends in **Apply in Save editor**. Click it, open your save in
the Save editor if none is open, click **Apply**, then click **Save** in the File menu.

`compile_record.toml`, in the output folder, notes what your compiles left in your save, so that the
next one can warn you when it writes over something changed there since, in PES's Edit mode for
example. You can leave that file alone.

While that PES version is running and the savefile is its own save (`EDIT00000000`, `EDIT.bin` on
PES 2015, in its folder under `Documents\KONAMI`), close its Edit mode and add
`--edit-mode-closed`: leaving Edit mode can write the game's own copy over the
save. The next time you open Edit mode it reads the new save, with no need to restart the game.
Savefiles at any other path are written without the flag.

**Settings**

These are in the settings file (`settings.toml` in the data folder):

| Setting | What it does |
|---|---|
| `cpk_name` | The name of the CPK `compile` builds |
| `output_folder_path` | Where it is built |
| `savefile_path` | The save the patch is applied to. `auto` takes the newest one of the PES version you compile for, under `Documents\KONAMI` |
| `pass_through` | `true` keeps most folders and files with errors instead of leaving them out |
| `strict_file_type_check` | `false` allows files of any type in an export |
| `teams_list_path` | The list of the teams and their IDs |
| `refs_cpk_name` | The name of the referees' CPK |
| `multicpk_mode` | `true` builds the whole cup's DLC, as several CPKs |
| `bins_cpk_name` | With `multicpk_mode`, the CPK of the files every team shares and of `overrides` |
| `teams_cpk_name` | With `multicpk_mode`, the CPKs the teams go into: `teams` fills `4cc_41_teams.cpk`, then `4cc_42_teams.cpk` and so on |
| `cpk_part_max_size` | The size in bytes at which the next of those CPKs is started |
| `dds_compression` | Whether `.dds` files are compressed, for a smaller CPK on PES 2015 to 2017. `auto` does it with `multicpk_mode` |

**Exit codes**

| Code | Meaning |
|---|---|
| 0 | No errors. |
| 1 | Finished, with an error reported. |
| 2 | The command line or a setting is wrong, and nothing ran. |
| 3 | The run stopped early. |
