# Unlimited Tool Works: File explorer plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

The File explorer (`crates/tools/file_explorer`, tool id `file-explorer`, sidebar label "File
explorer") browses a PES version's CPK archives, an install's and a DLC's, and reads, edits or
replaces the files inside them, as far as is practical. A file in a format the suite's crates
read is shown and edited; any other file is at least extracted and replaced. It covers what
members do today with two community tools, CPGE V0.7.1 and Jenkey's PES File Explorer 2014
(`C:/Data/4cc/0Tools/`), and with the single-format tools listed under "What members do
today". No phase holds it yet. It is built on the crates, the `apk` crate first
(`libs/apk.md`).

## What it opens

- **An install**: the PES folder the suite's settings hold for a version (PES 2015 to 2021).
  Its `Data/` and `download/` CPKs make one tree, as the game sees them (below).
- **A single CPK**, a DLC's or one a member built, on its own.
- **A loose file** from disk, shown and edited as one found in a CPK.

## The install's tree

The game finds a path in the last CPK of `download/DpFileList.bin` that holds it, and in
`Data/`'s own CPKs only when no listed CPK does: the `cpk` crate's `dp_file_list` reader states
the first part, and the Save editor's portraits read `Data/` that way. The tree shows each path
once, from the CPK that wins, and names that CPK. A path that other CPKs also hold lists them,
the hidden copies, so a member sees why an edit of theirs does not show in game.

Building the tree reads only each CPK's table of contents (`cpk::CpkArchive::open` and
`entries`), never a file's content, so the tree opens before any file is read. A file's bytes
are read when it is opened.

The Compiler (`bins/installed.rs`, the installed kit and team bins, walking only the CPKs
listed before its own) and the Save editor (`view/portraits.rs`, the portraits) each walk the
listed CPKs in load order today, in code of their own. That order, which CPKs and which one
wins a path, moves into the `cpk` crate as one type that the explorer and both tools call, each
tool keeping its own choice of CPKs: two copies of one rule drift, and the explorer would make a
third.

## How an edit reaches the game

An edit never rewrites a CPK that exists. Every edited or imported file goes into a list of
the member's changes, which the explorer packs into a new CPK, written to `download/` and
added to the end of `DpFileList.bin`, so it wins over every CPK before it. We do not write into
the game's own CPKs or a DLC's: the `cpk` writer stores every file uncompressed and rebuilds the
whole archive, so a rewritten CPK changes bytes the member never touched (and grows, where its
files were compressed), a game update can replace it, and nothing undoes the edit but a
reinstall. The explorer rebuilds or deletes a member's own CPK as a whole, and a change is
undone by taking it off the list and packing again.

The list of changes is kept between sessions, so a member builds a CPK over several sittings.
Packing it needs a `DpFileList.bin` writer in `cpk::dp_file_list`, which reads the file today
but writes none: the Compiler's `upgrade-dpfl` copies the cup's official list in place.

Writing the changes into a sider liveCPK folder instead of a CPK, as CPGE does, comes later
(below).

## What it does with each kind of file

What each kind gets, and which crate does it today. "Missing" is what the crate lacks for the
explorer.

| File | Shown | Edited | Crate today | Missing |
|---|---|---|---|---|
| Any file | its size, its CPK, a hex view | extracted, replaced | `cpk` | a hex view widget |
| WESYS-wrapped file | unwrapped | written back wrapped | `wezlib` | none |
| DDS, FTEX | the picture, each mip level | exported and imported as PNG or DDS | `dds_convert`, `ftex` | none for whole textures |
| apk menu pack | each texture, its named regions | a texture or a region's pixels replaced | `apk` | moving or resizing a region |
| FPK, FPKD | the files inside, browsed as a folder | a file inside replaced, the package repacked | `fpk` | none |
| FMDL | its texture paths | texture paths rewritten | `fmdl` (`ops::paths`) | other strings of its string table |
| Pre-Fox `.model`, `.mtl` | texture paths, an `.mtl`'s shaders | paths rewritten, a shader renamed | `pes_model` | none |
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

1. **Browse**: an install's tree (the shared walk moved into `cpk`) and a single CPK's; a file
   or folder extracted to disk, WESYS-wrapped files unwrapped on the way. The window's draft
   comes first (`docs/prototypes/`), as every view's does.
2. **Textures**: the preview of DDS and FTEX files, and their export as PNG or DDS.
3. **The member's CPK**: the list of changes, a file imported from disk in a path's place, the
   CPK packed into `download/`, and `DpFileList.bin` written.
4. **Inside files**: FPK packages browsed and repacked, apk textures and regions replaced,
   texture paths and `.mtl` shaders rewritten, `.str` and Fox files shown.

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
- **CPKs that list files by number only** (an `ITOC` table): the `cpk` reader opens them with
  no files. Which installs hold them, and whether a name map exists for them (Jenkey's
  explorer ships what looks like one, `JenkeyMap.dll`), is looked up before the browse slice.
- **The browser edition**: whether Limited Tool Works offers the explorer, which needs a
  folder of the game's files.
- **The window**: the tree, the file's view and the list of changes, drafted before the first
  slice.
