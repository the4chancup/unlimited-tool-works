The Ruleset editor's commands run from a terminal opened in the folder that holds
`UTW.exe`. A rules file (a `.4ccrules` file) is what a cup's teams are checked
against: tiers, stat targets, heights, cards and special rules, plus the code that runs
the check.

```text
.\UTW ruleset-editor validate <file>
.\UTW ruleset-editor update-logic <file>
.\UTW ruleset-editor summary <file> [-o <out>]
```

`validate` checks that a rules file loads: the text parses, the rules hold together (no
empty names or doubled ids, every id named exists, the tier counts fit the squad, the
height brackets ascend), and the checking code runs on a sample team. It prints nothing for
a file that passes, and one `rules_finding` line per problem for one that fails. The line
gives a line and column when the text is broken, or the entry that broke a rule (a path
like `tiers[2].free.tricks`).

`update-logic` replaces a file's checking code when it is an older official version, and
keeps the old file as `<file>.bak`. Until you run it, the file keeps working as it is. A
file whose checking code was edited by hand is refused: replacing it would discard someone's
code. A file that does not load is refused as well; run `validate` on it to see why.

`summary` prints the ruleset as readable rules text, ready to post as an invitational's
rules. With `-o` the text is written to a file instead, and the file it replaces is kept as
`<out>.bak`. To compare two rules files, run `summary` on each and diff the outputs.

Each command ends with an exit code scripts can test: 0 when it did its work, 1 when it
did its work but reported an error, 2 when it was refused before writing anything, 3
when a write failed.
