"""Tests for commit.py: `-a` and the files git does not track, the worklog check, and the
roadmap page each worklog commit carries."""

import os
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent / "pages"))
from roadmap_test import wl  # noqa: E402

SCRIPT = Path(__file__).with_name("commit.py")
ROADMAP = Path(__file__).parent / "pages" / "roadmap.py"
INBOX = Path(__file__).parent / "pages" / "inbox.py"
DEV_CYCLE = Path(__file__).parent / "pages" / "dev_cycle_map.py"
sys.path.insert(0, str(SCRIPT.parent))
from commit import ISOLATION, PAGES, PINNED, WINDOWS_SCAN, personal_matches  # noqa: E402
from wsl_tests import RUNNING_NAME  # noqa: E402 (on the path `commit` set)

GENERATED = {page for page, *_ in PAGES}
# Two of the fixture's steps set running, one by each side of a merge.
RUNNING_A = ("[ ] **A**", "[~] **A**")
RUNNING_D = ("[ ] **D**", "[~] **D**")
# The "### Now" line naming both, as the roadmap's check asks of a step turned running; it
# stands in the base, so neither side's edit touches it.
NOW_NAMING = "`A` and `D` in flight."


def git(repo: Path, *args: str) -> str:
    return subprocess.run(
        ["git", *args], cwd=repo, capture_output=True, text=True, check=True
    ).stdout


class CommitAll(unittest.TestCase):
    def setUp(self) -> None:
        self.dir = tempfile.TemporaryDirectory()
        self.repo = Path(self.dir.name)
        git(self.repo, "init", "-q")
        git(self.repo, "config", "user.name", "test")
        git(self.repo, "config", "user.email", "test@example.invalid")
        (self.repo / ".gitignore").write_text("scratch/\n", encoding="utf-8")
        (self.repo / "notes.txt").write_text("one\n", encoding="utf-8")
        # Any script's commit runs the mutation tests' isolation check: a stub that passes, which
        # the tests of that check and of the Windows-only scan replace.
        mutation = self.repo / "scripts" / "mutation"
        mutation.mkdir(parents=True)
        (mutation / "mutants_test.py").write_text("", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): start")
        self.message = self.repo / "scratch" / "MSG"
        self.message.parent.mkdir()
        self.message.write_text("chore(test): change the notes\n", encoding="utf-8")
        # Older than commit.py's bar for a message written by the command committing it.
        old = time.time() - 60
        os.utime(self.message, (old, old))
        (self.repo / "notes.txt").write_text("two\n", encoding="utf-8")

    def tearDown(self) -> None:
        self.dir.cleanup()

    def commit_all(self, *args: str) -> subprocess.CompletedProcess[str]:
        return subprocess.run(
            [sys.executable, str(SCRIPT), str(self.message), *(args or ("-a",))],
            cwd=self.repo, capture_output=True, text=True,
        )

    def test_an_untracked_file_stops_the_commit_and_is_named(self) -> None:
        (self.repo / "design.txt").write_text("new\n", encoding="utf-8")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.commit_all()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("design.txt", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def mark_wsl_run(self, pid: int, tree: Path | None = None) -> None:
        """The file a `just test-wsl` run keeps in the tree it reads (the fixture's own unless
        `tree` names a linked one), naming `pid`; ignored, as the repository's `.tmp/` is."""
        (self.repo / ".git" / "info" / "exclude").write_text(".tmp/\n", encoding="utf-8")
        marker = (tree or self.repo) / RUNNING_NAME
        marker.parent.mkdir()
        marker.write_text(f"{pid}\n", encoding="utf-8")

    def test_a_running_test_wsl_run_stops_a_commit_and_a_merge(self) -> None:
        git(self.repo, "checkout", "-q", "-b", "side")
        git(self.repo, "commit", "-q", "-am", "chore(test): the side's notes")
        # A clean tree, so that only the run's mark can stop the merge.
        git(self.repo, "checkout", "-q", "-")
        head = git(self.repo, "rev-parse", "HEAD")
        self.mark_wsl_run(os.getpid())
        merge = subprocess.run(
            [sys.executable, str(SCRIPT), "--merge", "side", str(self.message)],
            cwd=self.repo, capture_output=True, text=True,
        )
        self.assertEqual(merge.returncode, 1, merge.stdout + merge.stderr)
        self.assertIn(f"`just test-wsl` run (pid {os.getpid()})", merge.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)
        (self.repo / "notes.txt").write_text("three\n", encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn(f"`just test-wsl` run (pid {os.getpid()})", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_killed_test_wsl_run_s_file_lets_the_commit_through(self) -> None:
        ended = subprocess.run([sys.executable, "-c", "import os; print(os.getpid())"],
                               capture_output=True, text=True, check=True)
        self.mark_wsl_run(int(ended.stdout))
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_a_test_wsl_run_stops_commits_in_its_own_tree_only(self) -> None:
        # A linked tree has its own HEAD: a run reading it stops `--in` it from elsewhere and a
        # start in its subfolder, and lets a commit in the main tree through.
        outside = tempfile.TemporaryDirectory()
        self.addCleanup(outside.cleanup)
        tree = Path(outside.name) / "linked"
        git(self.repo, "worktree", "add", "-q", "-b", "linked", str(tree))
        (tree / "sub").mkdir()
        (tree / "notes.txt").write_text("linked\n", encoding="utf-8")
        self.mark_wsl_run(os.getpid(), tree)
        head = git(tree, "rev-parse", "HEAD")
        mark = Path(git(tree, "rev-parse", "--show-toplevel").strip()) / RUNNING_NAME
        for cwd, place in ((self.repo, ["--in", str(tree)]), (tree / "sub", [])):
            run = subprocess.run(
                [sys.executable, str(SCRIPT), *place, str(self.message), "-a"],
                cwd=cwd, capture_output=True, text=True,
            )
            self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
            self.assertIn(f"delete {mark})", run.stdout)
            self.assertEqual(git(tree, "rev-parse", "HEAD"), head)
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_an_ignored_file_lets_the_commit_through(self) -> None:
        (self.repo / "scratch" / "notes.log").write_text("log\n", encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def test_a_staged_new_file_goes_into_the_commit(self) -> None:
        (self.repo / "design.txt").write_text("new\n", encoding="utf-8")
        git(self.repo, "add", "design.txt")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual(sorted(files), ["design.txt", "notes.txt"])

    def commit_in(self, *args: str) -> subprocess.CompletedProcess[str]:
        """`--in` the fixture's tree, started elsewhere, committing its index (or `args`)."""
        with tempfile.TemporaryDirectory() as elsewhere:
            return subprocess.run(
                [sys.executable, str(SCRIPT), "--in", str(self.repo), str(self.message), *args],
                cwd=elsewhere, capture_output=True, text=True)

    def test_a_commit_in_a_worktree_leaving_an_edit_unstaged_is_refused(self) -> None:
        # The edit made after the worktree's `git add -A`: notes.txt staged, then changed again.
        git(self.repo, "add", "notes.txt")
        (self.repo / "notes.txt").write_text("three\n", encoding="utf-8")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.commit_in()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("leaves out notes.txt", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_commit_in_a_worktree_leaving_a_new_file_out_is_refused(self) -> None:
        git(self.repo, "add", "notes.txt")
        (self.repo / "design.txt").write_text("new\n", encoding="utf-8")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.commit_in()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("leaves out design.txt", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_commit_in_a_worktree_staged_whole_goes_through(self) -> None:
        (self.repo / "design.txt").write_text("new\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        run = self.commit_in()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual(sorted(files), ["design.txt", "notes.txt"])

    def test_a_commit_of_the_index_in_its_own_tree_may_leave_an_edit_out(self) -> None:
        # A partial commit in the main tree is sometimes meant: named after it, never refused.
        (self.repo / "design.txt").write_text("new\n", encoding="utf-8")
        git(self.repo, "add", "design.txt")
        run = subprocess.run([sys.executable, str(SCRIPT), str(self.message)],
                             cwd=self.repo, capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("left out, changed but not staged: notes.txt", run.stdout)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual(files, ["design.txt"])

    def commit_help(self) -> None:
        """Passing stubs of the gates a help topic's commit runs (the pointer gate for the
        `.md`, the doc-readers gate for `help.js` under `docs/`, the drafts bundler's test),
        a help topic and the drafts' copy of the help, committed."""
        for stub in ("scripts/gates/doc_pointers.py", "scripts/gates/doc_readers.py",
                     "scripts/drafts/bundle_drafts_test.py"):
            (self.repo / stub).parent.mkdir(parents=True, exist_ok=True)
            (self.repo / stub).write_text("", encoding="utf-8")
        self.topic = self.repo / "crates" / "tools" / "x" / "help" / "01_window.md"
        self.topic.parent.mkdir(parents=True)
        self.topic.write_text("**The list**\n", encoding="utf-8")
        self.draft = self.repo / "docs" / "prototypes" / "help.js"
        self.draft.parent.mkdir(parents=True)
        self.draft.write_text('"**The list**"\n', encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): a help topic")

    def test_a_help_topic_committed_without_the_drafts_help_is_refused(self) -> None:
        self.commit_help()
        head = git(self.repo, "rev-parse", "HEAD")
        self.topic.write_text("**The whole list**\n", encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("crates/tools/x/help/01_window.md changes the help", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_help_topic_committed_with_the_drafts_help_goes_through(self) -> None:
        self.commit_help()
        self.topic.write_text("**The whole list**\n", encoding="utf-8")
        self.draft.write_text('"**The whole list**"\n', encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertIn("crates/tools/x/help/01_window.md", files)
        self.assertIn("docs/prototypes/help.js", files)

    def test_a_crate_s_text_outside_its_help_needs_no_drafts_help(self) -> None:
        self.commit_help()
        readme = self.repo / "crates" / "tools" / "x" / "README.md"
        readme.write_text("The x tool.\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("crates/tools/x/README.md",
                      git(self.repo, "show", "--name-only", "--format=", "HEAD"))

    def machinery(self) -> None:
        """The machinery the scripted pages' commits need, uncommitted: the roadmap
        and inbox builds, passing stubs of the pointer, comment and doc-readers gates
        (a commit of a docs file or one the gates read runs them), and the four card
        pages."""
        (self.repo / "scripts" / "gates").mkdir(parents=True)
        (self.repo / "scripts" / "pages").mkdir(parents=True)
        shutil.copy(ROADMAP, self.repo / "scripts" / "pages" / "roadmap.py")
        shutil.copy(ROADMAP.with_name("roadmap_layout.js"),
                    self.repo / "scripts" / "pages" / "roadmap_layout.js")
        shutil.copy(INBOX, self.repo / "scripts" / "pages" / "inbox.py")
        # The doc gates run on these files too: stubs that pass.
        for gate in ("doc_pointers.py", "comment_refs.py", "doc_readers.py"):
            (self.repo / "scripts" / "gates" / gate).write_text("", encoding="utf-8")
        maintainer = self.repo / "docs" / "maintainer"
        maintainer.mkdir(parents=True)
        card = '<section class="entry" id="{0}"><h3>Card {0}</h3></section>\n'
        for name in ("questions", "proposals", "tasks", "ui_decisions"):
            (maintainer / f"{name}.html").write_text(card.format(name[0] + "1"),
                                                    encoding="utf-8")

    def commit_machinery(self) -> None:
        """machinery() in its own commit, so a commit under test names only its own
        files."""
        self.machinery()
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the page machinery")

    def worklog(self, item: str, now: str = "n.") -> None:
        """The worklog whose one step is `item` and whose "### Now" line is `now`, written
        and staged."""
        text = wl(item).replace("\n- n.\n", f"\n- {now}\n", 1)
        (self.repo / "docs" / "WORKLOG.md").write_text(text, encoding="utf-8")
        git(self.repo, "add", "-A")

    def commit_worklog(self, item: str, *args: str,
                       now: str = "n.") -> subprocess.CompletedProcess[str]:
        """Commits a worklog whose one step is `item` and whose "### Now" line is `now`,
        beside the page machinery in its own commit, with `args` (`-a` when none)."""
        self.commit_machinery()
        self.worklog(item, now)
        return self.commit_all(*args)

    def test_a_worklog_item_breaking_the_convention_stops_the_commit(self) -> None:
        self.commit_machinery()
        self.worklog("- a line with no checkbox and ID.\n")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.commit_all()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("9: no checkbox and ID", run.stdout)
        self.assertIn("the roadmap page could not be rebuilt", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_worklog_keeping_the_convention_is_committed(self) -> None:
        run = self.commit_worklog("- [ ] **A** a step.\n")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("docs/WORKLOG.md", git(self.repo, "show", "--name-only", "--format=", "HEAD"))

    def assert_page_committed(self, run: subprocess.CompletedProcess[str]) -> None:
        """The commit holds the roadmap page made from its worklog, and leaves no change to it."""
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        page = git(self.repo, "show", "HEAD:docs/maintainer/roadmap.html")
        self.assertIn("a step only this worklog has", page)
        self.assertEqual(git(self.repo, "status", "--porcelain", "--", "docs"), "")

    def test_a_worklog_commit_carries_the_roadmap_made_from_it(self) -> None:
        self.assert_page_committed(self.commit_worklog("- [ ] **A** a step only this worklog has.\n"))

    def test_a_worklog_commit_naming_its_paths_carries_the_roadmap_too(self) -> None:
        run = self.commit_worklog("- [ ] **A** a step only this worklog has.\n",
                                  "docs/WORKLOG.md", "scripts")
        self.assert_page_committed(run)

    def test_a_worklog_commit_of_the_index_carries_the_roadmap_too(self) -> None:
        run = self.commit_worklog("- [ ] **A** a step only this worklog has.\n", "-q")
        self.assert_page_committed(run)

    def test_a_worklog_commit_reports_the_pages_lines_apart_from_the_others(self) -> None:
        run = self.commit_worklog("- [ ] **A** a step only this worklog has.\n")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        rows = [row.split("\t") for row in
                git(self.repo, "show", "--numstat", "--format=", "HEAD").splitlines()]
        scripted = {"docs/maintainer/inbox.html", "docs/maintainer/roadmap.html"}
        rebuilt = [f"{row[2]} +{row[0]} -{row[1]}" for row in rows if row[2] in scripted]
        self.assertEqual(len(rebuilt), 2, "premise: the commit rebuilt both pages")
        others = [row for row in rows if row[2] not in scripted]
        self.assertTrue(others, "premise: the commit has other files")
        added = sum(int(row[0]) for row in others)
        deleted = sum(int(row[1]) for row in others)
        self.assertIn(
            f"commit: rebuilt by script: {', '.join(rebuilt)}; the other files: "
            f"+{added} -{deleted}\n", run.stdout)

    def test_a_binary_file_beside_the_worklog_counts_no_lines(self) -> None:
        self.commit_machinery()
        (self.repo / "picture.png").write_bytes(b"\x89PNG\x00\x01\x02")
        self.worklog("- [ ] **A** a step only this worklog has.\n")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        rows = [row.split("\t") for row in
                git(self.repo, "show", "--numstat", "--format=", "HEAD").splitlines()]
        self.assertIn(["-", "-", "picture.png"], rows, "premise: git counts no lines in it")
        others = [row for row in rows
                  if row[2] not in ("docs/maintainer/inbox.html",
                                    "docs/maintainer/roadmap.html", "picture.png")]
        added = sum(int(row[0]) for row in others)
        deleted = sum(int(row[1]) for row in others)
        self.assertIn(f"; the other files: +{added} -{deleted}\n", run.stdout)

    def commit_cards(self, page: str | None, *args: str) -> subprocess.CompletedProcess[str]:
        """Sets up the page machinery in its own commit, then commits a change to
        `page` (the notes file when None) with `args` (`-a` when none)."""
        self.commit_machinery()
        card = '<section class="entry" id="{0}"><h3>Card {0}</h3></section>\n'
        if page is not None:
            (self.repo / "docs" / "maintainer" / page).write_text(
                card.format(page[0] + "2"), encoding="utf-8")
        else:
            (self.repo / "notes.txt").write_text("three\n", encoding="utf-8")
        return self.commit_all(*args)

    def commit_card_page(self, page: str) -> str:
        """Commits a one-card rewrite of `page`; the rebuilt inbox in `HEAD`."""
        run = self.commit_cards(page)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertIn("docs/maintainer/inbox.html", files)
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")
        return git(self.repo, "show", "HEAD:docs/maintainer/inbox.html")

    def test_a_questions_commit_stages_the_rebuilt_inbox_page(self) -> None:
        inbox = self.commit_card_page("questions.html")
        self.assertIn('data-key="questions#q2"', inbox)
        self.assertNotIn('data-key="questions#q1"', inbox)
        self.assertIn('data-key="proposals#p1"', inbox)

    def test_a_proposals_commit_stages_the_rebuilt_inbox_page(self) -> None:
        inbox = self.commit_card_page("proposals.html")
        self.assertIn('data-key="proposals#p2"', inbox)
        self.assertIn('data-key="questions#q1"', inbox)

    def test_a_tasks_commit_stages_the_rebuilt_inbox_page(self) -> None:
        inbox = self.commit_card_page("tasks.html")
        self.assertIn('data-key="tasks#t2"', inbox)
        self.assertIn('data-key="questions#q1"', inbox)

    def test_a_ui_decisions_commit_stages_the_rebuilt_inbox_page(self) -> None:
        inbox = self.commit_card_page("ui_decisions.html")
        self.assertIn('data-key="ui_decisions#u2"', inbox)
        self.assertIn('data-key="questions#q1"', inbox)

    def test_a_card_commit_naming_its_path_stages_the_inbox_too(self) -> None:
        run = self.commit_cards("questions.html", "docs/maintainer/questions.html")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        inbox = git(self.repo, "show", "HEAD:docs/maintainer/inbox.html")
        self.assertIn('data-key="questions#q2"', inbox)
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def test_a_card_page_the_build_cannot_read_stops_the_commit(self) -> None:
        self.commit_machinery()
        head = git(self.repo, "rev-parse", "HEAD")
        (self.repo / "docs" / "maintainer" / "tasks.html").write_text(
            '<section class="entry"><h3>A task with no id</h3></section>\n',
            encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("the inbox page could not be rebuilt", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_worklog_commit_after_a_merge_puts_in_the_merged_cards_pointer(self) -> None:
        self.commit_machinery()
        base = git(self.repo, "branch", "--show-current").strip()
        git(self.repo, "checkout", "-q", "-b", "card")
        (self.repo / "docs" / "maintainer" / "tasks.html").write_text(
            '<section class="entry" id="t1"><h3>Card t1</h3></section>\n'
            '<section class="entry" id="t9"><h3>A task the branch adds</h3></section>\n',
            encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): a task card on a branch")
        git(self.repo, "checkout", "-q", base)
        git(self.repo, "merge", "--no-ff", "-m", "merge(test): the card branch", "card")
        self.worklog("- [ ] **A** a step after the merge.\n")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD")
        self.assertIn("docs/maintainer/inbox.html", files)
        inbox = git(self.repo, "show", "HEAD:docs/maintainer/inbox.html")
        self.assertIn('data-key="tasks#t9"', inbox)

    def test_a_commit_changing_neither_card_page_leaves_the_inbox_out(self) -> None:
        run = self.commit_cards(None)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertNotIn("docs/maintainer/inbox.html", files)
        self.assertFalse((self.repo / "docs" / "maintainer" / "inbox.html").exists())

    def commit_generators(self) -> None:
        """commit_machinery(), with the dev cycle chart's real script and a stand-in crate
        map (the real one asks cargo for the workspace), which writes every `Cargo.toml` it
        finds into its page."""
        self.machinery()
        shutil.copy(DEV_CYCLE, self.repo / "scripts" / "pages" / "dev_cycle_map.py")
        (self.repo / "scripts" / "pages" / "crate_map.py").write_text(
            "from pathlib import Path\n"
            "tomls = sorted(Path('.').rglob('Cargo.toml'))\n"
            "Path('docs/web/crate_map.html').write_text("
            "''.join(p.read_text() for p in tomls) or 'no crates')\n", encoding="utf-8")
        (self.repo / "docs" / "web").mkdir(parents=True)
        self.worklog("- [ ] **A** a step.\n")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the page machinery")

    def edit(self, path: str, old: str, new: str) -> None:
        file = self.repo / path
        text = file.read_text(encoding="utf-8")
        self.assertEqual(text.count(old), 1, f"premise: {old!r} once in {path}")
        file.write_text(text.replace(old, new), encoding="utf-8")

    def assert_carries(self, run: subprocess.CompletedProcess[str], page: str,
                       text: str) -> None:
        """The commit holds `page` holding `text` and no other generated page, and leaves no
        change behind."""
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual([path for path in files if path in GENERATED], [page])
        self.assertIn(text, git(self.repo, "show", f"HEAD:{page}"))
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def assert_refused(self, run: subprocess.CompletedProcess[str], head: str,
                       says: str) -> None:
        """The commit was refused saying `says`, and left HEAD and the index as they were but
        for what the test staged: no generated page staged."""
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn(says, run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)
        staged = git(self.repo, "diff", "--cached", "--name-only").split()
        self.assertEqual([path for path in staged if path in GENERATED], [])

    def assert_redraws(self, script: str, old: str, new: str, page: str) -> None:
        """A commit changing `script` alone, `old` to `new` in it, carries `page` redrawn."""
        self.commit_generators()
        self.edit(script, old, new)
        self.assert_carries(self.commit_all(), page, new)

    def test_the_roadmap_s_own_change_redraws_it(self) -> None:
        self.assert_redraws("scripts/pages/roadmap.py", "Unlimited Tool Works: roadmap",
                            "Unlimited Tool Works: the roadmap", "docs/maintainer/roadmap.html")

    def test_the_roadmap_layout_s_change_redraws_the_roadmap(self) -> None:
        self.assert_redraws("scripts/pages/roadmap_layout.js", "The roadmap page's timeline layout",
                            "The roadmap page's own timeline layout",
                            "docs/maintainer/roadmap.html")

    def test_the_inbox_s_own_change_redraws_it(self) -> None:
        self.assert_redraws("scripts/pages/inbox.py", "Unlimited Tool Works: inbox",
                            "Unlimited Tool Works: the inbox", "docs/maintainer/inbox.html")

    def test_the_dev_cycle_chart_s_own_change_redraws_it(self) -> None:
        self.assert_redraws("scripts/pages/dev_cycle_map.py", "Diff review and sweeps",
                            "Diff review, sweeps", "docs/web/dev_cycle.html")

    def test_the_crate_map_s_own_change_redraws_it(self) -> None:
        self.assert_redraws("scripts/pages/crate_map.py", "no crates", "not one crate",
                            "docs/web/crate_map.html")

    def test_a_generator_commit_naming_its_path_carries_the_page_too(self) -> None:
        self.commit_generators()
        self.edit("scripts/pages/dev_cycle_map.py", "Diff review and sweeps", "Diff review, edited")
        run = self.commit_all("scripts/pages/dev_cycle_map.py")
        self.assert_carries(run, "docs/web/dev_cycle.html", "Diff review, edited")

    def test_a_cargo_toml_in_any_folder_redraws_the_crate_map(self) -> None:
        self.commit_generators()
        for toml in ("Cargo.toml", "crates/libs/cpk/Cargo.toml"):
            with self.subTest(toml=toml):
                (self.repo / toml).parent.mkdir(parents=True, exist_ok=True)
                (self.repo / toml).write_text(f"# {toml}\n", encoding="utf-8")
                git(self.repo, "add", "-A")
                self.assert_carries(self.commit_all(), "docs/web/crate_map.html", f"# {toml}")

    def test_a_commit_touching_no_page_s_input_redraws_neither_new_page(self) -> None:
        self.commit_generators()
        (self.repo / "crates" / "a").mkdir(parents=True)
        (self.repo / "crates" / "a" / "NotCargo.toml").write_text("x\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual(files, ["crates/a/NotCargo.toml"])
        self.assertFalse((self.repo / "docs" / "web" / "dev_cycle.html").exists())
        self.assertFalse((self.repo / "docs" / "web" / "crate_map.html").exists())

    def test_an_input_change_left_unstaged_refuses_a_commit_of_the_index(self) -> None:
        self.commit_generators()
        head = git(self.repo, "rev-parse", "HEAD")
        self.edit("scripts/pages/dev_cycle_map.py", "Diff review and sweeps", "Diff review, sweeps")
        git(self.repo, "add", "-A")
        self.edit("scripts/pages/dev_cycle_map.py", "Diff review, sweeps", "Diff review, unstaged")
        self.assert_refused(self.commit_all("-q"), head,
                            "leaves out: scripts/pages/dev_cycle_map.py")

    def test_an_untracked_input_refuses_a_commit_of_the_index(self) -> None:
        self.commit_generators()
        head = git(self.repo, "rev-parse", "HEAD")
        (self.repo / "Cargo.toml").write_text("# root\n", encoding="utf-8")
        git(self.repo, "add", "Cargo.toml")
        (self.repo / "crates" / "a").mkdir(parents=True)
        (self.repo / "crates" / "a" / "Cargo.toml").write_text("# a\n", encoding="utf-8")
        self.assert_refused(self.commit_all("-q"), head, "leaves out: crates/a/Cargo.toml")

    def test_an_input_change_outside_the_named_paths_refuses_the_commit(self) -> None:
        self.commit_generators()
        head = git(self.repo, "rev-parse", "HEAD")
        self.edit("scripts/pages/roadmap.py", "Unlimited Tool Works: roadmap",
                  "Unlimited Tool Works: the roadmap")
        self.worklog("- [ ] **A** a step left out.\n")
        self.assert_refused(self.commit_all("scripts/pages/roadmap.py"), head,
                            "leaves out: docs/WORKLOG.md")

    def test_a_change_left_out_that_no_page_reads_lets_the_commit_through(self) -> None:
        self.commit_generators()
        self.edit("scripts/pages/dev_cycle_map.py", "Diff review and sweeps", "Diff review, sweeps")
        (self.repo / "notes.txt").write_text("three\n", encoding="utf-8")
        run = self.commit_all("scripts/pages/dev_cycle_map.py")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        files = git(self.repo, "show", "--name-only", "--format=", "HEAD").split()
        self.assertEqual(sorted(files), ["docs/web/dev_cycle.html", "scripts/pages/dev_cycle_map.py"])
        self.assertEqual(git(self.repo, "status", "--porcelain"), " M notes.txt\n")

    def test_a_refusal_after_a_redraw_leaves_the_page_unstaged(self) -> None:
        # The roadmap's script, a page the pointer gate reads, which then refuses the commit.
        self.commit_generators()
        (self.repo / "scripts" / "gates" / "doc_pointers.py").write_text(
            "raise SystemExit(1)\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): a pointer gate that fails")
        head = git(self.repo, "rev-parse", "HEAD")
        self.edit("scripts/pages/roadmap.py", "Unlimited Tool Works: roadmap",
                  "Unlimited Tool Works: the roadmap")
        self.assert_refused(self.commit_all(), head, "a doc pointer is broken")

    def failing_pointer_gate(self, *paths: str) -> None:
        """The page machinery's commit, then a commit replacing its passing pointer-gate
        stub with a gate that fails and planting each of `paths`."""
        self.commit_machinery()
        (self.repo / "scripts" / "gates" / "doc_pointers.py").write_text(
            "raise SystemExit(1)\n", encoding="utf-8")
        for path in paths:
            target = self.repo / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text("x = 1\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): a pointer gate that fails")

    def test_a_file_the_pointer_gate_reads_runs_it(self) -> None:
        # Every suffix the gate reads, and the justfile, runs it like a document's change does.
        paths = ("docs/x.md", "x.html", "x.rs", "x.py",
                 ".cargo/mutants.toml", ".github/workflows/x.yml", "justfile")
        self.failing_pointer_gate(*paths)
        for path in paths:
            with self.subTest(path=path):
                head = git(self.repo, "rev-parse", "HEAD")
                target = self.repo / path
                target.write_text("x = 2\n", encoding="utf-8")
                self.assert_refused(self.commit_all(), head, "a doc pointer is broken")
                target.write_text("x = 1\n", encoding="utf-8")

    def test_a_file_the_pointer_gate_does_not_read_skips_it(self) -> None:
        self.failing_pointer_gate()
        (self.repo / "notes.txt").write_text("three\n", encoding="utf-8")
        self.assertEqual(self.commit_all().returncode, 0)

    def test_a_file_the_comment_gate_reads_runs_it(self) -> None:
        # Each suffix the gate reads runs it (the pointer gate stub passes) and
        # its failure refuses the commit.
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        (gates / "comment_refs.py").write_text(
            "raise SystemExit(1)\n", encoding="utf-8")
        (gates / "doc_pointers.py").write_text("", encoding="utf-8")
        paths = ("x.rs", "x.toml", "x.py")
        for path in paths:
            (self.repo / path).write_text("x = 1\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): a comment gate that fails")
        for path in paths:
            with self.subTest(path=path):
                head = git(self.repo, "rev-parse", "HEAD")
                target = self.repo / path
                target.write_text("x = 2\n", encoding="utf-8")
                self.assert_refused(
                    self.commit_all(), head,
                    "the comment gate failed (above)")
                target.write_text("x = 1\n", encoding="utf-8")

    def test_a_generator_that_fails_stops_the_commit(self) -> None:
        self.commit_generators()
        head = git(self.repo, "rev-parse", "HEAD")
        self.edit("scripts/pages/dev_cycle_map.py", "import html\n", "import html\nraise SystemExit(1)\n")
        self.assert_refused(self.commit_all(), head, "the dev cycle chart could not be drawn")

    def test_a_commit_in_another_tree_draws_its_page_from_that_tree(self) -> None:
        self.commit_generators()
        self.edit("scripts/pages/dev_cycle_map.py", "Diff review and sweeps", "Diff review, sweeps")
        with tempfile.TemporaryDirectory() as elsewhere:
            run = subprocess.run(
                [sys.executable, str(SCRIPT), "--in", str(self.repo), str(self.message), "-a"],
                cwd=elsewhere, capture_output=True, text=True)
        self.assert_carries(run, "docs/web/dev_cycle.html", "Diff review, sweeps")

    def test_a_commit_started_in_a_subfolder_draws_its_page_from_the_root(self) -> None:
        # The roadmap's script opens its input by a path relative to the root.
        self.commit_generators()
        self.edit("scripts/pages/roadmap.py", "Unlimited Tool Works: roadmap",
                  "Unlimited Tool Works: the roadmap")
        run = subprocess.run([sys.executable, str(SCRIPT), str(self.message), "-a"],
                             cwd=self.repo / "docs", capture_output=True, text=True)
        self.assert_carries(run, "docs/maintainer/roadmap.html", "Unlimited Tool Works: the roadmap")

    def test_a_merge_redraws_no_page(self) -> None:
        self.commit_generators()
        base = git(self.repo, "branch", "--show-current").strip()
        git(self.repo, "checkout", "-q", "-b", "chart")
        self.edit("scripts/pages/dev_cycle_map.py", "Diff review and sweeps", "Diff review, sweeps")
        git(self.repo, "commit", "-q", "-am", "chore(test): the chart's script on a branch")
        git(self.repo, "checkout", "-q", base)
        run = subprocess.run([sys.executable, str(SCRIPT), "--merge", "chart", str(self.message)],
                             cwd=self.repo, capture_output=True, text=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(len(git(self.repo, "log", "-1", "--format=%P").split()), 2)
        self.assertNotIn("docs/web/dev_cycle.html", git(self.repo, "ls-files"))
        self.assertFalse((self.repo / "docs" / "web" / "dev_cycle.html").exists())

    def diverged(self, side: tuple[str, str], here: tuple[str, str],
                 notes: tuple[str, str] = ("two\n", "two\n")) -> str:
        """A branch `side` and the base each committing, through commit.py, one edit (old,
        new) of a worklog of four steps, so each commit redraws the roadmap, and `notes.txt`
        holding its text in `notes`; the base's name. Two steps set running conflict on a line
        of the page, and on no line of the worklog."""
        steps = "".join(f"- [ ] **{name}** step {name}.\n" for name in "ABCD")
        self.commit_worklog(steps, now=NOW_NAMING)
        base = git(self.repo, "branch", "--show-current").strip()
        git(self.repo, "checkout", "-q", "-b", "side")
        for edit, text in zip((side, here), notes):
            self.edit("docs/WORKLOG.md", *edit)
            (self.repo / "notes.txt").write_text(text, encoding="utf-8")
            run = self.commit_all()
            self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
            git(self.repo, "checkout", "-q", base)
        return base

    def merge_side(self) -> subprocess.CompletedProcess[str]:
        return subprocess.run([sys.executable, str(SCRIPT), "--merge", "side", str(self.message)],
                              cwd=self.repo, capture_output=True, text=True)

    def assert_merge_left(self, run: subprocess.CompletedProcess[str], head: str) -> None:
        """The merge stopped unfinished: HEAD as it was, git's merge still in progress."""
        self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)
        self.assertTrue((self.repo / ".git" / "MERGE_HEAD").is_file())

    def test_a_merge_conflicting_only_on_pages_redraws_them_and_commits(self) -> None:
        message = "chore(test): change the notes\n\nThe body, which the merge commit keeps.\n"
        self.message.write_text(message, encoding="utf-8")
        old = time.time() - 60
        os.utime(self.message, (old, old))
        self.diverged(RUNNING_A, RUNNING_D)
        run = self.merge_side()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("commit: redrew docs/maintainer/roadmap.html", run.stdout)
        self.assertEqual(len(git(self.repo, "log", "-1", "--format=%P").split()), 2)
        self.assertEqual(git(self.repo, "log", "-1", "--format=%B").rstrip("\n"),
                         message.rstrip("\n"))
        page = git(self.repo, "show", "HEAD:docs/maintainer/roadmap.html")
        self.assertNotIn("<<<<<<<", page)
        for parent in ("HEAD^1", "HEAD^2"):
            self.assertNotEqual(page, git(self.repo, "show", f"{parent}:docs/maintainer/roadmap.html"))
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def test_a_merge_conflicting_on_another_file_too_is_left_unfinished(self) -> None:
        # A file no page reads: a conflict in a page's input would stop the redraw by itself.
        self.diverged(RUNNING_A, RUNNING_D, notes=("side\n", "here\n"))
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.merge_side()
        self.assert_merge_left(run, head)
        self.assertNotIn("redrew", run.stdout)
        unmerged = git(self.repo, "diff", "--name-only", "--diff-filter=U").split()
        self.assertEqual(sorted(unmerged), ["docs/maintainer/roadmap.html", "notes.txt"])

    def test_a_page_that_cannot_be_redrawn_leaves_the_merge_unfinished(self) -> None:
        self.diverged(RUNNING_A, RUNNING_D)
        (self.repo / "scripts" / "pages" / "roadmap.py").write_text(
            "raise SystemExit(1)\n", encoding="utf-8")
        git(self.repo, "commit", "-q", "-am", "chore(test): a roadmap build that fails")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.merge_side()
        self.assert_merge_left(run, head)
        self.assertIn("docs/maintainer/roadmap.html could not be redrawn", run.stdout)

    def test_a_merge_git_refuses_before_starting_commits_nothing(self) -> None:
        self.diverged(RUNNING_A, RUNNING_D)
        self.edit("docs/WORKLOG.md", "step B.", "step B, uncommitted.")
        git(self.repo, "add", "-A")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.merge_side()
        self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)
        self.assertFalse((self.repo / ".git" / "MERGE_HEAD").exists())
        self.assertNotIn("redrew", run.stdout)

    def test_a_merge_in_progress_is_not_finished_by_another_merge(self) -> None:
        # Once the first merge's other conflict is resolved only its page conflicts, which
        # a second merge would redraw and commit under its own message.
        self.diverged(RUNNING_A, RUNNING_D, notes=("side\n", "here\n"))
        git(self.repo, "branch", "other", "side")
        head = git(self.repo, "rev-parse", "HEAD")
        self.assert_merge_left(self.merge_side(), head)
        (self.repo / "notes.txt").write_text("merged\n", encoding="utf-8")
        git(self.repo, "add", "notes.txt")
        run = subprocess.run([sys.executable, str(SCRIPT), "--merge", "other", str(self.message)],
                             cwd=self.repo, capture_output=True, text=True)
        self.assert_merge_left(run, head)
        self.assertIn("commit: nothing merged; a merge is already in progress here", run.stdout)

    def test_a_page_input_the_merge_leaves_out_leaves_it_unfinished(self) -> None:
        # git starts the merge: neither side touches the layout script.
        self.diverged(RUNNING_A, RUNNING_D)
        layout = self.repo / "scripts" / "pages" / "roadmap_layout.js"
        with layout.open("a", encoding="utf-8", newline="\n") as file:
            file.write("// uncommitted\n")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.merge_side()
        self.assert_merge_left(run, head)
        self.assertIn("docs/maintainer/roadmap.html would be drawn from changes the merge "
                      "leaves out: scripts/pages/roadmap_layout.js", run.stdout)
        unmerged = git(self.repo, "diff", "--name-only", "--diff-filter=U").split()
        self.assertEqual(unmerged, ["docs/maintainer/roadmap.html"])

    def add_card(self, page: str, card: str, landed: str) -> None:
        """Adds the entry `card` to the card page `page` through commit.py, which draws its
        pointer into the inbox, then dates that pointer `landed` in a commit of its own: a
        card that landed on an earlier day than the merge."""
        path = self.repo / "docs" / "maintainer" / page
        path.write_text(path.read_text(encoding="utf-8") + f'<section class="entry" '
                        f'id="{card}"><h3>Card {card}</h3></section>\n', encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        key = f'data-key="{page.removesuffix(".html")}#{card}" data-landed="'
        inbox = self.repo / "docs" / "maintainer" / "inbox.html"
        text = inbox.read_text(encoding="utf-8")
        start = text.index(key) + len(key)
        inbox.write_text(text[:start] + landed + text[text.index('"', start):],
                         encoding="utf-8", newline="\n")
        git(self.repo, "commit", "-qam", "chore(test): an earlier landing")

    def test_a_merge_conflicting_only_on_the_inbox_redraws_it_with_its_own_script(self) -> None:
        # Neither side edits a roadmap input, so the roadmap is not drawn at all: a finish that
        # ran the roadmap's script for every page leaves the inbox's conflict in place. Each
        # side adds one card, landed on its own day, which a finish taking one side's inbox
        # before the redraw would move to the merge's day.
        self.commit_machinery()
        base = git(self.repo, "branch", "--show-current").strip()
        git(self.repo, "checkout", "-q", "-b", "side")
        self.add_card("tasks.html", "t2", "2026-01-02")
        git(self.repo, "checkout", "-q", base)
        self.add_card("proposals.html", "p2", "2026-01-03")
        run = self.merge_side()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("commit: redrew docs/maintainer/inbox.html, the merge's only conflicts",
                      run.stdout)
        inbox = git(self.repo, "show", "HEAD:docs/maintainer/inbox.html")
        self.assertNotIn("<<<<<<<", inbox)
        for key, landed in (("tasks#t2", "2026-01-02"), ("proposals#p2", "2026-01-03")):
            self.assertIn(f'data-key="{key}" data-landed="{landed}"', inbox)
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def test_a_cherry_picks_page_conflict_is_left_to_it_by_a_merge(self) -> None:
        # git refuses the merge over the cherry-pick's unmerged page, and the page is the
        # cherry-pick's: finished, it would be committed under the merge's message.
        self.diverged(RUNNING_A, RUNNING_D)
        picked = subprocess.run(["git", "cherry-pick", "side"], cwd=self.repo,
                                capture_output=True, text=True)
        self.assertNotEqual(picked.returncode, 0, "premise: the cherry-pick stops")
        git(self.repo, "branch", "other", "side")
        head = git(self.repo, "rev-parse", "HEAD")
        run = subprocess.run([sys.executable, str(SCRIPT), "--merge", "other", str(self.message)],
                             cwd=self.repo, capture_output=True, text=True)
        self.assertNotEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotIn("redrew", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)
        self.assertTrue((self.repo / ".git" / "CHERRY_PICK_HEAD").is_file())
        unmerged = git(self.repo, "diff", "--name-only", "--diff-filter=U").split()
        self.assertEqual(unmerged, ["docs/maintainer/roadmap.html"])

    def add_crate(self, name: str) -> None:
        """Writes the manifest of a crate `name` under `crates/`, untracked."""
        manifest = self.repo / "crates" / name / "Cargo.toml"
        manifest.parent.mkdir(parents=True)
        manifest.write_text(f"# {name}\n", encoding="utf-8")

    def test_an_untracked_page_input_outside_the_folder_run_from_leaves_the_merge(self) -> None:
        # Each side adds a crate, so the crate map conflicts; the untracked manifest lies
        # outside `docs/`, where the merge is run, and the stand-in map reads every manifest.
        self.commit_generators()
        base = git(self.repo, "branch", "--show-current").strip()
        git(self.repo, "checkout", "-q", "-b", "side")
        self.add_crate("a")
        git(self.repo, "add", "-A")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        git(self.repo, "checkout", "-q", base)
        # The checkout took the folder with the side's page; the stand-in map does not make it.
        (self.repo / "docs" / "web").mkdir()
        self.add_crate("b")
        git(self.repo, "add", "-A")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.add_crate("local")
        head = git(self.repo, "rev-parse", "HEAD")
        run = subprocess.run([sys.executable, str(SCRIPT), "--merge", "side", str(self.message)],
                             cwd=self.repo / "docs", capture_output=True, text=True)
        self.assert_merge_left(run, head)
        self.assertIn("docs/web/crate_map.html would be drawn from changes the merge leaves "
                      "out: crates/local/Cargo.toml", run.stdout)

    def test_inputs_are_checked_before_any_page_is_redrawn(self) -> None:
        # Two pages conflict, the inbox first in git's order; only the roadmap's input is
        # dirty. Checked page by page, the inbox would be redrawn and staged first.
        self.commit_machinery()
        self.worklog("".join(f"- [ ] **{name}** step {name}.\n" for name in "ABCD"), NOW_NAMING)
        git(self.repo, "commit", "-q", "-m", "chore(test): the worklog, no page drawn")
        base = git(self.repo, "branch", "--show-current").strip()
        git(self.repo, "checkout", "-q", "-b", "side")
        self.edit("docs/WORKLOG.md", *RUNNING_A)
        self.add_card("tasks.html", "t2", "2026-01-02")
        git(self.repo, "checkout", "-q", base)
        self.edit("docs/WORKLOG.md", *RUNNING_D)
        self.add_card("proposals.html", "p2", "2026-01-03")
        with (self.repo / "scripts" / "pages" / "roadmap_layout.js").open(
                "a", encoding="utf-8", newline="\n") as file:
            file.write("// uncommitted\n")
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.merge_side()
        self.assert_merge_left(run, head)
        self.assertIn("docs/maintainer/roadmap.html would be drawn from changes the merge "
                      "leaves out: scripts/pages/roadmap_layout.js", run.stdout)
        unmerged = git(self.repo, "diff", "--name-only", "--diff-filter=U").split()
        self.assertEqual(unmerged, ["docs/maintainer/inbox.html", "docs/maintainer/roadmap.html"])

    def test_a_commit_rebuilding_nothing_reports_no_scripted_lines(self) -> None:
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotIn("rebuilt by script", run.stdout)

    def test_a_personal_line_warns_and_the_commit_goes_on(self) -> None:
        (self.repo / "notes.txt").write_text(
            "two\nThe move waits: the maintainer is\n  away from the PC.\n", encoding="utf-8")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("commit: warning: the changes may say something personal", run.stdout)
        self.assertIn("the maintainer is away from the PC", run.stdout)
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def test_a_personal_message_warns_too(self) -> None:
        self.message.write_text("chore(test): change the notes\n\nThe maintainer is on holiday.\n",
                                encoding="utf-8")
        old = time.time() - 60
        os.utime(self.message, (old, old))
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("commit: warning: the message may say something personal", run.stdout)

    def commit_rust(self, text: str) -> subprocess.CompletedProcess[str]:
        """Commits a new `lib.rs` holding `text`, with the repository's toolchain pin, so
        rustup finds the toolchain on a machine with no default, and stub doc gates."""
        shutil.copy(SCRIPT.parent.parent / "rust-toolchain.toml", self.repo)
        (self.repo / "scripts" / "gates").mkdir(parents=True)
        (self.repo / "scripts" / "gates" / "comment_refs.py").write_text("", encoding="utf-8")
        (self.repo / "scripts" / "gates" / "doc_pointers.py").write_text("", encoding="utf-8")
        (self.repo / "lib.rs").write_text(text, encoding="utf-8")
        git(self.repo, "add", "-A")
        return self.commit_all()

    def test_a_rust_file_rustfmt_would_change_stops_the_commit(self) -> None:
        head = git(self.repo, "rev-parse", "HEAD")
        run = self.commit_rust("fn main(){}\n")
        self.assertEqual(run.returncode, 1, run.stdout + run.stderr)
        self.assertIn("rustfmt would change a Rust file", run.stdout)
        self.assertEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_formatted_rust_file_is_committed(self) -> None:
        # `async` is a keyword from the 2018 edition on: parsed as Rust 2015, this fails.
        run = self.commit_rust("pub async fn run() {}\n")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertIn("lib.rs", git(self.repo, "show", "--name-only", "--format=", "HEAD"))

    def test_a_deleted_rust_file_is_not_checked(self) -> None:
        self.assertEqual(self.commit_rust("pub fn run() {}\n").returncode, 0)
        (self.repo / "lib.rs").unlink()
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(git(self.repo, "status", "--porcelain"), "")

    def test_a_crate_s_source_the_acceptance_gate_refuses_stops_the_commit(self) -> None:
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        (gates / "comment_refs.py").write_text("", encoding="utf-8")
        (gates / "doc_pointers.py").write_text("", encoding="utf-8")
        # Fails only when given the argument the real gate needs.
        (gates / "acceptance.py").write_text(
            "import sys\nraise SystemExit(sys.argv[1:] == ['report'])\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the gates")
        head = git(self.repo, "rev-parse", "HEAD")
        source = self.repo / "crates" / "x" / "lib.rs"
        source.parent.mkdir(parents=True)
        source.write_text("", encoding="utf-8")
        git(self.repo, "add", "-A")
        self.assert_refused(self.commit_all(), head, "the acceptance gate failed")

    def windows_scan_gates(self, scan_fails: bool) -> str:
        """Commits passing gates beside a Windows-only scan stub that, when `scan_fails`, fails
        only when given exactly the selectors the real scan is run with, else passes; returns
        HEAD."""
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        for gate in ("comment_refs.py", "doc_pointers.py", "acceptance.py", "colour_literals.py"):
            (gates / gate).write_text("", encoding="utf-8")
        mutation = self.repo / "scripts" / "mutation"
        verdict =(f"import sys\nraise SystemExit(sys.argv[1:] == {list(WINDOWS_SCAN)!r})\n"
                   if scan_fails else "")
        (mutation / "mutants_test.py").write_text(verdict, encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the gates")
        return git(self.repo, "rev-parse", "HEAD")

    def test_a_crate_s_source_the_windows_only_scan_refuses_stops_the_commit(self) -> None:
        head = self.windows_scan_gates(scan_fails=True)
        source = self.repo / "crates" / "x" / "lib.rs"
        source.parent.mkdir(parents=True)
        source.write_text("", encoding="utf-8")
        git(self.repo, "add", "-A")
        self.assert_refused(self.commit_all(), head, "the Windows-only scan failed")

    def test_a_commit_of_the_scan_s_tables_alone_runs_the_scan(self) -> None:
        head = self.windows_scan_gates(scan_fails=True)
        tables = self.repo / "scripts" / "mutation" / "mutants_test.py"
        tables.write_text(tables.read_text(encoding="utf-8") + "# an entry\n", encoding="utf-8")
        self.assert_refused(self.commit_all(), head, "the Windows-only scan failed")

    def test_a_crate_commit_leaving_a_table_change_out_stops_naming_it(self) -> None:
        head = self.windows_scan_gates(scan_fails=False)
        source = self.repo / "crates" / "x" / "lib.rs"
        source.parent.mkdir(parents=True)
        source.write_text("", encoding="utf-8")
        tables = self.repo / "scripts" / "mutation" / "mutants_test.py"
        tables.write_text("# an entry\n", encoding="utf-8")
        self.assert_refused(self.commit_all("crates/x/lib.rs"), head,
                            "leaves out: scripts/mutation/mutants_test.py")

    def pinned_gates(self) -> str:
        """Commits passing gates beside a `mutants_test.py` stub that fails only when given
        exactly the pinned-exclusion check's selectors; returns HEAD."""
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        for gate in ("comment_refs.py", "doc_pointers.py", "acceptance.py", "colour_literals.py"):
            (gates / gate).write_text("", encoding="utf-8")
        mutation = self.repo / "scripts" / "mutation"
        (mutation / "mutants_test.py").write_text(
            f"import sys\nraise SystemExit(sys.argv[1:] == {list(PINNED)!r})\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the gates")
        return git(self.repo, "rev-parse", "HEAD")

    def test_a_crate_s_source_or_the_mutants_config_runs_the_pinned_exclusion_check(
        self,
    ) -> None:
        head = self.pinned_gates()
        for name in ("crates/x/lib.rs", ".cargo/mutants.toml"):
            with self.subTest(name):
                path = self.repo / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text("", encoding="utf-8")
                git(self.repo, "add", "-A")
                self.assert_refused(self.commit_all(), head, "a line-pinned exclusion")
                git(self.repo, "rm", "-q", "--cached", name)
                path.unlink()

    def test_a_crate_s_source_the_colour_gate_refuses_stops_the_commit(self) -> None:
        self.windows_scan_gates(scan_fails=False)
        (self.repo / "scripts" / "gates" / "colour_literals.py").write_text(
            "raise SystemExit(1)\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): a failing colour gate")
        head = git(self.repo, "rev-parse", "HEAD")
        source = self.repo / "crates" / "x" / "lib.rs"
        source.parent.mkdir(parents=True)
        # Formatted, so that rustfmt's later check passes it and the colour gate alone refuses.
        source.write_text("pub fn run() {}\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        self.assert_refused(self.commit_all(), head, "the colour gate failed")

    def isolation_gates(self) -> str:
        """Commits passing gates for a mutation script test beside a `mutants_test.py` stub that
        fails only when given exactly the isolation check's selectors; returns HEAD."""
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        for gate in ("comment_refs.py", "doc_pointers.py", "wait_bounds.py"):
            (gates / gate).write_text("", encoding="utf-8")
        mutation = self.repo / "scripts" / "mutation"
        (mutation / "mutants_test.py").write_text(
            f"import sys\nraise SystemExit(sys.argv[1:] == {list(ISOLATION)!r})\n",
            encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the gates")
        return git(self.repo, "rev-parse", "HEAD")

    def test_a_mutation_script_test_or_fake_the_isolation_check_refuses_stops_the_commit(
        self,
    ) -> None:
        head = self.isolation_gates()
        # A test and the fakes, which the check reads; a script whose ssh calls it scans, in the
        # tool's folder and outside it.
        for name in ("mutation/driver_test.py", "mutation/fakes.py", "mutation/driver.py",
                     "gates/remote.py"):
            with self.subTest(name):
                path = self.repo / "scripts" / name
                path.write_text("x = 1\n", encoding="utf-8")
                git(self.repo, "add", "-A")
                self.assert_refused(self.commit_all(), head,
                                    "the mutation tests' isolation check failed")
                path.unlink()

    def test_the_isolation_check_runs_after_a_passing_windows_scan(self) -> None:
        # `mutants_test.py` is one of the scan's tables too: the scan passing must not end the
        # commit's checks before the isolation check.
        head = self.isolation_gates()
        stub = self.repo / "scripts" / "mutation" / "mutants_test.py"
        stub.write_text(stub.read_text(encoding="utf-8") + "# changed\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        self.assert_refused(self.commit_all(), head, "the mutation tests' isolation check failed")

    def test_a_script_file_that_is_no_python_skips_the_isolation_check(self) -> None:
        self.isolation_gates()
        (self.repo / "scripts" / "mutation" / "notes.txt").write_text("x\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def commit_python(
        self, *paths: str, gate_passes: bool = False
    ) -> tuple[subprocess.CompletedProcess[str], str]:
        """Commits new `paths` beside a passing comment gate, a passing pointer gate and a
        wait-bound gate that passes when `gate_passes`, else fails, after committing those
        gate files; returns the run and the HEAD before it."""
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        (gates / "comment_refs.py").write_text("", encoding="utf-8")
        (gates / "doc_pointers.py").write_text("", encoding="utf-8")
        verdict = "" if gate_passes else "raise SystemExit(1)\n"
        (gates / "wait_bounds.py").write_text(verdict, encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the gates")
        head = git(self.repo, "rev-parse", "HEAD")
        for path in paths:
            (self.repo / path).parent.mkdir(parents=True, exist_ok=True)
            (self.repo / path).write_text("x = 1\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        return self.commit_all(), head

    def test_a_script_test_the_wait_bound_gate_refuses_stops_the_commit(self) -> None:
        """The test beside its script, as a script's commit usually is."""
        run, head = self.commit_python("scripts/tools/thing.py", "scripts/tools/thing_test.py")
        self.assert_refused(run, head, "the wait-bound gate failed")

    def test_a_script_test_the_wait_bound_gate_passes_is_committed(self) -> None:
        run, head = self.commit_python("scripts/tools/thing_test.py", gate_passes=True)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotEqual(git(self.repo, "rev-parse", "HEAD"), head)
        self.assertIn("scripts/tools/thing_test.py", git(self.repo, "ls-files"))

    def test_a_script_that_is_not_a_test_skips_the_wait_bound_gate(self) -> None:
        run, _ = self.commit_python("scripts/tools/thing.py")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def test_a_test_outside_the_scripts_skips_the_wait_bound_gate(self) -> None:
        run, _ = self.commit_python("tools/thing_test.py")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)

    def commit_docs(
        self, path: str, readers_gate: str | None, cwd: Path | None = None,
        place: tuple[str, ...] = (),
    ) -> tuple[subprocess.CompletedProcess[str], str]:
        """Commits a new `path` beside passing pointer and drafts-bundler stubs and the
        doc-readers stub `readers_gate` (none when `None`), after committing those stubs,
        started in `cwd` (the fixture's root by default) with `place` (`--in <tree>`) before
        the message; returns the run and the HEAD before it."""
        gates = self.repo / "scripts" / "gates"
        gates.mkdir(parents=True)
        (gates / "doc_pointers.py").write_text("", encoding="utf-8")
        if readers_gate is not None:
            (gates / "doc_readers.py").write_text(readers_gate, encoding="utf-8")
        drafts = self.repo / "scripts" / "drafts"
        drafts.mkdir()
        (drafts / "bundle_drafts_test.py").write_text("", encoding="utf-8")
        git(self.repo, "add", "-A")
        git(self.repo, "commit", "-q", "-m", "chore(test): the gates")
        head = git(self.repo, "rev-parse", "HEAD")
        (self.repo / path).parent.mkdir(parents=True, exist_ok=True)
        (self.repo / path).write_text("x\n", encoding="utf-8")
        git(self.repo, "add", "-A")
        run = subprocess.run([sys.executable, str(SCRIPT), *place, str(self.message), "-a"],
                             cwd=cwd or self.repo, capture_output=True, text=True)
        return run, head

    def recording_gate(self, record: Path) -> str:
        """A doc-readers stub that writes the paths it is handed, one per line, to `record`
        (outside the repo, so the commit's `-a` does not refuse it as untracked)."""
        return ("import sys\nfrom pathlib import Path\n"
                f"Path({str(record)!r}).write_text('\\n'.join(sys.argv[1:]))\n")

    def assert_docs_readers_run(self, path: str) -> None:
        """A commit of `path` hands it to the doc-readers gate, whose failure refuses it: the
        stub fails only when handed exactly that path."""
        gate = f"import sys\nraise SystemExit(sys.argv[1:] == [{path!r}])\n"
        run, head = self.commit_docs(path, gate)
        self.assert_refused(run, head, "a test reading the changed docs failed")

    def test_a_spec_file_a_crate_s_tests_read_runs_them(self) -> None:
        self.assert_docs_readers_run("docs/spec/kit_config_editor.md")

    def test_a_file_in_a_docs_folder_a_crate_s_tests_read_runs_them(self) -> None:
        self.assert_docs_readers_run("docs/prototypes/assets/logos/new.png")

    def test_a_docs_path_no_table_names_still_reaches_the_gate(self) -> None:
        """The target tree's `doc_readers.py` decides which docs paths are read: a path its
        table does not name is handed over all the same, and its passing lets the commit
        through (the gate itself then runs no test for it)."""
        outside = tempfile.TemporaryDirectory()
        self.addCleanup(outside.cleanup)
        record = Path(outside.name) / "args.txt"
        run, _ = self.commit_docs("docs/spec/other.md", self.recording_gate(record))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertTrue(record.is_file(), "the gate never ran")
        self.assertEqual(record.read_text(encoding="utf-8").splitlines(),
                         ["docs/spec/other.md"])

    def test_a_tree_older_than_the_doc_readers_gate_commits_its_docs(self) -> None:
        """A branch held since before `doc_readers.py` existed has no gate to run: its docs
        commit goes through, and says no reader ran."""
        run, head = self.commit_docs("docs/spec/kit_config_editor.md", None)
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotEqual(git(self.repo, "rev-parse", "HEAD"), head)
        self.assertIn("commit: the tree being committed has no scripts/gates/doc_readers.py; "
                      "no test reading the changed docs runs", run.stdout)

    def test_a_held_tree_committed_from_a_current_one_skips_its_missing_gate(self) -> None:
        """`--in` the held tree, started in a tree whose own gate fails: the tree being
        committed decides, so its docs commit goes through."""
        outside = tempfile.TemporaryDirectory()
        self.addCleanup(outside.cleanup)
        gates = Path(outside.name) / "scripts" / "gates"
        gates.mkdir(parents=True)
        (gates / "doc_readers.py").write_text("raise SystemExit(1)\n", encoding="utf-8")
        run, head = self.commit_docs("docs/spec/kit_config_editor.md", None,
                                     cwd=Path(outside.name), place=("--in", str(self.repo)))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotEqual(git(self.repo, "rev-parse", "HEAD"), head)

    def test_a_docs_commit_started_in_a_subfolder_runs_the_gate(self) -> None:
        """The gate is looked for at the root of the tree, not in the folder run from."""
        outside = tempfile.TemporaryDirectory()
        self.addCleanup(outside.cleanup)
        record = Path(outside.name) / "args.txt"
        run, _ = self.commit_docs("docs/spec/other.md", self.recording_gate(record),
                                  cwd=self.repo / "docs")
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertTrue(record.is_file(), "the gate never ran")
        self.assertEqual(record.read_text(encoding="utf-8").splitlines(),
                         ["docs/spec/other.md"])

    def test_a_renamed_read_file_reaches_the_gate_under_its_old_path(self) -> None:
        """Rename detection would list only the new path; the gate's list keeps the old
        one too, which a reader may still open."""
        outside = tempfile.TemporaryDirectory()
        self.addCleanup(outside.cleanup)
        record = Path(outside.name) / "args.txt"
        run, _ = self.commit_docs("docs/spec/kit_config_editor.md",
                                  self.recording_gate(record))
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        # The first commit's record goes, so that only the rename's own run can pass.
        record.unlink()
        git(self.repo, "mv", "docs/spec/kit_config_editor.md",
            "docs/spec/kit_config_editor_renamed.md")
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertEqual(record.read_text(encoding="utf-8").splitlines(),
                         ["docs/spec/kit_config_editor.md",
                          "docs/spec/kit_config_editor_renamed.md"])

    def test_a_commit_saying_nothing_personal_warns_nothing(self) -> None:
        run = self.commit_all()
        self.assertEqual(run.returncode, 0, run.stdout + run.stderr)
        self.assertNotIn("warning", run.stdout)


class Personal(unittest.TestCase):
    def test_each_kind_of_phrase_matches(self) -> None:
        for text in ("postponed until the maintainer is back", "the user's away",
                     "the user was sick", "the maintainer will be on vacation",
                     "while they are away from this PC", "back at the desk",
                     "away from 2000-01-01 for two days", "away for 2 weeks",
                     "taking time off", "out of office"):
            self.assertTrue(personal_matches(text), text)

    def test_work_that_comes_back_is_no_match(self) -> None:
        for text in ("the button is back", "the 262K limit is back", "the maintainer's yes",
                     "waits until the maintainer starts it", "a folder kept away from the tree",
                     "the check is off by one", "four days of logs"):
            self.assertEqual(personal_matches(text), [], text)


if __name__ == "__main__":
    unittest.main()
