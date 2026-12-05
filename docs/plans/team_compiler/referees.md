# Unlimited Tool Works: Compiler plan: Referee exports

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Referee export processing

What exists of this is in `spec/team_compiler/referees.md` "Referee export processing".

**The referee body (`refkit`, PES 15-17).** On PES 18-21, until the Fox refkit is made, `fpc_off`
applies its settings preset alone there, with no body merged into the referee's face package.

**On PES 18-21 the marker is the referees' collar 255, `referee_collar_255.fmdl`, and its picture is the main texture of every referee kit.** It was
collar 77, with a texture of its own. The game paints a collar with the kit's texture, whatever picture the model names. The referees' models are full-body, so
the kit shows nowhere else. The marker's model keeps its own material, which leaves the picture's transparent parts transparent; the game's collar materials
fill them.

The referees load their collars from files with that prefix, so the teams keep every `collar_<ID>.fmdl`, 77 and 255 among them, and `kit_collar_reserved`
and the referees' claim in `collar_id_conflict` go.

It stays on the ground by its static painting: the referee step checks that the bundled FMDL is painted that way (the pre-Fox prop is unskinned,
no bone and no weight, and is the game's own prop, so it is not checked).

An install whose `dt00_x64.cpk` Red wrote a marker into draws that old one too, under ours, until the original file is back.

**Preparing the slot mapping is a separate tool's job.** The slots are not drawn uniformly. Each
PES version has measured slot appearance rates: flat per-slot chances on 17–21, and on 15/16 a
pattern table that demands matchday rotation. On PES 18–21, the community's Fox referee hook
overrides the draw from per-match lists.

The [Refs arranger](../refs_arranger.md) edits `players.txt` inside the refs export, either
against those tables or, when the hook decides who appears, as one slot per referee plus a
even fallback fill. On Fox it also edits the hook's `ref_lists.txt` beside it. Then it
switches the user to this tool for the compile.

The arranger never compiles, and this tool's referee behavior is unaffected by it: a saved
`players.txt` arrives like any other file edit via the folder watcher, and `ref_lists.txt` is not
this tool's concern.
