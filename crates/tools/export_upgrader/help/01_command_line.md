The Export upgrader migrates an export in the old (AET) layout to the new
format the Compiler reads. Its command runs from a terminal opened in the
folder that holds `UTW.exe`.

```text
.\UTW export-upgrader upgrade [<export>...] [--all <DIR>] [--savefile <EDIT> | --loose]
    [--coverage full|midcup] [-o <dir>]
```

`upgrade` takes one or more old exports, each a folder, a `.zip` or a `.7z`.
`--all <DIR>` adds every export in the folder DIR. The original exports are never
modified, and an upgrade writes a complete new export or nothing.

**Who wears which boots and gloves**

A team export takes `--savefile`, naming the save (`EDIT00000000`, `EDIT.bin`
on PES 2015) that says which player wears which boots and gloves, or `--loose`
to guess the wearer of each boots or gloves folder from its ID alone. A referee export (a name whose
first word is `refs`) takes neither.

With `--loose` each boots or gloves folder goes to the player at its ID's
position in the team's old block of 25 IDs (`k0128` is player 03 of the 126
block). Each pairing is reported as `wearer_assumed`, so it can be checked.
Without a save no look is written.

**Full or Midcup**

The output is a new folder beside the input, or inside the folder `-o` names. Its
name is the team's name without its slashes (`co` for `/co/`), then the coverage tag,
then the rest of the old name: `co - Spring` becomes `co Full - Spring`. Names that
already have a tag there keep it, and any others that hold `midcup` or `additions` get
`Midcup` instead of `Full`. Where the new name would be the input's own, it ends in
` upgraded` (`co Full Spring upgraded`).
`--coverage full` or `--coverage midcup` sets the tag, unless the name already has
the other one after the team's name.

Check the tag (`coverage_tag_chosen` reports it): an export that was only a mid-cup
update gets `Full` when its name says neither, and a `Full` export without kits
compiles placeholder ones in place of the team's installed kits.

**Exit codes**

- 0 when the migration is clean;
- 1 when the migration is not clean;
- 2 when the command, or one of its exports, was refused: nothing is written for it (a bad argument, an export that does not
  exist, a savefile that does not read as a save or does not hold the team);
- 3 when the output folder already exists, or the output could not be written.

With several exports, the exit code is the highest any of them gave.
