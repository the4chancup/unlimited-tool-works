"""Tests of `stale_mentions.py`: `python scripts/review/stale_mentions_test.py`."""

import contextlib
import io
import os
import re
import subprocess
import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))

import stale_mentions  # noqa: E402
from repo_case import RepoCase, git  # noqa: E402


class StaleMentions(RepoCase):
    """Each test runs `main` with its output captured (one test runs the
    script as a process instead)."""

    def run_main(self, *args: str) -> tuple[int, str]:
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = stale_mentions.main(["stale_mentions.py", *args])
        return code, out.getvalue() + err.getvalue()

    def test_a_backticked_span_held_elsewhere_is_listed(self):
        # `new_format` leaves old.py's comment but keep.rs still says it; the
        # two-character span `xy` stays out (three is the floor).
        base = self.commit({
            "old.py": "# the `new_format` lands\n# the `xy` flag\n",
            "keep.rs": "// new_format still\n// xy still\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`new_format`\n"
                         "  keep.rs:1: // new_format still\n"
                         "1 mention still stands\n")

    def test_a_path_token_held_elsewhere_is_listed_bare(self):
        # `x.toml` makes `.toml` a tracked extension; without it no token is
        # a path.
        base = self.commit({
            "old.py": 'path = ROOT / "x" / "notes.toml"\n',
            "keep.md": "see notes.toml here\n",
            "x.toml": "a = 1\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "notes.toml\n"
                         "  keep.md:1: see notes.toml here\n"
                         "1 mention still stands\n")

    def test_a_code_lines_paths_need_a_slash_quotes_or_backticks(self):
        # `self.locked` carves no `self.lock` (a token ends before a word
        # character and starts after one). On a code line a token counts
        # only with a `/`, inside quotes (`"` in .rs, `'`/`"` elsewhere) or
        # backticks: `self.lock()`, `args.json` and `'x.lock'` (a char, in
        # .rs) go. The kept file's last line would list any of them.
        base = self.commit({
            "old.py": (
                's = "self.locked"\n'
                "state = self.lock()\n"
                "data = load(args.json)\n"
                'cfg = "mutants.local.toml"\n'
                "x = 1  # fix scripts/x.py\n"
                "y = 2  # fix `x.json file`\n"
                "z = 'pic.bmp'\n"
            ),
            "old.rs": 'let d = "notes.toml";\nlet c = \'x.lock\';\n',
            "keep.md": (
                "uses mutants.local.toml daily\n"
                "names `x.json` file\n"
                "run scripts/x.py now\n"
                "pic.bmp named\n"
                "see notes.toml\n"
                "self.lock args.json self.locked x.lock stay\n"
            ),
            "Cargo.lock": "",
            "cfg.json": "{}",
            "x.toml": "a = 1\n",
            "img/pic.bmp": "\x00",
        })
        self.write("old.py", "")
        self.write("old.rs", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "mutants.local.toml\n"
                         "  keep.md:1: uses mutants.local.toml daily\n"
                         "scripts/x.py\n"
                         "  keep.md:3: run scripts/x.py now\n"
                         "x.json\n"
                         "  keep.md:2: names `x.json` file\n"
                         "pic.bmp\n"
                         "  keep.md:4: pic.bmp named\n"
                         "notes.toml\n"
                         "  keep.md:5: see notes.toml\n"
                         "5 mentions still stand\n")

    def test_a_comment_lines_words_reach_prose_elsewhere(self):
        # `//` is a comment, `#[...]` an attribute: the line of it is code
        # and yields no phrase, so "cfg all feature x" is never extracted.
        base = self.commit({
            "old.rs": (
                "// the queue holds each job\n"
                "#[cfg(all(feature = \"x\", feature = \"y\"))]\n"
                "fn f() {}\n"
            ),
            "keep.py": "# the queue holds each job\nbathe queue holds each job\n",
            "junk.md": "cfg all feature x\n",
        })
        self.write("old.rs", "fn f() {}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        # `bathe` gives "the queue holds each" no hit (a letter bounds it).
        # keep.py:2 shares four words, not five, with the source line, so
        # "queue holds each job" keeps only the keep.py:1 hit — the same list
        # the first phrase got, so they print under one header.
        self.assertEqual(out,
                         "\"the queue holds each\"\n"
                         "  keep.py:1: # the queue holds each job\n"
                         "1 mention still stands\n")

    def test_a_docstring_lines_words_reach_prose_elsewhere(self):
        # The docstring is gone from the working copy: its lines are prose
        # because they are docstring lines at <base>.
        base = self.commit({
            "old.py": (
                "def f():\n"
                '    """keeps the whole thing warm for later\n'
                "    \"\"\"\n"
                "    return 1\n"
            ),
            # Five shared words: one fewer and the hit is not listed.
            "keep.md": "the whole thing warm for later\n",
        })
        self.write("old.py", "def f():\n    return 2\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the whole thing warm\"\n"
                         "  keep.md:1: the whole thing warm for later\n"
                         "1 mention still stands\n")

    def test_a_function_name_s_words_reach_a_prose_line(self):
        # `def` and `fn` lines give their name's words: `drop_the_empty_teams`
        # yields "drop the empty teams", which keep.rs still states.
        base = self.commit({
            "old.py": "def drop_the_empty_teams(self):\n    pass\n",
            "old.rs": "fn take_the_long_path() {}\n",
            "keep.rs": ("// we drop the empty teams\n"
                        "// we take the long path\n"
                        "// def drop the empty\n"),
        })
        self.write("old.py", "")
        self.write("old.rs", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"drop the empty teams\"\n"
                         "  keep.rs:1: // we drop the empty teams\n"
                         "\"take the long path\"\n"
                         "  keep.rs:2: // we take the long path\n"
                         "2 mentions still stand\n")

    def test_a_phrase_reaches_an_underscored_test_name(self):
        # A non-word run reads the `_` of `test_its_place_in_the_listing` as
        # a word break; "logs its place in" finds nothing and is left out.
        # The two listed phrases share the one hit, so they print under one
        # header.
        base = self.commit({
            "old.py": "# logs its place in the listing\nx = 1\n",
            "keep.py": "def test_its_place_in_the_listing():\n    pass\n",
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"its place in the\"\n"
                         "  keep.py:1: def test_its_place_in_the_listing():\n"
                         "1 mention still stands\n")

    def test_a_markdown_lines_words_are_prose(self):
        base = self.commit({
            "old.md": "the setting was renamed twice\n",
            "keep.py": "# the setting was renamed twice\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the setting was renamed\"\n"
                         "  keep.py:1: # the setting was renamed twice\n"
                         "1 mention still stands\n")

    def test_a_mention_the_added_lines_restate_is_dropped(self):
        # The phrase moves lower in a.py and the span into b.py: the copy
        # each keeps elsewhere is not enough to list either.
        base = self.commit({
            "a.py": "# the cache stays warm\n# flag keeps `old_opt`\nx = 1\n",
            "b.py": "y = 2\n",
            "keep.md": "the cache stays warm\nold_opt\n",
        })
        self.write("a.py", "x = 1\n# the cache stays warm\n")
        self.write("b.py", "y = 2\nuses old_opt still\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_hit_on_a_line_the_diff_added_is_not_listed(self):
        # b.py's added line states the span in other case: a restatement is
        # case-exact for spans, so `NPROC` does not drop the mention; the hit
        # that line still gives (-i) is the diff's own and stays out, while
        # keep.rs's `NPROC` is the hit -i is for.
        base = self.commit({
            "a.py": "# flag `nproc` gone\nx = 1\n",
            "b.py": "y = 2\n",
            "keep.rs": "let cores = NPROC;\n",
        })
        self.write("a.py", "x = 1\n")
        self.write("b.py", "y = 2\nuses NPROC\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`nproc`\n"
                         "  keep.rs:1: let cores = NPROC;\n"
                         "1 mention still stands\n")

    def test_twenty_hits_list_but_more_print_only_the_count(self):
        base = self.commit({
            "old.py": "# the rare phrase tag\n# the other rare tag\nx = 1\n",
            "keep.md": "".join(
                [f"the rare phrase tag {i}\n" for i in range(20)]
                + [f"the other rare tag {i}\n" for i in range(21)]
            ),
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the rare phrase tag\"\n"
                         + "".join(f"  keep.md:{i + 1}: the rare phrase tag {i}\n"
                                   for i in range(20))
                         + "\"the other rare tag\"\n"
                         "  21 hits\n"
                         "2 mentions still stand\n")

    def test_a_code_line_yields_no_phrase(self):
        # A call's name words are not prose: the other file's statement is
        # left alone, and nothing is a mention.
        base = self.commit({
            "old.py": "x = compute_the_total_score_now(y)\n",
            "keep.md": "x compute the total score now\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_mention_two_removed_lines_share_is_kept_once(self):
        base = self.commit({
            "old.py": "# the rare phrase tag\n# the rare phrase tag\nx = 1\n",
            "keep.md": "the rare phrase tag\n",
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the rare phrase tag\"\n"
                         "  keep.md:1: the rare phrase tag\n"
                         "1 mention still stands\n")

    def test_the_script_as_a_process_prints_each_line_as_utf8(self):
        # `main` reconfigures stdout to UTF-8: a pipe defaults to the
        # locale's encoding (cp1252 here), where `⚠` cannot print.
        base = self.commit({
            "old.py": "# keeps `⚠ mode` on\nx = 1\n",
            "keep.md": "the `⚠ mode` stays\n",
        })
        self.write("old.py", "x = 1\n")
        env = dict(os.environ, PYTHONIOENCODING="cp1252", PYTHONUTF8="0")
        script = str(Path(stale_mentions.__file__).resolve())
        run = subprocess.run([sys.executable, script, base], cwd=self.repo,
                             capture_output=True, env=env)
        self.assertEqual(run.returncode, 0)
        self.assertEqual(run.stdout.decode("utf-8"),
                         "`⚠ mode`\n"
                         "  keep.md:1: the `⚠ mode` stays\n"
                         "1 mention still stands\n")
        bad = subprocess.run([sys.executable, script], cwd=self.repo,
                             capture_output=True, env=env)
        self.assertEqual(bad.returncode, 1)

    def test_a_base_that_does_not_resolve_is_gits_error(self):
        self.commit({"t.py": "x = 1\n"})
        code, out = self.run_main("refs/none", str(self.repo))
        self.assertEqual(code, 1)
        self.assertIn("refs/none", out)

    def test_a_word_keeps_its_apostrophe_and_its_digits(self):
        # `job's` is one word and `2` a word, so the phrases are built of
        # `the job's folder holds 2 saves`: `job` `s` `folder` would hit a
        # `job_s` and dropping `2` loses the fact.
        base = self.commit({
            "old.md": "the job's folder holds 2 saves\n",
            "keep.md": "the job's folder holds 2 saves now\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the job's folder holds\"\n"
                         "  keep.md:1: the job's folder holds 2 saves now\n"
                         "1 mention still stands\n")
        # The same hit list under each header would hide a dropped `2`:
        # the extraction is asserted directly too.
        path_re = stale_mentions.tracked_extensions(str(self.repo))
        self.assertIn(
            ("phrase", "folder holds 2 saves"),
            stale_mentions.line_mentions(
                "old.md", "the job's folder holds 2 saves", True, path_re))

    def test_a_phrase_restated_in_other_case_or_rewrapped_is_dropped(self):
        # b.py's two added lines are consecutive, so their comment-marked
        # text is joined: `the cache stays warm` crosses the break, and a
        # phrase restates without case. The kept copy changes nothing.
        base = self.commit({
            "old.md": "The Cache Stays Warm While It Runs\n",
            "b.py": "y = 2\n",
            "keep.md": "the cache stays warm while it runs\n",
        })
        self.write("old.md", "gone\n")
        self.write("b.py", "y = 2\n# THE CACHE STAYS\n# warm while it runs\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_path_tokens_extension_comes_from_the_tracked_files(self):
        # `.cmd` is a path extension because `x/runner.cmd` is tracked;
        # `.qq` is not, so `x/nope.qq` gives no mention.
        base = self.commit({
            "old.py": 'RUNNER = "scripts/gates/test_runner.cmd"\n'
                      'GONE = "x/nope.qq"\n',
            "x/runner.cmd": "echo hi\n",
            "keep.md": "run scripts/gates/test_runner.cmd now\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "scripts/gates/test_runner.cmd\n"
                         "  keep.md:1: run scripts/gates/test_runner.cmd now\n"
                         "1 mention still stands\n")

    def test_a_definition_line_gives_a_name_mention(self):
        # A class, struct, enum, trait, type alias or upper-case constant
        # line mentions the name, searched as an identifier: `RepoCases` is
        # not `RepoCase`.
        base = self.commit({
            "old.py": "class RepoCase(unittest.TestCase):\n    pass\n",
            "old.rs": "pub(crate) struct Mutant {\n    name: String,\n}\n"
                      "const MAX_HITS: usize = 20;\n"
                      "enum Kind {\n    A,\n}\n"
                      "trait Named {}\n"
                      "type Alias = u32;\n"
                      "static LIMIT: &str = \"x\";\n",
            "keep.md": "RepoCase Mutant MAX_HITS Kind Named Alias LIMIT"
                       " RepoCases\n",
        })
        self.write("old.py", "")
        self.write("old.rs", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        keep_hit = "  keep.md:1: RepoCase Mutant MAX_HITS Kind Named Alias" \
                   " LIMIT RepoCases\n"
        self.assertEqual(out,
                         "`RepoCase`\n" + keep_hit
                         + "`Mutant`\n" + keep_hit
                         + "`MAX_HITS`\n" + keep_hit
                         + "`Kind`\n" + keep_hit
                         + "`Named`\n" + keep_hit
                         + "`Alias`\n" + keep_hit
                         + "`LIMIT`\n" + keep_hit
                         + "7 mentions still stand\n")

    def test_a_prose_line_starting_with_a_type_keyword_gives_no_name(self):
        # A wrapped Markdown line starting "class of" defines no `of`, which
        # the kept file would hit.
        base = self.commit({
            "old.md": "class of failure stays\n",
            "keep.md": "a list of things\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_frozen_files_added_line_restates_nothing(self):
        # The decision entry quoting the old wording keeps no other text
        # current, so the kept file still lists.
        base = self.commit({
            "old.md": "the phrase moves out today\n",
            "docs/DECISIONS.md": "- an entry\n",
            "keep.md": "the phrase moves out today\n",
        })
        self.write("old.md", "gone\n")
        self.write("docs/DECISIONS.md",
                   "- an entry\n- the phrase moves out today\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the phrase moves out\"\n"
                         "  keep.md:1: the phrase moves out today\n"
                         "1 mention still stands\n")

    def test_a_literal_mentions_ends_are_bounded(self):
        # `nproc` ending in a word character is not a mention inside an
        # identifier that holds it on either side (`OpenProcess`), before it
        # (`xnproc`) or after it (`nprocx`).
        base = self.commit({
            "old.py": "# flag `nproc` gone\nx = 1\n",
            "keep.rs": "let p = OpenProcess();\nlet q = xnproc;\n"
                       "let r = nprocx();\nlet cores = nproc;\n",
        })
        self.write("old.py", "x = 1\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`nproc`\n"
                         "  keep.rs:4: let cores = nproc;\n"
                         "1 mention still stands\n")

    def test_a_commit_hash_span_gives_no_mention(self):
        # `d4ab604b` is 7-40 lowercase hex: a commit hash another historical
        # reference to is no stale fact. The phrases still list, under one
        # header since their hits are the same.
        base = self.commit({
            "old.md": "- collapsed `d4ab604b` did the thing\n",
            "keep.md": "collapsed d4ab604b did the thing too\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"collapsed d4ab604b did the\"\n"
                         "  keep.md:1: collapsed d4ab604b did the thing too\n"
                         "1 mention still stands\n")

    def test_frozen_files_are_neither_searched_nor_read(self):
        # A frozen file's removed line gives no mention (it is not read),
        # its move no path mention, and a generated file's copy of the
        # phrase is no hit (not searched): all stay out of the list.
        base = self.commit({
            "docs/DECISIONS.md": "- picked `frozen_opt` for it\n"
                                 "the frozen phrase lives on\n",
            "docs/LOG.md": "an entry\n",
            "docs/maintainer/inbox.html": "<p>the frozen phrase lives on</p>\n",
            "old.md": "the frozen phrase lives on\n",
            "keep.md": "frozen_opt\ndocs/LOG.md named\n",
        })
        self.write("docs/DECISIONS.md", "the frozen phrase lives on\n")
        self.write("old.md", "gone\n")
        (self.repo / "docs" / "LOG.md").rename(
            self.repo / "docs" / "LOG2.md")
        git(self.repo, "add", "-A")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_all_mentions_go_to_one_grep(self):
        # Two mentions still cost one whole-tree search: every pattern goes
        # to a single `git grep -f` whose hits are attributed in Python.
        base = self.commit({
            "old.py": "# flag `one_opt`\n# flag `two_opt`\nx = 1\n",
            "keep.md": "one_opt two_opt\n",
        })
        self.write("old.py", "x = 1\n")
        calls = []
        real_run = subprocess.run

        def counting(*args, **kwargs):
            calls.append(args[0])
            return real_run(*args, **kwargs)

        with mock.patch.object(stale_mentions.subprocess, "run", counting):
            code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`one_opt`\n"
                         "  keep.md:1: one_opt two_opt\n"
                         "`two_opt`\n"
                         "  keep.md:1: one_opt two_opt\n"
                         "2 mentions still stand\n")
        greps = [command for command in calls if "grep" in command]
        self.assertEqual(len(greps), 1)
        for flag in ("-n", "-I", "-i", "-P", "-f"):
            self.assertIn(flag, greps[0])

    def test_a_phrase_hit_shares_five_words_with_its_source(self):
        # The first kept line matches the phrase but shares only four
        # consecutive words with the removed line; the second shares five
        # and lists — under one header, since each phrase keeps the same
        # hit. The third shares five but embeds "the quick" inside the word
        # `xthe`, so the phrase's end bounds keep it out.
        base = self.commit({
            "old.md": "the quick brown fox jumps high over fences\n",
            "keep.md": "the quick brown fox\n",
            "keep2.md": "the quick brown fox jumps high\n",
            "keep3.md": "xthe quick brown fox jumps high\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the quick brown fox\"\n"
                         "  keep2.md:1: the quick brown fox jumps high\n"
                         "\"quick brown fox jumps\"\n"
                         "  keep2.md:1: the quick brown fox jumps high\n"
                         "  keep3.md:1: xthe quick brown fox jumps high\n"
                         "2 mentions still stand\n")

    def test_a_phrases_word_check_reads_every_source_line(self):
        # `alpha beta gamma delta` comes from both removed lines; a hit
        # sharing five words with only the second still lists.
        base = self.commit({
            "old.md": "rare alpha beta gamma delta\n"
                      "alpha beta gamma delta epsilon\n",
            "keep.md": "alpha beta gamma delta epsilon\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"alpha beta gamma delta\"\n"
                         "  keep.md:1: alpha beta gamma delta epsilon\n"
                         "\"beta gamma delta epsilon\"\n"
                         "  keep.md:1: alpha beta gamma delta epsilon\n"
                         "2 mentions still stand\n")

    def test_mentions_of_one_line_with_equal_hits_print_once(self):
        # Both spans of the one removed line keep the same hit, so the
        # second prints under the first's header and counts as one.
        base = self.commit({
            "old.md": "see `opt_one` and `opt_two` gone\n",
            "keep.md": "opt_one opt_two\n",
        })
        self.write("old.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`opt_one`\n"
                         "  keep.md:1: opt_one opt_two\n"
                         "1 mention still stands\n")

    def test_added_line_hits_are_dropped_before_the_cap(self):
        # `tok` has MAX_HITS + 1 hits but two are the diff's own added
        # lines: the nineteen left all list. `tok2` leaves twenty-one, so
        # twenty print and the rest count. The added lines hold the
        # mentions in other case (-i still hits them; a restatement is
        # case-exact for spans, so neither mention is dropped).
        base = self.commit({
            "old.py": "# `tok` `tok2` flags\nx = 1\n",
            "keep.md": "".join(
                [f"tok a{i}\n" for i in range(19)]
                + [f"tok2 b{i}\n" for i in range(21)]
            ),
        })
        self.write("old.py", "x = 1\n")
        self.write("keep.md", "".join(
            [f"tok a{i}\n" for i in range(19)]
            + [f"tok2 b{i}\n" for i in range(21)]
            + ["TOK c\n", "TOK c\n", "TOK2 c\n", "TOK2 c\n"]
        ))
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`tok`\n"
                         + "".join(f"  keep.md:{i + 1}: tok a{i}\n"
                                   for i in range(19))
                         + "`tok2`\n"
                         + "".join(f"  keep.md:{i + 20}: tok2 b{i}\n"
                                   for i in range(20))
                         + "  and 1 more\n"
                         "2 mentions still stand\n")

    def test_every_mention_of_a_real_line_matches_it(self):
        # Each line is copied verbatim from the real repository, and is not
        # read from it, so an edit of the file leaves the test alone; every
        # mention extracted from it must match the
        # line it came from — its search pattern, and its restatement check
        # with the line given as an added one, unwrapped and wrapped after
        # its second whitespace-separated word.
        root = Path(stale_mentions.__file__).resolve().parents[2]
        path_re = stale_mentions.tracked_extensions(str(root))
        self.assertIsNotNone(path_re)
        lines = [
            ("docs/RUNBOOK.md", True,
             "The baseline is a cold build in a fresh copy of the tree,"
             " about a minute, and the mean"),
            ("docs/spec/kit_config_editor.md", True,
             "with it.) But PES 2021 stock data carries both on model 160"
             " as well (32 configs), so"),
            ("docs/DECISIONS.md", True,
             "The run's layout is the same on every version: its known"
             " fields sit at the same offsets, Team"),
            ("docs/CONTRIBUTING.md", True,
             "`scripts/gates/test_runner.cmd` (`.cargo/config.toml`"
             " `runner`), which caps each process at 6 GB with"),
            ("scripts/review/repo_case.py", False,
             "class RepoCase(unittest.TestCase):"),
            ("crates/dev/extra_mutants/src/scan.rs", False,
             "pub(crate) struct Mutant {"),
        ]
        for path, prose, line in lines:
            with self.subTest(path=path):
                mentions = stale_mentions.line_mentions(
                    path, line, prose, path_re)
                self.assertTrue(mentions)
                second = re.match(r"\S+\s+\S+", line).end()
                wrapped = line[:second] + "\n" + line[second:]
                for kind, mention in mentions:
                    found_re = re.compile(
                        stale_mentions.pattern_of(kind, mention), re.IGNORECASE)
                    self.assertRegex(line, found_re)
                    restate_re = (
                        found_re if kind == "phrase"
                        else re.compile(stale_mentions.pattern_of(kind, mention))
                    )
                    self.assertRegex(line, restate_re)
                    self.assertRegex(wrapped, restate_re)

    def test_every_tracked_text_kind_is_declared(self):
        # `git ls-files --eol -z` in the repository names each tracked
        # file's kind in the index column; every text file's suffix (or
        # name, for one with none) must be a key of `KINDS`.
        root = Path(stale_mentions.__file__).resolve().parents[2]
        out = subprocess.run(
            ["git", "ls-files", "--eol", "-z"], cwd=root,
            capture_output=True, check=True,
        ).stdout.decode("utf-8")
        missing = set()
        for row in out.split("\0"):
            if not row.strip() or row.split()[0] == "i/-text":
                continue
            name = row.split("\t")[-1]
            key = Path(name).suffix or Path(name).name
            if key not in stale_mentions.KINDS:
                missing.add(key)
        self.assertFalse(missing, f"no kind for {sorted(missing)}")
        self.assertEqual(stale_mentions.kind_of("x/justfile"), "code")

    def test_a_removed_line_of_an_undeclared_kind_ends_the_run(self):
        base = self.commit({
            "old.foo": "the rare phrase tag\n",
            "keep.md": "the rare phrase tag\n",
        })
        self.write("old.foo", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 1)
        self.assertIn(
            "stale_mentions.py: old.foo: no kind for .foo: add it to KINDS",
            out)

    def test_an_html_pages_prose_gives_phrases_and_code_spans(self):
        # A `docs/web` page's prose counts (`.html` is a prose kind outside
        # `docs/prototypes/`): its tags are blanked before its words are
        # read and a `<code>…</code>` span is a span mention.
        base = self.commit({
            "docs/web/page.html": (
                "<p>the cache stays warm while it runs all day</p>\n"
                "<p>run <code>x_y_z</code> today</p>\n"
                "<p>try <code>d4ab604</code> today</p>\n"
            ),
            "keep.md": (
                "the cache stays warm while it runs all day\n"
                "x_y_z\n"
                "d4ab604\n"
            ),
        })
        self.write("docs/web/page.html", "<p>gone</p>\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the cache stays warm\"\n"
                         "  keep.md:1: the cache stays warm while it runs"
                         " all day\n"
                         "`x_y_z`\n"
                         "  keep.md:2: x_y_z\n"
                         "2 mentions still stand\n")
        self.assertEqual(
            stale_mentions.line_words(
                "docs/web/page.html", "<p>the <em>cache</em> stays</p>",
                True),
            ["the", "cache", "stays"])

    def test_a_prototypes_page_is_code(self):
        # Only the `.html` pages of `docs/prototypes/` are code: a
        # Markdown file beside them keeps its phrases.
        base = self.commit({
            "docs/prototypes/page.html": (
                "<p>the prototypes page holds a different sentence</p>\n"
                "<p>run <code>z_z_z</code> today</p>\n"
            ),
            "docs/prototypes/notes.md":
                "the cache stays warm while it runs all day\n",
            "keep.md": (
                "the cache stays warm while it runs all day\n"
                "z_z_z\n"
                "the prototypes page holds a different sentence\n"
            ),
        })
        self.write("docs/prototypes/page.html", "gone\n")
        self.write("docs/prototypes/notes.md", "gone\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "\"the cache stays warm\"\n"
                         "  keep.md:1: the cache stays warm while it runs"
                         " all day\n"
                         "1 mention still stands\n")

    def test_a_name_mentions_hits_match_in_exact_case(self):
        # `TIMEOUT` is an identifier: prose's `timeout` is no use of it,
        # while another `TIMEOUT` is. The grep stays `-i`; attribution is
        # exact for names.
        base = self.commit({
            "old.py": "TIMEOUT = 30\n",
            "keep.md": "the timeout for it\nTIMEOUT stays\n",
        })
        self.write("old.py", "")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`TIMEOUT`\n"
                         "  keep.md:2: TIMEOUT stays\n"
                         "1 mention still stands\n")

    def test_a_function_lines_name_is_a_name_mention(self):
        # `snapshot_source` is two words: no phrase comes of it, but a
        # `def`/`fn` line's name is a name mention beside the phrases.
        base = self.commit({
            "old.py": "def snapshot_source(tree):\n    return tree\n",
            "old.rs": "fn snapshot_source() {}\n",
            "keep.md": "`snapshot_source` is still named\n",
        })
        self.write("old.py", "def tree_snapshot(tree):\n    return tree\n")
        self.write("old.rs", "fn tree_snapshot() {}\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "`snapshot_source`\n"
                         "  keep.md:1: `snapshot_source` is still named\n"
                         "1 mention still stands\n")

    def test_a_def_line_keeping_its_name_lists_nothing(self):
        base = self.commit({
            "old.py": "def snapshot_source(tree):\n    return tree\n",
            "keep.md": "`snapshot_source` is still named\n",
        })
        self.write("old.py",
                   "def snapshot_source(tree, extra):\n    return tree\n")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_moved_files_old_path_is_a_mention(self):
        # `scripts/x.py` moves to `scripts/y.py`: the diff's `rename from`
        # line makes the old path a mention.
        base = self.commit({
            "scripts/x.py": "print('x')\n",
            "keep.md": "scripts/x.py is still named\n",
        })
        (self.repo / "scripts" / "x.py").rename(
            self.repo / "scripts" / "y.py")
        git(self.repo, "add", "-A")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "scripts/x.py\n"
                         "  keep.md:1: scripts/x.py is still named\n"
                         "1 mention still stands\n")

    def test_a_move_rewriting_the_reference_lists_nothing(self):
        base = self.commit({
            "scripts/x.py": "print('x')\n",
            "keep.md": "scripts/x.py is still named\n",
        })
        (self.repo / "scripts" / "x.py").rename(
            self.repo / "scripts" / "y.py")
        self.write("keep.md", "scripts/y.py is still named\n")
        git(self.repo, "add", "-A")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out, "no mention still stands\n")

    def test_a_deleted_files_old_path_is_a_mention(self):
        # `del.txt` goes (`--- a/` over `+++ /dev/null`) and `img/pic.bmp`,
        # the tree's only `.bmp` (`Binary files ... and /dev/null differ`):
        # the path mention is the diff header's, not the extension list's.
        base = self.commit({
            "del.txt": "some text\n",
            "img/pic.bmp": "\x00\xff",
            "keep.md": "del.txt is still named\nimg/pic.bmp is still named\n",
        })
        (self.repo / "del.txt").unlink()
        (self.repo / "img" / "pic.bmp").unlink()
        git(self.repo, "add", "-A")
        code, out = self.run_main(base, str(self.repo))
        self.assertEqual(code, 0)
        self.assertEqual(out,
                         "del.txt\n"
                         "  keep.md:1: del.txt is still named\n"
                         "img/pic.bmp\n"
                         "  keep.md:2: img/pic.bmp is still named\n"
                         "2 mentions still stand\n")

    def test_a_wrong_argument_count_prints_the_usage(self):
        for args in ((), ("a", "b", "c")):
            with self.subTest(args=args):
                code, out = self.run_main(*args)
                self.assertEqual(code, 1)
                self.assertIn("usage: stale_mentions.py <base> [<tree>]", out)


if __name__ == "__main__":
    unittest.main()
