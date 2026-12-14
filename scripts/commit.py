"""The way to commit in this repository: checks the message, then commits with it.

    python scripts/commit.py <message file> [git commit arguments...]
    python scripts/commit.py --merge <branch or commit> <message file>
    python scripts/commit.py --in <worktree> ...    either form, run in that worktree

`just commit <arguments>` runs it from the repository's root.

The message is checked by `scripts/gates/commit_message.py` (the first line's shape, type and
length, the blank line before the body, no agent credit); a message that fails is printed with
what is wrong and nothing is committed. The first form then runs `git commit -F <message file>`
with the arguments given (paths, `-a`, `--amend`); the second `git merge --no-ff <ref> -F
<message file>`, so a merge commit's message is checked like any other. `--in` runs either
in another worktree (a sidekick's under `4cc-studio-temp/`): a `cd` chained before the
command makes the agent harness ask the maintainer for permission. The message file is read
from where the script was run, while paths name the worktree's files.

The message, and the lines the commit adds, are searched for phrases saying where the
maintainer is, when they are free or that they are ill (`PERSONAL`), which no tracked file
holds: each match is printed as a warning, and the commit goes on, since a match may be about
something else.

A message file written under `FRESH_SECONDS` ago is refused too: only the command that
commits, or one sent beside it, could have written it, so it skipped the three readings every
message gets (`~/.claude/rules/shakespeare.md`) between being written and being committed.

With no paths and no `-a`, git commits the index alone; the script then names any tracked
file left changed and unstaged. With `-a`, which takes tracked files alone, it commits
nothing while a file is untracked and not ignored, and names it: a new file the commit
needed was once left out that way, and found only after the commit. A commit `--in` another
worktree commits nothing while it would leave a changed or untracked file out, and names
it: a sidekick's worktree is committed whole, and an edit made there after its `git add -A`
was twice left out of the commit, named only once it was made.

A commit that changes a file under `docs/prototypes/` first runs the drafts bundler's test
(`scripts/drafts/bundle_drafts_test.py`, under a second) and commits nothing when it fails:
a draft is pushed for the maintainer to open on the project's pages, often before a
checkpoint, and a template-literal image path once reached CI that way. A commit that
changes a help topic (a `.md` under a crate's `help/` folder) commits nothing unless
`docs/prototypes/help.js` changes in it too: every topic's text is in that file, which only
`just draft-help` writes, and a test in `studio` that a tool's own tests never run fails
while the two differ.
A commit that
changes a file the doc-pointer gate may read (a `.md`, `.html`, `.rs`, `.py`, `.toml` or
`.yml` file or the `justfile`) runs the gate (`scripts/gates/doc_pointers.py`,
under a second) the same way: a broken pointer otherwise surfaces only at the next
checkpoint, which then fails on a docs commit long since made. A commit that changes a `.rs`,
`.toml` or `.py` file runs the comment gate (`scripts/gates/comment_refs.py`, a few seconds)
likewise: a comment citing the project's history otherwise surfaces only at the next
checkpoint, and a test fixture's `# Worklog` line reads as such a comment. A commit that
changes a script test (a `*_test.py` under `scripts/`) runs the wait-bound gate
(`scripts/gates/wait_bounds.py`, under a second) likewise: a test's over-long wait otherwise
surfaces only at the next checkpoint. A commit that changes a `.rs` file under `crates/` runs the
acceptance gate (`scripts/gates/acceptance.py report`, a few seconds) likewise: a test's
miswritten scenario citation otherwise surfaces only at the next checkpoint. It also runs the
colour gate (`scripts/gates/colour_literals.py`, under a second) likewise: a colour written from a
literal failed the next checkpoint. And it runs the
mutation tool's Windows-only scan (`WINDOWS_SCAN`, about two seconds) likewise, as does a commit of
the scan's tables (`WINDOWS_SCAN_TABLES`): a `#[cfg(windows)]` test merged without its entry in
those tables failed the next checkpoint. The scan reads the working copy, so the commit is
refused while it leaves a change to those tables out. A commit that changes a crate's `.rs` file
or `.cargo/mutants.toml` also runs the check that each line-pinned exclusion there still names what
stands at its line (`PINNED`, under a second): a commit that moved such a line failed the next
pipeline, twice in one day. A commit that changes a Python script
under `scripts/` runs `mutants_test.py`'s isolation check (`ISOLATION`, under a second)
likewise, since the check reads the mutation tool's fakes and the tests beside them and scans
every other script's ssh calls: a fake built by hand failed the next checkpoint. A merge runs none of
these gates: each commit it brings in was made through this script. A commit that changes a `.rs` file runs
rustfmt in check mode on the changed ones (`formatted`) and commits nothing when it would
change one: an import out of order once passed the tests and clippy, and failed only the
checkpoint's format gate after the commit. A commit that changes a file under `docs/` hands the changed docs
paths to `scripts/gates/doc_readers.py`, last, which runs the tests of each crate its table
names as reading one (a spec block, the drafts' logos); the commit is refused when those
tests fail: a docs commit otherwise runs no test, and a spec block written ahead of its code once
failed the next checkpoint that way. A tree without that script, a branch held since before it
existed, commits its docs with a line saying no reader ran. A commit (not a merge) that changes
`docs/WORKLOG.md` runs `scripts/pages/roadmap.py` (under a second, before the doc-pointer gate,
which then checks the page's links too), which refuses a worklog item breaking the
convention its header states (otherwise found only by the next checkpoint's test), and
writes the roadmap page, which goes into the same commit: rebuilt by hand, the page fell
behind the worklog. A commit that changes `docs/maintainer/questions.html`,
`proposals.html`, `tasks.html` or `ui_decisions.html` runs `scripts/pages/inbox.py` the
same way and puts the rebuilt inbox page in the commit; a worklog commit rebuilds
both pages. The crate map (`scripts/pages/crate_map.py`) is rebuilt likewise when a
`Cargo.toml` changes. Each of the four pages, the dev cycle chart among them, is also
rebuilt when its own script changes (`PAGES`): a chart whose script was edited after the
chart was drawn was once committed beside it, showing the old text. A script reads the
working copy, so a page whose inputs have a change the commit leaves out (unstaged, or
outside the paths named) refuses the commit, naming them. The pages are staged only once
every check has passed, so a refused commit leaves none staged. After the commit it prints the lines the
scripted pages changed apart from the other files' (`report_scripted`), which git's summary
counts together. A merge rebuilds no page: the branch's commits did, and the lead's worklog
commit after it brings the roadmap and the inbox in step. The one exception is a merge whose
only conflicts are pages a script writes (`finish_merge`): it redraws them from the merged
inputs and makes the merge commit. A merge with any other conflict, or with a page that cannot
be redrawn or whose inputs have a change the merge leaves out, is left unfinished. While a
merge is in progress, `--merge` starts none.

Neither form commits while a `just test-wsl` run reads the tree, which it marks with a file
naming its pid: its tests that read HEAD failed when a merge moved HEAD under them.

Lead, sidekick, reviewer or script, nobody runs `git commit` or `git merge` with a message of
their own any other way: a script that worded its own once made 49 commits no reader of the
log can use. `just gates-changed` checks every commit since its base, which catches one made
around this file before it is pushed.
"""

import os
import re
import subprocess
import sys
import time
from pathlib import Path

import psutil

sys.path.insert(0, str(Path(__file__).resolve().parent / "gates"))
from commit_message import problems
from wsl_tests import RUNNING_NAME as WSL_RUNNING_NAME

# A message file younger than this was written by the command that commits it, or by one
# sent beside it; one written in the call before, and read, was measured at about 3 s, so
# a 5 s bar refused ordinary commits too.
FRESH_SECONDS = 2

# The workspace's `edition` (`Cargo.toml`, `[workspace.package]`), which rustfmt run on a
# file alone cannot read: without it, rustfmt parses as Rust 2015.
EDITION = "2024"

# The maintainer's card pages, whose change rebuilds the inbox.
CARD_PAGES = ("docs/maintainer/questions.html", "docs/maintainer/proposals.html",
              "docs/maintainer/tasks.html", "docs/maintainer/ui_decisions.html")

# Each page a script writes, from the repository's root: the script, the files whose change
# rebuilds it into the commit (matched by the path's end, so `Cargo.toml` is every crate's),
# and what a failed run says. The script itself is among them: a page drawn before its
# script's last edit was once committed beside it. The doc-pointer gate, run after, checks
# the rebuilt maintainer pages' links too; it reads no page under `docs/web/`.
PAGES = (
    ("docs/maintainer/roadmap.html", "scripts/pages/roadmap.py",
     ("docs/WORKLOG.md", "scripts/pages/roadmap.py", "scripts/pages/roadmap_layout.js"),
     "the roadmap page could not be rebuilt"),
    ("docs/maintainer/inbox.html", "scripts/pages/inbox.py",
     ("docs/WORKLOG.md", *CARD_PAGES, "scripts/pages/inbox.py"),
     "the inbox page could not be rebuilt"),
    ("docs/web/dev_cycle.html", "scripts/pages/dev_cycle_map.py",
     ("scripts/pages/dev_cycle_map.py",), "the dev cycle chart could not be drawn"),
    ("docs/web/crate_map.html", "scripts/pages/crate_map.py",
     ("scripts/pages/crate_map.py", "Cargo.toml"), "the crate map could not be drawn"),
)

# A help topic, from the repository's root, and the drafts' copy of the help built from them.
HELP_TOPIC = re.compile(r"crates/.+/help/[^/]+\.md")
DRAFT_HELP = "docs/prototypes/help.js"
# The Windows-only scan: the census of `#[cfg(windows)]` tests against the mutation tool's
# tables, and the test holding those tables against each other, and the files holding them.
WINDOWS_SCAN = ("WindowsOnly",
                "RecheckWindows.test_windows_only_extra_matches_its_files_untagged_lines_alone")
WINDOWS_SCAN_TABLES = ("scripts/mutation/mutants_test.py", "scripts/mutation/mutants.py")
ISOLATION = ("Isolation",)
# The check that each line-pinned exclusion in the mutation tool's config still names what stands
# at its line, which a commit moving that line breaks.
PINNED = ("TestCommand.test_every_line_pinned_exclusion_names_what_stands_at_its_place",)
MUTANTS_CONFIG = ".cargo/mutants.toml"

# Phrases saying where the maintainer is, when they are free or that they are ill, which no
# tracked file or message holds (docs/CONTRIBUTING.md "Commits"). Another wording slips past
# them and a match can be about something else, so they warn and the commit goes on.
PERSONAL = re.compile(
    r"\b(?:maintainer|user)(?:'s|'re| is| was| are| will be) (?:away|back|off|sick|ill"
    r"|unavailable|travel+ing|on (?:holiday|vacation|leave))\b"
    r"|\b(?:away from|back at) (?:this|the|their) (?:pc|computer|desk|machine)\b"
    r"|\baway (?:from \d{4}-\d{2}-\d{2} )?for (?:a|an|one|two|three|four|five|six|seven|\d+)"
    r" (?:days?|weeks?|months?)\b"
    r"|\b(?:on holiday|on vacation|out of office|out of town|sick leave|days off|time off)\b",
    re.IGNORECASE,
)


def main(argv: list[str]) -> int:
    start = Path.cwd()
    inside = argv[:1] == ["--in"] and len(argv) > 2
    if inside:
        os.chdir(argv[1])
        argv = argv[2:]
    merge = None
    if argv[:1] == ["--merge"] and len(argv) == 3:
        merge, argv = argv[1], argv[2:]
    if not argv or argv[0].startswith("-"):
        print(__doc__)
        return 2
    message, rest = start / argv[0], argv[1:]
    # The Shakespeare readings come between writing a text and committing it, so a message
    # written by this command, or one beside it, skipped them.
    age = time.time() - message.stat().st_mtime
    if age < FRESH_SECONDS:
        print(f"commit: nothing committed; {message} was written {age:.1f} s ago, by this "
              "command or one sent with it: read it three times (the Shakespeare rule), then "
              "commit")
        return 1
    found = problems(message.read_text(encoding="utf-8"))
    for problem in found:
        print(f"commit: {problem}")
    if found:
        print(f"commit: nothing committed; fix {message} (docs/CONTRIBUTING.md \"Commits\")")
        return 1
    warn_personal(message.read_text(encoding="utf-8"), "the message")
    reader = wsl_reader()
    if reader is not None:
        print(f"commit: nothing committed; a `just test-wsl` run (pid {reader}) reads this tree, "
              "and its tests that read HEAD fail when a commit moves it: run this again once it "
              f"ends (if none runs, delete {Path(toplevel()) / WSL_RUNNING_NAME})")
        return 1
    if merge is not None:
        # git would refuse to start this merge, and `finish_merge` would then commit the one in
        # progress under this message, whatever branch it brought in.
        if merging():
            print("commit: nothing merged; a merge is already in progress here: finish or "
                  "abort it first")
            return 1
        # A merge with nothing to bring in is a slip: run in the branch's own worktree (a `cd`
        # left behind), or the commit it follows failed. git only says "Already up to date".
        contained = ["git", "merge-base", "--is-ancestor", merge, "HEAD"]
        if subprocess.run(contained).returncode == 0:
            print(f"commit: nothing merged; {merge} is already in {Path.cwd()}'s HEAD: merge "
                  "from the tree that lacks it, after the branch's commit")
            return 1
        code = subprocess.run(["git", "merge", "--no-ff", merge, "-F", str(message)]).returncode
        return code if code == 0 else finish_merge(message, code)
    new = untracked([]) if "-a" in rest else []
    if new:
        print(f"commit: nothing committed; `-a` leaves out the untracked {', '.join(new)}: "
              "`git add` what the commit needs and delete the rest, then commit again")
        return 1
    add_new(rest)
    # After `add_new`, which stages a new file the commit names.
    left = left_out(rest) if inside else []
    if left:
        print(f"commit: nothing committed; a worktree is committed whole, and this leaves out "
              f"{', '.join(left)}: `git add -A` there, then commit again")
        return 1
    changed = changed_paths(rest)
    warn_personal(added_text(rest), "the changes")
    drafts = any(path.startswith("docs/prototypes/") for path in changed)
    if drafts and not passes("scripts/drafts/bundle_drafts_test.py"):
        print("commit: nothing committed; the drafts bundler's test failed (above)")
        return 1
    # Every help topic's text is in the drafts' copy of the help, which only a cargo build
    # writes; a test in `studio`, which a tool's own tests never run, holds the two equal, so a
    # topic committed alone failed the next checkpoint.
    topics = [path for path in changed if HELP_TOPIC.fullmatch(path)]
    if topics and DRAFT_HELP not in changed:
        print(f"commit: nothing committed; {', '.join(topics)} changes the help, and "
              f"{DRAFT_HELP} is not in the commit: run `just draft-help`, then commit both")
        return 1
    pages = [entry for entry in PAGES if any(rebuilds(path, entry[2]) for path in changed)]
    # A script reads the working copy, so an input the commit leaves out would be drawn into
    # a page that matches nothing committed.
    outside = left_out(rest) if pages else []
    for page, _, inputs, _ in pages:
        missing = [path for path in outside if rebuilds(path, inputs)]
        if missing:
            print(f"commit: nothing committed; {page} would be drawn from changes this commit "
                  f"leaves out: {', '.join(missing)}: stage or name them, then commit again")
            return 1
    for _, script, _, failure in pages:
        if not passes(script):
            print(f"commit: nothing committed; {failure} (above)")
            return 1
    scripted = [page for page, *_ in pages]
    docs = scripted or any(
        path == "justfile"
        or path.endswith((".md", ".html", ".rs", ".py", ".toml", ".yml"))
        for path in changed
    )
    if docs and not passes("scripts/gates/doc_pointers.py"):
        print("commit: nothing committed; a doc pointer is broken (above)")
        return 1
    sources = any(path.endswith((".rs", ".toml", ".py")) for path in changed)
    if sources and not passes("scripts/gates/comment_refs.py"):
        print("commit: nothing committed; the comment gate failed (above)")
        return 1
    crates = any(path.startswith("crates/") and path.endswith(".rs") for path in changed)
    if crates and not passes("scripts/gates/acceptance.py", "report"):
        print("commit: nothing committed; the acceptance gate failed (above)")
        return 1
    if crates and not passes("scripts/gates/colour_literals.py"):
        print("commit: nothing committed; the colour gate failed (above)")
        return 1
    # A commit of the scan's own tables runs it too. The scan reads the working copy, so a table
    # change the commit leaves out would pass a commit whose own tree fails the checkpoint.
    if crates or any(path in WINDOWS_SCAN_TABLES for path in changed):
        missing = [path for path in left_out(rest) if path in WINDOWS_SCAN_TABLES]
        if missing:
            print(f"commit: nothing committed; the Windows-only scan would read changes this "
                  f"commit leaves out: {', '.join(missing)}: stage or name them, then commit again")
            return 1
        if not passes("scripts/mutation/mutants_test.py", *WINDOWS_SCAN):
            print("commit: nothing committed; the Windows-only scan failed (above)")
            return 1
    if (crates or MUTANTS_CONFIG in changed) and not passes(
        "scripts/mutation/mutants_test.py", *PINNED
    ):
        print("commit: nothing committed; a line-pinned exclusion in .cargo/mutants.toml no "
              "longer names what stands at its line (above): move it to the line's new place")
        return 1
    # The isolation check reads `fakes.py` and the tests beside it, and scans every other script
    # under `scripts/` for its ssh calls, so any script's commit runs it: left to the checkpoint, a
    # fake built by hand passed its commit and failed there.
    mutation_tests = any(
        path.startswith("scripts/") and path.endswith(".py") for path in changed
    )
    if mutation_tests and not passes("scripts/mutation/mutants_test.py", *ISOLATION):
        print("commit: nothing committed; the mutation tests' isolation check failed (above)")
        return 1
    script_tests = any(
        path.startswith("scripts/") and path.endswith("_test.py") for path in changed
    )
    if script_tests and not passes("scripts/gates/wait_bounds.py"):
        print("commit: nothing committed; the wait-bound gate failed (above)")
        return 1
    if not formatted([path for path in changed if path.endswith(".rs")]):
        print("commit: nothing committed; rustfmt would change a Rust file (above): run "
              "`just cargo fmt`, then commit")
        return 1
    # Last, as the slowest: a crate build. A spec block written ahead of its code passed a docs
    # commit and failed the next checkpoint, since a docs commit runs no test. The gate's own
    # table decides which docs paths are read, in the tree being committed; `--no-renames`
    # keeps a renamed file's old path in the list, which a reader may still open.
    docs_paths = [path for path in changed_paths(rest, renames=False)
                  if path.startswith("docs/")]
    # A branch held since before the gate existed has no table to run; a merge runs no gate,
    # so its readers' tests next run in the pipeline's Linux gates after its merge, which test
    # every crate (the checkpoint's own test run leaves docs-only changes out).
    if docs_paths and not (Path(toplevel()) / "scripts/gates/doc_readers.py").is_file():
        print("commit: the tree being committed has no scripts/gates/doc_readers.py; "
              "no test reading the changed docs runs")
    elif docs_paths and not passes("scripts/gates/doc_readers.py", *docs_paths):
        print("commit: nothing committed; a test reading the changed docs failed (above)")
        return 1
    # Staged only now: a refusal above must leave no page staged for the next commit to take
    # without its input. By a path from the repository's root, whatever the directory run from.
    for page in scripted:
        subprocess.run(["git", "add", "--", f":/{page}"], check=True)
    if scripted and [arg for arg in rest if not arg.startswith("-")]:
        rest = [*rest, *(f":/{page}" for page in scripted)]
    code = subprocess.run(["git", "commit", "-F", str(message), *rest]).returncode
    if code == 0:
        report_left_out(rest)
        report_scripted(scripted)
    return code


def finish_merge(message: Path, code: int) -> int:
    """After a merge that stopped with `code`: when its only conflicts are scripted pages,
    redraws each from the merged inputs and makes the merge commit. Otherwise, or when a page
    cannot be redrawn or one of its inputs has a change the merge leaves out, the merge is
    left unfinished. Both sides of a merge often edit the worklog, and the roadmap page each
    side drew from it then conflicts, though git merged the worklog itself."""
    # A merge git refused leaves no merge to finish, though another operation (a stopped
    # cherry-pick) may hold page conflicts of its own.
    if not merging():
        return code
    conflicts = subprocess.run(["git", "diff", "--name-only", "--diff-filter=U"],
                               capture_output=True, text=True, check=True).stdout.splitlines()
    entries = {page: (script, inputs) for page, script, inputs, _ in PAGES}
    unscripted = [path for path in conflicts if path not in entries]
    if not conflicts or unscripted:
        return code
    # As for a commit: a script reads the working copy, so an uncommitted input would be drawn
    # into a page the merge commit holds. git starts a merge beside a change to a file it
    # does not touch.
    outside = left_out([])
    for page in conflicts:
        missing = [path for path in outside if rebuilds(path, entries[page][1])]
        if missing:
            print(f"commit: the merge is left unfinished; {page} would be drawn from changes "
                  f"the merge leaves out: {', '.join(missing)}")
            return 1
    for page in conflicts:
        if not passes(entries[page][0]):
            print(f"commit: the merge is left unfinished; {page} could not be redrawn (above)")
            return 1
        subprocess.run(["git", "add", "--", f":/{page}"], check=True)
    print(f"commit: redrew {', '.join(conflicts)}, the merge's only conflicts")
    return subprocess.run(["git", "commit", "-F", str(message)]).returncode


def merging() -> bool:
    """Whether a merge is in progress in the current tree."""
    head = ["git", "rev-parse", "-q", "--verify", "MERGE_HEAD"]
    return subprocess.run(head, capture_output=True).returncode == 0


def left_out(rest: list[str]) -> list[str]:
    """The changed or untracked files the commit `rest` does not take: the unstaged changes of
    a commit of the index, the changes outside the paths a commit names, and none with `-a`,
    which refused untracked files before."""
    if "-a" in rest:
        return []
    if [arg for arg in rest if not arg.startswith("-")]:
        every = subprocess.run(["git", "diff", "--name-only", "HEAD"], capture_output=True,
                               text=True, check=True).stdout.splitlines()
        taken = set(changed_paths(rest))
        outside = [path for path in every if path not in taken]
    else:
        outside = subprocess.run(["git", "diff", "--name-only"], capture_output=True,
                                 text=True, check=True).stdout.splitlines()
    return outside + untracked([])


def rebuilds(path: str, inputs: tuple[str, ...]) -> bool:
    """Whether a change to `path` (from the root) rebuilds a page with these `inputs`."""
    return any(path == name or path.endswith(f"/{name}") for name in inputs)


def report_scripted(scripted: list[str]) -> None:
    """Prints the lines the files this command rebuilt changed in the commit just made, apart
    from the other files': git's summary counts them together, and the roadmap page alone can
    move hundreds of lines. Prints nothing when none of them changed."""
    if not scripted:
        return
    numstat = subprocess.run(["git", "show", "--numstat", "--format=", "HEAD"],
                             capture_output=True, text=True, encoding="utf-8", check=True).stdout
    rebuilt = []
    added = deleted = 0
    for row in numstat.splitlines():
        plus, minus, path = row.split("\t", 2)
        if plus == "-":  # a binary file, which has no line counts
            continue
        if path in scripted:
            rebuilt.append(f"{path} +{plus} -{minus}")
        else:
            added += int(plus)
            deleted += int(minus)
    if rebuilt:
        print(f"commit: rebuilt by script: {', '.join(rebuilt)}; the other files: "
              f"+{added} -{deleted}")


def report_left_out(rest: list[str]) -> None:
    """After a commit of the index alone (no paths, no `-a`), names the tracked files still
    changed and unstaged. Such a commit is sometimes meant, so this only reports; but an edit
    made after a `git add -A` was once merged without, the commit having taken the index."""
    if [arg for arg in rest if not arg.startswith("-")] or "-a" in rest:
        return
    left = subprocess.run(
        ["git", "diff", "--name-only"], capture_output=True, text=True, check=True
    ).stdout.splitlines()
    if left:
        print(f"commit: left out, changed but not staged: {', '.join(left)}")


def add_new(rest: list[str]) -> None:
    """Stages the untracked files among the paths `rest` names: `git commit <paths>` refuses
    a path git does not know ("did not match any file"), so a new file named beside changed
    ones failed the whole commit. An ignored file is not listed as untracked, and stays
    refused."""
    paths = [arg for arg in rest if not arg.startswith("-")]
    if not paths:
        return
    new = untracked(paths)
    if new:
        subprocess.run(["git", "add", "--", *new], check=True)


def untracked(paths: list[str]) -> list[str]:
    """The files under `paths` git does not track and does not ignore, named as `paths` are,
    from the current folder; with no paths, those of the whole tree, from its root.
    `ls-files` alone lists only the current folder's, from it."""
    scope = ["--", *paths] if paths else ["--full-name", "--", ":/"]
    return subprocess.run(
        ["git", "ls-files", "--others", "--exclude-standard", *scope],
        capture_output=True, text=True, check=True,
    ).stdout.splitlines()


def changed_paths(rest: list[str], renames: bool = True) -> list[str]:
    """The files the commit `rest` describes changes: the paths it names (or, with none,
    what is staged) against HEAD, `-a` taking every tracked change. `renames` False lists a
    rename under both its old and new path, for the doc-readers gate, whose table may name
    the old one a reader still opens."""
    paths = [arg for arg in rest if not arg.startswith("-")]
    rename = [] if renames else ["--no-renames"]
    if paths or "-a" in rest:
        command = ["git", "diff", "--name-only", *rename, "HEAD", "--", *paths]
    else:
        command = ["git", "diff", "--cached", "--name-only", *rename]
    return subprocess.run(command, capture_output=True, text=True, check=True).stdout.splitlines()


def added_text(rest: list[str]) -> str:
    """The lines the commit `rest` describes adds, over the same files as `changed_paths`."""
    paths = [arg for arg in rest if not arg.startswith("-")]
    if paths or "-a" in rest:
        command = ["git", "diff", "-U0", "HEAD", "--", *paths]
    else:
        command = ["git", "diff", "--cached", "-U0"]
    diff = subprocess.run(command, capture_output=True, text=True, encoding="utf-8",
                          errors="replace", check=True).stdout
    return "\n".join(line[1:] for line in diff.splitlines()
                     if line.startswith("+") and not line.startswith("+++"))


def personal_matches(text: str) -> list[str]:
    """Each `PERSONAL` match in `text`, with some words around it. The text is flattened
    first, so a sentence wrapped across lines still matches."""
    flat = " ".join(text.split())
    return [flat[max(0, m.start() - 40):m.end() + 40] for m in PERSONAL.finditer(flat)]


def warn_personal(text: str, where: str) -> None:
    for snippet in personal_matches(text):
        print(f"commit: warning: {where} may say something personal about the maintainer, "
              f"which no tracked file holds (docs/CONTRIBUTING.md \"Commits\"): ...{snippet}...")


def passes(script: str, *args: str) -> bool:
    """Runs a check script of the tree being committed; whether it passed."""
    root = toplevel()
    # The tree being committed, which `--in` may make another worktree than this file's.
    # `roadmap.py` opens its input by a path relative to the root.
    command = [sys.executable, str(Path(root) / script), *args]
    return subprocess.run(command, cwd=root).returncode == 0


def formatted(paths: list[str]) -> bool:
    """Whether rustfmt leaves the Rust files `paths` (from the root, deleted ones skipped) as
    they are, under the repository's `rustfmt.toml`. Run from the root, so rustup takes the
    toolchain `rust-toolchain.toml` pins."""
    root = toplevel()
    present = [path for path in paths if (Path(root) / path).is_file()]
    if not present:
        return True
    command = ["rustfmt", "--check", "--edition", EDITION, "--", *present]
    return subprocess.run(command, cwd=root).returncode == 0


def wsl_reader() -> int | None:
    """The pid of the `just test-wsl` run reading this tree, from the file it keeps there
    (`wsl_tests.RUNNING_NAME`); `None` with no file, or when the pid it names no longer runs (a
    killed run's)."""
    try:
        pid = int((Path(toplevel()) / WSL_RUNNING_NAME).read_text(encoding="utf-8"))
    except FileNotFoundError:
        return None
    return pid if psutil.pid_exists(pid) else None


def toplevel() -> str:
    """The root of the tree being committed."""
    return subprocess.run(
        ["git", "rev-parse", "--show-toplevel"], capture_output=True, text=True, check=True
    ).stdout.strip()


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
