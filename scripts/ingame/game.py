"""In-game test harness: launch a PES install, screenshot its window, send it keys, close it.

Each command is one process call, so whoever drives a check reads a screenshot between steps.
`README.md` beside this file has the procedure of a whole check.

  python scripts/ingame/game.py launch GAME              start Sider, then the game (not
                                                         elevated); waits up to 120 s for its
                                                         window, then holds PES 2018 to 2021 to
                                                         two CPUs (`FOX_CPUS`)
  python scripts/ingame/game.py shot GAME OUT.png [SCALE]   screenshot of the game's client area
                                                         (SCALE 0.5 halves it)
  python scripts/ingame/game.py keys GAME KEY [KEY ...]  press keys in order (pydirectinput names;
                                                         "wait:N" sleeps N seconds; "hold:KEY:N"
                                                         holds KEY N seconds)
  python scripts/ingame/game.py pad-serve                plug in a virtual Xbox 360 pad and keep
                                                         it plugged in (run it in the background);
                                                         closes a running AntiMicroX first
  python scripts/ingame/game.py pad GAME INPUT [INPUT ...]   press pad inputs in order through
                                                         `pad-serve`'s pad (`PAD_BUTTONS`,
                                                         `PAD_STICKS`, `PAD_TRIGGERS` names;
                                                         "INPUT:N" taps it N times; "wait:N";
                                                         "hold:INPUT:N" holds it N seconds;
                                                         "press:INPUT" pushes it and leaves it
                                                         pushed until "release:INPUT", for a
                                                         chord such as A held while the d-pad
                                                         moves a player)
  python scripts/ingame/game.py pad-stop                 unplug the pad and end `pad-serve`
  python scripts/ingame/game.py chars GAME TEXT          type TEXT into the game's open text
                                                         field (a file name), focus left alone;
                                                         the pad's A confirms it
  python scripts/ingame/game.py obs-shot OUT.png [WIDTH]  OBS's frame of the scene capturing the games
                                                         (WIDTH scales it, height in proportion),
                                                         in OBS's in-game profile and the
                                                         `720pes` collection, switched to if
                                                         another is on (with no such collection,
                                                         a capture scene built in the open one);
                                                         starts OBS if it is not running
  python scripts/ingame/game.py obs-done                 put back what `obs-shot` changed in OBS,
                                                         then close OBS if `obs-shot` started it;
                                                         the last step of every check using OBS
  python scripts/ingame/game.py status GAME              is the game running, where is its window
  python scripts/ingame/game.py close GAME               terminate the game process (and Sider's)

GAME is a key of `GAMES` below (17, 19, 20 or 21), the one place the install paths are set.
Keys are DirectInput scan codes (pydirectinput), which the game reads only from the foreground,
so the window is brought to the front before keys or a shot. `pad` and `obs-shot` leave the
focus where it is: the game reads a virtual pad (`vgamepad`, over the ViGEmBus driver) in the
background, and OBS's Game Capture source draws the game even under other windows, so a check
driven by them does not take the user's keyboard after `launch`. Nothing here touches a save or
a game file. Needs Windows, `psutil`, `mss` and `Pillow` (for `shot`), `pydirectinput` (for `keys`),
`vgamepad` (for `pad`) and `obs-websocket-py` with OBS's WebSocket server on (for `obs-shot`).
"""

import ctypes
import ctypes.wintypes as wt
import json
import os
import re
import subprocess
import sys
import tempfile
import time

import psutil

# The external drive's games folder: the drive's letter changes when it is plugged in again.
DRIVE = "H:/Games"
# Per game: the install folder, the game's executable in it, Sider's executable relative to it,
# the process name tasklist shows for the running game, and its window's title (also its
# window class), which an OBS Game Capture source matches.
GAMES = {
    # No Sider (14, 15, 16, 18): used for save measurements, which load no CPK of ours.
    "14": {"dir": "E:/PES2014", "exe": "PES2014.exe", "sider": None, "proc": "pes2014.exe",
           "title": "Pro Evolution Soccer 2014"},
    "15": {"dir": f"{DRIVE}/PES2015", "exe": "PES2015.exe", "sider": None, "proc": "pes2015.exe",
           "title": "Pro Evolution Soccer 2015"},
    "16": {"dir": f"{DRIVE}/PES2016", "exe": "PES2016.exe", "sider": None, "proc": "pes2016.exe",
           "title": "Pro Evolution Soccer 2016"},
    "17": {"dir": "E:/PES2017", "exe": "PES2017.exe", "sider": "Sider/sider.exe", "proc": "pes2017.exe",
           "title": "Pro Evolution Soccer 2017"},
    "18": {"dir": f"{DRIVE}/PES2018", "exe": "PES2018.exe", "sider": None, "proc": "pes2018.exe",
           "title": "PRO EVOLUTION SOCCER 2018"},
    "19": {"dir": "E:/PES2019", "exe": "PES2019.exe", "sider": "sider-5.4.2/sider.exe", "proc": "pes2019.exe",
           "title": "PRO EVOLUTION SOCCER 2019"},
    # No Sider in this install: it is used for team exports, which load no CPK of ours.
    "20": {"dir": f"{DRIVE}/PES2020", "exe": "PES2020.exe", "sider": None, "proc": "pes2020.exe",
           "title": "eFootball PES 2020"},
    "21": {"dir": f"{DRIVE}/PES2021", "exe": "PES2021.exe", "sider": "sider/sider.exe", "proc": "pes2021.exe",
           "title": "eFootball PES 2021 SEASON UPDATE"},
}
COMMANDS = ("launch", "shot", "keys", "pad", "chars", "status", "close")
# PES 2021 fills the CPUs it is given even in Edit mode, and players report busy waits on every
# core in all the Fox versions. Two CPUs are enough for a check, and leave the others to the
# builds running beside it.
FOX_PROCS = ("pes2018.exe", "pes2019.exe", "pes2020.exe", "pes2021.exe")
FOX_CPUS = [2, 3]
# OBS's WebSocket server (Tools > WebSocket Server Settings), authentication off; the profile
# made for in-game checks (a 1280x720 canvas) and the maintainer's scene collection whose scene
# holds a Game Capture source per game, which `obs-shot` switches to; and the scene it builds
# in the open collection when that collection is missing, which `obs-done` removes.
OBS = {"host": "localhost", "port": 4455, "password": "", "profile": "ATF720p60",
       "collection": "720pes", "scene": "PES", "fallback_scene": "game.py capture",
       "exe": "C:/Program Files/obs-studio/bin/64bit/obs64.exe"}
# What `obs-shot` changed in OBS, for `obs-done` to put back: the profile, collection and
# program scene it found, whether it built the fallback scene, and the pid of an OBS it
# started. Kept between the two commands' processes, outside any worktree, since every
# worktree's checks drive the one OBS.
OBS_STATE = os.path.join(tempfile.gettempdir(), "utw_game_obs.json")
# Pad inputs by name: buttons, and stick directions as (stick, x, y) pushed fully. The menus
# move with the d-pad in lists and the left stick in the top menus' tabs; the right stick turns
# a player in Edit mode. Up is y -1.0, as the maintainer's ATF bot
# (`Tools_Marco/4cc-aes-atf-bot`, `helpers.press_left_analog`) drives these menus.
PAD_BUTTONS = {
    "a": "A", "b": "B", "x": "X", "y": "Y", "start": "START", "back": "BACK",
    "lb": "LEFT_SHOULDER", "rb": "RIGHT_SHOULDER",
    "up": "DPAD_UP", "down": "DPAD_DOWN", "left": "DPAD_LEFT", "right": "DPAD_RIGHT",
}
# XInput's stick Y axis is positive up (the reverse of screen coordinates).
PAD_STICKS = {
    "ls-up": ("left", 0.0, 1.0), "ls-down": ("left", 0.0, -1.0),
    "ls-left": ("left", -1.0, 0.0), "ls-right": ("left", 1.0, 0.0),
    "rs-up": ("right", 0.0, 1.0), "rs-down": ("right", 0.0, -1.0),
    "rs-left": ("right", -1.0, 0.0), "rs-right": ("right", 1.0, 0.0),
}
# The triggers, pulled fully: Edit mode's Appearance view zooms with them.
PAD_TRIGGERS = {"lt": "left", "rt": "right"}
# How long a tap holds an input, and the pause after it: the games miss shorter taps.
PAD_TAP_SECONDS = 0.2
PAD_GAP_SECONDS = 0.3
# A pad the driver has just plugged in is not read at once; the first inputs are lost without
# this wait.
PAD_CONNECT_SECONDS = 2.0
# The local port `pad-serve` listens on for `pad`'s input lists.
PAD_PORT = 47017
# AntiMicroX, the maintainer's pad-to-keyboard mapper: running, it turns each virtual-pad press
# into a keystroke typed into the window in front. `pad-serve`
# asks it to close, as from its window, and waits this long before ending it.
ANTIMICROX = "antimicrox.exe"
ANTIMICROX_CLOSE_SECONDS = 10
user32 = ctypes.windll.user32


def pids_of(proc_name: str) -> list[int]:
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {proc_name}", "/FO", "CSV", "/NH"],
                         capture_output=True, text=True, check=True).stdout
    pids = []
    for line in out.splitlines():
        parts = [p.strip('"') for p in line.split('","')]
        if len(parts) >= 2 and parts[0].lower() == proc_name.lower():
            pids.append(int(parts[1]))
    return pids


def main_window(pids: list[int]) -> tuple[int, str] | None:
    """The first visible top-level window owned by one of `pids`."""
    found = []
    proto = ctypes.WINFUNCTYPE(ctypes.c_bool, wt.HWND, wt.LPARAM)

    def callback(hwnd, _):
        if not user32.IsWindowVisible(hwnd):
            return True
        pid = wt.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids:
            length = user32.GetWindowTextLengthW(hwnd)
            title = ctypes.create_unicode_buffer(length + 1)
            user32.GetWindowTextW(hwnd, title, length + 1)
            rect = wt.RECT()
            user32.GetClientRect(hwnd, ctypes.byref(rect))
            if rect.right > 100 and rect.bottom > 100:
                found.append((hwnd, title.value))
        return True

    user32.EnumWindows(proto(callback), 0)
    return found[0] if found else None


def client_rect(hwnd: int) -> dict[str, int]:
    rect = wt.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(rect))
    origin = wt.POINT(0, 0)
    user32.ClientToScreen(hwnd, ctypes.byref(origin))
    return {"left": origin.x, "top": origin.y, "width": rect.right, "height": rect.bottom}


def bring_front(hwnd: int) -> None:
    """Makes `hwnd` the foreground window. A process that is not in the foreground may not
    steal focus, so a tap of Alt (the documented loophole) precedes the call; the result is
    checked, since a screenshot of the wrong window would read as a wrong game state."""
    user32.ShowWindow(hwnd, 9)  # SW_RESTORE
    for _ in range(3):
        if user32.GetForegroundWindow() == hwnd:
            break
        user32.keybd_event(0x12, 0, 0, 0)  # Alt down
        user32.SetForegroundWindow(hwnd)
        user32.keybd_event(0x12, 0, 2, 0)  # Alt up (KEYEVENTF_KEYUP)
        time.sleep(0.4)
    if user32.GetForegroundWindow() != hwnd:
        raise SystemExit("the game window could not be brought to the front")
    time.sleep(0.3)


def window_or_die(game: dict[str, str]) -> tuple[int, str]:
    pids = pids_of(game["proc"])
    if not pids:
        raise SystemExit(f"{game['proc']} is not running")
    win = main_window(pids)
    if not win:
        raise SystemExit(f"{game['proc']} (pid {pids}) has no visible window yet")
    return win


def missing_cpks(install_dir: str) -> list[str]:
    """The CPKs the install's `download/DpFileList.bin` lists that its `download/` folder lacks.
    With one missing, PES 2021 refuses every save's edit data on opening Edit as "from a
    different version", which reads as a fault of the save under test. An install with no list
    lacks none."""
    download = os.path.join(install_dir, "download")
    listing = os.path.join(download, "DpFileList.bin")
    if not os.path.isfile(listing):
        return []
    with open(listing, "rb") as f:
        names = [name.decode("ascii") for name in re.findall(rb"[\w.-]+\.cpk", f.read())]
    return [name for name in names if not os.path.isfile(os.path.join(download, name))]


def cmd_launch(game: dict[str, str]) -> None:
    if pids_of(game["proc"]):
        raise SystemExit(f"{game['proc']} is already running")
    cwd = game["dir"]
    missing = missing_cpks(cwd)
    if missing:
        raise SystemExit(f"{cwd}/download/DpFileList.bin lists CPKs the folder lacks: {', '.join(missing)}; "
                         "put them back first (the test slot's: deploy the compile, or install.py it), since "
                         "the game refuses every save's edit data while one is missing")
    if game["sider"] and not pids_of("sider.exe"):
        sider = f"{cwd}/{game['sider']}"
        subprocess.Popen([sider], cwd=os.path.dirname(sider), creationflags=subprocess.DETACHED_PROCESS)
        time.sleep(3)
    subprocess.Popen([f"{cwd}/{game['exe']}"], cwd=cwd, creationflags=subprocess.DETACHED_PROCESS)
    for _ in range(120):
        time.sleep(1)
        pids = pids_of(game["proc"])
        if not pids:
            continue
        win = main_window(pids)
        if win:
            print(f"window {win[0]:#x} {win[1]!r} {client_rect(win[0])}")
            if game["proc"] in FOX_PROCS:
                for pid in pids:
                    psutil.Process(pid).cpu_affinity(FOX_CPUS)
                print(f"held to CPUs {FOX_CPUS}")
            return
    raise SystemExit("no game window after 120 s")


def cmd_shot(game: dict[str, str], out: str, scale: float) -> None:
    import mss
    from PIL import Image
    hwnd, _ = window_or_die(game)
    bring_front(hwnd)
    rect = client_rect(hwnd)
    with mss.MSS() as sct:
        grab = sct.grab(rect)
        image = Image.frombytes("RGB", grab.size, grab.bgra, "raw", "BGRX")
    if scale != 1.0:
        image = image.resize((int(image.width * scale), int(image.height * scale)), Image.LANCZOS)
    temporary = out + ".tmp.png"
    image.save(temporary, "PNG")
    os.replace(temporary, out)
    print(f"{out}: {image.width}x{image.height} from {rect}")


def cmd_keys(game: dict[str, str], keys: list[str]) -> None:
    import pydirectinput
    pydirectinput.PAUSE = 0.15
    hwnd, _ = window_or_die(game)
    bring_front(hwnd)
    for key in keys:
        if key.startswith("wait:"):
            time.sleep(float(key[5:]))
        elif key.startswith("hold:"):
            _, name, seconds = key.split(":")
            pydirectinput.keyDown(name)
            time.sleep(float(seconds))
            pydirectinput.keyUp(name)
        else:
            pydirectinput.press(key)
    print(f"sent: {' '.join(keys)}")


def pad_set(pad, name: str, pressed: bool) -> None:
    """Pushes (or releases) the pad input `name`, one of `PAD_BUTTONS` or `PAD_STICKS`."""
    import vgamepad as vg
    if name in PAD_BUTTONS:
        button = getattr(vg.XUSB_BUTTON, f"XUSB_GAMEPAD_{PAD_BUTTONS[name]}")
        if pressed:
            pad.press_button(button=button)
        else:
            pad.release_button(button=button)
    elif name in PAD_STICKS:
        stick, x, y = PAD_STICKS[name]
        if not pressed:
            x, y = 0.0, 0.0
        if stick == "left":
            pad.left_joystick_float(x_value_float=x, y_value_float=y)
        else:
            pad.right_joystick_float(x_value_float=x, y_value_float=y)
    elif name in PAD_TRIGGERS:
        value = 1.0 if pressed else 0.0
        if PAD_TRIGGERS[name] == "left":
            pad.left_trigger_float(value_float=value)
        else:
            pad.right_trigger_float(value_float=value)
    else:
        raise SystemExit(f"unknown pad input {name!r}")
    pad.update()


def check_pad_inputs(inputs: list[str]) -> None:
    for item in inputs:
        if item.startswith("wait:"):
            continue
        if item.startswith(("hold:", "press:", "release:")):
            name, count = item.split(":")[1], ""
        else:
            name, count = item.partition(":")[::2]
        known = name in PAD_BUTTONS or name in PAD_STICKS or name in PAD_TRIGGERS
        if not known:
            raise SystemExit(f"unknown pad input {name!r}")
        if count and not count.isdigit():
            raise SystemExit(f"a repeat count is a whole number: {item!r}")


def xinput_slots() -> set[int]:
    """The XInput slots, 0 to 3, a pad is plugged into. A virtual pad's own slot is read as
    the slot it adds to these: neither `vgamepad`'s `get_index()` (the bus driver's serial)
    nor ViGEm's `vigem_target_x360_get_user_index` (0 for a second pad in slot 1) is it."""

    class State(ctypes.Structure):
        _fields_ = [("packet", ctypes.c_uint32), ("buttons", ctypes.c_uint16),
                    ("triggers", ctypes.c_uint8 * 2), ("sticks", ctypes.c_int16 * 4)]

    state = State()
    return {slot for slot in range(4)
            if ctypes.windll.xinput1_4.XInputGetState(slot, ctypes.byref(state)) == 0}


def close_antimicrox() -> None:
    """Closes AntiMicroX if it is running: asked first, as from its window, so it can save its
    settings; ended after `ANTIMICROX_CLOSE_SECONDS` if it is still running."""
    pids = pids_of(ANTIMICROX)
    if not pids:
        return
    for pid in pids:
        subprocess.run(["taskkill", "/PID", str(pid)], capture_output=True, check=False)
    deadline = time.monotonic() + ANTIMICROX_CLOSE_SECONDS
    while pids_of(ANTIMICROX) and time.monotonic() < deadline:
        time.sleep(1)
    left = pids_of(ANTIMICROX)
    for pid in left:
        subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True, check=False)
    if left:
        time.sleep(1)
    survivors = pids_of(ANTIMICROX)
    if survivors:
        raise SystemExit(f"pad-serve: AntiMicroX (pids {survivors}) did not close; close it,"
                         " then start `pad-serve` again")
    print(f"closed AntiMicroX (pids {pids}): it would type each pad press as a key")


def cmd_pad_serve() -> None:
    """Plugs in one virtual pad and keeps it plugged in until `pad-stop`, playing each input
    list `pad` sends. One pad for the whole session, not one per `pad` call: a pad plugged in
    and out at every call is never taken by the game as its controller.

    AntiMicroX is closed first (`close_antimicrox`), since it would turn each press into a
    keystroke.

    The pad must take XInput slot 0: PES 2017 ignored one in slot 1, behind a pad already
    holding slot 0, and answered one in slot 0. With slot 0 held, it stops at
    once and names the slots, rather than serve a pad whose presses reach nothing."""
    import socket
    import vgamepad as vg
    close_antimicrox()
    held = xinput_slots()
    pad = vg.VX360Gamepad()
    time.sleep(PAD_CONNECT_SECONDS)
    taken = sorted(xinput_slots() - held)
    if taken != [0]:
        del pad
        raise SystemExit(f"pad-serve: the pad took XInput slot {taken or 'none'}, not 0: slots"
                         f" {sorted(held)} were held already (a real controller, or a pad an"
                         " earlier `pad-serve` left plugged in). Unplug or stop what holds"
                         " slot 0, then start `pad-serve` again")
    with socket.create_server(("127.0.0.1", PAD_PORT)) as server:
        print(f"pad plugged in; serving on port {PAD_PORT}", flush=True)
        while True:
            connection, _ = server.accept()
            with connection:
                line = connection.makefile("r", encoding="utf-8").readline().split()
                if line == ["stop"]:
                    connection.sendall(b"stopped\n")
                    return
                play_pad_inputs(pad, line)
                # A client stopped mid-command (a script killed while its inputs played) is
                # gone by now; the pad stays plugged in for the next one.
                try:
                    connection.sendall(b"sent\n")
                except ConnectionError:
                    pass


def send_to_pad_server(words: list[str]) -> str:
    import socket
    try:
        with socket.create_connection(("127.0.0.1", PAD_PORT), timeout=5) as connection:
            # Inputs may wait for a while; the reply comes when they are all played.
            connection.settimeout(None)
            connection.sendall((" ".join(words) + "\n").encode("utf-8"))
            return connection.makefile("r", encoding="utf-8").readline().strip()
    except ConnectionRefusedError:
        raise SystemExit("no pad server: start `game.py pad-serve` first (in the background)")


def cmd_pad(game: dict[str, str], inputs: list[str]) -> None:
    check_pad_inputs(inputs)
    window_or_die(game)
    send_to_pad_server(inputs)
    print(f"sent: {' '.join(inputs)}")


def play_pad_inputs(pad, inputs: list[str]) -> None:
    for item in inputs:
        if item.startswith("wait:"):
            time.sleep(float(item[5:]))
            continue
        if item.startswith(("press:", "release:")):
            action, name = item.split(":")
            pad_set(pad, name, action == "press")
            time.sleep(PAD_GAP_SECONDS)
            continue
        if item.startswith("hold:"):
            _, name, seconds = item.split(":")
            hold, repeats = float(seconds), 1
        else:
            # `down:39` taps the input 39 times: a long list of a menu's rows walked in one
            # item, its count visible at a glance.
            name, _, count = item.partition(":")
            hold, repeats = PAD_TAP_SECONDS, int(count) if count else 1
        for _ in range(repeats):
            pad_set(pad, name, True)
            time.sleep(hold)
            pad_set(pad, name, False)
            time.sleep(PAD_GAP_SECONDS)


def cmd_chars(game: dict[str, str], text: str) -> None:
    """Posts each character as a window message, which the game's text field reads from the
    background (its keys are DirectInput, foreground only; a posted Enter is ignored)."""
    hwnd, _ = window_or_die(game)
    for ch in text:
        user32.PostMessageW(hwnd, 0x0102, ord(ch), 1)  # WM_CHAR
        time.sleep(0.15)
    print(f"typed: {text}")


def obs_state() -> dict:
    """`OBS_STATE`'s record, empty when nothing is to be put back."""
    try:
        with open(OBS_STATE, encoding="utf-8") as handle:
            return json.load(handle)
    except FileNotFoundError:
        return {}


def save_obs_state(state: dict) -> None:
    """Writes `state` to `OBS_STATE`, before the change it records is made, so a run cut short
    midway still leaves `obs-done` what to put back."""
    temporary = OBS_STATE + ".tmp"
    with open(temporary, "w", encoding="utf-8") as handle:
        json.dump(state, handle)
    os.replace(temporary, OBS_STATE)


def obs_call(ws, request):
    """`ws.call(request)`, stopping on a request OBS refused (a missing scene, a collection
    that failed to load), which obs-websocket-py only marks in the reply."""
    reply = ws.call(request)
    if not reply.status:
        raise SystemExit(f"OBS refused {reply.name} {reply.dataout}: {reply.datain}")
    return reply


def start_obs() -> bool:
    """Starts OBS if it is not running, so it need not be left open between checks,
    and waits until its WebSocket server answers with the loaded profile. The pid of an OBS
    started here is recorded, so `obs-done` closes that one and never one the user opened.
    Returns whether it started OBS: its scenes have just loaded."""
    from obswebsocket import obsws, requests
    from obswebsocket.exceptions import ConnectionFailure
    if pids_of("obs64.exe"):
        return False
    # Each OBS run leaves a marker here until it closes cleanly; one found at startup opens a
    # "Crash Detected" dialog that waits for a click. With no OBS running, every marker left
    # is stale. (OBS 32 dropped the --disable-shutdown-check flag that used to skip it.)
    sentinels = os.path.join(os.environ["APPDATA"], "obs-studio", ".sentinel")
    if os.path.isdir(sentinels):
        for name in os.listdir(sentinels):
            if name.startswith("run_"):
                os.remove(os.path.join(sentinels, name))
    # OBS finds its locale and plugins relative to the working folder, and fails to start from
    # any other.
    started = subprocess.Popen([OBS["exe"]], cwd=os.path.dirname(OBS["exe"]),
                               creationflags=subprocess.DETACHED_PROCESS)
    save_obs_state({**obs_state(), "started_pid": started.pid})
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        time.sleep(2)
        ws = obsws(OBS["host"], OBS["port"], OBS["password"])
        try:
            ws.connect()
        except ConnectionFailure:
            continue
        # While OBS loads, the server is up but its replies are empty.
        loaded = "currentProfileName" in ws.call(requests.GetProfileList()).datain
        ws.disconnect()
        if loaded:
            # OBS takes the focus as it opens (it ignores a start-up "do not activate"). The
            # maintainer keeps its window in view, so it stays shown: minimizing it hands the
            # focus back to the window in front before, and showing it again without
            # activating keeps it there.
            window = main_window(pids_of("obs64.exe"))
            if window:
                user32.ShowWindow(window[0], 6)  # SW_MINIMIZE
                user32.ShowWindow(window[0], 4)  # SW_SHOWNOACTIVATE
            print("OBS started")
            return True
    raise SystemExit("OBS started, but its WebSocket server did not answer within 60 s")


# How long a Game Capture source takes to hook a running game once its scene loads: a shot
# taken at once is black.
OBS_HOOK_SECONDS = 3


def prepare_obs_scene(ws, requests, state: dict, started: bool) -> str:
    """Sets OBS's program scene to the one that captures the games, and returns its name:
    `OBS["scene"]` in the `OBS["collection"]` collection, switched to if another is open; when
    the user has no such collection, `OBS["fallback_scene"]` in the open one, built with a Game
    Capture source per `GAMES` entry fitted to the canvas. Each change is recorded in `state`
    before it is made. `started` is whether OBS has just started, its scenes just loaded: like
    a change, it waits `OBS_HOOK_SECONDS` before the shot."""
    collections = obs_call(ws, requests.GetSceneCollectionList()).datain
    collection = collections["currentSceneCollectionName"]
    changed = False
    if OBS["collection"] in collections["sceneCollections"]:
        scene = OBS["scene"]
        if collection != OBS["collection"]:
            state.setdefault("collection", collection)
            save_obs_state(state)
            obs_call(ws, requests.SetCurrentSceneCollection(sceneCollectionName=OBS["collection"]))
            print(f"OBS scene collection {collection!r} -> {OBS['collection']!r}")
            changed = True
    else:
        scene = OBS["fallback_scene"]
        scenes = [row["sceneName"] for row in obs_call(ws, requests.GetSceneList()).datain["scenes"]]
        if scene not in scenes:
            state["fallback"] = True
            save_obs_state(state)
            obs_call(ws, requests.CreateScene(sceneName=scene))
            video = obs_call(ws, requests.GetVideoSettings()).datain
            # Each source scaled to fit the canvas from its top left, as `720pes`'s are: at
            # its own size a 1080p game would be cropped to the 720p canvas's corner. No
            # cursor drawn, as in `720pes`: the game keeps the foreground through a check.
            fit = {"positionX": 0, "positionY": 0, "alignment": 5,
                   "boundsType": "OBS_BOUNDS_SCALE_INNER", "boundsAlignment": 0,
                   "boundsWidth": video["baseWidth"], "boundsHeight": video["baseHeight"]}
            for key, game in GAMES.items():
                window = f"{game['title']}:{game['title']}:{game['exe']}"
                item = obs_call(ws, requests.CreateInput(
                    sceneName=scene, inputName=f"{scene} {key}", inputKind="game_capture",
                    inputSettings={"capture_mode": "window", "window": window,
                                   "capture_cursor": False},
                    sceneItemEnabled=True)).datain["sceneItemId"]
                obs_call(ws, requests.SetSceneItemTransform(
                    sceneName=scene, sceneItemId=item, sceneItemTransform=fit))
            print(f"OBS has no {OBS['collection']!r} collection: scene {scene!r} built in "
                  f"{collection!r}")
            changed = True
    program = obs_call(ws, requests.GetCurrentProgramScene()).datain["currentProgramSceneName"]
    if program != scene:
        # `obs-done` puts the scene back before the collection, so in the collection it
        # was recorded in.
        state.setdefault("scene", program)
        save_obs_state(state)
        obs_call(ws, requests.SetCurrentProgramScene(sceneName=scene))
        changed = True
    if changed or started:
        time.sleep(OBS_HOOK_SECONDS)
    return scene


def cmd_obs_done() -> None:
    """Puts back what `obs-shot` changed in OBS (the program scene, the fallback scene removed,
    the collection, the profile), then closes OBS if `start_obs` started it. With OBS closed
    meanwhile, the record is kept for the next `obs-done`."""
    from obswebsocket import obsws, requests
    state = obs_state()
    if not state:
        print("OBS: nothing to put back")
        return
    if not pids_of("obs64.exe"):
        print(f"OBS is not running: {OBS_STATE} kept for the next obs-done")
        return
    ws = obsws(OBS["host"], OBS["port"], OBS["password"])
    ws.connect()
    try:
        if "scene" in state:
            obs_call(ws, requests.SetCurrentProgramScene(sceneName=state["scene"]))
        if state.get("fallback"):
            for key in GAMES:
                obs_call(ws, requests.RemoveInput(inputName=f"{OBS['fallback_scene']} {key}"))
            obs_call(ws, requests.RemoveScene(sceneName=OBS["fallback_scene"]))
        if "collection" in state:
            obs_call(ws, requests.SetCurrentSceneCollection(sceneCollectionName=state["collection"]))
        if "profile" in state:
            obs_call(ws, requests.SetCurrentProfile(profileName=state["profile"]))
    finally:
        ws.disconnect()
    print(f"OBS put back: {state}")
    pid = state.get("started_pid")
    if pid in pids_of("obs64.exe"):
        # No /F: OBS closes as from its window, saving its settings and leaving no crash marker.
        subprocess.run(["taskkill", "/PID", str(pid)], capture_output=True, check=False)
        deadline = time.monotonic() + 30
        while pid in pids_of("obs64.exe"):
            if time.monotonic() > deadline:
                raise SystemExit(f"OBS (pid {pid}) did not close within 30 s")
            time.sleep(1)
        print("OBS closed")
    os.remove(OBS_STATE)


def cmd_obs_shot(out: str, width: int | None) -> None:
    import base64
    from obswebsocket import obsws, requests
    started = start_obs()
    ws = obsws(OBS["host"], OBS["port"], OBS["password"])
    ws.connect()
    try:
        # A streaming profile's canvas is up to 2560x1440, a frame too large for an agent to
        # read whole.
        # Each change records what it replaces first (`setdefault`: a later shot keeps the
        # first one's record), for `obs-done`.
        state = obs_state()
        profile = obs_call(ws, requests.GetProfileList()).datain["currentProfileName"]
        if profile != OBS["profile"]:
            state.setdefault("profile", profile)
            save_obs_state(state)
            obs_call(ws, requests.SetCurrentProfile(profileName=OBS["profile"]))
            print(f"OBS profile {profile!r} -> {OBS['profile']!r}")
        scene = prepare_obs_scene(ws, requests, state, started)
        fields = {"sourceName": scene, "imageFormat": "png"}
        if width:
            fields["imageWidth"] = width
        data = obs_call(ws, requests.GetSourceScreenshot(**fields)).datain["imageData"]
    finally:
        ws.disconnect()
    png = base64.b64decode(data.split(",", 1)[1])
    temporary = out + ".tmp.png"
    with open(temporary, "wb") as handle:
        handle.write(png)
    os.replace(temporary, out)
    print(f"{out}: {len(png)} bytes, scene {scene!r}")


def cmd_status(game: dict[str, str]) -> None:
    pids = pids_of(game["proc"])
    print(f"{game['proc']}: pids {pids}; sider.exe: {pids_of('sider.exe')}")
    if pids:
        win = main_window(pids)
        print(f"window: {win and (hex(win[0]), win[1], client_rect(win[0]))}")


def cmd_close(game: dict[str, str]) -> None:
    for name in (game["proc"], "sider.exe"):
        for pid in pids_of(name):
            subprocess.run(["taskkill", "/PID", str(pid), "/F"], capture_output=True, check=False)
            print(f"killed {name} {pid}")
    deadline = time.monotonic() + 30
    time.sleep(2)
    while pids_of(game["proc"]):
        if time.monotonic() > deadline:
            raise SystemExit(f"{game['proc']} still running")
        time.sleep(1)


def main(args: list[str]) -> int:
    # These name no game: OBS's capture scene draws whichever game runs, and the pad is the
    # system's.
    if len(args) in (2, 3) and args[0] == "obs-shot":
        cmd_obs_shot(args[1], int(args[2]) if len(args) > 2 else None)
        return 0
    if args == ["obs-done"]:
        cmd_obs_done()
        return 0
    if args == ["pad-serve"]:
        cmd_pad_serve()
        return 0
    if args == ["pad-stop"]:
        print(send_to_pad_server(["stop"]))
        return 0
    if len(args) < 2 or args[0] not in COMMANDS or args[1] not in GAMES:
        print(__doc__, file=sys.stderr)
        return 2
    command, game = args[0], GAMES[args[1]]
    if command in ("shot", "keys", "pad", "chars") and len(args) < 3:
        print(__doc__, file=sys.stderr)
        return 2
    if command == "launch":
        cmd_launch(game)
    elif command == "shot":
        cmd_shot(game, args[2], float(args[3]) if len(args) > 3 else 1.0)
    elif command == "keys":
        cmd_keys(game, args[2:])
    elif command == "pad":
        cmd_pad(game, args[2:])
    elif command == "chars":
        cmd_chars(game, args[2])
    elif command == "status":
        cmd_status(game)
    else:
        cmd_close(game)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
