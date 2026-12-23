"""Tests of scripts/gates/doc_pointers.py; `just doc-pointers` runs them before the check."""

import tempfile
import unittest
from pathlib import Path

from doc_pointers import anchors, broken_links, names_anchor, page_problems, page_text, pointers, problems, sources

PLAN = """# The Compiler

## Pipeline

### 5. Writer (single-threaded)

**Subfolders.** A subfolder is a player folder.

Rules:

- **Collars** — a collar model.

| Term | Meaning |
|---|---|
| **ATF** | The task force. |

## 2026-10-27 — core — A window closed maximized reopens maximized

```
## Not a heading inside a fence
```
"""

# The root documents a pointer names bare, each to its file, wherever the pointer is.
ROOT_DOCS = {
    "AGENTS": "AGENTS.md",
    "CHANGELOG": "CHANGELOG.md",
    "CONTRIBUTING": "docs/CONTRIBUTING.md",
    "DECISIONS": "docs/DECISIONS.md",
    "GLOSSARY": "docs/GLOSSARY.md",
    "RUNBOOK": "docs/RUNBOOK.md",
    "WORKLOG": "docs/WORKLOG.md",
}


class Pointers(unittest.TestCase):
    def test_one_title_with_or_without_backticks(self) -> None:
        found = pointers("docs/WORKLOG.md", 'see `a/b.md` "One" and c.md "Two"')
        self.assertEqual([(p.path, p.title) for p in found], [("a/b.md", "One"), ("c.md", "Two")])

    def test_titles_after_comma_and_or(self) -> None:
        found = pointers("x.md", '`b.md` "One", "Two" and "Three" or "Four"')
        self.assertEqual([p.title for p in found], ["One", "Two", "Three", "Four"])

    def test_a_root_document_named_bare(self) -> None:
        found = pointers("docs/x.md", 'see RUNBOOK "One" and `WORKLOG` "Two"')
        self.assertEqual(
            [(p.path, p.title) for p in found],
            [("docs/RUNBOOK.md", "One"), ("docs/WORKLOG.md", "Two")],
        )

    def test_every_form_of_a_name_starts_a_pointer_alone_on_its_line(self) -> None:
        for name in ("docs/spec/a.md", "maintainer/roadmap.html", *ROOT_DOCS):
            with self.subTest(name=name):
                found = pointers("docs/x.md", f'First.\nSee `{name}` "Title".\nLast.\n')
                self.assertEqual([(p.line, p.path, p.title) for p in found], [(2, ROOT_DOCS.get(name, name), "Title")])

    def test_a_quote_without_a_file_is_no_pointer(self) -> None:
        self.assertEqual(pointers("x.md", 'the word "One" alone'), [])

    def test_no_pointer_without_a_file_or_a_bare_name(self) -> None:
        self.assertEqual(pointers("docs/x.md", 'RUNBOOKS "Here"'), [])
        self.assertEqual(pointers("docs/x.md", 'runbook "Here"'), [])
        self.assertEqual(pointers("docs/x.md", 'README "Usage"'), [])
        self.assertEqual(pointers("docs/x.md", 'RUNBOOK says "Here"'), [])

    def test_a_title_wrapped_in_a_comment_is_read_whole(self) -> None:
        text = '//! the bar (`spec/core/gui.md` "The status\n//! bar") stays\nfn main() {}'
        found = pointers("crates/x/src/lib.rs", text)
        self.assertEqual([(p.line, p.path, p.title) for p in found], [(1, "spec/core/gui.md", "The status bar")])

    def test_a_path_ending_a_line_takes_its_titles_from_the_next(self) -> None:
        text = '    /// see `a.md`\n    /// "One", "Two" and\n    /// "Three", then `b.md` "Four"'
        found = pointers("crates/x/src/lib.rs", text)
        self.assertEqual(
            [(p.line, p.path, p.title) for p in found],
            [(1, "a.md", "One"), (1, "a.md", "Two"), (1, "a.md", "Three"), (3, "b.md", "Four")],
        )

    def test_a_title_wrapped_in_a_hash_comment_is_read_whole(self) -> None:
        text = 'exclude = [\n    (CONTRIBUTING.md "Testing\n    # and verification", "Mutation runs"),\n]'
        for source in [".cargo/extra_mutants.toml", ".github/workflows/x.yml", "justfile"]:
            with self.subTest(source=source):
                self.assertEqual(
                    [(p.line, p.title) for p in pointers(source, text)],
                    [(2, "Testing and verification"), (2, "Mutation runs")],
                )

    def test_a_hash_comment_wrap_in_a_script(self) -> None:
        text = '# see CONTRIBUTING.md "Testing\n# and verification", "Mutation runs"'
        self.assertEqual(
            [p.title for p in pointers("scripts/tool.py", text)],
            ["Testing and verification", "Mutation runs"],
        )

    def test_a_double_hash_mark_continues_like_a_single_one(self) -> None:
        text = '# see CONTRIBUTING.md "Testing\n## and verification"'
        self.assertEqual(
            [p.title for p in pointers("scripts/tool.py", text)],
            ["Testing and verification"],
        )

    def test_a_docstring_line_wraps_without_a_mark(self) -> None:
        text = '""" see CONTRIBUTING.md "Testing\nand verification" """'
        self.assertEqual(
            [p.title for p in pointers("scripts/tool.py", text)],
            ["Testing and verification"],
        )

    def test_a_hash_mark_alone_ends_the_pointer(self) -> None:
        text = '# see CONTRIBUTING.md "Testing\n#\n# and verification"'
        self.assertEqual(pointers("scripts/tool.py", text), [])

    def test_a_wrapped_paragraph_in_a_document(self) -> None:
        found = pointers("docs/WORKLOG.md", 'see `core/gui.md` "The status\n  bar", then')
        self.assertEqual([(p.line, p.title) for p in found], [(1, "The status bar")])

    def test_a_complete_pointer_does_not_take_the_next_line(self) -> None:
        found = pointers("docs/WORKLOG.md", 'see `a.md` "One"\n"Two" is a quote')
        self.assertEqual([p.title for p in found], ["One"])

    def test_no_wrap_across_a_blank_line_or_into_code(self) -> None:
        self.assertEqual(pointers("docs/WORKLOG.md", 'see `a.md` "One\n\ntwo" is a quote'), [])
        self.assertEqual(pointers("crates/x/src/lib.rs", '// see `a.md` "One\nlet s = "two";'), [])

    def test_a_title_blank_once_cleaned_is_no_pointer(self) -> None:
        # The shape of a page script's table of texts: two adjacent string literals, the
        # first ending `RUNBOOK.md "`, read as a pointer whose title is the space between.
        text = 'x = "the rules land in AGENTS.md or RUNBOOK.md "\n    "and DECISIONS.md"\n'
        self.assertEqual(pointers("scripts/tool.py", text), [])
        self.assertEqual(pointers("docs/x.md", '`a.md` " "'), [])


class Anchors(unittest.TestCase):
    def test_every_anchor_form(self) -> None:
        found = anchors(PLAN)
        titles = ["Pipeline", "5. Writer", "Writer", "Subfolders", "Rules", "Collars", "ATF"]
        for title in [*titles, "A window closed maximized reopens maximized"]:
            self.assertTrue(names_anchor(found, title), title)

    def test_an_early_decision_heading_sets_its_scope_off_by_hyphens(self) -> None:
        found = anchors(
            "## 2026-09-12 - aesthetics export / Team compiler - shared textures - packed\n"
            "## 2026-10-27 — pes-models — A window\n"
        )
        self.assertTrue(names_anchor(found, "shared textures - packed"))
        self.assertFalse(names_anchor(found, "packed"))
        self.assertTrue(names_anchor(found, "A window"))

    def test_a_decision_heading_may_set_its_date_off_by_a_colon(self) -> None:
        found = anchors("## 2026-11-14: no panel stretches unless it is allowed to\n")
        self.assertTrue(names_anchor(found, "no panel stretches"))
        self.assertFalse(names_anchor(found, "allowed to"))

    def test_a_title_may_end_where_a_semicolon_follows(self) -> None:
        found = {"The drafts take egui's spacing; the app keeps the defaults"}
        self.assertTrue(names_anchor(found, "The drafts take egui's spacing"))
        self.assertFalse(names_anchor(found, "The drafts take egui"))

    def test_a_fenced_heading_is_no_anchor(self) -> None:
        self.assertFalse(names_anchor(anchors(PLAN), "Not a heading inside a fence"))

    def test_a_title_names_an_anchor_by_whole_words(self) -> None:
        found = {"Testing and verification", "Phase 5: Savefile integration"}
        self.assertTrue(names_anchor(found, "Testing"))
        self.assertTrue(names_anchor(found, "Phase 5"))
        self.assertFalse(names_anchor(found, "Test"))
        self.assertFalse(names_anchor(found, "Phase 50"))

    def test_a_whitespace_only_title_never_resolves(self) -> None:
        self.assertFalse(names_anchor(anchors(PLAN), "   "))
        self.assertFalse(names_anchor({"A heading"}, ""))


class Problems(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        (self.root / "docs" / "plans" / "core").mkdir(parents=True)
        (self.root / "docs" / "spec" / "core").mkdir(parents=True)
        (self.root / "docs" / "plans" / "core" / "gui.md").write_text("## Cancellation\n", encoding="utf-8")
        (self.root / "docs" / "spec" / "core" / "gui.md").write_text("## Grid\n", encoding="utf-8")
        for path in ROOT_DOCS.values():
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("## Here\n", encoding="utf-8")

    def tearDown(self) -> None:
        self.dir.cleanup()

    def check(self, source: str, line: str) -> list[str]:
        return problems(self.root, pointers(source, line))

    def test_a_root_document_named_bare_resolves_to_its_file(self) -> None:
        for name, path in ROOT_DOCS.items():
            with self.subTest(name=name):
                self.assertEqual(self.check("docs/x.md", f'{name} "Here"'), [])
                self.assertEqual(
                    self.check("docs/x.md", f'{name} "Gone"'),
                    [f'docs/x.md:1: {path} has no "Gone"'],
                )

    def test_a_bare_name_in_code_resolves_from_the_root(self) -> None:
        self.assertEqual(self.check("crates/x/src/lib.rs", '// RUNBOOK "Here"'), [])
        self.assertEqual(
            self.check("crates/x/src/lib.rs", '// RUNBOOK "Gone"'),
            ['crates/x/src/lib.rs:1: docs/RUNBOOK.md has no "Gone"'],
        )

    def test_a_bare_pointer_wrapped_across_a_line_end(self) -> None:
        self.assertEqual(
            self.check("docs/WORKLOG.md", 'see RUNBOOK\n"Gone"'),
            ['docs/WORKLOG.md:1: docs/RUNBOOK.md has no "Gone"'],
        )

    def test_a_bare_plan_path_resolves_under_plans(self) -> None:
        self.assertEqual(self.check("docs/WORKLOG.md", '`core/gui.md` "Cancellation"'), [])

    def test_a_spec_section_needs_its_tree(self) -> None:
        self.assertEqual(self.check("docs/WORKLOG.md", '`spec/core/gui.md` "Grid"'), [])
        self.assertEqual(
            self.check("docs/WORKLOG.md", '`core/gui.md` "Grid"'),
            ['docs/WORKLOG.md:1: docs/plans/core/gui.md has no "Grid"'],
        )

    def test_a_path_resolves_beside_its_file_first(self) -> None:
        self.assertEqual(self.check("docs/spec/core/README.md", '`gui.md` "Grid"'), [])

    def test_one_path_in_two_folders_names_the_file_of_each(self) -> None:
        found = pointers("docs/spec/core/README.md", '`gui.md` "Grid"')
        found += pointers("docs/plans/core/README.md", '`gui.md` "Cancellation"')
        self.assertEqual(problems(self.root, found), [])

    def test_a_missing_file_fails_in_docs_only(self) -> None:
        self.assertEqual(
            self.check("docs/WORKLOG.md", '`gui.md` "Grid"'), ["docs/WORKLOG.md:1: `gui.md` names no file"]
        )
        self.assertEqual(self.check("crates/x/README.md", '`USAGE.md` "Flags"'), [])

    def test_a_date_between_the_name_and_the_title(self) -> None:
        self.assertEqual(self.check("docs/x.md", 'DECISIONS 2026-11-24 "Here"'), [])
        self.assertEqual(
            self.check("docs/x.md", 'DECISIONS 2026-11-24 "Gone"'),
            ['docs/x.md:1: docs/DECISIONS.md has no "Gone"'],
        )

    def test_a_date_and_a_comma_between_the_name_and_the_title(self) -> None:
        self.assertEqual(self.check("docs/x.md", 'DECISIONS 2026-11-24, "Here"'), [])
        self.assertEqual(
            self.check("docs/x.md", 'DECISIONS 2026-11-24, "Gone"'),
            ['docs/x.md:1: docs/DECISIONS.md has no "Gone"'],
        )

    def test_a_possessive_path_names_a_pointer(self) -> None:
        self.assertEqual(self.check("docs/x.md", '`WORKLOG.md`\'s "Here"'), [])
        self.assertEqual(
            self.check("docs/x.md", '`WORKLOG.md`\'s "Gone"'),
            ['docs/x.md:1: docs/WORKLOG.md has no "Gone"'],
        )

    def test_a_possessive_link_names_a_pointer(self) -> None:
        self.assertEqual(self.check("docs/x.md", '[spec](plans/core/gui.md)\'s "Cancellation"'), [])
        self.assertEqual(
            self.check("docs/x.md", '[spec](plans/core/gui.md)\'s "Gone"'),
            ['docs/x.md:1: docs/plans/core/gui.md has no "Gone"'],
        )

    def test_a_links_closing_bracket_alone_names_a_pointer(self) -> None:
        self.assertEqual(self.check("docs/x.md", '[spec](plans/core/gui.md) "Cancellation"'), [])
        self.assertEqual(
            self.check("docs/x.md", '[spec](plans/core/gui.md) "Gone"'),
            ['docs/x.md:1: docs/plans/core/gui.md has no "Gone"'],
        )

    def test_a_first_title_in_brackets(self) -> None:
        self.assertEqual(self.check("docs/x.md", '`AGENTS.md` ("Here")'), [])
        self.assertEqual(
            self.check("docs/x.md", '`AGENTS.md` ("Gone")'),
            ['docs/x.md:1: AGENTS.md has no "Gone"'],
        )

    def test_a_links_closing_bracket_then_a_first_title_in_brackets(self) -> None:
        self.assertEqual(self.check("docs/x.md", '[spec](plans/core/gui.md) ("Cancellation")'), [])
        self.assertEqual(
            self.check("docs/x.md", '[spec](plans/core/gui.md) ("Gone")'),
            ['docs/x.md:1: docs/plans/core/gui.md has no "Gone"'],
        )

    def test_an_escaped_quote_in_a_script_reads_as_a_quote(self) -> None:
        self.assertEqual(
            self.check("scripts/x.py", 'x = "(docs/CONTRIBUTING.md \\"Here\\")"'), []
        )
        self.assertEqual(
            self.check("scripts/x.py", 'x = "(docs/CONTRIBUTING.md \\"Gone\\")"'),
            ['scripts/x.py:1: docs/CONTRIBUTING.md has no "Gone"'],
        )
        for source in ("crates/x/src/lib.rs", "x.toml"):
            with self.subTest(source=source):
                text = 'x = "(docs/CONTRIBUTING.md \\"Gone\\")"'
                self.assertEqual(self.check(source, text), [])

    def test_a_pointer_split_over_two_literals_is_read_cut_at_the_split(self) -> None:
        text = 'x = ("(docs/CONTRIBUTING.md \\"Ru"\n     "les\\")")'
        self.assertEqual(
            self.check("scripts/x.py", text),
            ['scripts/x.py:1: docs/CONTRIBUTING.md has no "Ru"'],
        )

    def test_a_bare_names_missing_root_file_is_a_problem_wherever_it_stands(self) -> None:
        (self.root / "CHANGELOG.md").unlink()
        self.assertEqual(
            self.check("scripts/x.py", '# CHANGELOG "Notes"'),
            ["scripts/x.py:1: `CHANGELOG.md` names no file"],
        )
        self.assertEqual(self.check("scripts/x.py", '# `USAGE.md` "Flags"'), [])
        self.assertEqual(self.check("scripts/x.py", '# `CHANGELOG.md` "Notes"'), [])

    def test_a_wrapped_pointer_keeps_the_forms_before_its_titles(self) -> None:
        for name, shown in [
            ("DECISIONS 2026-11-24", "docs/DECISIONS.md"),
            ("DECISIONS 2026-11-24,", "docs/DECISIONS.md"),
            ("RUNBOOK's", "docs/RUNBOOK.md"),
            ("[spec](plans/core/gui.md)", "docs/plans/core/gui.md"),
            ("[spec](plans/core/gui.md)'s", "docs/plans/core/gui.md"),
        ]:
            with self.subTest(name=name):
                self.assertEqual(
                    self.check("docs/x.md", f'{name}\n"Gone"'),
                    [f'docs/x.md:1: {shown} has no "Gone"'],
                )
        self.assertEqual(
            self.check("docs/x.md", '`AGENTS.md` ("Here" and\n"Gone")'),
            ['docs/x.md:1: AGENTS.md has no "Gone"'],
        )
        self.assertEqual(
            self.check("docs/x.md", '[spec](plans/core/gui.md) ("Cancellation" and\n"Gone")'),
            ['docs/x.md:1: docs/plans/core/gui.md has no "Gone"'],
        )
        self.assertEqual(
            self.check("docs/x.md", '`AGENTS.md` ("Here\nand Gone")'),
            ['docs/x.md:1: AGENTS.md has no "Here and Gone"'],
        )

    def test_a_pointer_into_the_scratch_folder_fails_where_its_file_exists_too(self) -> None:
        (self.root / ".tmp").mkdir()
        (self.root / ".tmp" / "rulings.md").write_text("## Round A3\n", encoding="utf-8")
        scratch = "docs/WORKLOG.md:1: `.tmp/rulings.md` points into the scratch folder, which no clone has"
        self.assertEqual(self.check("docs/WORKLOG.md", '`.tmp/rulings.md` "Round A3"'), [scratch])
        self.assertEqual(
            self.check("crates/x/src/lib.rs", '// `.tmp/phase_08/8_29/rulings.md` "Round S6c4b"'),
            ["crates/x/src/lib.rs:1: `.tmp/phase_08/8_29/rulings.md` points into the scratch folder, which no clone has"],
        )
        self.assertEqual(self.check("docs/WORKLOG.md", "the rulings in `.tmp/rulings.md`, round A3"), [])

    def test_code_points_at_the_spec_alone(self) -> None:
        self.assertEqual(self.check("crates/x/src/lib.rs", '//! `spec/core/gui.md` "Grid"'), [])
        self.assertEqual(
            self.check("crates/x/src/lib.rs", '//! `docs/plans/core/gui.md` "Cancellation"'),
            ['crates/x/src/lib.rs:1: code points at the plan docs/plans/core/gui.md "Cancellation"'],
        )

    def test_a_wrapped_pointer_in_code_is_checked(self) -> None:
        source = "crates/x/src/lib.rs"
        self.assertEqual(self.check(source, '// the layout (`spec/core/gui.md`\n// "Grid")'), [])
        self.assertEqual(
            self.check(source, '// the layout (`spec/core/gui.md`\n// "Gridlines")'),
            ['crates/x/src/lib.rs:1: docs/spec/core/gui.md has no "Gridlines"'],
        )

    def test_sources_covers_the_scripts_and_the_config_files(self) -> None:
        for path in [
            "scripts/tool.py", "a.toml", ".cargo/a.toml", ".config/a.toml",
            ".github/workflows/a.yml", "justfile", "scripts/tool_test.py",
            "scripts/gates/doc_pointers.py", "docs/prototypes/x.js",
            "resources/x.py", "crates/x/target/lib.rs",
            "scripts/nested/tool.py", "scripts/nested/tool_test.py",
            "docs/LOG.md", ".cargo/nested/x.toml", ".config/nested/a.toml",
        ]:
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("", encoding="utf-8")
        expected = {
            "AGENTS.md", "a.toml", "justfile",
            ".cargo/a.toml", ".config/a.toml", ".github/workflows/a.yml",
            "scripts/tool.py", "scripts/nested/tool.py", ".config/nested/a.toml",
            "docs/CONTRIBUTING.md", "docs/GLOSSARY.md",
            "docs/RUNBOOK.md", "docs/WORKLOG.md",
            "docs/plans/core/gui.md", "docs/spec/core/gui.md",
        }
        found = {f.relative_to(self.root).as_posix() for f in sources(self.root)}
        self.assertEqual(found, expected)

    def test_a_link_names_a_file_beside_its_own(self) -> None:
        source = "docs/spec/core/README.md"
        self.assertEqual(broken_links(self.root, source, "[gui](gui.md#grid) [x](https://a.md)"), [])
        self.assertEqual(
            broken_links(self.root, source, "see [plan](../plans/core/missing.md)"),
            ["docs/spec/core/README.md:1: link to `../plans/core/missing.md` names no file"],
        )


class Pages(unittest.TestCase):
    SOURCE = "docs/maintainer/roadmap.html"

    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.root = Path(self.dir.name)
        (self.root / "docs" / "maintainer").mkdir(parents=True)
        (self.root / "docs" / "maintainer" / "maintainer.css").write_text("", encoding="utf-8")

    def tearDown(self) -> None:
        self.dir.cleanup()

    def test_a_pointer_in_tags_is_read_on_its_line(self) -> None:
        page = '<!--\nsee <code>AGENTS.md</code> "Conduct"\n-->\n<p>From: <code>plans/x.md</code> &quot;Gaps &amp; more&quot;</p>'
        found = pointers(self.SOURCE, page_text(page))
        self.assertEqual([(p.line, p.path, p.title) for p in found], [(2, "AGENTS.md", "Conduct"), (4, "plans/x.md", "Gaps & more")])

    def test_a_path_starting_a_drawn_line_of_an_svg_is_read_apart_from_the_line_before(self) -> None:
        # As the roadmap draws a row: its label, then one positioned span per drawn line, all
        # on one line of the page. A path starts the first drawn line and the third; a code
        # span inside a word stays part of the word; the next page line keeps its number.
        page = ('<svg><text>STEP</text><text><tspan x="1" y="0">AGENTS.md &quot;Conduct&quot; '
                'says</tspan><tspan x="1" y="2">it also cuts</tspan><tspan x="1" y="3">'
                '<tspan font-family="mono">RUNBOOK.md</tspan> &quot;Lead and sidekick&quot;, see '
                'pre<tspan font-family="mono">fix.md</tspan> &quot;Sec&quot;</tspan></text>\n'
                '<text>plans/x.md &quot;Gaps&quot;</text></svg>')
        found = pointers(self.SOURCE, page_text(page))
        self.assertEqual([(p.line, p.path, p.title) for p in found],
                         [(1, "AGENTS.md", "Conduct"), (1, "RUNBOOK.md", "Lead and sidekick"),
                          (1, "prefix.md", "Sec"), (2, "plans/x.md", "Gaps")])

    def test_a_relative_target_must_exist_but_a_url_need_not(self) -> None:
        page = (
            '<link href="maintainer.css"><a href="#q1">'
            '<a href="https://example.org/a">\n<a href="../prototypes/index.html#save_editor?a=1">'
            '\n<img src="gone.png">'
        )
        self.assertEqual(
            page_problems(self.root, self.SOURCE, page),
            ["docs/maintainer/roadmap.html:2: `../prototypes/index.html` names no file",
             "docs/maintainer/roadmap.html:3: `gone.png` names no file"],
        )

    def test_a_pointer_names_a_page_by_its_headings(self) -> None:
        page = '<h2>Timeline</h2>\n<h3>title.log and <code>chants</code></h3>\n'
        (self.root / self.SOURCE).write_text(page, encoding="utf-8")
        plan = 'see `docs/maintainer/roadmap.html` "title.log and chants", "Timeline"'
        self.assertEqual(problems(self.root, pointers("docs/plans/music_player.md", plan)), [])
        self.assertEqual(
            problems(self.root, pointers("docs/WORKLOG.md", '`maintainer/roadmap.html` "Chaoshorn"')),
            ['docs/WORKLOG.md:1: docs/maintainer/roadmap.html has no "Chaoshorn"'],
        )


if __name__ == "__main__":
    unittest.main()
