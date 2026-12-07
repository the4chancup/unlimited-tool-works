"""Tests of `variants.py`'s questions over listings built in the test: `python scripts/library_parity/variants_test.py`."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import find_archives  # noqa: E402
import variants  # noqa: E402


def make(files, reads=None, name="u0714p1 cup", path="C:/cup/u0714p1 cup", kind="folder", dirs=None):
    reads = reads or {}
    return variants.Export(name, path, kind, list(files), dirs or set(), lambda rel: reads[rel])


def value(tally, key):
    return dict(tally.counts.get(("exports", key), {}))


class Questions(unittest.TestCase):
    def test_variants_counts_the_census_variants(self):
        reads = {
            "u0714 note.txt": b"Team: /co/\nKit Colours:\n- 1-2-3\n",
            "e note.txt": b"Kit Colours:\n- 1-2-3\n",
            "Faces/XXX05 - A/face.mtl": b"not wrapped",
            "Faces/XXX05 - A/face.xml": b"<face/>",
        }
        a = make(["u0714 note.txt", "Faces/XXX05 - A/face.fmdl", "Faces/XXX05 - A/face.mtl",
                  "Faces/XXX05 - A/face.xml", "Boots/k0430 - B/boots.fmdl",
                  "Gloves/g0123 - D/gloves.fmdl", "Kit Configs/XXX_DEF_1st_realUni.bin",
                  "Kit Textures/u0792p1.dds", "Kit Textures/u0792p1.ftex",
                  "Portraits/player_01.dds", "Logo/team_r.png",
                  "Common/shiny.dds", "Common/shiny.ftex"], reads, name="u0714p1 Full")
        b = make(["Misc/readme.txt", "Misc/u0792p1.dds", "loose.txt"], name="u0792p1 misc")
        c = make(["Wrapper/Faces/XXX01 - C/x.fmdl"], name="u0805p1 wrapped")
        e = make(["e note.txt", "f note.txt", "Boots/K0600 - G/y.txt",
                  "Gloves/g77 - H/z.txt", "Faces/XXX30 - E/x.fmdl",
                  "Kit Configs/XXX_DEF_gk2nd_realUni.bin",
                  "Kit Textures/sub/atlas.dds", "Kit Textures/bad.txt",
                  "Portraits/player_24.dds", "Logo/a_r.png", "Logo/b_r.png"],
                 {"e note.txt": b"Kit Colours:\n- 1-2-3\n"}, name="u0901p1 cup")
        r = make(["refs.txt", "Players/x/boots/k0001/u0792p1.fmdl"], name="refs Spring Full")
        r2 = make(["refs list.txt", "Boots/k0001/u0792p1.fmdl"], name="refs Winter Midcup")
        tally = variants.question_variants([a, b, c, e, r, r2], [])
        self.assertEqual(tally.looked, 6)
        self.assertEqual(value(tally, "container"), {"folder": 6})
        self.assertEqual(value(tally, "root.wrapper_folder"), {False: 5, True: 1})
        self.assertEqual(value(tally, "root.is_old_export"), {True: 5, False: 1})
        self.assertEqual(value(tally, "identity"), {"team": 3, "referee": 2})
        self.assertEqual(value(tally, "names.kit_token"), {True: 3, False: 2})
        self.assertEqual(value(tally, "textures.dds_ftex_pair_anywhere"), {True: 1, False: 4})
        self.assertEqual(value(tally, ".mtl.wrapped"), {False: 1})
        self.assertEqual(value(tally, "face.xml.wrapped"), {False: 1})
        self.assertEqual(value(tally, "boots.name"), {"four digits": 1, "upper case": 1})
        self.assertEqual(value(tally, "boots.modelless"), {False: 1, True: 1})
        self.assertEqual(value(tally, "gloves.name"), {"four digits": 1, "other": 1})
        self.assertEqual(value(tally, "gloves.modelless"), {False: 1, True: 1})
        self.assertEqual(value(tally, "faces.slot"), {"valid": 2, "invalid": 1})
        self.assertEqual(value(tally, "note.count"), {0: 1, 1: 1, 2: 1})
        self.assertEqual(value(tally, "note.team_line"), {True: 1, False: 1})
        self.assertEqual(value(tally, "configs.name"), {"slot": 1, "gk2nd+": 1})
        self.assertEqual(value(tally, "textures.name"), {"dds": 1, "ftex": 1, "invalid": 1})
        self.assertEqual(value(tally, "portraits.name"), {"valid": 1, "prefix case or slot": 1})
        self.assertEqual(value(tally, "logo.role_taken"), {False: 2, True: 1})
        self.assertEqual(value(tally, "refs.layout"), {"Players/": 1, "root": 1})
        self.assertEqual(value(tally, "refs.roster_file"), {"refs.txt": 1, "refs list.txt": 1})

    def test_note_bom_counts_the_team_note(self):
        a = make(["a note.txt", "z note.txt", "Faces/x.fmdl"],
                 {"a note.txt": b"\xef\xbb\xbfTeam: /co/\n", "z note.txt": b"plain"},
                 name="u0714p1 cup")
        b = make(["b note.txt", "Faces/x.fmdl"], {"b note.txt": b"plain"}, name="u0792p1 cup")
        c = make(["refs.txt", "u0805 note.txt", "Players/x/boots/k0001/u0792p1.fmdl"],
                 {"u0805 note.txt": b"\xef\xbb\xbfTeam: /kfg/\n"}, name="refs Spring Full")
        d = make(["c note.txt", "Faces/x.fmdl"], name="u0714p1 archived", kind="7z")
        d.read = None
        e = make(["e note.txt", "Faces/x.fmdl"], name="u0901p1 cup")

        def denied(rel):
            raise OSError("denied")
        e.read = denied
        tally = variants.note_bom([a, b, c, d, e], [])
        self.assertEqual(tally.looked, 5)
        self.assertEqual(value(tally, "notes"), {"bom": 1, "no bom": 1, "unreadable": 2})

    def test_token_folders_counts_token_files_in_kind_folders(self):
        a = make(["Faces/XXX05 - A/u0792p1.dds", "Boots/k0430 - B/u0714p1.dds",
                  "Common/u0792p1.dds", "Faces/XXX05 - A/plain.dds",
                  "Kit Textures/u0805p1.dds"], name="u0714p1 mixed")
        b = make(["Faces/XXX06 - B/u0792p1.dds", "Faces/XXX06 - B/plain.dds"], name="u0792p1 single")
        c = make(["Kit Textures/u0805p1.dds", "Faces/x.fmdl"], name="u0805p1 kit")
        d = make(["Faces/XXX15 - A/clothes/boots/u0792p1.dds",
                  "Faces/XXX15 - A/u0714p1.dds"], name="u0714p1 nested")
        tally = variants.token_folders([a, b, c, d], [])
        self.assertEqual(tally.looked, 4)
        self.assertEqual(value(tally, "exports"), {"holds token file": 3, "mixed spellings": 1})
        self.assertEqual(value(tally, "files"), {"faces": 4, "boots": 2})
        self.assertEqual(value(tally, "folders"), {"faces": 4, "boots": 2})
        boots_parents = tally.examples[("exports", "folders", "boots")]
        self.assertTrue(any("clothes/boots" in example for example in boots_parents))

    def test_token_clash_counts_a_respelling_collision(self):
        a = make(["Faces/XXX05 - A/u0792p1.dds", "Boots/k0430 - B/u0714p1.dds",
                  "Faces/XXX05 - A/u0792p2.dds", "Boots/k0430 - B/plain.dds"],
                 name="u0714p1 clash")
        b = make(["Faces/XXX05 - A/u0792p1.dds", "Boots/k0430 - B/u0792p1.dds"],
                 name="u0792p1 same")
        c = make(["Faces/XXX05 - A/u0792p2.dds", "Boots/k0430 - B/u0792p2.dds",
                  "Faces/XXX05 - A/clothes/u0714p9.dds"], name="u0805p1 same raw")
        tally = variants.token_clash([a, b, c], [])
        self.assertEqual(tally.looked, 3)
        self.assertEqual(value(tally, "clashes"), {"u0tp1.dds": 1})

    def test_archive_token_dirs_counts_archive_token_directories(self):
        archive = variants.Export("u0792p1 pack", "C:/cup/u0792p1 pack.zip", "zip",
                                  ["Export/Common/u0792p1/boots.dds", "Export/Common/u0805g1/skin.dds",
                                   "Export/Common/plain/y.dds"],
                                  {"Export/Common/u0792p1", "Export/Common/u0714g2"})
        folder = make(["Common/u0792p1/x.dds", "Faces/x.fmdl"], name="u0714p1 folder")
        unreadable = [("C:/cup/bad.7z", "7z", RuntimeError("no"))]
        tally = variants.archive_token_dirs([archive, folder], unreadable)
        self.assertEqual(tally.looked, 2)
        self.assertEqual(value(tally, "token_dirs"), {"p": 1, "g": 2})
        self.assertEqual(value(tally, "unreadable"), {"RuntimeError": 1})

    def test_studio_token_names_counts_delimited_studio_tokens(self):
        a = make(["Common/u0792p1/kit1.dds", "Faces/XXX05 - A/my-kitF_shirt.dds",
                  "Kit Textures/u0805p1/kit1.dds", "Common/u0792p1/notkit1.dds",
                  "Faces/XXX05 - A/kit2_shirt.dds",
                  "Gloves/g1951 - Endless Spinoffs/Kit2_u0XXXp1.dds", "Faces/x.fmdl"],
                 name="u0714p1 studio")
        b = make(["Kit Textures/kit1.dds", "Faces/x.fmdl"], name="u0792p1 plain")
        tally = variants.studio_token_names([a, b], [])
        self.assertEqual(tally.looked, 2)
        self.assertEqual(value(tally, "files"), {"kit1": 1, "kitf": 1, "kit2": 1})

    def test_dds_ftex_pairs_counts_same_stem_pairs(self):
        a = make(["Faces/XXX05 - A/hair.dds", "Faces/XXX05 - A/hair.ftex",
                  "Faces/XXX05 - A/skin.dds", "Boots/k0430 - B/skin.ftex",
                  "Boots/k0430 - B/Shiny.dds", "Boots/k0430 - B/shiny.ftex",
                  "Common/shiny.DDS", "Common/shiny.FTEX"], name="u0714p1 pairs")
        b = make(["Faces/XXX05 - A/only.dds", "Kit Textures/only.ftex"], name="u0792p1 apart")
        tally = variants.dds_ftex_pairs([a, b], [])
        self.assertEqual(tally.looked, 2)
        self.assertEqual(value(tally, "pairs"), {"hair": 1, "shiny": 2})

    def test_empty_directories_count_as_folders(self):
        a = make([], dirs={"faces"})
        b = make(["u0714 note.txt", "Boots/k0431 - C/boots.fmdl", "Faces/x.fmdl"],
                 {"u0714 note.txt": b"Team: /co/\n"},
                 dirs={"Boots", "Boots/k0430 - B", "Boots/k0431 - C"})
        tally = variants.question_variants([a, b], [])
        self.assertEqual(value(tally, "root.is_old_export"), {True: 2})
        self.assertEqual(value(tally, "boots.name"), {"four digits": 2})
        self.assertEqual(value(tally, "boots.modelless"), {True: 1, False: 1})

    def test_folder_export_reads_empty_directories(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "u0714p1 cup"
            (root / "Faces" / "XXX01 - CEO").mkdir(parents=True)
            (root / "Faces" / "XXX02 - Player").mkdir(parents=True)
            (root / "Faces" / "XXX02 - Player" / "face.fmdl").write_bytes(b"")
            export = variants.folder_export(str(root))
        tally = variants.Tally()
        variants.census_export(export, tally)
        self.assertIn("Faces/XXX01 - CEO", export.dirs)
        self.assertEqual(value(tally, "faces.slot"), {"valid": 2})

    def test_seven_zip_export_keeps_os_artifacts(self):
        calls = []

        def fake_listing(path, keep_artifacts=False):
            calls.append(keep_artifacts)
            return ["Thumbs.db", "Faces/x.fmdl"], {"Faces"}
        with mock.patch.object(variants.find_archives, "listing", fake_listing):
            export = variants.seven_zip_export("C:/cup/x.7z", "7z")
        self.assertEqual(calls, [True])
        self.assertEqual(export.files, ["Thumbs.db", "Faces/x.fmdl"])

    def test_listing_drops_os_artifacts_unless_asked(self):
        slt = ("Path = Thumbs.db\nFolder = -\n\n"
               "Path = desktop.ini\nFolder = -\n\n"
               "Path = .DS_Store\nFolder = -\n\n"
               "Path = Faces\nFolder = +\n\n"
               "Path = Faces/x.fmdl\nFolder = -\n\n"
               "Path = Faces/Thumbs.db\nFolder = -\n\n"
               "Path = __MACOSX/junk.bin\nFolder = -\n\n"
               "Path = ._hidden.fmdl\nFolder = -\n\n")

        def fake_run(cmd, **kwargs):
            return subprocess.CompletedProcess(cmd, 0, stdout=slt.encode(), stderr=b"")
        with mock.patch.object(find_archives.subprocess, "run", fake_run):
            files, folders = find_archives.listing("C:/cup/x.7z")
            kept_files, kept_folders = find_archives.listing("C:/cup/x.7z", keep_artifacts=True)
        self.assertEqual(files, ["Faces/x.fmdl"])
        self.assertEqual(folders, {"Faces"})
        self.assertEqual(kept_files,
                         ["Thumbs.db", "desktop.ini", ".DS_Store", "Faces/x.fmdl",
                          "Faces/Thumbs.db", "__MACOSX/junk.bin", "._hidden.fmdl"])
        self.assertEqual(kept_folders, {"Faces", "__MACOSX"})


if __name__ == "__main__":
    unittest.main()
