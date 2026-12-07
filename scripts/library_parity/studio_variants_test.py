"""Tests of `studio_variants.py` over upgraded exports built in the test:
`python scripts/library_parity/studio_variants_test.py`."""

import os
import struct
import sys
import tempfile
import unittest
import zlib
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import census  # noqa: E402
import studio_variants  # noqa: E402
import variants  # noqa: E402


def u32(buf, at, value):
    struct.pack_into("<I", buf, at, value)


def dds(width=64, height=64, fourcc=b"DXT1", cube=False):
    """A 128-byte legacy DDS header plus a payload."""
    head = bytearray(128)
    head[0:4] = b"DDS "
    u32(head, 4, 124)
    u32(head, 8, 0x0002100F)
    u32(head, 12, height)
    u32(head, 16, width)
    u32(head, 20, max(width, 16) * 4)
    u32(head, 28, 1)
    u32(head, 76, 32)
    u32(head, 80, 0x4 if fourcc.strip(b"\0 ") else 0x41)
    head[84:88] = fourcc
    u32(head, 108, 0x1000)
    u32(head, 112, 0x200 if cube else 0)
    return bytes(head) + b"\0" * 16


def dx10_dds(width=64, height=64, dxgi=71, cube=False):
    """A legacy header whose FourCC is `DX10`, then the 20-byte DX10 block."""
    head = bytearray(dds(width, height, b"DX10"))[:128]
    tail = bytearray(20)
    u32(tail, 0, dxgi)
    u32(tail, 4, 3)
    u32(tail, 8, 4 if cube else 0)
    u32(tail, 12, 1)
    return bytes(head) + bytes(tail)


def wesys_dds(payload):
    """`wezlib`'s wrap: `WESYS` at bytes 3..8, zlib deflate after 16 bytes."""
    head = bytearray(16)
    head[3:8] = b"WESYS"
    return bytes(head) + zlib.compress(payload)


def png(width, height):
    head = (b"\x89PNG\r\n\x1a\n" + struct.pack(">I", 13) + b"IHDR"
            + struct.pack(">II", width, height)
            + b"\x08\x06\x00\x00\x00")
    return head + b"\0" * 8


def build(root, files, out_name="co Full Spring"):
    for rel, data in files.items():
        path = Path(root, out_name, *rel.split("/"))
        path.parent.mkdir(parents=True, exist_ok=True)
        if isinstance(data, str):
            data = data.encode()
        path.write_bytes(data)


def count(root, name="C:/old/co Spring.zip", out_name="co Full Spring"):
    export = Path(root, out_name)
    export.mkdir(parents=True, exist_ok=True)
    tally = variants.Tally()
    studio_variants.count(str(export), name, tally)
    return tally


def values(tally, key):
    """Every (group, value-count) noted for `key`, groups merged."""
    merged = {}
    for (group, k), counter in tally.counts.items():
        if k == key:
            for value, n in counter.items():
                merged[value] = merged.get(value, 0) + n
    return merged


class Variants(unittest.TestCase):
    def test_export_kind_and_coverage(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "exports")
            build(root, {})
            team = count(root, "C:/old/co Spring.zip", "co Full Spring")
            self.assertEqual(values(team, "export.kind"), {"team": 1})
            self.assertEqual(values(team, "export.coverage"), {"Full": 1})
            refs = count(root, "C:/old/refs Winter", "refs Winter")
            self.assertEqual(values(refs, "export.kind"), {"referee": 1})
            self.assertEqual(values(refs, "export.coverage"), {"none": 1})
            mid = count(root, "C:/old/jp Summer.midcup.zip",
                        "jp Midcup Summer")
            self.assertEqual(values(mid, "export.coverage"), {"Midcup": 1})

    def test_player_folder_keys(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "exports")
            files = {
                "Players/05 - Ann/face_high.fmdl": b"skh_hand_l\0",
                "Players/05 - Ann/face_high.skl": b"",
                "Players/05 - Ann/hair.fmdl": b"",
                "Players/05 - Ann/hair.skl": b"",
                "Players/05 - Ann/boots.fmdl": b"",
                "Players/05 - Ann/lace.skl": b"",
                "Players/05 - Ann/x.fmdl": b"",
                "Players/05 - Ann/x.model": b"",
                "Players/05 - Ann/y.glb": b"",
                "Players/05 - Ann/pants_kit1.fmdl": b"",
                "Players/05 - Ann/kit2/inner.fmdl": b"",
                "Players/05 - Ann/fpc_on.txt": b"",
                "Players/05 - Ann/settings.toml":
                    b'name = "Ann"\n[appearance]\nheight = 1\n',
                "Players/05 - Ann/Crops.face": b"",
                "Players/05 - Ann/Crops.boots.txt": b"",
                "Players/05 - Ann/hat.dds.common": b"",
                "Players/05 - Ann/face_diff.bin": b"",
                "Players/05 - Ann/face_diff.xml": b"",
                "Players/05 - Ann/face.xml": b"",
                "Players/05 - Ann/fcl_hair_sim.fclo": b"",
                "Players/05 - Ann/extra/notes.txt": b"",
                "Players/06 - Bo/ingame_face.toml": b"",
                "Players/06 - Bo/face.fmdl": b"",
                "Common/hat.dds": dds(),
            }
            build(root, files)
            tally = count(root)
            got = {k: values(tally, "player." + k) for k in (
                "model_formats", "same_stem_two_formats", "ingame_face",
                "fpc_marker", "kit_variant_models", "skl", "fclo",
                "face_diff", "face_xml", "common_links", "shared_links",
                "subfolders", "settings_keys", "hand_weight_proxy")}
            self.assertEqual(got["model_formats"],
                             {"fmdl,gltf,model": 1, "fmdl": 1})
            self.assertEqual(got["same_stem_two_formats"], {True: 1, False: 1})
            self.assertEqual(got["ingame_face"], {False: 1, True: 1})
            self.assertEqual(got["fpc_marker"], {"fpc_on": 1, "none": 1})
            self.assertEqual(got["kit_variant_models"], {True: 1, False: 1})
            self.assertEqual(got["skl"],
                             {"paired,slotless,unpaired": 1, "none": 1})
            self.assertEqual(got["fclo"], {"fcl_hair_sim.fclo": 1, "none": 1})
            self.assertEqual(got["face_diff"], {"both": 1, "none": 1})
            self.assertEqual(got["face_xml"], {True: 1, False: 1})
            self.assertEqual(got["common_links"], {"texture": 1, "none": 1})
            self.assertEqual(got["shared_links"],
                             {"boots.txt,face": 1, "none": 1})
            self.assertEqual(got["subfolders"], {"extra,kit2": 1,
                                                "none": 1})
            self.assertEqual(got["settings_keys"],
                             {"appearance,name": 1, "none": 1})
            self.assertEqual(got["hand_weight_proxy"], {1: 1, 0: 1})

    def test_textures_and_dds(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "exports")
            files = {
                "a.dds": dx10_dds(dxgi=71),
                "a.ftex": b"",
                "pants_nrm.dds": dds(fourcc=b"DXT5"),
                "pants_kit1_nrm.dds": dds(fourcc=b"DXT5"),
                "kit2_norm.dds": dds(),
                "cube.dds": dds(cube=True),
                "wrapped.dds": wesys_dds(dds()),
                "plain.png": png(8, 8),
                "sub/only.tga": b"",
            }
            build(root, files)
            tally = count(root)
            self.assertEqual(values(tally, "texture.ext"),
                             {"dds": 6, "ftex": 1, "png": 1, "tga": 1})
            self.assertEqual(values(tally, "texture.nrm"),
                             {False: 7, True: 2})
            self.assertEqual(values(tally, "dds.header"),
                             {"dx10": 1, "legacy": 5})
            self.assertEqual(values(tally, "dds.format"),
                             {"71": 1, "DXT1": 3, "DXT5": 2})
            self.assertEqual(values(tally, "dds.cube"), {True: 1, False: 5})
            self.assertEqual(values(tally, "dds.wesys"), {True: 1, False: 5})
            self.assertEqual(values(tally, "texture.stem_two_exts"),
                             {1: 1, 0: 1})

    def test_portraits_and_logos(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "exports")
            files = {
                "Players/01 - A/portrait.dds": dx10_dds(dxgi=28),
                "Portraits/02.dds": dds(fourcc=b"DXT5"),
                "logo.png": png(64, 64),
                "logo_small.png": png(32, 64),
                "logo_wide.dds": dds(width=32, height=64),
                "logo.ftex": b"",
            }
            build(root, files)
            tally = count(root)
            self.assertEqual(values(tally, "portrait.header"),
                             {"dx10": 1, "legacy": 1})
            self.assertEqual(values(tally, "portrait.format"),
                             {"28": 1, "DXT5": 1})
            self.assertEqual(values(tally, "logo.files"),
                             {"dds,ftex,png": 1})
            self.assertEqual(values(tally, "logo.square"),
                             {True: 1, False: 2, "other": 1})

    def test_kits_common_collars_shared(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "exports")
            files = {
                "Kits/p1/kit.dds": dds(),
                "Kits/p1/kit_back.ftex": b"",
                "Kits/p1/kit_name.png": png(4, 4),
                "Kits/p1/colors.txt": "#c11200\n211 74 79\n",
                "Kits/p1/config.toml": "x = 1\n",
                "Kits/p2/kit.dds": dds(),
                # A file directly in `Kits/` is no kit folder.
                "Kits/notes.txt": "",
                "Common/a.fmdl": b"",
                "Common/deep/b.model": b"",
                "Common/kit1/c.fmdl": b"",
                "Collars/top.dds": dds(),
                "Collars/sub/nested.png": png(2, 2),
                "Faces/A/x.fmdl": b"",
                "Faces/B/y.model": b"",
                "Boots/C/z.glb": b"",
            }
            build(root, files)
            tally = count(root)
            self.assertEqual(values(tally, "kit.texture_stems"),
                             {"kit,kit_back,kit_name": 1, "kit": 1})
            self.assertEqual(values(tally, "kit.colors"), {2: 1, "none": 1})
            self.assertEqual(values(tally, "kit.config"), {True: 1, False: 1})
            self.assertEqual(values(tally, "common.direct_files"), {1: 1})
            self.assertEqual(values(tally, "common.max_depth"), {2: 1})
            self.assertEqual(values(tally, "common.kit_token_dirs"),
                             {"kit1": 1})
            self.assertEqual(values(tally, "common.model_formats"),
                             {"fmdl,model": 1})
            self.assertEqual(values(tally, "collars.exts"),
                             {"dds": 1, "png": 1})
            self.assertEqual(values(tally, "collars.nested"), {True: 1})
            self.assertEqual(values(tally, "shared.faces.folders"), {2: 1})
            self.assertEqual(values(tally, "shared.boots.folders"), {1: 1})
            self.assertEqual(values(tally, "shared.gloves.folders"), {0: 1})
            self.assertEqual(values(tally, "shared.model_formats"),
                             {"fmdl": 1, "model": 1, "gltf": 1})

    def test_referee_marker(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp, "exports")
            build(root, {"ref_marker.dds": dds()}, "refs Winter")
            tally = count(root, "C:/old/refs Winter", "refs Winter")
            self.assertEqual(values(tally, "referee.marker"), {True: 1})
            build(root, {"players.txt": "x\n"})
            team = count(root, "C:/old/co Spring.zip", "co Full Spring")
            self.assertFalse(any(k == "referee.marker"
                                 for (_g, k) in team.counts))


class Wiring(unittest.TestCase):
    def test_run_one_counts_only_exit_zero_and_removes_output(self):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp, "out")
            out.mkdir()
            calls = []

            def fake_run(command, **kwargs):
                calls.append(command)
                target = Path(command[command.index("-o") + 1])
                export = target / "co Full Spring"
                export.mkdir()
                (export / "x.fmdl").write_bytes(b"")
                code = 0 if len(calls) == 1 else 1
                return mock.Mock(returncode=code, stdout=b"", stderr=b"")

            with mock.patch.object(census, "OUT", str(out)), \
                    mock.patch("subprocess.run", fake_run):
                first = census.run_one(
                    (0, "utw.exe", "C:/old/co Spring.zip", True))
                second = census.run_one(
                    (1, "utw.exe", "C:/old/jp Summer.zip", True))
            self.assertIsNotNone(first[8])
            self.assertIsNone(second[8])
            self.assertEqual(list(out.iterdir()), [])
            self.assertIn("export.kind",
                          {k for (_g, k) in first[8].counts})


if __name__ == "__main__":
    unittest.main()
