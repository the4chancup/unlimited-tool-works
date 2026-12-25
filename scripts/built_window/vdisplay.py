"""A virtual monitor at 100% scaling for the built-window checks, on only while a series of them runs.

  python scripts/built_window/vdisplay.py on       add the monitor; returns once it is on the desktop
  python scripts/built_window/vdisplay.py off      remove it
  python scripts/built_window/vdisplay.py status   the virtual monitors on the desktop, and this script's keeper

`gui.py`'s points are pixels only on a monitor at 100% scaling (96 dpi), and this machine's own
monitors are at 200%, so `gui.py place` moves the app's window onto the virtual one. The monitor
comes from the Parsec Virtual Display Adapter (nomi-san's parsec-vdd, which the maintainer
installs). The driver keeps a display only while something pings it at least every 100 ms, so
`on` starts a detached keeper process that adds the display, pings it and removes it when `off`
asks: a keeper that dies some other way stops pinging and the driver drops the display itself,
so no check leaves a monitor behind. That holds only while nothing else pings the driver: a ping
keeps every display alive, so with the Parsec manager (ParsecVDisplay) running, a dead keeper's
display stays until it is removed by its index. Nothing here needs administrator rights.

`on` puts the monitor at the primary monitor's top-right corner, touching it at that corner
only, so the pointer rarely strays onto it: Windows would put it edge to edge. It also puts the
other monitors back as they were. Windows keeps a layout for each set of monitors, and adding one
brings back the layout this set last had, an old resolution of the others included. Windows
then remembers the layout `on` leaves."""
import ctypes
import ctypes.wintypes as wt
import json
import os
import subprocess
import sys
import time
from pathlib import Path

import psutil

STATE_DIR = Path(os.environ.get("LOCALAPPDATA", ".")) / "4cc-studio" / "vdisplay"
KEEPER_FILE = STATE_DIR / "keeper.json"
STOP_FILE = STATE_DIR / "stop"
KEEPER_LOG = STATE_DIR / "keeper.log"
ADAPTER = "Parsec Virtual Display Adapter"
# The driver's interface and its IOCTLs, as nomi-san/parsec-vdd's `core/parsec-vdd.h` gives them.
INTERFACE_GUID = (0x00B41627, 0x04C4, 0x429E, (0xA2, 0x6E, 0x02, 0x65, 0xCF, 0x50, 0xC8, 0xFA))
IOCTL_ADD, IOCTL_REMOVE, IOCTL_UPDATE, IOCTL_VERSION = 0x0022E004, 0x0022A008, 0x0022A00C, 0x0022E010
# The driver drops a display not pinged within 100 ms.
PING_SECONDS = 0.05
WAIT_SECONDS = 15
WIDTH, HEIGHT = 1920, 1080


class GUID(ctypes.Structure):
    _fields_ = [("Data1", wt.DWORD), ("Data2", wt.WORD), ("Data3", wt.WORD), ("Data4", ctypes.c_ubyte * 8)]


class SP_DEVICE_INTERFACE_DATA(ctypes.Structure):
    _fields_ = [("cbSize", wt.DWORD), ("InterfaceClassGuid", GUID), ("Flags", wt.DWORD),
                ("Reserved", ctypes.c_size_t)]


class OVERLAPPED(ctypes.Structure):
    _fields_ = [("Internal", ctypes.c_size_t), ("InternalHigh", ctypes.c_size_t), ("Offset", wt.DWORD),
                ("OffsetHigh", wt.DWORD), ("hEvent", wt.HANDLE)]


class DISPLAY_DEVICEW(ctypes.Structure):
    _fields_ = [("cb", wt.DWORD), ("DeviceName", wt.WCHAR * 32), ("DeviceString", wt.WCHAR * 128),
                ("StateFlags", wt.DWORD), ("DeviceID", wt.WCHAR * 128), ("DeviceKey", wt.WCHAR * 128)]


class DEVMODEW(ctypes.Structure):
    _fields_ = [("dmDeviceName", wt.WCHAR * 32), ("dmSpecVersion", wt.WORD), ("dmDriverVersion", wt.WORD),
                ("dmSize", wt.WORD), ("dmDriverExtra", wt.WORD), ("dmFields", wt.DWORD),
                ("dmPositionX", wt.LONG), ("dmPositionY", wt.LONG), ("dmDisplayOrientation", wt.DWORD),
                ("dmDisplayFixedOutput", wt.DWORD), ("dmColor", ctypes.c_short), ("dmDuplex", ctypes.c_short),
                ("dmYResolution", ctypes.c_short), ("dmTTOption", ctypes.c_short), ("dmCollate", ctypes.c_short),
                ("dmFormName", wt.WCHAR * 32), ("dmLogPixels", wt.WORD), ("dmBitsPerPel", wt.DWORD),
                ("dmPelsWidth", wt.DWORD), ("dmPelsHeight", wt.DWORD), ("dmDisplayFlags", wt.DWORD),
                ("dmDisplayFrequency", wt.DWORD), ("rest", wt.DWORD * 8)]


def current_mode(name: str | None) -> DEVMODEW:
    """The display's current mode, its position included (the primary's when `name` is None)."""
    mode = DEVMODEW()
    mode.dmSize = ctypes.sizeof(mode)
    assert ctypes.windll.user32.EnumDisplaySettingsW(name, -1, ctypes.byref(mode)), name  # ENUM_CURRENT_SETTINGS
    return mode


def layout(mode: DEVMODEW) -> tuple[int, int, int, int]:
    """The display's width, height and place on the desktop, in physical pixels."""
    return mode.dmPelsWidth, mode.dmPelsHeight, mode.dmPositionX, mode.dmPositionY


def lay_out(added: list[str], kept: dict[str, DEVMODEW]) -> None:
    """Sets each display of `added` to WIDTH x HEIGHT, touching the primary monitor's top-right corner and only
    there, and gives each display of `kept` the mode it holds where Windows has changed it: all in one change."""
    user32 = ctypes.windll.user32
    changed = {name: mode for name, mode in kept.items() if layout(current_mode(name)) != layout(mode)}
    primary = next(mode for mode in kept.values() if (mode.dmPositionX, mode.dmPositionY) == (0, 0))
    for name in added:
        changed[name] = current_mode(name)
        changed[name].dmPelsWidth, changed[name].dmPelsHeight = WIDTH, HEIGHT
        changed[name].dmPositionX, changed[name].dmPositionY = primary.dmPelsWidth, -HEIGHT
    for name, mode in changed.items():
        mode.dmFields = 0x20 | 0x80000 | 0x100000  # DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT
        # CDS_UPDATEREGISTRY | CDS_NORESET, then a null call applies them.
        result = user32.ChangeDisplaySettingsExW(name, ctypes.byref(mode), None, 0x1 | 0x10000000, None)
        assert result == 0, f"vdisplay: {name} could not be placed (result {result})"
    assert user32.ChangeDisplaySettingsExW(None, None, None, 0, None) == 0


def remove_payload(index: int) -> bytes:
    """The remove IOCTL's input: the display's index as a big-endian 16-bit number."""
    return index.to_bytes(2, "big")


def displays(adapter: str | None = None) -> list[str]:
    """The device names (`\\\\.\\DISPLAY6`) of the displays on the desktop, or of `adapter`'s alone."""
    user32 = ctypes.windll.user32
    found, i = [], 0
    while True:
        dev = DISPLAY_DEVICEW()
        dev.cb = ctypes.sizeof(dev)
        if not user32.EnumDisplayDevicesW(None, i, ctypes.byref(dev), 0):
            return found
        if adapter in (None, dev.DeviceString) and dev.StateFlags & 1:  # DISPLAY_DEVICE_ATTACHED_TO_DESKTOP
            found.append(dev.DeviceName)
        i += 1


def virtual_displays() -> list[str]:
    """The virtual adapter's displays on the desktop."""
    return displays(ADAPTER)


def open_device() -> int:
    """A handle on the driver's device, or an exit naming why there is none."""
    setupapi, kernel32 = ctypes.windll.setupapi, ctypes.windll.kernel32
    setupapi.SetupDiGetClassDevsW.restype = wt.HANDLE
    kernel32.CreateFileW.restype = wt.HANDLE
    guid = GUID(INTERFACE_GUID[0], INTERFACE_GUID[1], INTERFACE_GUID[2], (ctypes.c_ubyte * 8)(*INTERFACE_GUID[3]))
    info = setupapi.SetupDiGetClassDevsW(ctypes.byref(guid), None, None, 0x02 | 0x10)  # PRESENT | DEVICEINTERFACE
    if info in (None, wt.HANDLE(-1).value):
        sys.exit("vdisplay: the device list could not be read")
    info = wt.HANDLE(info)  # a 64-bit handle: ctypes passes a bare int as 32 bits
    try:
        iface = SP_DEVICE_INTERFACE_DATA()
        iface.cbSize = ctypes.sizeof(iface)
        if not setupapi.SetupDiEnumDeviceInterfaces(info, None, ctypes.byref(guid), 0, ctypes.byref(iface)):
            sys.exit(f"vdisplay: no {ADAPTER}: install nomi-san's parsec-vdd first")
        size = wt.DWORD()
        setupapi.SetupDiGetDeviceInterfaceDetailW(info, ctypes.byref(iface), None, 0, ctypes.byref(size), None)
        detail = ctypes.create_string_buffer(size.value)
        ctypes.cast(detail, ctypes.POINTER(wt.DWORD))[0] = 8  # cbSize of the 64-bit detail struct
        if not setupapi.SetupDiGetDeviceInterfaceDetailW(info, ctypes.byref(iface), detail, size, None, None):
            sys.exit("vdisplay: the device's path could not be read")
        path = ctypes.wstring_at(ctypes.addressof(detail) + 4)
    finally:
        setupapi.SetupDiDestroyDeviceInfoList(info)
    # GENERIC_READ | GENERIC_WRITE, shared, OPEN_EXISTING, overlapped (the header adds no-buffering and
    # write-through, which these IOCTLs do not need).
    handle = kernel32.CreateFileW(path, 0xC0000000, 0x3, None, 3, 0x80 | 0x40000000, None)
    if handle in (None, wt.HANDLE(-1).value):
        sys.exit(f"vdisplay: the device could not be opened (error {kernel32.GetLastError()})")
    return handle


def ioctl(handle: int, code: int, data: bytes = b"") -> int:
    """Sends `code` with `data` in a zeroed 32-byte buffer; the driver's 32-bit answer, or -1."""
    kernel32 = ctypes.windll.kernel32
    kernel32.CreateEventW.restype = wt.HANDLE
    in_buffer = (ctypes.c_ubyte * 32)(*data)
    out = wt.DWORD()
    done = wt.DWORD()
    overlapped = OVERLAPPED()
    overlapped.hEvent = kernel32.CreateEventW(None, True, False, None)
    try:
        kernel32.DeviceIoControl(wt.HANDLE(handle), code, in_buffer, 32, ctypes.byref(out), 4, None,
                                 ctypes.byref(overlapped))
        if not kernel32.GetOverlappedResultEx(wt.HANDLE(handle), ctypes.byref(overlapped), ctypes.byref(done),
                                              5000, False):
            return -1
        return out.value
    finally:
        kernel32.CloseHandle(wt.HANDLE(overlapped.hEvent))


def keeper_pid() -> int | None:
    """The running keeper's pid, or None (a keeper file left by a dead one counts as none)."""
    try:
        pid = json.loads(KEEPER_FILE.read_text(encoding="utf-8"))["pid"]
        if "vdisplay.py" in " ".join(psutil.Process(pid).cmdline()):
            return pid
    except (OSError, ValueError, KeyError, psutil.Error):
        pass
    return None


def hold() -> None:
    """The keeper: adds a display, pings the driver until `off` writes the stop file, then removes it."""
    psutil.Process().nice(psutil.ABOVE_NORMAL_PRIORITY_CLASS)  # a late ping costs the display
    handle = open_device()
    index = ioctl(handle, IOCTL_ADD)
    if index in (-1, 0xFFFFFFFF):
        sys.exit("vdisplay: the driver added no display")
    ioctl(handle, IOCTL_UPDATE)  # before the file write below, which a disk stall could stretch past 100 ms
    tmp = KEEPER_FILE.with_suffix(".tmp")
    tmp.write_text(json.dumps({"pid": os.getpid(), "index": index}), encoding="utf-8")
    os.replace(tmp, KEEPER_FILE)
    try:
        while not STOP_FILE.exists():
            ioctl(handle, IOCTL_UPDATE)
            time.sleep(PING_SECONDS)
    finally:
        ioctl(handle, IOCTL_REMOVE, remove_payload(index))
        ioctl(handle, IOCTL_UPDATE)
        ctypes.windll.kernel32.CloseHandle(wt.HANDLE(handle))
        for path in (KEEPER_FILE, STOP_FILE):
            path.unlink(missing_ok=True)


def wait_for(condition, what: str) -> None:
    for _ in range(int(WAIT_SECONDS / 0.25)):
        if condition():
            return
        time.sleep(0.25)
    log = KEEPER_LOG.read_text(encoding="utf-8", errors="replace").strip() if KEEPER_LOG.is_file() else ""
    sys.exit(f"vdisplay: {what} after {WAIT_SECONDS} s" + (f"; the keeper's log:\n{log}" if log else ""))


def on() -> None:
    if keeper_pid():
        if virtual_displays():
            print(f"already on: {', '.join(virtual_displays())}")
            return
        off()  # a keeper whose display the driver dropped (a ping came late): start a fresh one
    STATE_DIR.mkdir(parents=True, exist_ok=True)
    STOP_FILE.unlink(missing_ok=True)
    ctypes.windll.user32.SetThreadDpiAwarenessContext(ctypes.c_void_p(-4))  # positions in physical pixels
    before = {name: current_mode(name) for name in displays()}
    # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW: it outlives the caller's shell.
    with open(KEEPER_LOG, "w", encoding="utf-8") as log:
        subprocess.Popen([sys.executable, str(Path(__file__).resolve()), "hold"],
                         creationflags=0x8 | 0x200 | 0x08000000, stdin=subprocess.DEVNULL, stdout=log, stderr=log)
    wait_for(lambda: set(virtual_displays()) - set(before), "no virtual monitor came on the desktop")
    added = sorted(set(virtual_displays()) - set(before))
    lay_out(added, before)
    print("on: " + ", ".join(f"{name} at ({current_mode(name).dmPositionX}, {current_mode(name).dmPositionY})"
                             for name in added))


def off() -> None:
    pid = keeper_pid()
    if not pid:
        print("off already")
        return
    STOP_FILE.write_text("", encoding="utf-8")
    wait_for(lambda: not psutil.pid_exists(pid), "the keeper has not ended")
    print("off")


def status() -> None:
    pid = keeper_pid()
    print(f"virtual monitors on the desktop: {', '.join(virtual_displays()) or 'none'}; "
          f"this script's keeper: {pid or 'none'}")


if __name__ == "__main__":
    commands = {"on": on, "off": off, "status": status, "hold": hold}
    if len(sys.argv) != 2 or sys.argv[1] not in commands:
        sys.exit(__doc__)
    commands[sys.argv[1]]()
