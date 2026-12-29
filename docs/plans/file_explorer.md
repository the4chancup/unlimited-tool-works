# Unlimited Tool Works: File explorer plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

The File explorer (`crates/tools/file_explorer`, tool id `file-explorer`, sidebar label "File
explorer") browses a PES version's CPK archives, an install's and a DLC's, and reads, edits or
replaces the files inside them, as far as is practical. A file in a format the suite's crates
read is shown, and edited where the table below says so; any other file is at least extracted
and replaced. It covers what members do today with two community tools, CPGE V0.7.1 and
Jenkey's PES File Explorer 2014 (`C:/Data/4cc/0Tools/`), and with the single-format tools
listed under "What members do today". No phase holds it yet.

## What it opens

- **An install**: the PES folder the suite's settings hold for a version (PES 2015 to 2021).
  Its `Data/` and `download/` CPKs make one tree, as the game sees them (below).
- **A single CPK**, a DLC's or one a member built, on its own: read and extracted only, since
  an edit belongs to an install (below).
- **A loose file** from disk, shown in the same views as a file found in a CPK.

## The install's tree

How the game picks the CPK a path comes from:

- Of the CPKs `download/DpFileList.bin` lists, the last one that holds the path wins. The list
  sets their order, and by convention it lists them by their names' numbers, lowest first, so
  the highest number wins (the `cpk` crate's `dp_file_list` reads them in the list's order).
- The listed CPKs win over `Data/`'s, for the files the game reads once it is running. On PES
  2021 the cup's title screen (`4cc_10_seasonal.cpk`) shows in place of the copies in
  `dt00_x64.cpk` and `dt11_x64.cpk`, and the cup's kit bins (`UniformParameter.bin`,
  `UniColor.bin`) replace `dt00`'s.
- The files the game reads while it starts come from `dt00_x64.cpk` alone, because the other
  CPKs are not attached yet. The explorer cannot tell those files from the archives. What we
  know so far, all on PES 2021 (worklog `dataorder`):
  - As far as the maintainer knows, the files inside `common_package.fpk`
    (`Asset/model/character/#Win/`), the players' shared models and skeletons, cannot be replaced.
  - Neither can the players' skin textures, loose in `dt00`
    (`Asset/model/character/common/sourceimages/`). Copies in a listed CPK, in `dt17` or in `dt42`
    were never drawn, whether `dt00` held them or not.
  - Other files of `dt00` can be replaced. In a match, a listed CPK's copy of the arrow over the
    controlled player was drawn (`Asset/model/game2d/`), and its copy of the stamina gauge
    changed the bar's color.
  - The same CPK's copies of the round shadow, the crowd's textures and the 3D emblems' textures
    changed nothing on screen. The game may read `dt00`'s while it starts, or draw other files
    there: the test cannot tell which.
- Among `Data/`'s CPKs the highest number wins, which no test in game has checked yet. On PES 2021
  their shared copies are identical but for the `_4K_` fonts and `common/etc/TeamColor.bin`,
  which the cup replaces, so the order rarely shows.
- Marco's reverse engineering of PES 2021 (`C:/Data/4cc/Tools_Marco/GodotFootball`, its
  `README.md`) mounts `Data/`'s CPKs by name, a `_4K_` CPK after its base, then `download/`'s in
  the list's order. It also skips a listed CPK that is missing, which the game does not do
  (below).
- When the list names a CPK that `download/` lacks, the game loads none of `download/`'s CPKs
  (the Save editor's portraits, `view/portraits.rs`, `Game::read`). PES 2021 then refused every
  save as data from a different version, until the missing CPK was put back (worklog
  `launchguard`). The tree shows `Data/` alone and says which CPK is missing.

The tree shows each path once, from the CPK that wins, and names that CPK. A path that other
CPKs also hold lists them, the hidden copies, so a member sees why an edit of theirs does not
show in game.

Building the tree reads only each CPK's table of contents (`cpk::CpkArchive::open` and
`entries`), never a file's content, so the tree opens before any file is read. A file's bytes
are read when it is opened. Every CPK of the PES 2015 to 2021 installs at hand, the cup's
included, lists its files by name; none lists them by number only (an `ITOC` table alone),
which the reader would open as empty.

The Compiler (`bins/installed.rs`, the installed kit and team bins, walking only the CPKs
listed before its own) and the Save editor (`view/portraits.rs`, the portraits) each walk the
listed CPKs in load order today, in code of their own. That order, which CPKs and which one
wins a path, moves into the `cpk` crate as one type that the explorer and both tools call, each
tool keeping its own choice of CPKs: two copies of one rule drift, and the explorer would make a
third.

## How an edit reaches the game

The explorer never rewrites the game's own CPKs or a DLC's. Every edited or imported file goes
into the member's changes, which the explorer packs into a CPK of the member's own, written to
`download/` and added to the end of `DpFileList.bin`, so it wins over every CPK before it. We do
not write into a CPK the explorer did not make: the `cpk` writer stores every file uncompressed
and rebuilds the whole archive, so a rewritten CPK changes bytes the member never touched (and
grows, where its files were compressed), a game update can replace it, and nothing undoes the
edit but a reinstall. The member's own CPK is rebuilt or deleted as a whole, and a change is
undone by taking it out of the changes and packing again.

**The changes** are a folder per PES version in the suite's data folder, laid out as the game's
paths, holding a copy of each file: an edited file is saved there under its path, and an
imported one is copied there under the path it replaces or one the member picks. A folder of
copies, not a list of source paths, because a source file moved or edited after the import
would change the CPK unseen; and a folder laid out as the game's paths is what a sider liveCPK
folder is, so the later sider work (below) writes the same folder to another place. The folder
keeps the name the member gave the CPK. Packing refuses a name that another listed CPK has,
unless it is the one this folder packed last. Packing under a new name replaces the CPK this
folder packed last: the old file is deleted from `download/`, and its entry in `DpFileList.bin`
takes the new name where it stood (at the end, if the member took it out of the list). That
way the folder never leaves a second CPK of its own behind.

**`DpFileList.bin`** is the one file the explorer writes in place, since the game reads it
loose from `download/` to know which CPKs to load: the CPK of the member's own is added at its
end, and the member adds, removes and reorders CPKs. The old file is kept beside it as
`DpFileList.bin.bak`, as the Compiler's `upgrade-dpfl` keeps it. That needs a writer in
`cpk::dp_file_list`, which reads the file today but writes none: `upgrade-dpfl` copies the cup's
official list in place.

## What it does with each kind of file

What each kind gets, and which crate does it today. The last column is what that crate lacks
for the explorer; the window's own work (the views, a hex view) is the slices'.

| File | Shown | Edited | Crate today | The crate lacks |
|---|---|---|---|---|
| Any file | its size, its CPK, a hex view | extracted, replaced | `cpk` | none |
| WESYS-wrapped file | unwrapped | written back wrapped, with its own first three bytes | `wezlib` | a write that keeps those bytes: `compress` always writes `00 10 01`, which differs by version (`libs/pes_strings.md`), and `apk` keeps them in its own code |
| DDS, FTEX | the picture, each mip level | exported as PNG (the mip level shown) or DDS (the whole texture); a PNG or DDS imported in its place, converted to the path's format (DDS on PES 15-17, FTEX on 18-21) with its mip levels made anew | `dds_convert`, `ftex` | none for whole textures |
| apk menu pack | each texture, its named regions | a texture or a region's pixels replaced | `apk` | moving or resizing a region |
| FPK, FPKD | the files inside, browsed as a folder | a file inside replaced, the package repacked | `fpk` | none |
| FMDL | its texture paths | texture paths rewritten | `fmdl` (`ops::paths`) | other strings of its string table |
| Pre-Fox `.mtl` | its texture paths and shaders | paths rewritten, a shader renamed | `pes_model` | none |
| Fox file (`.fox2`) | its entities as XML | none at first | `fox2` | none |
| `.str` texts | the texts by section | none until the String editor's writer | `pes_strings` | a writer (`string_editor.md`) |
| `DpFileList.bin` | its CPKs in load order | CPKs added, removed, reordered | `cpk::dp_file_list` | a writer |

The texture preview decodes through `dds_convert` to RGBA, as the Save editor's portraits do
(`view/portraits.rs`, `color_image`).

## What members do today

The tools the explorer replaces, file by file. A kind of file the table above leaves out is
under "To define":

- CPKs: an install's `Data/` and `download/` browsed as one tree, or a single CPK; files
  extracted, replaced and packed into a new CPK; every CPK of a folder unpacked at once
  (CPGE, CriPakTools, STPN_17's PES CPK Tool, a batch unpacker);
- WESYS-wrapped files opened unwrapped and written back wrapped (Jenkey's explorer, the
  zlib tools);
- DDS and FTEX textures previewed, exported and imported as PNG or DDS (CPGE, Jenkey's
  explorer, FtexTool);
- apk menu packs: textures previewed and replaced, sprite regions edited (the PES Apk Bin
  Tool, the PES Texture Editor, `pesafp_texturetool.py`);
- FPK archives unpacked and repacked (GzsTool, CPGE);
- models: an FMDL's string table edited, its texture paths above all (MTLTools, an FMDL
  ID changer); a pre-Fox `.mtl`'s shader rewritten across a DLC's nested face CPKs (a
  shader renamer);
- Fox files and `.str` texts viewed (CPGE; the [String editor](string_editor.md) edits
  the texts);
- `face_diff.bin`'s named fields edited (zlac's diff_check);
- `DpFileList.bin` edited: the DLC's CPKs added, removed and ordered (CPGE);
- `.mtar` motion archives unpacked and repacked, their `.gani` motions named from a PES
  dictionary (MtarTool-PES);
- `.fsop` shader packs unpacked and repacked (pes-file-tools);
- the game's ball list, and the ball each competition uses (normal, winter, final)
  (CPGE);
- ADX and AIX audio played (Jenkey's explorer);
- any file viewed and edited in hex (CPGE);
- sider's liveCPK folders laid over the tree, with a file exported straight to its place
  in one, and `sider.ini`'s folders and scripts edited (CPGE).

## The first phase

Slices in this order, each landed and reviewed before the next is briefed:

1. **Browse**: first, whether the order above holds on the other versions (it was tried on PES
   2021 alone); then an install's
   tree (the load order as one type in `cpk`) and a single CPK's, and a file or folder
   extracted to disk, WESYS-wrapped files unwrapped on the way. The window's draft,
   `docs/prototypes/tools/file_explorer.js`, draws the first three slices: the tree, a file's
   view and the changes.
2. **Textures**: the preview of DDS and FTEX files, from a CPK or from disk, and their export
   as PNG or DDS.
3. **The member's CPK**: the changes folder, a file imported from disk in a path's place (a
   texture converted to the path's format), the CPK packed into `download/`, and
   `DpFileList.bin` written.
4. **Inside files**: FPK packages browsed and repacked, apk textures and regions replaced,
   texture paths and `.mtl` shaders rewritten, `.str` and Fox files shown, each view drafted
   before the slice.

The hex view comes with the slice that first needs it, a file no other view shows.

## To define

- **Formats no crate reads**: `face_diff.bin`'s named fields (the Compiler's `face_diff.rs`
  reads only its two counts, and is private to the Compiler), `.mtar`, `.fsop`, the ball list
  (`Ball.bin`, with the Balls compiler's `pesdb`), ADX and AIX audio (no codec in the suite).
  Each is researched before it is planned, as the `apk` format was. USM videos have a plan,
  `libs/usm.md`, whose reader gives the explorer a video's streams and properties.
- **sider**: liveCPK folders laid over the tree, a file exported to its place in one, and
  `sider.ini` read and written. The Compiler writes a `livecpk/` tree for its sideload deploy
  (`output/deploy.rs`), and nothing reads one.
- **The browser edition**: whether Limited Tool Works offers the explorer, which needs a
  folder of the game's files.
