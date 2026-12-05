# Built-window checks

Scripts for looking at a release build's own window, the way a member sees it: copy the build
into a portable folder with known settings, start it, drive it, capture it, close it. Each step
is one command, so the person (or agent) running the check looks at a capture before choosing
the next input. A headless test sees the widgets egui lays out; only the built window shows what
the GPU draws (a texture's sampling, a font's hinting, the window's own scaling).

| Script | Does |
|---|---|
| `monitors.py` | prints each monitor's rectangle, work area and DPI: run first, since the primary monitor and its scaling decide where the window opens and what a capture's pixels mean |
| `setup.py` | `dark` or `light`: copies `target/release/utw.exe` into the portable copy, its settings to the default window (1280 x 780) and the theme asked; refuses while the copy runs |
| `vdisplay.py` | `on` or `off`: a virtual monitor at 100% for a series of checks |
| `launch.py` | starts the portable copy detached, in its own folder, and moves its window onto a monitor at 100% |
| `gui.py` | `info`, `click`, `move`, `drag`, `wheel`, `hwheel`, `keys`, `type`, `shot`/`wshot`, `burst`, `open`/`folder`/`cancel` for the app's own dialogs, `size`/`maximize`, `place`, `close` |

`gui.py`'s points are the capture's pixels only on a monitor at 100%; on this machine's 4K at
200% a click lands at half the point given. So a series of checks starts with `vdisplay.py on`,
which adds a virtual 1920x1080 monitor at 100%, and ends with `vdisplay.py off`. `launch.py`
moves the window onto the virtual monitor (`gui.py place`); while it is not on, onto another
monitor at 100%.

Each script's docstring has its exact usage. The portable copy is the folder `UTW_APP` names,
`.tmp/0_0_1s4t_v2/app` by default (its `data/settings.toml` is the copy's own, so a check never
touches the user's settings). The window's title is "Unlimited Tool Works". In the Save
editor, `gui.py keys ctrl+7` opens the maintainer's real PES 2017 save, which holds the cup's
teams (the PES 2021 one holds none, so its list is empty): a check only reads it and never
presses Save. A key is steadier than a menu point, since the File menu moves as it grows.

A shipped build greys out the tools still listed in `CLI_ONLY` (`crates/studio/src/main.rs`):
the Compiler and the Export upgrader until their views land. A look at one of their windows
runs on a release build made in the `look_grid` worktree (beside the repository, under
`4cc-studio-temp`), checked out at the commit to look at, with the tool taken off that list
and the edit never committed. A build in a sidekick's worktree cannot open them.

## The rules `gui.py` keeps

Input goes only into the app's own window: every point is in client coordinates and asserted
inside the client rect. Clicks, drags, the wheel and keys are posted to the app's window as
window messages, so they need neither the foreground nor the real pointer, and no key can reach
another program (keys once sent through the real keyboard typed into the user's chat box). The
hover commands, which move the real pointer, bring the app to the front first and refuse a point
another window covers (a notification over the app once took a click meant for it). Captures use
PrintWindow, never a screen grab, so another window over the app does not end up in the
picture. `close` sends `WM_CLOSE`, as the window's close button does; the app is never killed.
A check that opens a save opens a copy, or opens it read-only and never saves: the user's saves
are backed up and restored by hash around any check that could write one.

A window narrower than the default 1280 points scales the whole UI down with it, so `size`
cannot make room tighter for a widget: everything shrinks together. To test a widget against
the window's edge, make its content longer (a long name, more rows), not the window smaller.

## Requirements

Windows, Python with `psutil` and `Pillow`, and a release build (`target/release/utw.exe`).
`vdisplay.py` also needs the Parsec Virtual Display Adapter installed (nomi-san's parsec-vdd), and
Parsec's own manager app closed, since its pings would keep the monitor of a keeper that died
on the desktop.
