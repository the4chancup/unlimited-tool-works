"""Tests for comment_refs.py: what each pattern lists and what it lets through."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import comment_refs
from comment_refs import hits_in


class CommentRefsTest(unittest.TestCase):
    def kinds(self, path: str, text: str) -> list[str]:
        return [kind for _, kind, _ in hits_in(path, text)]

    def test_each_kind_of_pointer_is_listed(self):
        text = "\n".join(
            [
                '// (core plan, "Phase 1"; see the window paragraph)',
                "/// written as plan's table says",
                "//! `plans/save_editor.md` \"Tactics editor\"",
                "// the Compiler's plan extends them",
                "// the core plan renamed the pass",
                "// Phase 8 renamed the pass",
                "// DECISIONS 2026-10-27 \"No narrow-pane fallback\"",
                "// the worklog's open issue",
                "// 2.17f's conversion rules",
                "// the 0.0.1m2 audit",
                "// Round S4's S4a-2, the row's band",
                "// ruled in S1drivera-4",
                "// S4-2 ruled it",
                "// R4-2 ruled it",
                "// Round S4 ruled it",
                "// review A3-3 was rejected",
                "// the sidekick's contradiction",
                '//! Stages 3 and 4 (`team_compiler/pipeline.md` "3. Per-model-folder")',
                "// as `gui.md` says",
                "// measured at 3.w",
                "// 3.7's diff runs",
                "// moved here at step 4.18",
                "// the hand split of 4.14e3",
                "// excluded since mutants-diff 95f20eac",
                "// excluded since mutants_diff 95f20eac",
                "// the comparison the brief specifies",
                "// (not the brief's row byte 10, asserted)",
                "// the stray drops of step 0.0.2-poc7",
                "// the logos added at slice 0.0.2-logo a",
                "// the respelling in worklog 0.0.2-poc12",
                "// Slice 0.0.2-logo a added the root logo",
                "// Worklog 0.0.2-poc12 respelled it",
                "// reworked in S1docrefs",
                "// reworked in P2d4b",
                "// reworked in A1pcmap",
                "// Astra flagged the band",
                "// SWE-2 wrote the check",
                "// the plan holds the layout",
                "// its plan names the pass",
                "// this plan holds the layout",
                "// the maintainer asked for it",
                "// the maintainer chose the layout",
                "// the maintainer decided the layout",
                "// the maintainer rejected it",
                "// the maintainer ruled for it",
                "// the maintainer wanted the wide one",
                "// Step 4.18 moved it",
                "// this brief names it",
                "// its brief leaves it out",
                "// a brief wrote it so",
                "// every brief's shape",
                "// round A1 ruled it",
                "// the lead's fixture holds it",
                "// a side-lead's target",
                "// The same ruling's swap half",
                "// The same finding's other half",
                "// The same decision's other half",
                "// The same concern's other half",
                "// see LOG.md",
            ]
        )
        self.assertEqual(
            self.kinds("crates/x/src/lib.rs", text),
            [
                "plan", "plan", "plan", "plan", "plan", "plan", "decisions", "worklog", "step",
                "step", "review", "review", "review", "review", "review", "review", "agent",
                "document", "document",
                "step", "step", "step", "step", "history", "history", "agent", "agent", "step",
                "step",
                "worklog", "step", "worklog", "review", "review", "review", "agent", "agent",
                "plan", "plan", "plan", "attribution", "attribution", "attribution",
                "attribution", "attribution", "attribution", "step", "agent", "agent",
                "agent", "agent", "review", "agent", "agent", "review", "review", "review",
                "review", "worklog",
            ],
        )

    def test_who_decided_and_when_is_listed(self):
        text = "\n".join(
            [
                "/// — no headings, so every panel lines up (the",
                "/// maintainer, 2026-10-26). Each row a drag handle",
                "// the r1 shape the",
                "// maintainer rejected), and wrapped across the list",
                "# PES 19's slots (the maintainer's, 2026-10-10) are the last entries",
                "// the maintainer's split (2026-10-27) puts the head first",
                "// the maintainer's split 2026-10-27 puts the head first",
            ]
        )
        self.assertEqual(
            self.kinds("crates/x/src/lib.rs", text),
            ["attribution", "attribution", "attribution", "attribution"],
        )
        self.assertEqual(self.kinds("scripts/x.py", text.splitlines()[4]), ["attribution"])

    def test_the_maintainers_files_and_machine_pass(self):
        text = "\n".join(
            [
                "// starter's name in the maintainer's PES 2021 save, which ran 50 points",
                "/// The maintainer's desk: an FHD primary at the origin at 100%",
                "// the maintainer's value, written out so a slipped shift fails",
                "// the maintainer's save",
            ]
        )
        self.assertEqual(self.kinds("crates/x/src/lib.rs", text), [])

    def test_a_toml_or_python_comment_is_read_after_its_hash(self):
        self.assertEqual(self.kinds("Cargo.toml", '# (core plan, "Phase 1")'), ["plan"])
        self.assertEqual(self.kinds("scripts/x.py", "    # 5.6e's rule"), ["step"])

    def test_what_the_rule_allows_passes(self):
        text = "\n".join(
            [
                '// spec/core/gui.md "Scaling with the width" says why',
                "// the draft's `.lrow` spans the list",
                "// ST-WIN-02",
                "// egui 0.37.0 applies the zoom at the next pass",
                "// a planned tool, an airplane, the plane's normal",
                "// steps 2-4's plan for the face",
                "// 1.5 points wider",
                "// within 1.3e-5 of the body's",
                "// 2.5 times the width; at 1.5 points",
                "// egui 0.37's roles, egui 0.36.1's widgets",
                "// `pre-alpha` for 0.0.x, `alpha` for 0.y.z",
                "// BAG VGL18.5's `player_XXX08.jpg` migrated",
                '// docs/spec/core/gui.md "Shell layout"',
                '// docs/CONTRIBUTING.md "Commits"',
                '// docs/RUNBOOK.md "Review rounds"',
                "// the provenance in tests/fixtures/README.md",
                "// tests/fixtures/face_diff/README.md says how it was made",
                "// pes_model/tests/fixtures/README.md lists it",
                "// packed by the 0.0.2-pes14.1 release",
                "// the 0.0.3-vgl27.1 bundle",
                "// S3 of the rounds",
                "// commit a1b2c3 renamed it",
                "// a row's lead space",
                "// The same grid's vertical",
                'let s = "plans/x.md"; // not a whole-line comment',
            ]
        )
        self.assertEqual(self.kinds("crates/x/src/lib.rs", text), [])
        self.assertEqual(self.kinds("scripts/x.py", '# RUNBOOK.md "Review rounds"'), [])
        self.assertEqual(
            self.kinds(
                "Cargo.toml",
                '# cargo-mutants configuration (CONTRIBUTING.md "Mutation runs")',
            ),
            [],
        )

    def test_code_is_not_read_as_a_comment(self):
        self.assertEqual(self.kinds("crates/x/src/lib.rs", 'let path = "plans/x.md";'), [])
        self.assertEqual(self.kinds("Cargo.toml", 'note = "the core plan"'), [])

    def test_docstrings_of_each_scope_are_read(self):
        text = "\n".join(
            [
                '"""Module docstring, from 4.7a.',
                "",
                "its third line, from 4.7a too.",
                '"""',
                "",
                "class Fixture:",
                '    """Class docstring, from 4.7a."""',
                "",
                "    def method(self):",
                '        """Method docstring, from 4.7a."""',
                "",
                "async def watch():",
                '    """Async docstring, from 4.7a."""',
                "",
                "def helper():",
                '    """Function docstring, from 4.7a."""',
                "",
                "def outer():",
                '    """Outer docstring.',
                "",
                "        its indented line, from 4.7a.",
                '    """',
                "",
                "    def inner():",
                '        """Inner docstring, from 4.7a."""',
            ]
        )
        self.assertEqual(
            [(line, kind, comment) for line, kind, comment in hits_in("scripts/x.py", text)],
            [
                (1, "step", "Module docstring, from 4.7a."),
                (3, "step", "its third line, from 4.7a too."),
                (7, "step", "Class docstring, from 4.7a."),
                (10, "step", "Method docstring, from 4.7a."),
                (13, "step", "Async docstring, from 4.7a."),
                (16, "step", "Function docstring, from 4.7a."),
                (21, "step", "its indented line, from 4.7a."),
                (25, "step", "Inner docstring, from 4.7a."),
            ],
        )

    def test_a_docstring_is_read_for_the_history_kinds(self):
        text = "\n".join(
            [
                '"""What the fixture holds.',
                "",
                "The first look asked for the second file (S4a-2); the run at",
                "mutants-diff 95f20eac measured the first; the",
                "maintainer, 2026-10-26 picked the layout.",
                "S4a-2 and 4.7a share one line;",
                "rebuilt at worklog 0.0.2-poc12.",
                "Slice 0.0.2-logo a added the root logo;",
                "Worklog 0.0.2-poc12 respelled it.",
                '"""',
                "# a comment from 4.7a, below the docstring",
            ]
        )
        self.assertEqual(
            [(line, kind) for line, kind, _ in hits_in("scripts/x.py", text)],
            [(3, "review"), (4, "history"), (5, "attribution"), (6, "step"), (7, "step"),
             (8, "step"), (9, "step"), (11, "step")],
        )

    def test_a_docstring_naming_its_subject_passes(self):
        docstring = (
            '"""Reads WORKLOG.md, the core plan and DECISIONS.md, writes notes.md; '
            'the sidekick runs it."""'
        )
        self.assertEqual(hits_in("scripts/x.py", docstring), [])
        comments = "\n".join(
            [
                "# reads WORKLOG.md",
                "# the core plan",
                "# DECISIONS",
                "# notes.md",
                "# the sidekick's run",
            ]
        )
        self.assertEqual(
            self.kinds("scripts/x.py", comments),
            ["worklog", "plan", "decisions", "document", "agent"],
        )

    def test_a_string_that_is_not_a_docstring_passes(self):
        text = "\n".join(
            [
                'TEXT = """Not a docstring, from 4.7a."""',
                "",
                "def f():",
                "    x = 1",
                '    """Not a docstring either, from 4.7a."""',
                "    return x",
                "",
                "def stub():",
                "    ...",
                "",
                "def call():",
                '    print("Not a docstring, from 4.7a.")',
            ]
        )
        self.assertEqual(hits_in("scripts/x.py", text), [])

    def test_a_comment_line_inside_a_docstring_is_listed_once(self):
        text = "\n".join(['"""', "# 4.7a notes", '"""'])
        hits = hits_in("scripts/x.py", text)
        self.assertEqual([(line, kind) for line, kind, _ in hits], [(2, "step")])

    def test_an_unparseable_python_file_fails_naming_it(self):
        with self.assertRaises(SystemExit) as caught:
            hits_in("scripts/broken.py", "def broken(:\n")
        self.assertIn("scripts/broken.py", str(caught.exception))

    def test_a_comment_matching_two_kinds_is_listed_once(self):
        hits = hits_in("crates/x/src/lib.rs", "// plans/x.md and DECISIONS")
        self.assertEqual([(line, kind) for line, kind, _ in hits], [(1, "plan")])

    def test_a_comment_naming_a_legacy_tool_is_listed_under_crates(self):
        for text in (
            "// the fold table the tools called `missingBones`\n",
            "// as 4ccEditor writes it\n",
            "// `menu_lists.cpp` lines 70-81\n",
            "// the folder find_mtl_file searched\n",
            "// Blue's stock lists\n",
        ):
            with self.subTest(text=text):
                self.assertEqual(
                    self.kinds("crates/libs/model_convert/src/lib.rs", text), ["legacy"])

    def test_a_crate_manifest_comment_is_read_too(self):
        text = "# the tools' missingBones table\n"
        self.assertEqual(self.kinds("crates/libs/model_convert/Cargo.toml", text), ["legacy"])

    def test_the_same_comment_outside_crates_passes(self):
        self.assertEqual(self.kinds("scripts/x.py", "# missingBones folds it"), [])
        self.assertEqual(self.kinds("Cargo.toml", "# missingBones folds it"), [])

    def test_a_parity_file_may_name_the_tool(self):
        path = "crates/libs/pes_savefile/src/interchange/legacy_golden.rs"
        self.assertEqual(self.kinds(path, "// exported by 4ccEditor\n"), [])

    def test_a_parity_file_is_read_for_the_other_kinds(self):
        path = "crates/libs/pes_savefile/src/interchange/legacy_golden.rs"
        self.assertEqual(self.kinds(path, "// the core plan\n"), ["plan"])

    def test_a_docstring_naming_it_passes(self):
        text = '"""Reads the missingBones table."""\n'
        self.assertEqual(hits_in("crates/x/tool.py", text), [])

    def test_a_comment_holding_red_passes(self):
        for text in ("// the Red system's manlet bonus\n", "// the red's weight\n"):
            with self.subTest(text=text):
                self.assertEqual(self.kinds("crates/libs/aatf/src/lib.rs", text), [])

    def test_a_longer_word_is_not_a_hit(self):
        text = "// missingBonesX folds it\n"
        self.assertEqual(self.kinds("crates/libs/model_convert/src/lib.rs", text), [])


class MainTest(unittest.TestCase):
    def summary(self, files: dict[str, str], argv: tuple = ()) -> tuple[int, list[str]]:
        """`main`'s exit code and printed lines on a tree holding only `files`,
        `tracked_files` and `ROOT` faked (`sys.stdout` is a TextIOWrapper, not a
        StringIO, so `main`'s `reconfigure` call lands)."""
        with tempfile.TemporaryDirectory() as root:
            for path, text in files.items():
                target = Path(root) / path
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text(text, encoding="utf-8")
            out = io.TextIOWrapper(io.BytesIO(), encoding="utf-8", newline="")
            with mock.patch.object(comment_refs, "ROOT", Path(root)), \
                    mock.patch.object(
                        comment_refs, "tracked_files", lambda: list(files)), \
                    contextlib.redirect_stdout(out):
                code = comment_refs.main(list(argv))
            out.flush()
            return code, out.buffer.getvalue().decode("utf-8").splitlines()

    def test_no_hit_prints_the_zero_summary_and_passes(self):
        code, lines = self.summary({})
        self.assertEqual(
            lines, ["0 comments or docstring lines citing the project's history"])
        self.assertEqual(code, 0)

    def test_one_hit_is_listed_and_the_summary_takes_the_singular(self):
        code, lines = self.summary({"crates/x/src/lib.rs": "// the core plan\n"})
        self.assertEqual(
            lines,
            [
                "crates/x/src/lib.rs:1: plan: // the core plan",
                "1 comment or docstring line citing the project's history",
            ],
        )
        self.assertEqual(code, 1)

    def test_named_files_alone_are_read(self):
        files = {"crates/x/src/lib.rs": "// the core plan\n", "scripts/x.py": "# Phase 8 renamed it\n"}
        code, lines = self.summary(files, ("scripts/x.py",))
        self.assertEqual(
            lines,
            [
                "scripts/x.py:1: plan: # Phase 8 renamed it",
                "1 comment or docstring line citing the project's history",
            ],
        )
        self.assertEqual(code, 1)

    def test_several_hits_take_the_plural_summary(self):
        code, lines = self.summary(
            {"crates/x/src/lib.rs": "// the core plan\n// Phase 8 renamed it\n"})
        self.assertEqual(
            lines,
            [
                "crates/x/src/lib.rs:1: plan: // the core plan",
                "crates/x/src/lib.rs:2: plan: // Phase 8 renamed it",
                "2 comments or docstring lines citing the project's history",
            ],
        )
        self.assertEqual(code, 1)

    def test_count_groups_by_crate_under_crates_and_by_folder_elsewhere(self):
        code, lines = self.summary(
            {
                "crates/libs/x/src/lib.rs": "// the core plan\n// Phase 8 renamed it\n",
                "crates/studio_core/src/lib.rs": "// the core plan\n",
                "crates/tools/y/src/lib.rs": "// the core plan\n",
                "crates/dev/z/src/lib.rs": "// the core plan\n",
                "scripts/x.py": "# the core plan\n",
                "Cargo.toml": "# the core plan\n",
            },
            ("--count",),
        )
        self.assertEqual(
            lines,
            [
                "    2 crates/libs/x",
                "    1 crates/studio_core",
                "    1 crates/tools/y",
                "    1 crates/dev/z",
                "    1 scripts",
                "    1 Cargo.toml",
                "7 comments or docstring lines citing the project's history",
            ],
        )
        self.assertEqual(code, 1)


if __name__ == "__main__":
    unittest.main()
