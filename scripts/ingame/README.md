# In-game check harness

Scripts for checking compiled output in the game itself: put a compiled CPK where the game
loads it, start the game, drive its menus, take screenshots, close it, and put the game back as
it was. Each step is one command, so the person (or agent) running the check looks at a
screenshot before choosing the next inputs.

Edit mode is enough to check how a player looks: players look the same there as in a match,
goalkeepers included. Only an outfielder's second kit onward needs a match, since Edit mode
shows kit 1 alone.

| Script | Does |
|---|---|
| `game.py` | `launch`, `pad-serve`/`pad`/`pad-stop`, `obs-shot`/`obs-done`, `chars`, `keys`, `shot`, `status`, `close` for one game (install paths in its `GAMES`) |
| `burst.py` | a series of screenshots plus contact sheets, for a cutscene such as the walkout |
| `install.py` | `install` a compiled CPK into the game's test slot, `revert` it (slot and hash in its `TEST_SLOTS`) |
| `saves.py` | `backup` the live save files before a check that changes the save, `put` a test save in, `keep` the game's result, `restore` the user's own and retire that backup, `status`; every step checked by SHA-256 |

Each script's docstring has its exact usage; running one without arguments prints it.

## Pad and OBS, or keys and screen

Two ways to drive the game. **The pad and OBS** (`pad`, `obs-shot`, and `chars` for a text field
such as an export's file name) leave the user's keyboard alone: the game reads a virtual Xbox 360 pad in the background, and OBS's Game Capture source
draws the game even when other windows cover it, so the user keeps working while a check runs.
**Keys and the screen** (`keys`, `shot`, and `burst.py`) bring the game window to the front
before each command, since the game reads keys only from the foreground: they take the user's
keyboard. Use the pad and OBS; keys and the screen are the fallback when OBS cannot be used.

When an `obs-shot` shows no game (black, or another window), the check stops and reports it, with
the monitors that Windows has at that moment: their sizes, their scaling and which is the main one
(`tend look monitors` prints them where the development cycle is attached, and Windows' display
settings show them). Once it meant that Windows had no real display: a
single 640x480 desktop, the monitor in standby. A check never changes OBS's sources or settings, a
Windows setting, the display mode or the registry to get a picture back.

Menus that look like lists can be grids. In PES 2014's team menu (Edit, Teams, a league, a
team: Game Plan, Squad Number, Team Name, Emblem, Strip, Home Ground), up and down move the
cursor three rows at a time, so two runs (2026-11-22) never reached Team Name. The menu is
probably three across, with left and right moving one row; that is not yet tried.

## Requirements

- Windows (the window and process calls are Win32), Python 3.10 or later.
- The games installed where `GAMES` in `game.py` says. PES 14, 17 and 19 are on `E:`; the others
  are on the external drive, in the folder `DRIVE` in `game.py` names (`H:/Games`; change it when
  the drive gets another letter). Each game has Sider at the path `GAMES` gives, but PES 14, 15,
  16 and 18 (used for save measurements) and PES 20 (used for team exports), which have none.
  `game.py launch` starts Sider first, then the game, not elevated.
- `pip install psutil`: every command of `game.py` needs it, and so do `burst.py` and
  `install.py`, which import `game.py`.
- For the pad: the ViGEmBus driver and `pip install vgamepad`, and the game's settings tool set
  to XInput controllers (with DirectInput and no pad assigned, the game ignores the pad).
- For `obs-shot`: OBS with a profile for in-game checks with a 1280x720 canvas, the
  maintainer's `720pes` scene collection, whose `PES` scene holds a Game Capture source for
  each game, its WebSocket server on (Tools > WebSocket Server Settings, port 4455,
  authentication off), and `pip install obs-websocket-py`. `obs-shot` switches to the profile
  and the collection; on a PC with no `720pes` collection it builds a capture scene of its own
  in the open one instead. OBS need not be left open: `obs-shot` starts it if it is not
  running, and hands the focus back to the window that had it. `obs-done` puts back the
  profile, collection and scene `obs-shot` found, removes the scene it built, and closes OBS
  if `obs-shot` started it, never one the user opened. OBS's path, the names and the
  server's settings are `OBS` in `game.py`.
- For keys and the screen: `pip install mss Pillow pydirectinput` (`pydirectinput` sends
  DirectInput scan codes, the only keys the games read).
- `install.py` knows the test slots of PES 16 and 17 (`download/4cc_90_test.cpk`), PES 19
  (`download/4cc_68_midcup.cpk`) and PES 21 (`download/4cc_99_test.cpk`), each the last entry of its
  DpFileList, so it overrides every other CPK. There are two exceptions:
  - The external drive's PES 2016 lists no `4cc_90_test.cpk` (its list ends with
    `4cc_removeplayers2.cpk`), so `install 16` refuses there until the list and the folder get it.
  - PES 19's slot is the last but one. After it comes `4cc_69_midcup.cpk`, a CPK of the maintainer's
    own, which wins wherever the two hold the same file. It holds the files that all teams share for
    their kits (`UniformParameter.bin`, `UniColor.bin`, `TeamColor.bin`), so a test CPK's kit
    settings and colors don't show in this game. Before a look, compare the two CPKs' lists
    (`just cargo run -p cpk --example cpk_list -- <archive.cpk>`): no other file may be in both.

  Another game needs its own `TEST_SLOTS` entry: the slot's file and the SHA-256 of the file
  installed there.

## One check, end to end (PES 17)

Run every command from the repository root. Screenshots go under `.tmp/` (gitignored). Below,
`pad 17 ...` is short for `python scripts/ingame/game.py pad 17 ...`.

1. Compile the export without installing it, as the test slot's CPK so the compile reads the
   install's kit configs and colors: `cpk_name = '4cc_90_test'` in the `[compiler]`
   settings, then `UTW compiler compile --no-deploy --export <export folder>`. The
   CPK lands in the output folder (the `output_folder_path` setting, beside the executable).
   When the check is to show which file the game draws, every picture it could draw differs from the others, the
   kits' and the template's included.
2. With the game closed, put it into the test slot:
   `python scripts/ingame/install.py install 17 <output folder>/4cc_90_test.cpk`.
   The first install keeps the slot's own file as `.tmp/ingame/pes17/4cc_90_test.cpk.original`.
3. Plug the pad in for the session, in the background: `python scripts/ingame/game.py pad-serve`.
   It stays plugged in until `pad-stop`; a pad plugged in per command is never taken by the game.
   `pad-serve` first closes a running AntiMicroX, since that program would turn each pad press into a keystroke
   typed into the window in front.
4. `python scripts/ingame/game.py launch 17`. PES 2018 to 2021 are then held to two CPUs, because they would
   otherwise keep them all busy.
5. Drive to what the check looks at, with
   `python scripts/ingame/game.py obs-shot .tmp/ingame/step.png 512` after each move to see where
   the menus went. Menu positions depend on the save and the team, so these sequences are where to
   start, not fixed (team /a/ of the 4chan Cup on the maintainer's save, 2026-10-10):
   - To the main menu: `pad 17 wait:12 a wait:3 a wait:14`. The left stick moves the main
     menu's tabs, the d-pad its tiles: `pad 17 ls-left wait:1 ls-left wait:2` lands on EXTRAS,
     whose cursor starts on APPLY LIVE UPDATE; EDIT is one tile up.
   - **Edit mode, a player's appearance**: `pad 17 up wait:1 a wait:6` (Edit), `a wait:4`
     (Ponies), `down wait:1 a wait:4` (Edit Pony), `a wait:3` (4chan Cup), `down wait:1 a wait:4`
     (/a/, the second team; the list is alphabetical from /3/, so `down:39 wait:2 a wait:5`
     is /out/), then on the roster's first player `a wait:4` and
     `down:5 wait:1 a wait:5` (Appearance, the sixth item of the Edit Pony menu). `b wait:2
     b wait:3` returns to the roster, `down` moves to the next player. `obs-shot` with no
     width gives the full 1920x1080 frame to crop. The Face view opens zoomed on the head and
     draws the face package alone; `hold:lt:3` zooms out to the whole body, `hold:rt:2` then
     `hold:rs-up:2` to the socks (`hold:rt:3` then `hold:rs-down:2` frames the head on
     PES 21), `hold:rs-left:1` turns the player half round. Strip Style
     (`down:3 a` from Face) holds the Sleeves row five rows down (`down:4`, `right` toggles
     Long), which is how a long-sleeve kit variant is seen. Pick the team by what its save
     holds: /a/'s players are billboard models whose save hides the standard body, so a face
     put on an /a/ slot draws with no body at all (three runs lost to that on 2026-10-10);
     /out/'s PES 17 players are standard bodies in the game's boots, which show a kit whole.
   - **PES 21, the same view**: `pad 21 wait:25 a wait:5 wait:12 a wait:6 b wait:2` passes
     the title and the "Rigging" load; the second `a` lands on the top menu and opens Kick
     Off's submenu, which the `b` closes (without it, the next inputs start a Dribbling drill).
     Take an `obs-shot` here: the top menu is a grid of icons moved by the left stick, the
     cursor on Kick Off, top left; `ls-right:3 wait:1 a wait:3` opens Settings (the wrench),
     whose first item is Edit; `a wait:4` opens it behind an "Image List Load Data Not Found"
     box that `a wait:3` dismisses onto the Edit Menu with the cursor on Players; `a wait:3`
     (Players), `down wait:1 a wait:4` (Edit Player), `a wait:6` (4chan Cup Main; the league
     choice lists Invitational Teams, /vg/ League, whose VGL teams run in id order, and Other
     below it), `down:38 wait:2 a wait:5` (/out/: the teams run by name; check the name with
     an `obs-shot` before the `a`; the list loads after the league's `a`, and with `wait:3`
     there its first tap was lost on every run of 2026-10-15; after `wait:6`, `down:21` in /vg/
     League landed on VGL 22 exactly, 2026-10-25), `down:N wait:1 a wait:4` (a row: the roster's order, not the Squad List's),
     `down:5 wait:1 a wait:7` (Appearance). Never send a blind `ls-up` on the Edit Menu: it
     wraps to Load, whose `a` asks to erase the edit data (B declines). A sequence that
     drifts into a training drill is left with `start`, `down:5 a`, `right a` (Top Menu). A
     save the game refuses ("data from a different version", shown on opening Edit) starts
     the first-run "General Rigging" setup at launch instead of the top menu. PES 2021 shows
     that refusal for every save while `download/DpFileList.bin` lists a CPK the folder lacks
     (the test slot's, when a `--no-deploy` compile left it uninstalled), so `launch` refuses
     such an install and names the missing CPK.
   - **PES 19, the same view**, from the title screen, which takes no press for about 25 seconds after
     `launch` returns (start the first `pad` with `wait:25`): `a wait:6` (top menu), `rb:4 wait:2` (Extras),
     `a wait:5` (Edit, behind an "Image List" box), `a wait:4` (dismisses it), `a wait:3` (Players),
     `down wait:1 a wait:5` (Edit Player), `a wait:6` (4chan Cup), `down:38 wait:1 a wait:5` (/out/),
     then `a wait:4` and `down:5 wait:1 a wait:7` (Appearance). `hold:rt:1` zooms in and
     `hold:rs-down:0.5` moves the view up to the neck.
   - **PES 19, a match**, the only place to see the referees, from the title screen: `a wait:6` (top menu),
     `rb wait:1` (Kick Off), `a wait:4` (Exhibition Match), `a wait:4` (controller), `a wait:3 a wait:4` (a warning
     and a message), `a wait:3 a wait:3 a wait:3` (4chan Cup, /a/ at home and its OK), `a wait:4` (/aco/ away),
     `a` (KICK-OFF). After the line-up, `a wait:2` starts play.
   - **A match's walkout** (keys; the enters accept the last match's teams, which the game
     remembers only when that match was quit from the pause menu):
     `keys 17 wait:12 enter wait:3 enter wait:12 enter wait:5 enter wait:5 enter wait:2 enter
     wait:3 enter wait:2 enter wait:2 enter wait:3`, then `keys 17 wait:4` and at once
     `python scripts/ingame/burst.py 17 48 walkout 1.2` for 48 frames 1.2 s apart
     (`.tmp/ingame/walkout_NN.png`, with `walkout_sheetN.png` contact sheets of 16 frames each).
   - **Fine moves and replays** (the maintainer, 2026-10-27): on a formation screen the d-pad
     moves a held player one unit per press where a stick push jumps several, so an edge reads
     to the unit; in a match, Replay is offered only once the ball has been kicked off.
6. `python scripts/ingame/game.py close 17` (ends the game and Sider), then
   `python scripts/ingame/game.py pad-stop` (unplugs the pad) and
   `python scripts/ingame/game.py obs-done` (puts OBS back as it was found).
7. `python scripts/ingame/install.py revert 17` puts the slot's own file back. The kept copy
   stays in `.tmp/ingame/pes17/` for the next check.

## The game's saves

- The game may write its save itself when Edit mode is left, even with every value as it was: PES 2021
  once a player's screens were opened, PES 2017 after a change that was undone again. The file then has
  another hash. So a look confirms no change, and a check
  compares what the save holds: its players with `UTW save-editor diff`, which leaves the teams out,
  and each team in question with `UTW save-editor export-toml` on both saves.
- On the maintainer's PES 2017, the Edit Menu's Stadium list closes the game, whatever the save
  (2026-12-24). No check opens it.
- `saves.py` does not keep the `EDIT00000000.bak` beside the live save, which every Save of the
  Save editor over that save replaces. A check that saves there copies it aside first and puts it
  back after.

## What it never touches

- No save, but through `saves.py`, whose `restore` puts the user's own back.
- No `DpFileList.bin`, and no CPK but the test slot. `install.py` writes the slot alone (through
  a `.partial` file beside it, renamed into place once its hash matches) and refuses when the
  game runs or the slot holds neither its original, the CPK it installed last nor the CPK
  being installed (a launcher's compile deployed it; accepted once the original is kept).
- No game executable or Sider file: `game.py` only starts and ends them.
