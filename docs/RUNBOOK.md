# Runbook

What is true of this project alone about how its work runs: its checkpoint and the records it
keeps, its mutation runs and the VPS that shares them, its scratch folder and tools, what its
machine asks of the agents, what a phase's close and a release mean here, what a brief and a
review name here, and which of its surfaces are in which review tier. How the work runs in any
project is the development cycle's (`AGENTS.md` "Who reads what"); where the two differ, this
file wins. The maintainer's card pages (questions, proposals, tasks, UI decisions) are kept
outside this repository. Read a section before starting what it covers.

## How the work runs

This section holds this project's checkpoint and pipeline, and where its records and looks are
kept; the order of the work, in any project, is the development cycle's.

**The checkpoint, the pipeline and the push are the development cycle's commands** (`tend
checkpoint`, `tend pipeline`, `tend push`), as is every other `tend` command in this file, and
`bonsai.toml` says what they run here. A checkpoint is `just gates-changed` and the diff's
mutation run (`tend mutants_diff`), each since the last commit that passed it. Without the
cycle, the same gates are `just gates-changed <commit>`, and a mutation run is plain `cargo
mutants` (`CONTRIBUTING.md` "Mutation runs").

- **The mutation run's jobs go to the mutation driver** ("Mutation runs and the VPS"), so the
  driver must be running on this PC.
- **The gates of a checkpoint run on Windows**, and the Linux gates on one of two routes. `main`
  can be pushed only once both have passed.
- **The VPS is the default route** (`tend pipeline`): `tend remote_gates`, started beside the
  checkpoint.
- **WSL is the other** (`tend pipeline --on wsl`): `just gates-wsl`, after the checkpoint, which
  the route runs under `tend driver hold-while`; run by hand, the recipe holds no lane. The
  lead takes it only when a deadline is tight and the VPS is busy. WSL's VM runs at normal
  priority whatever starts it, so its gates are the one job on this PC that does not yield to
  the maintainer's programs. It would be quicker: its clone keeps its build between runs, so
  its gates take about six minutes, where the VPS's take eight, built cold; and its setup
  installs CI's Python packages itself, where the VPS's are installed by hand.
- **`tend pipeline --local`** skips the Linux gates, for when neither machine can take them. Its
  mutation jobs still go to the VPS, and a job that cannot be sent runs on this PC, its extra
  shards included. When the VPS cannot take those either, `--local --no-mutants` leaves them to
  the next checkpoint.
- **Stopping a pipeline starts on the VPS** when its gates run there. They are the service
  `studio-gates`, which outlives the run on this PC, so it is stopped first, from Git Bash:
  `/c/Windows/System32/OpenSSH/ssh.exe bonfire "sudo -n systemctl stop studio-gates"`. This PC's
  side of the gates then ends by itself, clearing their build cache there and letting the VPS lane
  go on. The rest is the development cycle's.

Wherever the Linux gates run, they first hold that machine's mutation lane, so that it starts no
new shard. On the VPS they then wait for the shard it is running to end, and for any other remote
gates run from this PC (the remote lock). In WSL they build beside the shard.

A pipeline is refused before it starts when its route cannot take the gates: WSL's VM will not
start, or the VPS cannot be reached, is running its gates unit or is short of disk. A shard
running in the VPS lane is no reason to refuse, since the gates wait for it.

The VPS's gates start beside the checkpoint, not after it, because their hold keeps the VPS lane
from starting any queued shard until they end, the checkpoint's own among them, while this PC's
lane still takes them. Started after the checkpoint, they had to wait for each of those shards.

A pipeline runs in the gate worktree, `../4cc-studio-temp/gate`, which has its own `target/`.
The handover's sync stamps what `tend checkpoint status` prints into the handover, and ends
with an error once more than ten code commits are past the gate.

**One home per event.** What happened is written once:

| Event | Its one home |
|---|---|
| A choice made where the plan was silent | the plan edit and its `DECISIONS.md` entry |
| A step's state | its worklog line |
| What a commit did and why | the commit message; `docs/LOG.md` is frozen at 2026-11-11, and the dated log since is `git log` |

**The spec changes with its code, never ahead of it.** A decision about something already
built, whose code is not changed yet, edits no spec section ahead of that code: its spec text
lands in the commit that changes the code. The spec says what the suite
does now, and some tests compare spec text with the code's output (`scripts/gates/doc_readers.py`
runs them when a commit touches such a file).

**A step collapses when it closes.** A closed worklog step is one line: its ID and title,
the date, the landing commit, one clause of what it delivered, with its `manual: checked`
lines under it. An open step keeps what is left to do and what its doer needs.

**Looks owed have one home each.** Every check that only the game or the built window can
make, and that is still owed, is written down once. Those the in-game harness can make
(`scripts/ingame/`, with OBS when the maintainer has not set it off-limits) are lines of the
worklog's "Pending looks" section, ordered by what a wrong result would cost; those only the
maintainer can make are cards on the maintainer's tasks page. A step or a decision that says
"not checked in game" adds its line or card in the same edit. The lead sends what the harness
can make to an in-game run ("Agents and harness") whenever the list holds a game-facing write,
and hands the maintainer the rest as one batch per game session. The
cards run on one build, a release build copied to `4cc-studio-temp/tasks_build/` and named in
the tasks page's intro with its commit; a card that needs a later commit refreshes the copy
and the intro in the same edit (never while the maintainer has it open: copy beside it then).

**A tool whose draft is not buildable gets no work on its built UI.** No slice changes its
look, and no difference between its built window and its draft is captured, logged or fixed,
until the maintainer calls its draft buildable. A buildable draft can still change later; it
is the one the build follows meanwhile. Which drafts are buildable is listed in the worklog's
"Current status", and a tool not listed there has none. A change to such
a tool's code that a member does not see (a rename, a test) still lands, and a test that
clicks its UI is fixed in the test.

**How a built window is looked at.** The release build is captured at each state the look names, with
the draft rendered at the same state beside it. `tend look` starts, drives and captures a copy of the
program, which `scripts/built_window/setup.py` fills first (that folder's `README.md`). The states
include each tool's first open, from a fresh start, beside the draft's first view: the Ruleset
editor once opened on a full page where its draft opens a dialog. A difference traced to a
draft's CSS rule is searched for in that rule's other selectors too (`.sel` in the help's tree
and in its search results), since a slice that missed one usually missed its siblings. A build
handed to the maintainer to try a screen is first walked in the built window as a member would
use it: into the screen from each screen that leads there, and out of it by each way out, a
capture each, so that a way in or out no scenario names is still seen once.

**A draft edit that changes what a screen does starts in the decisions log.** Before a draft
edit changes what a screen does, not only how it looks, `DECISIONS.md` is searched for that
behaviour: an entry found is followed, or argued against with the maintainer before the edit.

**Counts over the real exports come from the kept index.** `scripts/census/` builds an index
of the export library's textures and model references in `.census/` (gitignored, and never
emptied by a disk cleanup) and answers a question about them in seconds, each count beside a
control count (`scripts/census/README.md`). A count that a spec section, a decision or a
ruling cites is cited as its query, not as a scratch file: three such files were gone when
they were next needed.

## Mutation runs and the VPS

How the mutation runs are run, answered and shared out between this PC and the VPS is the
development cycle's. This section holds what is true of this project alone.

**The VPS is `bonfire`**, an alias in `~/.ssh/config`, which the user environment variable
`STUDIO_MUTANTS_REMOTE=bonfire` names on the maintainer's PC. By hand from Git Bash, it is
`/c/Windows/System32/OpenSSH/ssh.exe bonfire`.

**The driver starts at logon.** A file in the maintainer's Startup folder,
`utw_mutation_driver.vbs`, starts this PC's lane hidden, from the main tree, once the VPS
answers over ssh or after 5 minutes without an answer, since the driver's start removes the
VPS's orphaned jobs. Its log is `.tmp/driver_pc.log`, the one before kept as
`.tmp/driver_pc.prev.log`, and a start by hand after a stop writes to the same log.

**What the VPS has for this project's gates.** Its rustup's default toolchain is the one
`rust-toolchain.toml` pins, set again with each bump (`rustup default <version>`), since outside
the clone nothing else picks one. `cargo-about` 0.9.2 is in `~/.cargo/bin` too (the release
workflow's version, `--features cli`), so `tend remote_gates just release <version>` packs a
Linux bundle there, into the clone's `target/dist`. A bundle built on the host asks for a newer
C library than the release workflow's (glibc 2.39, where the workflow builds on Ubuntu 22.04),
so it serves a test, never a release: a Linux bundle handed to a member comes from WSL ("A
hand-given build"). The packages CI installs through pip come to the VPS's Python from Debian's
packages instead:

- Pillow from `python3-pil` (11.1.0 on Debian 13, where CI pins 12.3.0): `just test` runs the
  drafts tooling's tests, which read images through it, and without it the recipe stopped there
  with the tests after it unrun;
- psutil from `python3-psutil` (7.0.0, where CI pins 7.1.0), for the process-tree tests of
  `run_tests.py`.

A package added to CI's `pip install` line is installed there too, from Debian's package.

**The VPS's production service comes first**: the mutation runs and the gates there run
memory-capped and at idle CPU priority, and the VPS itself is never stopped. The service is used
by nobody for now, so the project may fill the host's disk but for the 2 GiB it leaves the
host's own system.

**When the maintainer's PC is suspect, the heavy runs go to the VPS.** Four `MEMORY_MANAGEMENT`
bugchecks there, the last during a run and all four in `rustc.exe` at one kernel site, once
moved them until third-party drivers were removed. The switch stays for the next time, and is
off now.

## The scratch folder

This section names this project's scratch folders and tools, how its builds are cleaned up and
where a mutation run is kept; what any project's scratch folder asks, and how mutation runs are
cleaned up, is the development cycle's.

**`.tmp/` holds one folder per subphase, inside its phase's folder** (`phase_04/4_17/` for
every 4.17 slice's briefs, reports, diffs, logs and probes; a release's steps under
`release_0_0_1/`, `release_0_0_2/`; a named folder of no one step in its phase's folder when it
has one, else in `topics/`). The top level keeps only what a path names from outside: `lead/`
(the lead's live notes and handover), `sidekick/` (the sidekick launcher's), `reference/` (cup
material), the folders scripts default to (`ingame/`, `library_parity/`, `draft_shots/`,
`draft_compare/`, `0_0_1s4t_v2/app`, the built-window copy), the two files the lead's tools
append to (`report.md`, an autonomous run's step summaries, and `duck_rulings.md`, the review
rulings), and a folder a running job is writing until the job ends.

**`.old/` holds what is done with**: a closed phase's folder whole, a topic untouched for weeks.
A cleanup may delete it once checked that nothing in it is needed: a save backup never goes
with its folder (it moves aside to `.tmp/kept_saves/` first), and what may be the only copy of
cup data is asked about.

**A pointer into `.tmp/` in a document is a historical note**, never kept current: what matters
past its step is in the documents, and scratch is scratch. A folder's name being unique, a
stale path still finds it (`.tmp/4_17/` is `.tmp/.old/phase_04/4_17/` now) through the
Everything index. A file found by name goes through that index too, never a recursive search:
`.tmp/` holds tens of gigabytes, saves and CPKs among them.

**Temporary folders outside the repository** (a git worktree for a review, a side-lead, a
release or in-game build) go under `../4cc-studio-temp/<name>`. A slice's worktree, or a
review's, has its `.tmp/` copied to main's `.tmp/worktrees/<folder>/` before it goes, and a
release's or an in-game build's worktree goes once its work is done. None but the
pipeline's `gate` ("How the work runs") is kept for reuse: a new one at the commit in question
is quick to add.

**The history was rewritten twice.** It was reworded and force-pushed on 2026-11-04 (old refs
in `refs/archive/pre-reword/`), and rewritten again from 2026-12-01 on and force-pushed on
2026-12-16 (old tips in `refs/archive/pre-2026-12-16/`): a clone or worktree made before holds
the old history, so it refetches and never merges it back. A whole-crate mutation run launched
from a commit the second rewrite replaced names the old one, which `tend mutants_diff
--checked` refuses as no ancestor of HEAD: the crate is recorded from a run launched since.

**A script likely to be run again goes in `scripts/`**, with its usage in the docstring, its
paths from the repository root or an environment variable rather than a scratch path, and a
line here or in the folder's `README.md`.

**The tools.** The agents' own tooling is not the project's and stays out of the repository, in
`~/.claude/tools/` on the maintainer's machine: the below-normal build wrapper, the safe amend,
the sidekick launcher and its waiter, the detached runner, the context and disk watchers, the
handover's stamp, the review-cost readers and the waiter on a GitHub run (`gh_run_wait.py`,
which keeps waiting through a network error where `gh run watch` stops); each takes the
repository from the directory it runs in. The project's own are under `scripts/`:

- a release candidate: `scripts/release/build_remapped.py` builds the release exe with `just
  release`'s flags and checks it leaks no local path, and `scripts/release/make_candidate.py
  <commit>` stages the unpacked bundle from it in `../4cc-studio-temp/candidate-<version>`;
- a draft: `scripts/drafts/sgrep.py <file> <regex>` greps it past its embedded data rows;
- a review: `acceptance_ids.py <ID or prefix>...` (a scenario's definition, citations and
  manual checks);
- a release: `win7_imports.py <exe>` (imports Windows 7 lacks) and `bloat_compare.py <old>
  <new>` (two `cargo bloat --crates` tables);
- the bundled fonts: `cut_flex.py` and `symbols_used.py` (`resources/fonts/README.md`);
- a save or a binary: `unwesys.py` (inflate WESYS-wrapped files) and `strings.py`;
- a capture: `crop.py`;
- a console check: `conpty_run.py` (runs a command under a real terminal).

Each says its usage in its docstring.

**A mutation run kept past the next run that sets its results aside** (for a diff run, any
later diff run; for a whole-crate run, the crate's next one) goes in
`.tmp/<subphase>/mutants_<step>_<what>/` before that run starts, with its summaries alone:
whole-folder copies once grew `.tmp/` to 17 GB.

A sidekick tree's `target/` goes once its slice is merged and no rework is coming
(`python scripts/builds/clear_targets.py sk_<step>`, run first with `--dry-run`, which lists
what it would remove; it refuses an unmerged or unclean tree and one a running process works
in):
left for the next disk alarm, six finished trees held 108 GB on 2026-11-21.
When C: fills, a finished tree's `target/` can go whole, and the main tree's `target/debug`
once nothing builds there (254 GiB on 2026-10-26, mostly stale `deps`): cargo rebuilds them,
each run rewrites its generated config, and the cost table lives outside every `target/`.

A tree whose next build should stay quick (main's, the gate's) loses only what its current build
does not need: `python scripts/builds/clear_caches.py [--dry-run] [--over GB] <name>...` (`main`
or a folder under `4cc-studio-temp`) removes its incremental caches, the tests' scratch and the
older builds `scripts/builds/stale_deps.py` finds, refusing a tree a build or test runs in.
A pipeline runs it on main and the gate before it starts, as `bonsai.toml`'s `[pipeline]`
says, and clears a tree only when its `target/` holds more than the size given there, so
neither needs it by hand.

Before a pause of days, when only mutation runs will build, the gate's and main's `target/`
can go whole: `python scripts/builds/clear_for_pause.py main gate` lists what it would remove,
and `--apply` removes it. It keeps the test timings
(`run_tests_times.json`) and packed archives, and refuses a target a running process uses
(113 GB on 2026-11-24).

## Agents and harness

This section holds what this project's machine, builds and in-game checks ask of the agents;
how agents are run and watched, in any project, is the development cycle's.

**In-game checks are run by an agent on a cheap model that reads pictures, never by the lead.**
Driving a game is dozens of screenshot-and-input turns. The lead builds the binary and compiles
the CPK, then briefs the check like any
other step: the scenario or question, the game and its test slot, the folder the screenshots
go to (`.tmp/<step>/ingame/`), and, for each thing to look at,
what a pass and a failure would look like. A brief that has the run read a save with the
CLI names a copy of `utw.exe` in the run's own folder, never main's `target/debug/utw.exe`:
while that binary runs, Windows keeps the file locked, so a build on main cannot replace it.
The agent runs `scripts/ingame/` (its README is the brief's reading): the pad and OBS only, never keys or the screen, which take the
maintainer's keyboard; `saves.py backup` before anything that changes a save and `restore`
after; the game closed and `install.py revert` run at the end, pass or fail. Its report gives,
per thing looked at, the verdict, the screenshot file that shows it, and what in the image
shows it. The lead then reads only those key images, and only where a verdict matters to what
it lands or is uncertain; the rest of the run stays unread. A PES 18-21 check whose timing
matters (a match, a cutscene) holds every cargo command on the machine while the game runs (the
lead's builds and gates included); a look at a player in Edit mode does not, since the builds run
below normal priority. The brief says which game, so the lead knows when to wait.

**Parallel worktrees never share a `target/`.** Each worktree's builds go to its
own `CARGO_TARGET_DIR` (`../4cc-studio-temp/wt-<x>/target`), at `CARGO_BUILD_JOBS=4`. Cargo names a workspace crate's build output by its path relative
to the workspace root, so every worktree writes the same file name for the same crate, and a
build in one worktree takes another's output as up to date: one `save_editor` build once
linked another worktree's `aatf` (a constant reported missing in a tree that has it). Cargo's
lock on a shared folder serializes builds but does not stop this. Each folder costs a full
build and about 40 GB of disk; a worktree that only edits documents or scripts builds nothing,
so it costs neither. The one
exception is a release candidate's staging worktree, which builds the candidate into the main tree's
`target/` to spare a full build; afterwards the main tree's next build takes the candidate's
crates as up to date. So after staging, touch every file `git diff --name-only
<candidate> HEAD -- crates Cargo.toml Cargo.lock` lists in the main tree before its next build
(`.tmp/lead/touch_diverged.py <candidate>` does it); the staging worktree also needs an empty
`target/` of its own (`WORKLOG.md` Issues).

**At most three cargo builds at once, on the whole machine**: the machine has three build
slots (`scripts/gates/build_slot.py`), and each build waits for one. A justfile line that
compiles starts with `{{build}}`, which on Windows waits for a free slot and holds it until the
line ends; builds that wait start in the order they asked, and a build started inside a slot
(a script's own `just` calls) takes none. This PC's mutation driver lane takes a slot for each
shard and each recheck it runs here, and keeps one while it is held, since the hold is there to
keep the PC light. A pipeline holds slots only through its recipe lines: one on the VPS, or
with `--local`, holds none while its checkpoint waits on the driver, and one on WSL holds one
while its Linux gates build there. A sidekick compiles for under a third of its run, so it
is launched whenever work is ready for it, and its builds queue for the slots. A time-sensitive build, such as a test build the maintainer asked for,
starts at once past the limit with `UTW_BUILD_NOW="<why>"` in its environment, `<why>` a
sentence saying why it cannot wait; it still counts while it runs. `python
scripts/gates/build_slot.py --status` lists the builds running and waiting. A running build is
never stopped. With the Optane's 64 GiB swap on `F:`, three builds at once do not risk
exhausting memory.

**Every build and test job runs at below-normal priority**: at normal priority two jobs left
the maintainer's machine barely usable, while a below-normal one yields every processor to
their own programs and slows only while they use it. The priority is inherited, so it is set
where a job starts. Every `just` recipe lowers itself: on Windows the justfile's shell is
`scripts/gates/low_priority.py`, which sets the priority on
itself before it starts each line, and keeps the job off two logical processors, one core. To run a gate
at full speed, set `UTW_PRIORITY=normal` in the environment. So cargo runs only
through `just`: a recipe where one fits, and `just cargo <args>` for the rest (a package's
tests, a release build). The mutation runs start cargo-mutants lowered themselves. A job
found at normal priority is lowered with its whole process tree
(`~/.claude/tools/lower_tree.ps1 -Match <text>`, adding `-Free 2` to take it off one core too).

**A build or test run is stopped with `just stop <tree>`** (a worktree's name or path; none for
the tree the command runs in), never by ending its shell alone, which leaves the script inside
it running: a stopped gate script once went on to its next stage beside its rerun, both writing one log.
`scripts/builds/stop_builds.py` stops the tree's cargo,
rustc and test binaries and the scripts that launched them, while an agent's own session in
the tree keeps running; `--list` shows what it would stop.

**A headless sidekick's launch prompt asks for every cargo command in the foreground**, with a
timeout of up to 600000 ms, splitting the packages over several calls when one would take
longer: what it starts in the background dies with its session.

**The overseer**, which reads the lead's work once an hour, runs detached on the lead's
session: `~/.claude/tools/overseer_live.py <session> --work ../4cc-studio-temp/overseer_live
--worklog docs/WORKLOG.md --at-minute 2`, its log `.tmp/overseer_live.log`. While one of its
notes waits, the watcher's probe `.tmp/lead/note_probe.py` wakes an idle lead.

## Phases and releases

This section says what each step of a phase's close and of a release's cut means in this
project, and how its side lines and hand-given builds are made; the order of a close and of a
cut, and their reasons, are the development cycle's.

**Before a tool phase** (any phase whose deliverable is a tool crate, or savefile writing): the
tool's plan gets an "Acceptance" section: stable-ID, GIVEN/WHEN/THEN scenarios for the
user-observable behavior that phase delivers (format in `CONTRIBUTING.md` "Testing"). Written
just-in-time for that phase only, never for the whole project up front: requirements written far
ahead of the code that meets them go stale. Lib phases do not get one; for a format crate the
fixture and the parity standard *are* the spec. A scenario for something a legacy tool already
does (a control Studio keeps or replaces) states the effect read from that tool's source, citing
the function, never one inferred from the control's name: SE-GUI-08 was written from the plan's
"drag-and-drop reordering replaces the up/down spinner" and reordered the roster, where
4ccEditor's spinner trades the two players' records between their ids, and the draft built on it
carried the error two more days, every review checking the draft against the scenario.

**What a save's numbers mean is read off the game's own screens.** A save holds numbers, and we show
many of them as words: 0 is Wide, 1 is Centre. When two words are swapped, every test still passes,
because our code writes and reads with the same table, and the game hands the number back unchanged.
0.0.1 went out with Attacking area reversed in this way. Its words came from a comment in 4ccEditor's
source, the comment was wrong, and no look in the game had covered that setting. So:

- **Before a release calls a PES version supported, that version is read back whole** (SE-GAME-01 to
  03): `import-toml` writes a Team TOML that sets every value apart from the save's into a copy of a
  save, and an in-game run compares each row of Edit mode with the file. The first one, on PES 2019,
  showed the reversed setting on all three presets.
- **Slices that add a stored value, move it or change its word** add a line to the worklog's "Pending
  looks" in their own commit, to read that value back on the supported versions that have it. The
  release that would first ship the change waits for that look, a 0.x.x release too.
- **Older tools are compared with each other before their words are taken.** 4ccEditor and SEN:P-AI
  were written apart, and they disagreed on Attacking area. Tools that agree do not replace the look.
  They count only for values that no screen shows, which the save's specification lists with what we
  know of each (`spec/pes_savefile/verification.md`).

**Closing a phase** takes the development cycle's four steps; here each means:

1. **Converge**, against the phase's plan sections and its acceptance IDs. The lead's
   design-health pass runs over the phase's crates, and beside the design sweep ("Lead and
   sidekick") it holds:
   - every `pub` item listed with the consumer that justifies it: a crate, the CLI, the
     bindings, or a plan section naming one;
   - `tend mutants_diff --closure` (a diff run, the extra kinds included, over what each crate
     changed since its last triaged whole-crate run) over the phase's crates, every survivor
     triaged (`CONTRIBUTING.md` "Mutation runs");
   - `just citation-audit`, every flag ruled (`CONTRIBUTING.md` "Citation audit");
   - for a crate that reads a file format, a **census**, since fixtures and mutation runs only
     test the files someone thought to add: every file of that format on the
     maintainer's machine (found through the Everything index, archives opened) run through
     read, the semantic round trip and `check`, tallied by outcome, each failing class
     diagnosed before it is fixed or recorded as a refusal, and re-run after every fix with a
     regression check (`scripts/census/`: the file list, the tally and the regression check;
     its README says how a run fits them). A census of a bit-packed format also tallies the
     bits real records set that no schema field covers: a round trip keeps them, so only this
     tally shows a field modeled too narrow (one found PES 18's dribbling-arm motion read as 2
     bits of 3, misread for 2,808 players).
   - for a phase that changes the Compiler or the Export upgrader, a rerun of the upgrade
     census and of our compile of the library, compared entry by entry with the last
     checkpoint (`scripts/library_parity/`, its README's rerun order;
     `spec/team_compiler/testing.md` "Testing: parity against Red (adapted from Blue)"), each
     changed entry traced to a commit of the phase or fixed; Red is not run.

   The closure run happens twice: in the lead's audit, where its survivors seed the first
   rework brief, and once at close, after the reviewer loop ends. The rework rounds in between
   are measured together, one `tend mutants_diff <the parent of the first slice's merge>` as
   each review loop starts, over its slices ("Lead and sidekick", the mutation run). Neither
   run holds the work up: the next phase starts while a run is under way, and the closing
   phase keeps its row open until the run's survivors are triaged and their tests land. The
   whole-crate runs are not part of the close: the rolling job runs them one after another
   ("Mutation runs and the VPS"), and each one's survivors are triaged when it ends.
2. **Move** what the phase delivered from `docs/plans/` to the same file and heading in
   `docs/spec/`. Acceptance IDs stay, as the behavior contract, and future-tense wording is
   converted; a section partly delivered keeps its heading in both trees, the plan's part
   pointing at the spec section it builds on. `just doc-pointers` then lists every pointer
   left naming the old tree, and code points at the spec alone. `GLOSSARY.md`'s rows for the
   moved terms are repointed by hand, since a pointer into a plan file that still exists (as a
   stub naming its spec twin) resolves and the check passes it. The gates run after the move,
   comment-only edits included, since a comment can sit inside text a test pins: one repointed
   in `aatf`'s hashed `logic.rhai` left the crate's close mutation run's baseline failing.
3. **Collapse** the worklog's step list to the phase row, keeping its `manual: checked` lines,
   which are the manual scenarios' proofs (`CONTRIBUTING.md` "Testing").
4. **The root `README.md`** says what the suite does now, the phases done and the one next,
   in words for someone who has never opened `docs/`: it is the first page a visitor reads.
   It gives no number that goes stale between two closes, such as how many tests there are.

**Cutting a release.** A release whose phases are still open gets the converge and its
design-health pass over what it ships, before the cut. One part of that pass never holds a
0.x.x cut: the closure run over its crates. Every slice a release ships had its diff run,
which tests the mutants of the lines it changed. During 0.x.x the project releases, then
patches what the closure finds afterwards: a hobby project's previews can afford the
concession, and its members get fixes sooner than a release held for the run would give them.
The run comes after the cut, and its survivors' tests go into the next release, or a patch
when a survivor hides a real bug. From 1.0.0 on, the closure's survivors are triaged before
the cut.

The maintainer approves the release's `CHANGELOG.md` section before every cut, on main or a
side line. The lead drafts it from the `[Unreleased]` lines, and the cut, its version bump
included, starts only after the approval.

**Preparing a cup's ruleset.** A cup's rules page is usually a copy of another cup's with some words
changed, and the changed words are easy to read past. Tag Team Cup 7's page gave its shortest players
one more skill card and one more COM style in its table. Its list said only "one additional card", which
are the 4cc's words. The ruleset followed the list, no test or review noticed, and 0.0.3 told teams
that legal players broke the rules. So every built-in ruleset is prepared in these steps:

1. **Compare the page with the page or pages it was copied from**, by script. Copy the text of each out
   of the browser into a file, then run `scripts/rulesets/page_diff.py` on their rules sections. Each
   line it prints gets a ruling of its own. Only lines that are the same word for word may be read as
   they are in the other cup's ruleset. The script doesn't compare the order of the lines, so check by
   eye that each rule still stands under the same heading. Pages written anew have nothing to compare.

   Keep the files, and name the day they were saved in the plan's section on the ruleset, because
   organizers go on editing their pages. Before the release, save the cup's page again and compare it
   with the kept one, by the same script.
2. **Quote the page in the plan.** Each row of the ruleset's coverage table quotes the sentence it
   covers. Where the page states a rule twice in different words, as in a list and a table, ask the
   organizer which one holds, even when one of them looks like a slip.
3. **Test it with players made from the page alone.** Someone who has seen neither the ruleset nor the
   coverage table writes a legal team, then changes it one rule at a time, to just inside and just
   outside what the page allows. Each team goes into a save with `UTW save-editor import-toml`, and is
   judged with

       UTW save-editor check-aatf <save> --rules <ruleset>

   where `<ruleset>` is its short name (`ttc7`) in a build that holds it, or a `.4ccrules` file.
   Without `--rules`, the teams are judged by the ruleset picked in the Save editor. Whatever is judged
   otherwise than the page says is a mistake in the ruleset or a question for the organizer. Run the
   same teams again on the program in the release's draft, before it is published.
4. **Have the organizer confirm examples before the release**: for each pair of a tier and a height
   bracket that the rules allow, one player with everything allowed, the cards, positions and stats
   written out.

**Releasing a side line.** A side line is a branch released on its own from the same
repository, such as the PES 2014 builds on `pes14`. Its releases need a tag prefix of their
own, so that the update check never offers a side line's build to a member on main, nor
main's build to a member on the side line. On the branch:

1. set `TAG_PREFIX` in `crates/studio_core/src/updater/mod.rs` to `<line>-v` (`pes14-v`);
2. in `.github/workflows/release.yml`, set the `TAG_PREFIX` env value to the same prefix and
   the tag pattern under `on: push: tags` to `<line>-v*` (GitHub reads no variable there);
3. give the workspace version a pre-release part naming the line, `<version>-<line>.<n>`
   (`0.0.2-pes14.1`), at the cut: in `Cargo.toml`'s `workspace.package.version`, in
   `resources/bundle/README.txt`'s first line, and in `Cargo.lock` (any build updates it). The
   workflow marks a version with a pre-release part as a pre-release, so GitHub never shows a
   side line's build as the repository's latest release. Without that part nothing fails: the
   build is published as a full release and takes the Latest badge from main's.

Main's check passes over the side line's tags because they do not start with `v`, so main
needs no change.

A commit of main's cherry-picked onto a side line gets its `git show --stat` compared with
main's before anything else: a new entry in `DECISIONS.md` can bring along main's entries
since the two branches parted, with no conflict to show it. One did on 2026-11-21, carrying
11 of main's decisions onto `pes14`.

**A hand-given build** (`0.0.2-poc.1`, `0.0.3-dev.1`: a fix a cup's organizer needs before the
next release) is never tagged, pushed or published. It is packed from a worktree on a branch
whose one commit gives the workspace version a pre-release part (`0.0.3-dev.1`) in
`Cargo.toml`, `Cargo.lock` and `resources/bundle/README.txt`'s first line, and the maintainer
hands the archives over. On that branch:

- `just release <version>` packs the Windows bundle;
- `just release-wsl <version>` packs the Linux one in WSL's Ubuntu 22.04, whose glibc (2.35)
  is the release workflow's floor, so the bundle starts wherever a released one does. It
  builds the committed HEAD and checks that the binary starts and asks for no newer glibc.
  The distro and its build user are made once, as root, with
  `wsl -d Ubuntu-22.04 -u root -- bash scripts/release/wsl/setup.sh`.

Both land in the target directory's `dist/`.

**The VGL organizer's build** is a hand-given build that is never released: the branch
`vgl27`, its version `<next>-vgl27.<n>` (`0.0.3-vgl27.1`), which keeps the legacy mode below. Its
commit also sets `TAG_PREFIX` to `vgl27-v`, as a side line's does, and no such tag is ever published, so
the update check
never offers it main's release: a pre-release ranks under its release (`0.0.3-vgl27.1` under
`0.0.3`), and taking that release would lose the legacy mode. A new VGL build merges main
into `vgl27` (the commit wrapper's `--in <worktree> --merge main`), raises `<n>`, and is packed and handed
over as above.

VGL27's legacy mode (the upgrader's `--legacy-ids`, the Compiler's `legacy_ids.toml`, the
launcher passing the flag) lives on `vgl27` alone. Main removed it in one merge, and `vgl27`
merged main and then reverted that merge (`git revert --no-commit -m 1 <merge>`, then
the wrapper's `--in` with a `chore(vgl27):` message, as `revert` is no commit type), so git
counts the removal as merged: later merges of
main leave legacy mode in place. A change on main to code legacy mode touches can still
conflict there, and is resolved keeping both.

## Lead and sidekick

This section holds what a brief and a review name in this project; the method of briefing a
sidekick and reviewing its work is the development cycle's.

**What the lead hand-writes**: the workspace lints, CI, `rust-toolchain.toml`, the acceptance-ID
scanner, any golden file, any measurement, and what each fixture expects: its outcome, and the
wrong versions its test must fail on. A sidekick may write a fixture's code from those.

**What a brief names here.** Its reading pointers name the plan sections and
`CONTRIBUTING.md`; it gives the acceptance IDs and the step's `→ verify:` criterion. Its Verify list names, beside the
changed crate's own tests:

- the tests of every crate that consumes it, each crate's whole suite (`just cargo test -p
  <crate>`, never `--lib` alone, which leaves out the CLI tests that compare a written file's
  bytes); `fmdl`'s and `pes_model`'s consumers include `python_bindings`, whose test is `just
  bindings`, outside `just gates`;
- `just acceptance`, which takes seconds, when the slice's tests cite a scenario ID;
- `just wasm-check`, when the slice changes `studio_core` or a lib crate.

A brief that adds tests to a file past about a thousand lines orders that file's split
(`CONTRIBUTING.md` "Placement") as its first step, a pure move. One that changes a function
excused from the 200-line limit orders the function's split first, or gives the reason it cannot
be split (`CONTRIBUTING.md` "Code style"). A brief for a script copies
`CONTRIBUTING.md`'s "Tests fail, they never hang" bullet. A brief's `Draft:` lines name a file
and a function or class under `docs/prototypes/`, each checked against the draft's diff before
the brief goes out; when a design has to be made first, the lead renders or drives it, and the
plan, DECISIONS and the draft land together.

`fmdl::ops` and `pes_model::ops` are twins: each holds the same operations for its own format
(the mesh split and its combine, the merge, texture paths, vertex encoding). A defect a review
finds in one is searched for in the other before its fix brief goes out, and each copy found
joins the brief.

A brief's own wording of a format fact reaches the code's comments, so it names no legacy tool
(`CONTRIBUTING.md` "Code style"): "a 0-byte block carries no matrices", never the add-on that
writes one.

A red run's perturbation never calls what opens on the maintainer's desktop (the file manager,
a dialog, a browser): it drops what that call would be handed, a failure the test's recorder
sees as well.

**Three maxims of the `helium` skill, in this project.** The skill states them for any project;
the three paragraphs below say what each means here.

**Where a behaviour is stated.** A search for the texts a change makes false covers the spec
and plan sections, the help topics, the message catalog's
rows, tooltips and other UI strings, the comments the app writes into `settings.toml`,
`config.toml` and `materials.toml`, the fixtures' READMEs, docstrings and comments. For a
behaviour a member sees there are two more, the Acceptance scenario and the draft function
that state it: a ruling that changes such a behaviour names both in a line of its own, or
says why they stay. A change to a name the window shows (a stat's, a label's), or to a rule a
message, a help topic or a catalog row states (which files a step packs, what a finding
means), pastes, in its brief, the hits of a search for the old name or rule over every tracked
file (`git grep`), scripts, settings and generated pages included, each to update or keep: the
tests that fail list only the lookups, never the comments and scenarios that state the old name.

**The special entries of an export shown in a view** are: a folder a validator makes up, a
wrapper folder flattened away, items set aside before
they were read, reserved names, two folders claiming one slot, a row whose files the output
leaves out (a referee export's logo), and a file packed with no folder of its own (a
portrait for a slot with no player folder).

**A test of something a member does in the window** (a click, a key press, a drag) starts from a
state in which each field the action should set holds some other value, so that only the action can
set it. For example, a test of pressing Stats to leave Squad first enters Squad from
Appearance, and moves the active cell off the row the press should select. A field the action
must leave alone keeps its value, and is asserted kept. What a sidekick needs while it codes (egui's
layers and keys, what a frame may touch, the rules for tests) is in `CONTRIBUTING.md`.

**The lead's review, in this project.** Before a commit, the changed
packages' tests, clippy and fmt run in the real workspace (the dependents' tests run at the next
checkpoint, `CONTRIBUTING.md` "Testing and verification"), with the gates that read text,
which take seconds: `just line-endings doc-pointers changelog comment-refs colour-literals
corner-radius wait-bounds draft-save-layout acceptance` (`acceptance` last, since it would take the next name as its mode).
`just verify-slice <worktree> <package>...` runs all of them in a sidekick's worktree, started
detached with its output logged. It stages the worktree's files first, since the text gates read
only tracked files, and every step runs even after one fails. With `--perturb <list>` it ends with
`tend perturb_check` on that list, the slice's wrong versions.

The honesty and design sweeps look for what the `helium` skill lists ("Reviewing the delegate's
work"). `tend review_sweep` finds part of it, by the patterns in `bonsai.toml`'s `[sweep]` table,
and `tend clones --diff <base>` lists each copy the diff makes. This project adds to the lists:

- To the **honesty sweep**:
  - an `.expect(` outside tests whose message does not say why it holds (`CONTRIBUTING.md`);
  - a script test's wait bounded other than by 120 seconds, in a shape `just wait-bounds` does
    not read (its docstring lists them);
  - a test that cites a GUI scenario and never draws the window (a frame, a click). It is a unit
    test, so it loses the citation or gains the drive, and no gate can tell the two apart.
- To the **design sweep**, over the tests as over the production code:
  - `== Engine::` or `!= Engine::`, a test against one engine, which a third would pass silently;
  - a comment naming or alluding to a legacy tool outside a parity test;
  - a comment that cites a plan or a review in words `just comment-refs` does not read
    (`CONTRIBUTING.md` "Comments stand on their own").

Two more checks run the tests on wrong code:

- The **wrong versions** of each new test run through `tend perturb_check` (`COMMAND` `just
  cargo test -p <crate> ...`), every entry red, before the merge. For a ruleset's fixtures
  (`aatf`'s `rulesets/*.rhai`), the list is built from the data block itself, not from its
  rules alone: each value the ruleset it was made from held differently set back to that value,
  each list entry dropped once, and each tier taken off each special that names it. For a test
  answering a mutation survivor, the list holds the survivor's mutant and the wrong versions
  beside it a maintainer would plausibly write, not the mutant alone.
- The **mutation run**, `tend mutants_diff <the parent of the first slice's merge>`, once per
  review loop as it starts, beside its first review round, is the one check that measures
  rather than reads: each survivor may be an assertion never written. Every survivor is triaged
  per `CONTRIBUTING.md` "Mutation runs" before the surface closes, the missing tests going
  into the first round's fix slice.

When a review finds slop that no list names, the fix is a new entry here or in
`CONTRIBUTING.md`, and a pattern in `[sweep]` where one can find it.

## Review rounds

A change is reviewed by a model of another family than the one that wrote it, as deep as a
defect in it would cost. This section says which of this project's surfaces are in which tier;
what a tier is, and when its rounds stop, is the development cycle's.

- **Tier 1**, what writes what the game or a member's save reads: a CPK's content, a converted
  model or texture, the savefile codec and its patch, an interchange file, the Export
  upgrader's output, the updater's swap, and the "Report a problem" bundle, which the maintainer
  debugs from, so a wrong one misleads the fix.
- **Tier 2**, other shipped code: a check and its messages, a view, the command line's surface. Its paid rounds go by
  area, below.
- **Tier 3**, scripts, CI, documents, drafts, the mutation machinery and every gate.

**Which changes get a free round** is the cycle's rule too ("How deep: the tiers" in its document on review rounds), on trial since
2026-12-28 because only a third of the free rounds here had found a fault that real use could meet (`DECISIONS.md`, "fewer free
reviews, on trial"). The files that it speaks of are here a save, an export and a CPK.

**The areas of tier 2**, each read once by the paid reviewer before a release:

- **the shell**: the main window with its sidebar, settings, help, console and notices (`studio`, `studio_core`);
- **the Compiler's window**, with the grid that it shares with the Export upgrader's (`team_compiler/src/view/`, `export_grid`);
- **the Compiler's checks**: what `check` finds in an export, the messages, and the command line;
- **the Export upgrader**: its window, messages and command line;
- **the Save editor**: every screen but the Squad table, with the widgets that it shares (`team_widgets`), and the command line;
- **the Squad table** (`save_editor/src/view/squad/`);
- **the rulesets**: the rules (`aatf`) and the Ruleset editor.

What an area holds of tier 1 keeps the rounds of that tier. For release 0.1.0 a round reads only what no paid round has read since
`v0.0.2`: too much has changed since then to pay for any of it twice.

**The vital scripts**, whose defect silently loses or misreports a measurement, which no gate
catches because the gates run through them: the test runner `run_tests.py`, `test_runner.py`
and `crates/dev/test_runner`; `scripts/census/` and `scripts/library_parity/`; the release
build's `release.py`, `build_remapped.py` and `make_candidate.py`. Each change to one is
reviewed. A test a change adds to one is shown to fail by `tend perturb_check`, on
a list that holds the few wrong versions the change's main path needs.

**The citation audit before every review round over code**, whichever model reviews. `just
citation-audit` (`CONTRIBUTING.md` "Citation audit": cached, so a run pays for changed pairs
only) runs first and its flags are ruled, so that no reviewer spends
concerns on a test that does not prove the scenario it cites. It sees only cited pairs: a rule
the spec states with no scenario of its own, or a test that passes because another rule gives
the same result on its fixture, is still the reviewers' and the mutation run's to find.

**What counts as a real input here.** A concern's input is real when a community export, the
game's own files or a save holds it, or the crate's own readers and operations produce it. A
ruling that rests on its absence names the count over the real exports (`scripts/census/`): a
loop was once called ended on a defect that 192 real number atlases reach.

**A new refusal in a format reader is run over the real files before it merges.** The brief's
census counts the refused shape on the old code. The lead also runs the built reader over every
real file of that format on this machine (the census's path list, or one from the Everything
index) and lists what it refuses. A real file refused drops the rule: a census once missed a ball
texture that a tighter record-size rule in `ftex` would have refused.

**A surface is split** for a review at the crates' own boundaries: one crate, or a format
crate's `format/`, `ops/` and `check.rs`, each with its plan sections. At converge the surface
is one crate, or one coupled pair, never the phase.
