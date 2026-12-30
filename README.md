# Unlimited Tool Works

Unlimited Tool Works (UTW) is one program for making and running the 4chan Cup's tournaments in Pro
Evolution Soccer, from PES 2015 to PES 2021. It is meant to replace the separate tools that the
community uses today, and runs on Windows and Linux, in a window or from the command line.

It is still in development. The 0.x releases are for testing, so file formats can change between
them.

## Download

1. Get the latest version from the
   [releases page](https://github.com/the4chancup/unlimited-tool-works/releases/latest): the `.7z`
   for Windows, or the `.tar.gz` for Linux.
2. Unpack it into a folder of its own.
3. Open `UTW.exe` (`utw` on Linux).

`README.txt`, in the same folder, takes you from there, and the **?** button in the program opens the
help. When a new version comes out, UTW offers to update itself.

## What works now

- **Save editor**: edits a savefile's players, teams and tactics, and checks teams against a cup's
  rules (AATF). The **Squad** screen shows a whole team in one table, and the Comparator lists what
  differs between two saves. PES 2017, PES 2019 and PES 2021 are officially supported.
- **Compiler** (preview): turns teams' exports (faces, kits, boots, portraits and so on) into the CPKs
  that the game loads, and writes the players' looks into the save.
- **Export upgrader** (preview): turns exports made in the old format into the one that the Compiler
  reads.
- **Ruleset editor** (unfinished): edits the rules files that the Save editor checks teams with.

In the current release, the Compiler and the Export upgrader have no window. You run them through two
files in UTW's folder, `quick_compile.bat` and `quick_upgrade.bat`, or from the command line.

[CHANGELOG.md](CHANGELOG.md) lists what each release changed.

## What comes next

**0.1.0** will bring the windows of the Compiler and the Export upgrader. The other tools come after
it: for stadiums, music, match tracking, kit configs, referees, balls and players' looks. The
[development plan](docs/plans/core/development_plan.md) has the order and the details.

## Something went wrong?

Click **Report a problem**, near the bottom of the sidebar, and post the file it saves on the /aesco/
server or in the divegrass thread.

## Building it yourself

You need Rust, installed through [rustup](https://rustup.rs), which downloads the right version of the
compiler by itself. In the repository's folder, run:

```
cargo build --release -p studio
```

The program is then in `target/release`, as `utw.exe` on Windows and `utw` on Linux.

If you want to work on the code, start here:

- [AGENTS.md](AGENTS.md): a short introduction to the project and its documents
- [docs/CONTRIBUTING.md](docs/CONTRIBUTING.md): the coding rules, and the checks every change must pass
- [docs/spec/](docs/spec/README.md): what the suite does now, and why
- [docs/plans/](docs/plans/README.md): what isn't built yet
- [docs/WORKLOG.md](docs/WORKLOG.md): where the work stands
- [the crate map](https://the4chancup.github.io/unlimited-tool-works/web/crate_map.html): how the code
  is divided

## License

Licensed under either of

- Apache License, Version 2.0 (`LICENSE-APACHE` or <http://www.apache.org/licenses/LICENSE-2.0>)
- MIT license (`LICENSE-MIT` or <http://opensource.org/licenses/MIT>)

at your option. Unless you explicitly state otherwise, any contribution intentionally submitted
for inclusion in the work by you shall be dual licensed as above, without any additional terms or
conditions.

**Not covered by these licenses:** data extracted from the Pro Evolution Soccer games and kept in
this repository or embedded in the binary for interoperability: the player skeletons under
`resources/skeletons/`, `DpFileList.bin` and the other `.bin` templates, the kit-icon reference
sheet, and similar game-derived files. Those remain the property of Konami Digital Entertainment.
They are included so the tools can produce files the games read, and nothing here grants any
right to them beyond that use.
