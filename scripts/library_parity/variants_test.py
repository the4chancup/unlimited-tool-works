"""Tests of `variants.py`'s questions over listings built in the test: `python scripts/library_parity/variants_test.py`."""

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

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
            "Faces/XXX05 - A/face.mtl": b"not wrapped",
            "Faces/XXX05 - A/face.xml": b"<face/>",
        }
        a = make(["u0714 note.txt", "Faces/XXX05 - A/face.fmdl", "Faces/XXX05 - A/face.mtl",
                  "Faces/XXX05 - A/face.xml", "Boots/k0430 - B/boots.fmdl",
                  "Kit Textures/u0792p1.dds", "Kit Textures/u0792p1.ftex",
                  "Common/shiny.dds", "Common/shiny.ftex"], reads, name="u0714p1 Full")
        b = make(["Misc/readme.txt", "Misc/u0792p1.dds", "loose.txt"], name="u0792p1 misc")
        c = make(["Wrapper/Faces/XXX01 - C/x.fmdl"], name="u0805p1 wrapped")
        tally = variants.question_variants([a, b, c], [])
        self.assertEqual(tally.looked, 3)
        self.assertEqual(value(tally, "container"), {"folder": 3})
        self.assertEqual(value(tally, "root.wrapper_folder"), {False: 2, True: 1})
        self.assertEqual(value(tally, "root.is_old_export"), {True: 2, False: 1})
        self.assertEqual(value(tally, "names.kit_token"), {True: 1, False: 1})
        self.assertEqual(value(tally, "textures.dds_ftex_pair_anywhere"), {True: 1, False: 1})
        self.assertEqual(value(tally, ".mtl.wrapped"), {False: 1})
        self.assertEqual(value(tally, "face.xml.wrapped"), {False: 1})

    def test_note_bom_counts_the_team_note(self):
        a = make(["a note.txt", "z note.txt", "Faces/x.fmdl"],
                 {"a note.txt": b"\xef\xbb\xbfTeam: /co/\n", "z note.txt": b"plain"},
                 name="u0714p1 cup")
        b = make(["b note.txt", "Faces/x.fmdl"], {"b note.txt": b"plain"}, name="u0792p1 cup")
        c = make(["refs.txt", "u0805 note.txt", "Players/x/boots/k0001/u0792p1.fmdl"],
                 {"u0805 note.txt": b"\xef\xbb\xbfTeam: /kfg/\n"}, name="refs Spring Full")
        d = make(["c note.txt", "Faces/x.fmdl"], name="u0714p1 archived", kind="7z")
        d.read = None
        tally = variants.note_bom([a, b, c, d], [])
        self.assertEqual(tally.looked, 4)
        self.assertEqual(value(tally, "notes"), {"bom": 1, "no bom": 1, "unreadable": 1})

    def test_token_folders_counts_token_files_in_kind_folders(self):
        a = make(["Faces/XXX05 - A/u0792p1.dds", "Boots/k0430 - B/u0714p1.dds",
                  "Common/u0792p1.dds", "Faces/XXX05 - A/plain.dds",
                  "Kit Textures/u0805p1.dds"], name="u0714p1 mixed")
        b = make(["Faces/XXX06 - B/u0792p1.dds", "Faces/XXX06 - B/plain.dds"], name="u0792p1 single")
        c = make(["Kit Textures/u0792p1.dds", "Faces/x.fmdl"], name="u0805p1 kit")
        tally = variants.token_folders([a, b, c], [])
        self.assertEqual(tally.looked, 3)
        self.assertEqual(value(tally, "exports"), {"holds token file": 2, "mixed spellings": 1})
        self.assertEqual(value(tally, "files"), {"faces": 2, "boots": 1})
        self.assertEqual(value(tally, "folders"), {"faces": 2, "boots": 1})

    def test_token_clash_counts_a_respelling_collision(self):
        a = make(["Faces/XXX05 - A/u0792p1.dds", "Boots/k0430 - B/u0714p1.dds",
                  "Faces/XXX05 - A/u0792p2.dds", "Boots/k0430 - B/plain.dds"],
                 name="u0714p1 clash")
        b = make(["Faces/XXX05 - A/u0792p1.dds", "Boots/k0430 - B/u0792p1.dds"],
                 name="u0792p1 same")
        tally = variants.token_clash([a, b], [])
        self.assertEqual(tally.looked, 2)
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
                  "Kit Textures/u0805p1/kit1.dds", "Common/u0792p1/notkit1.dds", "Faces/x.fmdl"],
                 name="u0714p1 studio")
        b = make(["Kit Textures/kit1.dds", "Faces/x.fmdl"], name="u0792p1 plain")
        tally = variants.studio_token_names([a, b], [])
        self.assertEqual(tally.looked, 2)
        self.assertEqual(value(tally, "files"), {"kit1": 1, "kitf": 1})

    def test_dds_ftex_pairs_counts_same_stem_pairs(self):
        a = make(["Faces/XXX05 - A/hair.dds", "Faces/XXX05 - A/hair.ftex",
                  "Faces/XXX05 - A/skin.dds", "Boots/k0430 - B/skin.ftex",
                  "Common/shiny.DDS", "Common/shiny.FTEX"], name="u0714p1 pairs")
        b = make(["Faces/XXX05 - A/only.dds", "Kit Textures/only.ftex"], name="u0792p1 apart")
        tally = variants.dds_ftex_pairs([a, b], [])
        self.assertEqual(tally.looked, 2)
        self.assertEqual(value(tally, "pairs"), {"hair": 1, "shiny": 1})


if __name__ == "__main__":
    unittest.main()
