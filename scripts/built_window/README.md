# Built-window checks

Looking at a release build's own window, the way a member sees it: copy the build into a portable
folder with known settings, start it, drive it, capture it, close it. A headless test sees the
widgets egui lays out; only the built window shows what the GPU draws (a texture's sampling, a
font's hinting, the window's own scaling).

1. Build the program: `just cargo build --release -p studio`.
2. With the copy closed, run `python scripts/built_window/setup.py dark` (or `light`). It puts the
   build in the copy and sets the copy's window to its default size and that theme.
3. Look at the copy with `tend look`, a command of the development cycle: `tend look start` starts
   it, and the top of its script says the rest. Without the cycle, start the copy's `UTW.exe` and look
   at it by hand.

The portable copy is the folder that `UTW_APP` names, `.tmp/0_0_1s4t_v2/app` by default. Its
`data/settings.toml` is its own, so a check never touches the user's settings. `tend look` runs the
default one (the `[look]` table of `bonsai.toml`), and another with `--folder`.

## What is true of this program's window

- In the Save editor, `ctrl+7` opens the maintainer's real PES 2017 save, which holds the cup's teams
  (the PES 2021 one holds none, so its list is empty). A check only reads it and never presses Save.
- A key is steadier than a point in the File menu, which moves as the menu grows.
- A check that opens any other save opens a copy, or never saves. The user's saves are backed up, and
  restored by hash, around any check that could write one.
- A window narrower than the default 1280 points scales the whole UI down with it, so a smaller window
  cannot make room tighter for a widget: everything shrinks together. To test a widget against the
  window's edge, make its content longer (a long name, more rows).
- A click can be lost while a game runs beside the program, so a check takes a capture after each click,
  and clicks again when nothing changed.

`setup.py` needs Python with `psutil`, a release build (`target/release/utw.exe`), and a copy that has run
once, since it edits the settings file it finds there.
