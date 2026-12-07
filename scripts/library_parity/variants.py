"""Answers questions about the variants the old exports on this machine hold.

Reads the exports `find_folders.py` (`folders.tsv`) and `find_archives.py`
(`archives.tsv`, class `export`) listed under `config.CENSUS_DIR`, builds each
listing once (a folder walked; a `.zip` through `zipfile`; a `.7z` or `.rar`
listed through 7-Zip as `find_archives.py` does, never extracted), and reads only
the small files the census needs (the Note, `face.xml`, `.mtl`) from a folder or a
`.zip`. `variants` counts each variant the Export upgrader branches on; the other
questions are the real-input checks its review rulings cite (README, "The old
exports' variants"). Writes nothing. Usage: variants.py [question...]
"""
import os
import re
import sys
import zipfile
from collections import Counter, defaultdict
from concurrent.futures import ThreadPoolExecutor

import config
import find_archives

HERE = config.CENSUS_DIR
OLD_FOLDERS = set(config.OLD_FOLDERS)
OS_ARTIFACTS = find_archives.OS_ARTIFACTS
SEPARATORS = re.compile(r"[.\-_+\s]+")
CONFIG = re.compile(r"^.{3}_def_(.+)_realuni\.bin$", re.I)
TEXTURE = re.compile(r"^u.{4}(p[1-9]|g1)(_.*)?\.(dds|ftex)$", re.I)
PORTRAIT = re.compile(r"^player_.*(\d\d)\.[^.]{3}$")
KIT_TOKEN = re.compile(r"u0[0-9a-z]{3}[pg]\d", re.I)
MODEL_TYPES = ("face_neck", "handl", "handr", "glovel", "glover", "uniform", "shirt",
               "pants_nocloth", "eye", "mouth")
TOKEN_FOLDERS = re.compile(r"u0\w{3}p\d", re.I)
TOKEN_CLASH = re.compile(r"(u0)(\w{3})(p\d)", re.I)
TOKEN_DIRS = re.compile(r"^u0\w{3}([pg])\d$", re.I)
TOKEN_STUDIO = re.compile(r"(?:^|[_.-])(kit[NF1-9])(?=[_.-]|$)")
STUDIO_FOLDERS = {"faces", "boots", "gloves", "common"}
CLASH_KINDS = ("faces", "boots", "gloves")
BOM = b"\xef\xbb\xbf"


class Tally:
    """Counts per (location, key) value, with up to three examples per value."""

    def __init__(self):
        self.counts = defaultdict(Counter)
        self.examples = defaultdict(list)
        self.looked = 0

    def note(self, group, key, value, example):
        self.counts[(group, key)][value] += 1
        bucket = self.examples[(group, key, value)]
        if len(bucket) < 3 and example not in bucket:
            bucket.append(example)

    def report(self, title, out=None):
        lines = [f"{title} ({self.looked} exports):"]
        for group, key in sorted(self.counts):
            lines.append(f"[{group}] {key}:")
            counter = self.counts[(group, key)]
            for value, count in sorted(counter.items(), key=lambda item: (-item[1], repr(item[0]))):
                lines.append(f"    {value!r}: {count}")
                for example in self.examples[(group, key, value)]:
                    lines.append(f"        e.g. {example}")
        text = "\n".join(lines)
        if out is None:
            print(text)
        else:
            out.write(text + "\n")


class Export:
    """One listed export: `/`-joined paths below its root, archive dirs, and a
    reader for the small files (None for an archive 7-Zip only lists)."""

    def __init__(self, name, path, kind, files, dirs=None, read=None):
        self.name, self.path, self.kind = name, path, kind
        self.files = list(files)
        self.dirs = set(dirs or ())
        self.read = read
        self.prepared = None


def group_of(path):
    p = path.lower()
    if "4cc-studio" in p:
        return "repository"
    if any(s in p for s in ("\\tools_mine\\", "\\4cc aet compiler", "\\tools_4cc",
                            "\\0tools", "\\tools_marco")):
        return "tools"
    return "exports"


def tops(files, dirs):
    folders, loose = set(), []
    for f in files:
        parts = f.split("/")
        if parts[-1].lower() in OS_ARTIFACTS:
            continue
        if len(parts) == 1:
            loose.append(f)
        else:
            folders.add(parts[0])
    for d in dirs:
        folders.add(d.split("/")[0])
    return folders, loose


def is_old_root(files, dirs):
    folders, loose = tops(files, dirs)
    names = {f.lower() for f in folders}
    return bool(names & OLD_FOLDERS) or any(
        f.lower().endswith(".txt") and ("note" in f.lower() or f.lower() in ("refs.txt", "refs list.txt"))
        for f in loose)


def below(files, folder):
    """Files below a top folder (any case), as paths below it."""
    out = []
    for f in files:
        parts = f.split("/")
        if len(parts) > 1 and parts[0].lower() == folder:
            out.append("/".join(parts[1:]))
    return out


def below_dirs(dirs, folder):
    """The direct child folder names below a top folder (any case), from directory paths."""
    children = set()
    for d in dirs:
        parts = d.split("/")
        if len(parts) > 1 and parts[0].lower() == folder:
            children.add(parts[1])
    return children


class Prepared:
    __slots__ = ("export", "files", "dirs", "read", "wrapped")

    def __init__(self, export, files, dirs, read, wrapped):
        self.export, self.files, self.dirs, self.read, self.wrapped = export, files, dirs, read, wrapped


def prepare(export):
    """The export with a lone wrapper folder resolved, computed once."""
    if export.prepared is not None:
        return export.prepared
    files, dirs, read, wrapped = list(export.files), set(export.dirs), export.read, False
    if not is_old_root(files, dirs):
        folders, loose = tops(files, dirs)
        if len(folders) == 1 and not loose:
            top = next(iter(folders))
            files = [f[len(top) + 1:] for f in files if f.startswith(top + "/")]
            dirs = {d[len(top) + 1:] for d in dirs if d.startswith(top + "/")}
            if read is not None:
                old_read = read
                read = lambda rel, old_read=old_read, top=top: old_read(top + "/" + rel)
            wrapped = True
    export.prepared = Prepared(export, files, dirs, read, wrapped)
    return export.prepared


def ancestor_dirs(paths):
    dirs = set()
    for path in paths:
        parts = path.split("/")
        for depth in range(1, len(parts)):
            dirs.add("/".join(parts[:depth]))
    return dirs


def normalize_entry(name):
    return name.replace("\\", "/").strip("/")


def export_name(path, kind):
    base = os.path.basename(path.rstrip("/\\"))
    return base if kind == "folder" else os.path.splitext(base)[0]


def folder_export(path):
    files, dirs = [], set()
    for top, _dirs, names in os.walk(path):
        rel = os.path.relpath(top, path).replace("\\", "/")
        if rel != ".":
            dirs.add(rel)
        files += [n if rel == "." else rel + "/" + n for n in names]

    def read(rel):
        with open(os.path.join(path, *rel.split("/")), "rb") as handle:
            return handle.read()
    return Export(export_name(path, "folder"), path, "folder", files,
                  dirs | ancestor_dirs(files), read)


def zip_export(path):
    archive = zipfile.ZipFile(path)
    files, explicit, original = [], set(), {}
    for name in archive.namelist():
        norm = normalize_entry(name)
        if not norm:
            continue
        if name.endswith(("/", "\\")):
            explicit.add(norm)
        else:
            files.append(norm)
            original.setdefault(norm, name)
    dirs = explicit | ancestor_dirs(files) | ancestor_dirs(explicit)
    return Export(export_name(path, "zip"), path, "zip", files, dirs,
                  lambda rel: archive.read(original[rel]))


def seven_zip_export(path, kind):
    files, folders = find_archives.listing(path, keep_artifacts=True)
    return Export(export_name(path, kind), path, kind, files, folders)


def build_export(path, kind):
    if kind == "folder":
        return folder_export(path)
    if kind == "zip":
        return zip_export(path)
    return seven_zip_export(path, kind)


def read_rows():
    for name, finder in (("folders.tsv", "find_folders.py"),
                         ("archives.tsv", "find_archives.py")):
        if not os.path.exists(os.path.join(HERE, name)):
            raise SystemExit(f"{name} is missing; run {finder} first")
    folders = []
    with open(os.path.join(HERE, "folders.tsv"), encoding="utf-8") as handle:
        for line in handle:
            path = line.rstrip("\n").split("\t")[0]
            if path:
                folders.append(path)
    archives = []
    with open(os.path.join(HERE, "archives.tsv"), encoding="utf-8") as handle:
        for line in handle:
            parts = line.rstrip("\n").split("\t")
            if len(parts) >= 3 and parts[2] == "export":
                kind = os.path.splitext(parts[0])[1].lstrip(".").lower()
                if kind in ("zip", "7z", "rar"):
                    archives.append((parts[0], kind))
    return folders, archives


def candidates():
    """The listed exports, deduplicated by lower-cased name with a folder kept
    over an archive, folders first then archives."""
    folders, archives = read_rows()
    chosen = {}
    for path in sorted(folders, key=str.lower):
        chosen.setdefault(export_name(path, "folder").lower(), (path, "folder"))
    for path, kind in sorted(archives, key=lambda item: item[0].lower()):
        chosen.setdefault(export_name(path, kind).lower(), (path, kind))
    return sorted(chosen.values(), key=lambda item: (item[1] != "folder", item[0].lower()))


def build_one(item):
    path, kind = item
    try:
        return build_export(path, kind)
    except Exception as error:
        return path, kind, error


def load_exports():
    exports, unreadable = [], []
    with ThreadPoolExecutor(max_workers=8) as pool:
        for result in pool.map(build_one, candidates()):
            if isinstance(result, Export):
                exports.append(result)
            else:
                unreadable.append(result)
    return exports, unreadable


def name_tokens(name):
    return [t for t in SEPARATORS.split(name) if t]


def is_referee(name):
    tokens = name_tokens(name)
    return bool(tokens) and tokens[0].lower() == "refs"


def note_census(prepared, group, tally, name):
    try:
        text = prepared.read(name).decode("utf-8", "replace")
    except Exception:
        return
    section, gk, players, thirds = None, 0, 0, Counter()
    for line in text.splitlines():
        words = line.strip().lower().split()
        if len(words) >= 2 and words[0] in ("team", "kit") and words[1].startswith("co"):
            section = words[0]
            tally.note(group, "note.colour_header", " ".join(words[:2]), prepared.export.name)
            continue
        if words and words[0].startswith(("player", "other", "notes")):
            section = None
        if section == "kit" and line.strip().startswith("-"):
            if "gk:" in line.lower():
                gk += 1
            else:
                players += 1
                parts = [p.strip() for p in line.rsplit(":", 1)[-1].split("-")]
                if len(parts) == 3:
                    thirds["number" if parts[2].isdigit() else "colour"] += 1
    tally.note(group, "note.team_line", any(l.startswith("Team:") for l in text.splitlines()), prepared.export.name)
    tally.note(group, "note.other_notes", any(l.strip().lower().startswith("other notes") for l in text.splitlines()), prepared.export.name)
    tally.note(group, "note.gk_entries", min(gk, 2), prepared.export.name)
    tally.note(group, "note.player_kit_entries", "10+" if players > 9 else players, prepared.export.name)
    for key in thirds:
        tally.note(group, "note.kit_third_part", key, prepared.export.name)


def faces_census(prepared, group, tally, files):
    e = prepared.export
    slots, folders = Counter(), defaultdict(list)
    for f in files:
        if "/" in f:
            folders[f.split("/")[0]].append(f.split("/", 1)[1])
    for name in below_dirs(prepared.dirs, "faces"):
        folders.setdefault(name, [])
    for name, inner in folders.items():
        slot = name[3:5]
        valid = len(name) >= 5 and slot.isdigit() and 1 <= int(slot) <= 23
        tally.note(group, "faces.slot", "valid" if valid else "invalid", e.name)
        if valid:
            slots[int(slot)] += 1
            rest = name[5:]
            tally.note(group, "faces.name_part",
                       "none" if not rest else repr(rest[:3]) if not rest[0].isalnum() else "glued", e.name)
        lower = [p.lower() for p in inner]
        tally.note(group, "faces.game_path",
                   any(p.startswith("common/character0/model/character/face/real/") for p in lower), e.name)
        direct = [p for p in lower if "/" not in p]
        tally.note(group, "faces.portraits", min(sum(p.endswith("portrait.dds") for p in direct), 2), e.name)
        for marker in ("ingame_face", "ingame_face.txt"):
            if marker in direct:
                tally.note(group, "faces.ingame_marker", marker, e.name)
    tally.note(group, "faces.slot_taken", any(n > 1 for n in slots.values()), e.name)


def item_census(prepared, group, tally, kind, files):
    e = prepared.export
    ids, folders = Counter(), defaultdict(list)
    for f in files:
        if "/" in f:
            folders[f.split("/")[0]].append(f.split("/", 1)[1].lower())
    for name in below_dirs(prepared.dirs, kind):
        folders.setdefault(name, [])
    letter = "k" if kind == "boots" else "g"
    for name, inner in folders.items():
        m = re.match(r"^%s(\d{4})" % letter, name) or (kind == "gloves" and re.match(r"^g(\d{3})(?!\d)", name))
        if m:
            form = "four digits" if len(m.group(1)) == 4 else "three digits"
            ids[int(m.group(1))] += 1
        else:
            form = "upper case" if re.match(r"^%s\d{3,4}" % letter.upper(), name) else "other"
        tally.note(group, kind + ".name", form, e.name)
        models = [p for p in inner if p.endswith((".model", ".fmdl"))]
        tally.note(group, kind + ".modelless", not models, e.name)
        allowed = ("boots",) if kind == "boots" else ("glove_l", "glove_r")
        for p in inner:
            if p.endswith(".fmdl"):
                stem = p.rsplit("/", 1)[-1][:-5]
                tally.note(group, kind + ".fmdl_stem",
                           "standard" if stem in allowed or any(stem.endswith("_" + a) for a in allowed) else "stray",
                           e.name)
    tally.note(group, kind + ".id_taken", any(n > 1 for n in ids.values()), e.name)


def configs_census(prepared, group, tally, files):
    e = prepared.export
    slots = Counter()
    for f in files:
        tally.note(group, "configs.depth", min(f.count("/"), 2), e.name)
        m = CONFIG.match(f.rsplit("/", 1)[-1])
        if not m:
            tally.note(group, "configs.name", "invalid", e.name)
            continue
        suffix = m.group(1).lower()
        if re.fullmatch(r"[1-9](st|nd|rd|th)", suffix) or suffix == "gk1st":
            tally.note(group, "configs.name", "slot", e.name)
            slots[suffix] += 1
        elif re.fullmatch(r"gk[2-9](st|nd|rd|th)", suffix):
            tally.note(group, "configs.name", "gk2nd+", e.name)
        else:
            tally.note(group, "configs.name", "other suffix", e.name)
    tally.note(group, "configs.slot_twice", any(n > 1 for n in slots.values()), e.name)


def textures_census(prepared, group, tally, files):
    e = prepared.export
    stems = defaultdict(set)
    for f in files:
        if "/" in f:
            tally.note(group, "textures.in_subfolder", True, e.name)
            continue
        m = TEXTURE.match(f)
        tally.note(group, "textures.name", m.group(3).lower() if m else "invalid", e.name)
        if m:
            stems[f.rsplit(".", 1)[0].lower()].add(m.group(3).lower())
    tally.note(group, "textures.dds_and_ftex_one_stem", any(len(v) > 1 for v in stems.values()), e.name)


def portraits_census(prepared, group, tally, files):
    e = prepared.export
    slots = Counter()
    for f in files:
        if "/" in f:
            tally.note(group, "portraits.in_subfolder", True, e.name)
            continue
        m = PORTRAIT.match(f)
        if m and 1 <= int(m.group(1)) <= 23:
            slots[m.group(1)] += 1
            tally.note(group, "portraits.name", "valid", e.name)
        elif f.lower().startswith("player_"):
            tally.note(group, "portraits.name", "prefix case or slot", e.name)
        else:
            tally.note(group, "portraits.name", "other", e.name)
    tally.note(group, "portraits.slot_taken", any(n > 1 for n in slots.values()), e.name)


def logo_census(prepared, group, tally, files):
    e = prepared.export
    roles = Counter()
    for f in files:
        low = f.lower()
        role = next((r for r in ("_r_ll.png", "_r_l.png", "_r.png") if low.endswith(r)), None)
        if "/" in f or not role:
            tally.note(group, "logo.member", "invalid", e.name)
        else:
            roles[role] += 1
    for role in roles:
        tally.note(group, "logo.role", role, e.name)
    tally.note(group, "logo.role_taken", any(n > 1 for n in roles.values()), e.name)


def model_census(prepared, group, tally, files):
    e = prepared.export
    low = [f.lower() for f in files]
    has_model = any(f.endswith(".model") for f in low)
    has_fmdl = any(f.endswith(".fmdl") for f in low)
    tally.note(group, "models.engine",
               {(True, True): "both", (True, False): ".model", (False, True): ".fmdl", (False, False): "none"}[(has_model, has_fmdl)], e.name)
    tally.note(group, "names.kit_token", any(KIT_TOKEN.search(f) for f in files), e.name)
    tally.note(group, "names.fcl_hair_sim", any(f.endswith("fcl_hair_sim.skl") for f in low), e.name)
    renames = Counter()
    for f in low:
        stem = f.rsplit("/", 1)[-1]
        if stem.endswith((".model", ".model.common")):
            if any(stem.startswith(t + "_") for t in MODEL_TYPES):
                renames["leading type"] += 1
            if stem.startswith("oral_") and "_win32" in stem:
                renames["oral win32"] += 1
    for key in renames:
        tally.note(group, "names.model_rename", key, e.name)
    dirs = defaultdict(set)
    for f in low:
        if f.endswith((".dds", ".ftex")):
            dirs[f.rsplit(".", 1)[0]].add(f.rsplit(".", 1)[1])
    tally.note(group, "textures.dds_ftex_pair_anywhere", any(len(v) > 1 for v in dirs.values()), e.name)
    if not prepared.read:
        return
    for f in files:
        name = f.lower().rsplit("/", 1)[-1]
        if name == "face.xml" or name.endswith(".mtl"):
            try:
                head = prepared.read(f)[:8]
            except Exception:
                continue
            tally.note(group, ("face.xml" if name == "face.xml" else ".mtl") + ".wrapped",
                       head[3:8] == b"WESYS", e.name)


def referee_census(prepared, group, tally, files, folders, loose):
    e = prepared.export
    names = {f.lower() for f in loose}
    tally.note(group, "refs.roster_file",
               "+".join(n for n in ("refs.txt", "refs list.txt") if n in names) or "none", e.name)
    tally.note(group, "refs.ref_marker", "ref_marker.dds" in names, e.name)
    tally.note(group, "refs.other_root_files", len(names - {"refs.txt", "refs list.txt", "ref_marker.dds"}) > 0, e.name)
    players = "players" in {f.lower() for f in folders}
    tally.note(group, "refs.layout", "Players/" if players else "root", e.name)
    base = below(files, "players") if players else [f for f in files if "/" in f]
    layout = Counter()
    for f in base:
        parts = [p.lower() for p in f.split("/")[1:-1]]
        for i, p in enumerate(parts):
            if p in ("face", "boots", "gloves", "common"):
                layout["nested" if i > 0 and parts[i - 1] in ("face", "boots", "gloves", "common") else p] += 1
    for key in layout:
        tally.note(group, "refs.layout_subfolder", key, e.name)


def team_census(prepared, group, tally, files, folders, loose):
    e = prepared.export
    notes = [f for f in loose if f.lower().endswith(".txt") and "note" in f.lower()]
    tally.note(group, "note.count", min(len(notes), 2), e.name)
    tally.note(group, "root.stray_files", len(loose) - len(notes) > 0, e.name)
    if notes and prepared.read:
        note_census(prepared, group, tally, sorted(notes)[0])
    faces_census(prepared, group, tally, below(files, "faces"))
    for kind in ("boots", "gloves"):
        item_census(prepared, group, tally, kind, below(files, kind))
    configs_census(prepared, group, tally, below(files, "kit configs"))
    textures_census(prepared, group, tally, below(files, "kit textures"))
    portraits_census(prepared, group, tally, below(files, "portraits"))
    logo_census(prepared, group, tally, below(files, "logo"))
    for folder in ("collars", "common", "other"):
        tally.note(group, "folder." + folder, folder in {x.lower() for x in folders}, e.name)


def census_export(export, tally):
    group = group_of(export.path)
    prepared = prepare(export)
    tally.note(group, "container", export.kind, export.name)
    tally.note(group, "root.wrapper_folder", prepared.wrapped, export.name)
    if not is_old_root(prepared.files, prepared.dirs):
        tally.note(group, "root.is_old_export", False, export.name)
        return
    tally.note(group, "root.is_old_export", True, export.name)
    files = [f for f in prepared.files if f.split("/")[-1].lower() not in OS_ARTIFACTS]
    tally.note(group, "root.os_artifacts", len(files) != len(prepared.files), export.name)
    tally.note(group, "root.fpk_xml", any(f.lower().endswith(".fpk.xml") for f in files), export.name)
    files = [f for f in files if not f.lower().endswith(".fpk.xml")]
    folders, loose = tops(files, prepared.dirs)
    for folder in folders:
        inner = below(files, folder.lower())
        subs = {f.split("/")[0].lower() for f in inner}
        if subs == {folder.lower()} and all("/" in f for f in inner):
            tally.note(group, "root.same_named_subfolder", folder.lower(), export.name)
    tokens = name_tokens(export.name)
    referee = bool(tokens) and tokens[0].lower() == "refs"
    tally.note(group, "identity", "referee" if referee else "team", export.name)
    second = tokens[1].lower() if len(tokens) > 1 else ""
    tally.note(group, "name.second_token", second if second in ("full", "midcup") else "other", export.name)
    tally.note(group, "name.holds_midcup_or_additions", bool(re.search("midcup|additions", export.name, re.I)), export.name)
    tally.note(group, "root.top_folders", ",".join(sorted(f.lower() for f in folders)) or "-", export.name)
    if referee:
        referee_census(prepared, group, tally, files, folders, loose)
    else:
        team_census(prepared, group, tally, files, folders, loose)
    model_census(prepared, group, tally, files)


def old_view(export):
    prepared = prepare(export)
    return prepared if is_old_root(prepared.files, prepared.dirs) else None


def note_bom(exports, unreadable):
    tally = Tally()
    tally.looked = len(exports)
    for export in exports:
        prepared = old_view(export)
        if prepared is None or is_referee(export.name):
            continue
        _folders, loose = tops(prepared.files, prepared.dirs)
        notes = [f for f in loose if f.lower().endswith(".txt") and "note" in f.lower()]
        if not notes:
            continue
        name = sorted(notes)[0]
        group = group_of(export.path)
        if prepared.read is None:
            tally.note(group, "notes", "unreadable", export.name)
            continue
        try:
            head = prepared.read(name)[:3]
        except Exception:
            head = None
        tally.note(group, "notes", "bom" if head == BOM else "no bom" if head is not None else "unreadable",
                   export.name)
    return tally


def token_folders(exports, unreadable):
    tally = Tally()
    tally.looked = len(exports)
    kinds = ("boots", "gloves", "faces")
    for export in exports:
        prepared = old_view(export)
        if prepared is None:
            continue
        group, roots, parents = group_of(export.path), defaultdict(set), defaultdict(set)
        holds = mixed = False
        for f in prepared.files:
            base = f.rsplit("/", 1)[-1]
            match = TOKEN_FOLDERS.search(base)
            if not match:
                continue
            parts = f.split("/")
            lowered = [p.lower() for p in parts[:-1]]
            hits = [i for i, p in enumerate(lowered) if p in kinds]
            if not hits:
                continue
            roots["/".join(parts[:-1][:max(hits)])].add(match.group(0)[2:5].lower())
            parent = "/".join(parts[:-1])
            for kind in kinds:
                if kind in lowered:
                    tally.note(group, "files", kind, f"{export.name}: {f}")
                    parents[kind].add(parent)
        if roots:
            holds = True
            mixed = any(len(s) > 1 for s in roots.values())
        if holds:
            tally.note(group, "exports", "holds token file", export.name)
        if mixed:
            tally.note(group, "exports", "mixed spellings", export.name)
        for kind in kinds:
            for parent in sorted(parents[kind]):
                tally.note(group, "folders", kind, f"{export.name}: {parent}")
    return tally


def token_clash(exports, unreadable):
    tally = Tally()
    tally.looked = len(exports)
    for export in exports:
        prepared = old_view(export)
        if prepared is None:
            continue
        group = group_of(export.path)
        roots = defaultdict(set)
        for f in prepared.files:
            base = f.rsplit("/", 1)[-1]
            match = TOKEN_CLASH.search(base)
            if not match:
                continue
            parts = f.split("/")
            lowered = [p.lower() for p in parts[:-1]]
            hits = [i for i, p in enumerate(lowered) if p in CLASH_KINDS]
            if hits:
                roots["/".join(parts[:-1][:max(hits)])].add(match.group(2).lower())
        for root, spellings in roots.items():
            if len(spellings) < 2:
                continue
            root_parts = root.split("/") if root else []
            root_lower = [p.lower() for p in root_parts]
            names = defaultdict(set)
            for f in prepared.files:
                parts = f.split("/")
                if len(parts) != len(root_parts) + 3:
                    continue
                if [p.lower() for p in parts[:len(root_parts)]] != root_lower:
                    continue
                kind = parts[len(root_parts)].lower()
                if kind not in CLASH_KINDS:
                    continue
                filename = parts[-1]
                if not TOKEN_CLASH.search(filename):
                    continue
                folded = TOKEN_CLASH.sub(lambda m: m.group(1) + "t" + m.group(3), filename).lower()
                names[folded].add((kind, parts[-2], filename))
            for folded, entries in names.items():
                kinds = {kind for kind, _folder, _name in entries}
                raws = {name.lower() for _kind, _folder, name in entries}
                if "faces" in kinds and len(kinds) > 1 and len(raws) > 1:
                    tally.note(group, "clashes", folded, export.name if not root else f"{export.name}: {root}")
    return tally


def archive_token_dirs(exports, unreadable):
    tally = Tally()
    archives = [e for e in exports if e.kind != "folder"]
    tally.looked = len(archives) + sum(1 for _p, kind, _e in unreadable if kind != "folder")
    for export in archives:
        group, hits = group_of(export.path), defaultdict(set)
        for f in export.files:
            segments = f.split("/")[:-1]
            for segment in segments:
                match = TOKEN_DIRS.match(segment)
                if match:
                    hits[match.group(1).lower()].add(segment)
        for d in export.dirs:
            for segment in d.split("/"):
                match = TOKEN_DIRS.match(segment)
                if match:
                    hits[match.group(1).lower()].add(segment)
        for kind in sorted(hits):
            for segment in sorted(hits[kind]):
                tally.note(group, "token_dirs", kind, f"{export.name}: {segment}")
    for path, kind, error in unreadable:
        if kind != "folder":
            tally.note(group_of(path), "unreadable", type(error).__name__, os.path.basename(path))
    return tally


def studio_token_names(exports, unreadable):
    tally = Tally()
    tally.looked = len(exports)
    for export in exports:
        prepared = old_view(export)
        if prepared is None:
            continue
        group = group_of(export.path)
        for f in prepared.files:
            parts = f.split("/")
            if not STUDIO_FOLDERS & {p.lower() for p in parts[:-1]}:
                continue
            match = TOKEN_STUDIO.search(parts[-1])
            if match:
                tally.note(group, "files", match.group(1).lower(), f"{export.name}: {f}")
    return tally


def dds_ftex_pairs(exports, unreadable):
    tally = Tally()
    tally.looked = len(exports)
    for export in exports:
        prepared = old_view(export)
        if prepared is None:
            continue
        group, dds = group_of(export.path), set()
        ftex = []
        for f in prepared.files:
            low = f.lower()
            directory, _, base = f.rpartition("/")
            stem = base.rsplit(".", 1)[0].lower()
            if low.endswith(".dds"):
                dds.add((directory.lower(), stem))
            elif low.endswith(".ftex"):
                ftex.append(f)
        for f in ftex:
            directory, _, base = f.rpartition("/")
            stem = base.rsplit(".", 1)[0].lower()
            if (directory.lower(), stem) in dds:
                tally.note(group, "pairs", stem, f"{export.name}: {f}")
    return tally


def question_variants(exports, unreadable):
    tally = Tally()
    tally.looked = len(exports) + len(unreadable)
    for export in exports:
        census_export(export, tally)
    for path, _kind, error in unreadable:
        tally.note(group_of(path), "container.unreadable", type(error).__name__, os.path.basename(path))
    return tally


QUESTIONS = {
    "variants": question_variants,
    "note-bom": note_bom,
    "token-folders": token_folders,
    "token-clash": token_clash,
    "archive-token-dirs": archive_token_dirs,
    "studio-token-names": studio_token_names,
    "dds-ftex-pairs": dds_ftex_pairs,
}


def main(argv):
    wanted = argv[1:] or list(QUESTIONS)
    for question in wanted:
        if question not in QUESTIONS:
            raise SystemExit(f"unknown question {question!r}; choices: {', '.join(QUESTIONS)}")
    exports, unreadable = load_exports()
    for question in wanted:
        QUESTIONS[question](exports, unreadable).report(question)


if __name__ == "__main__":
    # Export names hold characters Windows' default code page lacks: printed to a file or a
    # pipe, the report stopped at the first one.
    sys.stdout.reconfigure(encoding="utf-8")
    main(sys.argv)
