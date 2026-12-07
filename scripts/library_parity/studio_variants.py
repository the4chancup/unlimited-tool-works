"""Counts the variants the Compiler's `processing` and `plan` modules branch on,
in each export the Export upgrader writes.

`count(export_root, name, tally)` walks one upgraded export — the folder the
upgrade wrote inside `out/<n>/` — and notes each variant on `tally`, a
`variants.Tally` grouped by `variants.group_of` of the input's path, each
value's example the export's name. `name` is the upgrade's input path, the
same string `census.py`'s `run_one` was given, so the referee rule and the
grouping read it as the census does. Every rule is read from the crate that
applies it; the comment above each key names the file and function.
"""
import os
import re
import struct
import tomllib
import zlib
from pathlib import Path

import variants

TEXTURE_EXTS = {"dds", "ftex", "png", "jpg", "jpeg", "bmp", "webp", "tga",
                "tif", "tiff", "jxl"}
MODEL_CATEGORIES = {"fmdl": "fmdl", "model": "model", "glb": "gltf", "gltf": "gltf"}
# `plan/roles.rs` `KIT_TEXTURE_STEMS`.
KIT_TEXTURE_STEMS = ("kit", "kit_back", "kit_chest", "kit_leg", "kit_name",
                     "kit_mask", "kit_srm")
# `conventions/file_types.rs` `MARKERS`, name to the marker it declares; `icon_<N>`
# is `icon` whatever its number.
MARKER_NAMES = {"ingame_face": "ingame_face", "fpc_on": "fpc_on",
                "fpc_off": "fpc_off", "fpc": "fpc_on", "pre-fox": "pre-fox",
                "fox": "fox", "write_names": "write_names"}
MODEL_SUFFIXES = (("facehigh", "face_high"), ("hairhigh", "hair_high"),
                  ("oral", "oral"), ("fclhair", "fcl_hair"), ("boots", "boots"),
                  ("glovel", "glove_l"), ("glover", "glove_r"),
                  ("handl", "hand_l"), ("handr", "hand_r"))
SLOTLESS = {"face_high", "hair_high", "oral"}
GLOVES = {"glove_l", "glove_r", "hand_l", "hand_r"}
SHARED_KINDS = (("faces", "Faces"), ("boots", "Boots"), ("gloves", "Gloves"))
ROOT_FOLDERS = {"players", "faces", "boots", "gloves", "kits", "portraits",
                "common", "collars"}
OS_ARTIFACTS = {"thumbs.db", "desktop.ini", ".ds_store"}
WESYS_MAGIC = b"WESYS"


def _export_name(path):
    """`census.py`'s `name_of`: the basename, a `.zip`/`.7z` stem dropped."""
    base = os.path.basename(path)
    lowered = base.lower()
    if lowered.endswith(".zip") or lowered.endswith(".7z"):
        base = os.path.splitext(base)[0]
    return base


def _tokens(name):
    """`parse/identity.rs` `tokens`: split on `.`, `-`, `+`, `_`, whitespace."""
    return [t for t in re.split(r"[.\-_+\s]+", name) if t]


def _coverage(folder_name):
    """`parse/identity.rs` `coverage` on the output folder's name."""
    parts = _tokens(folder_name)
    if len(parts) < 2:
        return "none"
    tag = parts[1].lower()
    return "Full" if tag == "full" else "Midcup" if tag == "midcup" else "none"


def _ext(name):
    return name.rsplit(".", 1)[-1].lower() if "." in name else ""


def _stem(name):
    """`plan/roles.rs` `file_stem` (and `path_stem` on a `/`-path): the name up
    to its last `.`."""
    return name.rsplit(".", 1)[0] if "." in name else name


def _fold(text):
    """`vtree::fold_name`'s case fold, close enough for ASCII export names."""
    return text.lower()


def _find_token(stem):
    """`kit_token.rs` `find_token`: `kit` + `N`/`F`/`1`-`9` between `_`, `-`,
    `.`, or the stem's ends, spelled exactly so (case-sensitive); returns
    `(start, end, kind)` — the token's span and `reference`, `fallback` or
    `variant` — or None."""
    at = 0
    while True:
        at = stem.find("kit", at)
        if at < 0:
            return None
        i = at + 3
        kind = None
        if i < len(stem) and stem[i] == "N":
            kind = "reference"
        elif i < len(stem) and stem[i] == "F":
            kind = "fallback"
        elif i < len(stem) and "1" <= stem[i] <= "9":
            kind = "variant"
        before = stem[at - 1] if at else ""
        after = stem[i + 1] if i + 1 < len(stem) else ""
        if kind and before in ("", "_", "-", ".") and after in ("", "_", "-", "."):
            return at, i + 1, kind
        at += 1


def _kit_token(stem):
    """`kit_token.rs` `kit_token`'s kind: `reference`, `fallback` or
    `variant`, None when the stem holds no token."""
    found = _find_token(stem)
    return found[2] if found else None


def _kit_folder(segment):
    """`kit_token.rs` `kit_folder`: a whole segment spelled `kitN`, `kitF`,
    `kit1`..`kit9` exactly."""
    return len(segment) == 4 and _kit_token(segment) is not None


def _kit_path_token(path):
    """`kit_token.rs` `kit_path_token`: the file name's token first, else the
    first directory segment spelled as a kit folder."""
    directory, _, name = path.rpartition("/")
    if _kit_token(_stem(name)) is not None:
        return True
    return any(_kit_folder(seg) for seg in directory.split("/") if seg)


def _without_kit_token(stem):
    """`kit_token.rs` `without_kit_token`: the stem minus its first token and
    one delimiter beside it — the one before the token when there is one,
    otherwise the one after."""
    found = _find_token(stem)
    if found is None:
        return stem
    start, end, _kind = found
    if start > 0:
        return stem[:start - 1] + stem[end:]
    if end < len(stem):
        return stem[:start] + stem[end + 1:]
    return stem[:start] + stem[end:]


def _model_suffix(stem):
    """`player_folder.rs` `model_suffix`/`ends_with_name`: the stem's trailing
    suffix, its kit token dropped first. The stem's non-underscore characters,
    read from the end, must spell the suffix, and what precedes them must be
    empty or end with `_`."""
    stem = _without_kit_token(stem)
    for spelling, suffix in MODEL_SUFFIXES:
        want = [c for c in spelling if c != "_"]
        chars = [(i, c.lower()) for i, c in enumerate(stem) if c != "_"]
        if len(chars) < len(want) or [c for _, c in chars[-len(want):]] != want:
            continue
        start = chars[-len(want)][0]
        if start == 0 or stem[:start].endswith("_"):
            return suffix
    return None


def _marker(name):
    """`file_types.rs` `classify`'s marker arm: a name, or a name minus one
    `.txt`, that is a marker spelling; `icon_<digits>` any number."""
    candidates = [name]
    if name.lower().endswith(".txt"):
        candidates.insert(0, name[:-4])
    for candidate in candidates:
        low = candidate.lower()
        if low in MARKER_NAMES:
            return MARKER_NAMES[low]
        if low.startswith("icon_") and low[5:].isdigit():
            return "icon"
    return None


def _shared_link(name):
    """`file_types.rs` `shared_link_name`: `.boots`/`.face`/`.gloves`, a
    tolerated `.txt` stripped first; returns (kind, had_txt) or None."""
    had_txt = name.lower().endswith(".txt")
    stem = name[:-4] if had_txt else name
    low = stem.lower()
    for suffix, kind in ((".boots", "boots"), (".face", "face"),
                         (".gloves", "gloves")):
        if low.endswith(suffix) and stem[: -len(suffix)].strip():
            return kind, had_txt
    return None


def _common_link(name):
    """`file_types.rs` `is_common_link`: `.common`, a tolerated `.common.txt`."""
    low = name.lower()
    if low.endswith(".common.txt"):
        return name[:-len(".common.txt")]
    if low.endswith(".common"):
        return name[:-len(".common")]
    return None


def _link_target_kind(path):
    """`roles.rs` `linked_common_files`'s read of a `.common` target's name:
    a model, an `.mtl`, a texture, or neither."""
    low = path.lower()
    ext = _ext(low)
    if ext in MODEL_CATEGORIES:
        return "model"
    if ext == "mtl":
        return "mtl"
    if ext in TEXTURE_EXTS:
        return "texture"
    return "other"


def _read(path):
    return Path(path).read_bytes()


def _color_count(path):
    """`colors_txt.rs` `read_colors_txt` with room for every line: the count
    of lines that hold one color."""
    try:
        raw = _read(path)
    except OSError:
        return None
    raw = raw.removeprefix(b"\xef\xbb\xbf")
    count = 0
    for line in raw.split(b"\n"):
        line = line.removesuffix(b"\r")
        try:
            text = line.decode("utf-8")
        except UnicodeDecodeError:
            continue
        if _line_color(text) is not None:
            count += 1
    return count


def _line_color(line):
    """`colors_txt.rs` `line_color`: the color a non-blank line holds, or
    None. A label's last `:`, an optional `- ` bullet, `#RRGGBB` or three
    decimal components."""
    line = line.lstrip()
    if line.startswith("- "):
        line = line[2:]
    colon = line.rfind(":")
    color = line[colon + 1:] if colon >= 0 else line
    color = color.strip()
    if color.startswith("#"):
        hexpart = color[1:]
        if len(hexpart) == 6 and all(c in "0123456789abcdefABCDEF"
                                     for c in hexpart):
            return True
        return None
    parts = [p for p in color.replace(",", " ").split(" ") if p]
    if len(parts) != 3:
        return None
    for part in parts:
        if not part.isdigit() or not 0 <= int(part) <= 255:
            return None
    return True


def _wrapped_dds(data):
    """`wezlib::is_wrapped`/`unwrap`: a WESYS header at bytes 3..8, zlib
    deflate after the 16-byte header; the DDS bytes or None."""
    if len(data) < 16 or data[3:8] != WESYS_MAGIC:
        return None
    try:
        return zlib.decompress(data[16:])
    except zlib.error:
        return None


def _dds_bytes(path):
    """The file's bytes, a WESYS unwrap applied when present
    (`processing/texture.rs` `unwrap` on the read path)."""
    data = _read(path)
    inner = _wrapped_dds(data)
    return inner if inner is not None else data


def _u32(data, at):
    return struct.unpack_from("<I", data, at)[0] if len(data) >= at + 4 else 0


def _dds_info(data):
    """`processing/texture.rs`'s read of a DDS header: (`header`, `format`,
    `cube`) — `dx10` when the pixel-format FourCC is `DX10` (`dds.rs` reads the
    DXGI format at byte 128), else `legacy`; `format` the FourCC, the DXGI
    number, or `uncompressed`; `cube` the cubemap flag of either header."""
    if len(data) < 128 or data[:4] != b"DDS ":
        return ("other", "other", False)
    fourcc = data[84:88]
    cube = bool(_u32(data, 112) & 0x200)
    if fourcc == b"DX10":
        if len(data) >= 148:
            return ("dx10", str(_u32(data, 128)),
                    cube or bool(_u32(data, 136) & 4))
        return ("dx10", "dx10?", cube)
    if _u32(data, 80) & 4 and fourcc.strip(b"\0 "):
        return ("legacy", fourcc.decode("latin-1").rstrip("\0 "), cube)
    return ("legacy", "uncompressed", cube)


def _png_square(data):
    """A PNG's IHDR width and height are equal (`root.rs`'s logo fit reads the
    same header; PNG integers are big-endian)."""
    if len(data) >= 24 and data[:8] == b"\x89PNG\r\n\x1a\n" \
            and data[12:16] == b"IHDR":
        return struct.unpack_from(">I", data, 16)[0] \
            == struct.unpack_from(">I", data, 20)[0]
    return None


def _dds_square(data):
    """A DDS's header width and height are equal."""
    info_data = _wrapped_dds(data)
    body = info_data if info_data is not None else data
    if len(body) < 28 or body[:4] != b"DDS ":
        return None
    return _u32(body, 16) == _u32(body, 12)


def _listing(root):
    """`variants.folder_export`'s walk: the export's file paths `/`-joined and
    its directory set, OS artifacts skipped."""
    files, dirs = [], set()
    for dirpath, dirnames, filenames in os.walk(root):
        rel_dir = os.path.relpath(dirpath, root).replace(os.sep, "/")
        if rel_dir != ".":
            dirs.add(rel_dir)
        for filename in filenames:
            if filename.lower() in OS_ARTIFACTS:
                continue
            rel = filename if rel_dir == "." else rel_dir + "/" + filename
            files.append(rel)
    for path in files:
        parts = path.split("/")
        for i in range(1, len(parts)):
            dirs.add("/".join(parts[:i]))
    return sorted(files), dirs


def _joined(values):
    return ",".join(sorted(values)) if values else "none"


def _model_role(stem, ingame_face):
    """`roles.rs` `model_role`: (package, slot-name) a model stem gives,
    `ingame_face` rerouting the face fallback to boots."""
    suffix = _model_suffix(stem)
    if suffix in ("face_high", "hair_high", "oral"):
        role = ("face", suffix)
    elif suffix in ("fcl_hair", None):
        role = ("face", "fcl_hair")
    elif suffix == "boots":
        role = ("boots", "boots")
    elif suffix in GLOVES:
        role = ("gloves", suffix)
    else:
        role = ("none", None)
    if ingame_face and role == ("face", "fcl_hair"):
        return ("boots", "boots")
    return role


def _count_player(tally, group, example, root, folder, inner):
    """The per-player-folder keys, `root` the export's path, `folder` the
    `Players/<name>/` prefix and `inner` the export's paths at or below it."""
    below = [p[len(folder):] for p in inner]
    direct = [p for p in below if "/" not in p]
    direct_names = {p for p in direct}
    names = {p.rsplit("/", 1)[-1] for p in below}
    subfolders = {p.split("/", 1)[0] for p in below if "/" in p}
    models = [p for p in below if _ext(p.rsplit("/", 1)[-1]) in MODEL_CATEGORIES]
    note = lambda key, value: tally.note(group, "player." + key, value, example)

    formats = {_model_category(p) for p in models}
    note("model_formats", _joined(formats))
    stems = {}
    for p in models:
        stems.setdefault(_fold(_stem(p)), set()).add(_model_category(p))
    note("same_stem_two_formats", any(len(v) > 1 for v in stems.values()))
    ingame = any(n.lower() == "ingame_face.toml" for n in direct_names)
    note("ingame_face", ingame)
    markers = {_marker(n) for n in direct_names if _marker(n)}
    note("fpc_marker", _joined(markers))
    # `kit_variants.rs` `model_variant_sets`: a `.fmdl`/`.model` whose stem
    # carries a `kit1`-`kit9` or `kitF` token (`kitN` is no member); a
    # kit-token directory segment is no model variant.
    kit_models = any(
        _ext(p.rsplit("/", 1)[-1]) in ("fmdl", "model")
        and _kit_token(_stem(p.rsplit("/", 1)[-1])) in ("variant", "fallback")
        for p in models)
    note("kit_variant_models", kit_models)
    note("skl", _skl_values(below, models, ingame))
    note("fclo", _joined({n.lower() for n in names
                        if _ext(n) == "fclo"}))
    note("face_diff", _face_diff(direct_names))
    note("face_xml", any(n.lower() == "face.xml" for n in direct_names))
    note("common_links", _common_links(below))
    note("shared_links", _shared_links(below))
    note("subfolders", _joined(subfolders))
    note("settings_keys", _settings_keys(root, folder, direct))
    note("hand_weight_proxy", _hand_weight_proxies(root, folder, below, ingame))


def _model_category(path):
    return MODEL_CATEGORIES[_ext(path.rsplit("/", 1)[-1])]


def _skl_values(below, models, ingame):
    """`plan/mod.rs` `model_stems` + `roles.rs` `model_role` for `.skl`
    pairing: `paired` with a hair or boots stem, `slotless` for a
    `face_high`/`hair_high`/`oral` stem, `unpaired` for neither."""
    hair, boots, slotless = set(), set(), set()
    for p in models:
        ext = _ext(p.rsplit("/", 1)[-1])
        if ext not in ("fmdl", "model"):
            continue
        role = _model_role(_stem(p.rsplit("/", 1)[-1]), ingame)
        stem = _fold(_stem(p))
        if role == ("face", "fcl_hair"):
            hair.add(stem)
        elif role == ("boots", "boots"):
            boots.add(stem)
        elif role[0] == "face":
            slotless.add(stem)
    values = set()
    for p in below:
        if _ext(p.rsplit("/", 1)[-1]) != "skl":
            continue
        stem = _fold(_stem(p))
        if stem in hair or stem in boots:
            values.add("paired")
        elif stem in slotless:
            values.add("slotless")
        else:
            values.add("unpaired")
    return _joined(values)


def _face_diff(names):
    has_bin = any(n.lower() == "face_diff.bin" for n in names)
    has_xml = any(n.lower() == "face_diff.xml" for n in names)
    return "both" if has_bin and has_xml else "bin" if has_bin \
        else "xml" if has_xml else "none"


def _common_links(below):
    """`roles.rs` `linked_common_files`: each `.common` link's target kind,
    `kit-token` when the target path carries one (`kit_path_token`)."""
    values = set()
    for p in below:
        link = _common_link(p.rsplit("/", 1)[-1])
        if link is None:
            continue
        target = p.rsplit("/", 1)[0] + "/" + link if "/" in p else link
        values.add(_link_target_kind(target))
        if _kit_path_token(target):
            values.add("kit-token")
    return _joined(values)


def _shared_links(below):
    """`file_types.rs` `shared_link_name` over the folder's link files at any
    depth (`validate/links.rs` `counts_as_link`)."""
    values = set()
    for p in below:
        link = _shared_link(p.rsplit("/", 1)[-1])
        if link is not None:
            kind, had_txt = link
            values.add(kind + (".txt" if had_txt else ""))
    return _joined(values)


def _settings_keys(root, folder, direct):
    """`processing/save.rs`'s read of `settings.toml`: the sorted top-level
    keys; `[appearance]` reads as `appearance`."""
    hit = [n for n in direct if n.lower() == "settings.toml"]
    if not hit:
        return "none"
    try:
        with open(os.path.join(root, folder, hit[0]), "rb") as handle:
            table = tomllib.load(handle)
    except (OSError, tomllib.TOMLDecodeError):
        return "invalid"
    return _joined(table.keys())


def _hand_weight_proxies(root, folder, below, ingame):
    """A proxy for `deep/model.rs`'s `hand_weighted` (`skh_*_l`/`_r` bone
    weights the deep pass finds): face-named models (`named_as_face`, the
    Face package of `model_role`) whose bytes hold `skh_`. The real test is
    the deep pass's; this counts how many models it would read."""
    count = 0
    for p in below:
        name = p.rsplit("/", 1)[-1]
        if _ext(name) not in ("fmdl", "model"):
            continue
        role = _model_role(_stem(name), ingame)
        if role[0] != "face":
            continue
        try:
            with open(os.path.join(root, folder, p), "rb") as handle:
                if b"skh_" in handle.read():
                    count += 1
        except OSError:
            continue
    return count


def _textures(tally, group, example, root, files):
    """Per texture file `texture.ext`/`texture.nrm` (`processing/texture.rs`
    `texture_role`: the stem's kit token dropped, a trailing `_nrm` any case
    is the normal map) and per `.dds` `dds.header`/`dds.format`/`dds.cube`/
    `dds.wesys`; per folder `texture.stem_two_exts` (one stem, two texture
    extensions, `plan`'s texture-pair read)."""
    folders = {}
    for rel in files:
        name = rel.rsplit("/", 1)[-1]
        ext = _ext(name)
        if ext not in TEXTURE_EXTS:
            continue
        folder = rel.rsplit("/", 1)[0] if "/" in rel else ""
        tally.note(group, "texture.ext", ext, example)
        stem = _without_kit_token(_stem(name))
        tally.note(group, "texture.nrm", stem.lower().endswith("_nrm"), example)
        folders.setdefault(folder, {}).setdefault(
            _fold(_stem(name)), set()).add(ext)
        if ext == "dds":
            try:
                raw = _read(os.path.join(root, *rel.split("/")))
            except OSError:
                continue
            inner = _wrapped_dds(raw)
            wesys = inner is not None
            header, form, cube = _dds_info(inner if wesys else raw)
            tally.note(group, "dds.header", header, example)
            tally.note(group, "dds.format", form, example)
            tally.note(group, "dds.cube", cube, example)
            tally.note(group, "dds.wesys", wesys, example)
    for folder, stems in folders.items():
        pairs = sum(1 for exts in stems.values() if len(exts) > 1)
        tally.note(group, "texture.stem_two_exts", pairs, example)


def _is_portrait(rel):
    """`validate/folders.rs` `is_portrait_name` + `check_portraits`'s
    `Portraits/NN` slot: a `portrait.*` texture directly in a player folder,
    or a `.dds` directly in `Portraits/` named for a slot."""
    parts = rel.split("/")
    name = parts[-1]
    if len(parts) == 3 and parts[0].lower() == "players" \
            and _ext(name) in TEXTURE_EXTS \
            and _stem(name).lower() == "portrait":
        return True
    if len(parts) == 2 and parts[0].lower() == "portraits" \
            and _ext(name) == "dds":
        slot = _stem(name)
        return slot.isdigit() and 1 <= int(slot) <= 23
    return False


def _portraits(tally, group, example, root, files):
    """`processing/texture.rs` `portrait`: each portrait `.dds`'s header and
    format, read as `dds.*` reads them."""
    for rel in files:
        if _ext(rel.rsplit("/", 1)[-1]) != "dds" or not _is_portrait(rel):
            continue
        header, form, _ = _dds_info(_dds_bytes(
            os.path.join(root, *rel.split("/"))))
        tally.note(group, "portrait.header", header, example)
        tally.note(group, "portrait.format", form, example)


def _logos(tally, group, example, root, files):
    """`validate/root.rs` `is_logo_name`: a root file whose stem starts
    `logo` (any case); `logo.square` from the PNG IHDR or DDS header's
    width and height."""
    exts, squares = set(), []
    for rel in files:
        if "/" in rel:
            continue
        name = rel
        if _ext(name) not in TEXTURE_EXTS \
                or not _stem(name).lower().startswith("logo"):
            continue
        exts.add(_ext(name))
        try:
            data = _read(os.path.join(root, rel))
        except OSError:
            squares.append("unreadable")
            continue
        ext = _ext(name)
        if ext == "png":
            squares.append(_png_square(data))
        elif ext == "dds":
            squares.append(_dds_square(data))
        else:
            squares.append("other")
    tally.note(group, "logo.files", _joined(exts), example)
    for square in squares:
        tally.note(group, "logo.square", square, example)


def _section_files(files, folder):
    """Paths below a root folder name (matched any case), folder prefix
    dropped."""
    below = [p.split("/", 1)[1] for p in files
             if p.split("/", 1)[0].lower() == folder.lower()
             and "/" in p]
    return below


def _common(tally, group, example, root, files):
    """`roles.rs` `is_read_common_file`/`linked_common_files` over `Common/`:
    direct files, depth, kit-folder directory segments, model formats."""
    below = _section_files(files, "common")
    tally.note(group, "common.direct_files",
               sum(1 for p in below if "/" not in p), example)
    tally.note(group, "common.max_depth",
               max((p.count("/") + 1 for p in below), default=0), example)
    dirs = {"/".join(p.split("/")[:-1]) for p in below if "/" in p}
    kit_dirs = {d for d in dirs
                if any(_kit_folder(s) for s in d.split("/"))}
    tally.note(group, "common.kit_token_dirs", _joined(kit_dirs), example)
    formats = {_model_category(p) for p in below
               if _ext(p.rsplit("/", 1)[-1]) in MODEL_CATEGORIES}
    tally.note(group, "common.model_formats", _joined(formats), example)


def _collars(tally, group, example, files):
    """`roles.rs` `collar_file`: every file below `Collars/`, its extension
    and whether it sits in a subfolder."""
    below = _section_files(files, "collars")
    for p in below:
        tally.note(group, "collars.exts",
                   _ext(p.rsplit("/", 1)[-1]) or "none", example)
    tally.note(group, "collars.nested",
               any("/" in p for p in below), example)


def _shared(tally, group, example, files):
    """`validate/folders.rs` `SharedModelFolder`: each `Faces/`/`Boots/`/
    `Gloves/` subfolder count and its model formats (`model_role`'s read of
    the folder's models)."""
    for kind, folder in SHARED_KINDS:
        below = _section_files(files, folder)
        subfolders = sorted({p.split("/", 1)[0] for p in below if "/" in p})
        tally.note(group, "shared.%s.folders" % kind, len(subfolders), example)
        for sub in subfolders:
            inner = [p.split("/", 1)[1] for p in below
                     if p.startswith(sub + "/")]
            formats = {_model_category(p) for p in inner
                       if _ext(p.rsplit("/", 1)[-1]) in MODEL_CATEGORIES}
            tally.note(group, "shared.model_formats", _joined(formats),
                       example)


KIT_SLOTS = {"p%d" % n for n in range(1, 10)} | {"g1"}


def _kit_stems(hits):
    """A `Kits/` folder's direct texture stems, any kit token dropped — the
    `kit.texture_stems` candidates before the `KIT_TEXTURE_STEMS` cut."""
    stems = set()
    for p in hits:
        inner = p.split("/", 2)[2]
        if "/" in inner or _ext(inner) not in TEXTURE_EXTS:
            continue
        stems.add(_without_kit_token(_stem(inner)).lower())
    return stems


def _kits(tally, group, example, root, files):
    """`plan/roles.rs` `KIT_TEXTURE_STEMS`, `kit.rs` `listed_colors` and
    `config.toml` per surviving `Kits/<slot>/` folder. `Kits/all/` is no
    slot: its direct texture stems join each slot's (`validate/kits.rs`),
    and it gets no `kit.*` note of its own."""
    folders = {}
    for p in files:
        parts = p.split("/")
        if len(parts) > 2 and parts[0].lower() == "kits":
            folders.setdefault(parts[1], []).append(p)
    # The upgrader writes the slot folders and `all/` under these names only.
    shared = set()
    for name, hits in folders.items():
        if name.lower() == "all":
            shared = _kit_stems(hits)
    for name in sorted(folders):
        if name.lower() not in KIT_SLOTS:
            continue
        hits = folders[name]
        stems = _kit_stems(hits) | shared
        tally.note(group, "kit.texture_stems",
                   _joined(stems & set(KIT_TEXTURE_STEMS)), example)
        colors = [p for p in hits if p.split("/", 2)[2].lower() == "colors.txt"]
        if colors:
            count = _color_count(os.path.join(root, *colors[0].split("/")))
            tally.note(group, "kit.colors",
                       count if count is not None else "unreadable", example)
        else:
            tally.note(group, "kit.colors", "none", example)
        tally.note(group, "kit.config",
                   any(p.split("/", 2)[2].lower() == "config.toml"
                       for p in hits), example)


def count(export_root, name, tally):
    """Note every key on `tally` for the upgraded export at `export_root`,
    `name` the upgrade's input path (its basename gives the example name and
    the referee rule `census.py`'s `run_one` applies)."""
    group = variants.group_of(name)
    example = _export_name(name)
    files, _dirs = _listing(export_root)
    root_name = os.path.basename(os.path.normpath(export_root))

    # `parse/identity.rs` `coverage` on the output folder's name, the kind the
    # name's first word `refs` as `census.py`'s `run_one` decides it;
    # `parse/mod.rs`: a referee export carries no tag, it is always full.
    referee = example.split(" ")[0].lower() == "refs"
    tally.note(group, "export.kind", "referee" if referee else "team", example)
    tally.note(group, "export.coverage",
               "Full" if referee else _coverage(root_name), example)

    players = {}
    for rel in files:
        parts = rel.split("/")
        if len(parts) >= 3 and parts[0].lower() == "players":
            players.setdefault(parts[1], []).append(rel)
    for folder in sorted(players):
        # The folder prefix keeps the spelling the files carry.
        first = players[folder][0].split("/")
        actual = first[0] + "/" + first[1] + "/"
        _count_player(tally, group, example, export_root, actual,
                      players[folder])

    _textures(tally, group, example, export_root, files)
    _portraits(tally, group, example, export_root, files)
    _logos(tally, group, example, export_root, files)
    _common(tally, group, example, export_root, files)
    _collars(tally, group, example, files)
    _shared(tally, group, example, files)
    _kits(tally, group, example, export_root, files)

    if referee:
        tally.note(group, "referee.marker",
                   any(p.lower() == "ref_marker.dds" for p in files), example)
