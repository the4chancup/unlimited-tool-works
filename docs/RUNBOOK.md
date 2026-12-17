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

**A checkpoint is one command.** `just checkpoint` runs `gates-changed` and `mutants-diff`
since the last gated commit and then moves that commit, the git ref
`refs/checkpoints/gated`, to the commit it started on (`scripts/gates/checkpoint.py`; a
clone seeds the ref once, as the script says). Its mutants run as jobs of the mutation driver
(below), so the driver must be running on this PC. The mutation run starts from a ref of its own,
`refs/checkpoints/mutated`, which only a run whose mutants all ran moves: a checkpoint with
`--no-mutants` leaves it behind, so the next run's mutants cover what it skipped (one ref
serving both once left 166 commits out of every mutation run). The gates read the working tree, so a commit
or an edit made while they run leaves the ref where it was, and the checkpoint is run again.
It runs at the end of a review loop, at a worklog step's close, after a merge, and before a
push is asked for. `just checkpoint-status` says how far HEAD is past the gate, what is not
pushed, and what CI made of the pushed head: the lead runs it after every push the
maintainer makes, and a red run is looked at before other work. The handover's sync stamps
the same lines into the handover and ends with an error once more than ten code commits are
past the gate. We do not keep the last gated commit as a typed note, nor the two runs as
separate steps to remember: three loops once closed with neither run, and a push went red on
a broken pointer.

**The checkpoint runs beside the work, not in front of it.** `just pipeline` runs the
checkpoint and then the Linux gates in WSL (`just gates-wsl`) on the commit main's HEAD was
on when it started, from the gate worktree (`../4cc-studio-temp/gate`, with its own `target/`), so main's
tree stays free: the lead commits, merges and briefs the next slice while it runs, and reads
its log when it ends (`scripts/gates/pipeline.py`; started detached and logged, one run at a
time). It refuses at once when WSL's VM will not start, rather than after the checkpoint's
tests. **The lead runs `just pipeline --remote`, which runs the Linux gates on the VPS**, and
plain `just pipeline`, in WSL, only when a deadline is tight and the VPS is busy. WSL's VM runs at
normal priority whatever starts it, so its gates are the one job on this PC that does not yield
to the maintainer's programs. WSL would be quicker: the clone `just gates-wsl` builds in keeps
its build between runs, so its gates take about six minutes, where the VPS's take eight, built
cold; and WSL's setup installs CI's Python packages itself, where the VPS's are installed by
hand. Wherever they run, they first hold that machine's mutation lane
and wait for the shard it is running to end. `just pipeline --remote` runs them on the
VPS (`just gates-remote`): it first waits for another remote gates run from this PC to end
(the remote lock), then refuses at once when the remote cannot be reached, the host's gates
unit is running or it is short of disk. A shard the VPS lane is running is no reason for the
pipeline's check to refuse: `just gates-remote` holds the lane and waits for the shard to end,
its own refusal still covering one the lane starts after the wait's last poll. The remote
gates start beside the checkpoint, not after it: their hold keeps the VPS lane from starting
any queued shard until they end, the checkpoint's own mutation jobs among them, while this
PC's lane still takes them. Started after the checkpoint, the gates had to wait for each of
those shards. Their lines come in among the checkpoint's, each after
`linux gates | `; the run waits for both, and fails when either does.
When neither WSL nor the VPS can take the Linux gates, `just pipeline --local` runs the
checkpoint alone; the Linux gates it leaves owed go on the handover until a full `just
pipeline` runs them. Its checkpoint still sends its mutation jobs to the VPS, and a job that
cannot be sent runs on this PC, its extra shards included. When the VPS cannot take the mutation jobs either, `just pipeline
--local --no-mutants` skips the checkpoint's mutation run, and the next checkpoint whose mutation run is not
skipped covers these commits too. A pass
moves the same ref, `refs/checkpoints/gated`. A failure is fixed by a commit on top and the next run gates it, as a
red CI run is handled. We do not run `just checkpoint` in main's own tree while there is
other work to do: it froze the tree for the gates' length after every slice, with the
Linux gates' wait behind it, and the next slice stood still for both. What still waits for
a green run is the sentence "main can be pushed": the last run must have gated the latest
commit that touches code, on both systems. A run whose checkpoint and Linux gates both pass
moves a second ref, `refs/checkpoints/pipeline`, and `just push` sends main up to that commit
and no further: `refs/checkpoints/gated` cannot be pushed from, because the checkpoint moves it
without waiting for the Linux gates or what they find. A push yes covers the commits that exist when
the maintainer gives it, so `just push --before "<the yes's time>"` stops at the newest of
main's commits made before it.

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

**How a built window is looked at.** The release build is captured at each state the look names
(`scripts/built_window/`), with the draft rendered at the same state beside it. The states
include each tool's first open, from a fresh start, beside the draft's first view: the Ruleset
editor once opened on a full page where its draft opens a dialog. A difference traced to a
draft's CSS rule is searched for in that rule's other selectors too (`.sel` in the help's tree
and in its search results), since a slice that missed one usually missed its siblings. A build
handed to the maintainer to try a screen is first walked in the built window as a member would
use it: into the screen from each screen that leads there, and out of it to each, a capture
each, so that a way in or out no scenario names is still seen once.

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

**A whole-crate run started by hand is a mutation driver job.** `just mutants <crate>`
queues a whole-crate job of the crate, with its extra pass, on the driver (below) and
returns. The job runs on `HEAD`'s commit, never the working tree's edits. Both lanes, this
PC's and the VPS's, take its shards ahead of the rolling job's, so a stop of either machine
loses one shard at most. The driver must be running for any of them to run. Once every
shard is done, this PC's driver files the job under `mutants.rolling/<crate>/` of the tree
the driver runs from, as it files a rolling job, so queue the job from that tree, where `just
mutants-checked` can record its commit. Its triage ends the same way as a rolling job's, with
`just mutants-checked <crate>`. A job that cannot
be sent to the VPS (`STUDIO_MUTANTS_REMOTE` names no host, the crate is in
`LOCAL_ONLY_CRATES`, or the send fails) runs on this PC, its extra shards included.
A crate in `EXCLUDED_CRATES` (`save_editor` for now, DECISIONS 2026-11-27) is in no driver
job: the driver queues none for it, so `just mutants` refuses it, the rolling job passes it
over, and a diff run leaves its changes out. `just extra-mutants <crate>` still runs its
extra mutants by hand. `just mutants` also refuses a crate
with no mutant to run, and a crate whose whole-crate job is still queued, the rolling job's
included, since both jobs would be filed under `mutants.rolling/<crate>/`, the later
replacing the earlier.

The runs share five locks, always taken in this order where one needs several:

- a diff run's own (`.tmp/mutants.diff.lock`), held for the whole run, so two diff runs in
  one tree take turns;
- the tree's (`.tmp/mutants.tree.lock`), for its result folders (`mutants.diff/`,
  `mutants.rolling/`, `extra_mutants.out/`);
- the build lock, for any run that builds on this machine;
- the remote lock, for the VPS's clone, which `just gates-remote` holds for its whole run;
- the cost table's.

`just mutants-diff` runs no mutant itself: it queues a job on the mutation driver (below)
for each crate with a mutant on the changed lines, outside `EXCLUDED_CRATES`, and waits for
them, holding its own lock
but not the tree's, because the driver on this PC takes the tree's lock to file a finished
job, and a diff run holding it would stop the driver it waits for. Its jobs go ahead of the
rolling job's shards, so the first of them waits at most one shard on either lane.

A job sent to the VPS also selects each mutant's tests, on both machines, except in the
extra shards this PC runs. Before its first
shard of the job, the VPS lane builds a coverage map, which tests cover which lines
(`scripts/mutation/coverage_map.py`), the extra kinds' mutants included when the job has
extra shards. The VPS's extra shards then run each mutant on the tests its map entry names
(`--selection`), and the cargo-mutants shards run with a stand-in for cargo
(`scripts/mutation/select_tests.py`, started through `select_tests.cmd` on Windows) that
adds to each mutant's test phase the filter of the tests covering its changed lines. This
PC never builds a map: between its shards it fetches the VPS's map once that is built, and
its later cargo-mutants shards of the job select their tests by it too. Its extra shards run
the full suite: a filter naming only tests Windows does not build would file a mutant
untested, and of the extra pass's survivors only those in Windows-only code get a full-suite
rerun at the finish. A shard it ran before the map came
ran the full suite, and so does every mutant of a job whose map failed: time lost, never a
wrong outcome. The map is built on Linux, so it cannot name a test that only Windows runs,
and a survivor of a shard on this PC may be one that only such a test catches. So once the
map has come, the job's finish reruns every survivor of this PC's shards on the full suite:
the map is never wrong about a catch, only about a survivor, so rerunning the survivors
gives the full suite's answer.

**The VPS is named by a variable.** On the maintainer's PC the user environment variable
`STUDIO_MUTANTS_REMOTE=bonfire` (an alias in `~/.ssh/config`) names the host the driver
sends its jobs to. Agent and IDE shells started before the variable was set do not see it,
so the scripts also read it from the user's registry environment: an agent shell without
the variable once ran all 806 `pes_savefile` mutants locally, over three hours. An empty
value in the process opts out.

`mutants-diff` queues one driver job per crate
the diff mutates, each with its own baseline and so its own timeout, not
one run for the diff: one run's baseline tests every crate it mutates, and at `mutants-diff
95f20eac` (`music_export`, `pes_savefile`, `save_editor`) a `music_export` mutant that hung a
loop waited 751 s here and about 1100 s on the VPS where its tests take 1 to 2 s; nine timeouts
cost about 2.5 h of job time, more than the two machines' speed difference. A job's
cargo-mutants shards test the diff's mutants alone (`--in-diff`), and its extra shards, which
either lane runs, test the extra kinds over the lines the diff changed in its crate. A
crate with neither kind of mutant on those lines gets no job, nor does a crate in
`EXCLUDED_CRATES`. A job that could not be sent to the VPS runs on this PC, its extra shards
included. Each finished job moves from the driver's `done/` folder to
`mutants.diff/<crate>/`, and the survivors of all of them are listed together in
`mutants.diff/missed_all.txt`, each crate's cargo-mutants ones before its extra ones. Two diff
runs started in one tree take turns, the second waiting until the first has filed its results.
A `mutants-diff` stopped while it waits leaves its jobs running, and their results then stay in
the driver's `done/` folder.

A job is cut into shards by an estimate of its run on this machine (`driver.shard_count`):
one shard per `SHARD_SECONDS`, at least two from `TWO_SHARD_SECONDS` so both lanes can take
one, and never more than the job has mutants. The estimate is the unmutated baseline plus
each mutant's crate's measured mean seconds per mutant, cargo-mutants' two jobs running at
once (the cost table,
`%LOCALAPPDATA%/4cc-studio/mutants-cost.json`, `~/.cache/4cc-studio/` off Windows, refreshed
by each shard this PC's lane runs on the full suite; one per user rather than per tree, so the main tree and
the mutants worktree share it and deleting a `target/` loses none of it; a never-run crate
falls back to its size, a never-measured baseline to 60 s), because cost follows a crate's
test suite, not the mutant count (0.7-1.4 s for most crates, 33-37 s for `pes_savefile`).
The baseline is a cold build in a fresh copy of the tree, about a minute, and the mean
counts each job's cold first build and every timeout: an estimate that left all three out
put a 38-mutant diff at 80 s, and it took 270 s (the estimate now says 266 s).

This PC's shards run at below-normal priority with each of
their two cargo processes given half the logical CPUs (`sized_config`), not with two CPUs
held back: the machine stays usable by priority, and the run gets
what the user leaves idle (measured level with the old cap). A starved test can then time
out, so a timeout that no infinite loop explains is rerun before it counts as caught, unless
its log (`shard-<k>/mutants.out/log/` in the job's results) already shows tests reported `FAILED`: the mutant is
then caught, and the run only outlasted its limit because several failing tests each waited
out a bounded wait (the update dialog's tests wait up to 10 s for a frame, and a mutant of
`updater::install` fails a dozen of them under a 20 s limit). A single test past 180 s is
not a timeout but a catch: nextest stops it (CONTRIBUTING.md "A test fails, it never hangs"),
so the timeouts left are runs in which each test ends in time but the whole run does not. A
test starved that long is filed as caught, and the job's finish lists each such catch in
`result.json`'s `starved`. A build
killed for memory (a VPS shard's cap) is filed by cargo-mutants as unviable, which hides
an untested mutant: eframe's dependency tree once outgrew a 6 GiB cap and 12 remote mutants
went untested that way, so a job's finish counts every killed build untested and fails the
job. It does the same for an extra shard that never finished its pass, and for a survivor
that this PC reran without testing it. A failed link counts the same way: a Windows SDK update once
removed the system libraries mid-run, and every local mutant of a diff run was filed
unviable. Manual ssh from
Git Bash uses `/c/Windows/System32/OpenSSH/ssh.exe bonfire`: Git's own `ssh` cannot reach the
Windows agent that holds the key. **A job runs on the tree it was queued with**: a diff job
on the working tree as `mutants-diff` found it (a git tree object, `mutants.working_tree`),
a whole-crate job on `HEAD`'s commit. Each job extracts its own copy of that tree into its
folder, and every shard, listing and config reads that copy, never the working tree, so
edits and merges are safe once the command has started. Every crate of one diff runs on the
same tree.
**One run building here at a time, each queued with its snapshot**: `extra-mutants`
snapshots first, then takes the tree's lock and the build lock (`mutants.lock` beside the
cost table, which makes a worktree's run that builds here queue too), so a run launched
while another is under way waits its turn with the tree it was launched on, and edits and
merges are safe while it waits. This PC's driver lane runs each shard and each rerun of a
job's survivors under the same build lock. Runs
are launched as separate commands, never chained: a chain's later run snapshots only when
the one before ends, and a run queued that way once snapshotted a half-edited crate and had
to be stopped. A run sets the last one's
results aside (`mutants.diff.old`, `mutants.rolling/<crate>.old`) rather than deleting them. The lead
launches a long run detached, with
PowerShell `Start-Process bash.exe <script> -WindowStyle Hidden` from a script under `.tmp/`,
never with the Bash tool's background mode: its two-hour cap kills the run, and stopping it
kills the console the run's children need, after which every build fails with `0xC0000142`
and cargo-mutants files the mutant as unviable (once 273 of 274 in 23 s).

`.cargo/mutants_checked.toml` holds, for each crate, the commit its last triaged
whole-crate run was launched from, which the run's `launched_from.txt` holds. Once the run's
survivors are triaged, `just mutants-checked <crate>` records it there, reading the commit
from the run's results in `mutants.rolling/<crate>/` unless one is named after the crate;
while a kept run is there, a named commit must be that run's. It refuses a kept run that
measured less than the crate: one with no `result.json`, a code other than 0, 2 or 3 (1
meaning mutants went untested), or no extra pass in its `job.json`.
`just mutants-closure [crate ...]` runs `mutants-diff` over what each crate (the named
ones, or every workspace crate) changed since its recorded commit. A crate with no record
is listed and makes the run exit 1, as untested mutants do, until a whole run of it is
triaged.

**The mutation driver's rolling job runs the whole-crate runs nobody waits on.** The driver
runs on the maintainer's PC. A file in their Startup folder, `utw_mutation_driver.vbs`, starts
it hidden at logon, once the VPS answers over ssh or after 5 minutes without an answer, since
the driver's start removes the VPS's orphaned jobs. After a stop, the lead starts it again
detached, into the same log the logon start keeps
(`python ~/.claude/tools/run_detached.py .tmp/driver_pc.log just driver run`). It is left
running: the diff runs (`mutants-diff`,
`mutants-closure` and so the checkpoint) queue their jobs on it, and refuse when it is not
running. Whenever its queue holds no job, it queues a crate that changed since its last
whole-crate run, with its extra pass, on `HEAD`'s commit (never the working tree's edits).
When no crate changed, it queues nothing until a commit changes one. A crate counts as
changed when its folder differs from the one at the commit its last run measured, in more than
the comments and whitespace of its `.rs` files. Doc comments still count in a file that names
`clap`, which prints them as a command's help. A change outside the folder (in a crate it
depends on, in `Cargo.lock`, in the mutation settings) does not count, and a run that left
mutants untested is not repeated. Where either calls for a new run, queue it with `just
mutants <crate>`. Of several changed crates, the one checked longest ago goes first, by the later of its
`.cargo/mutants_checked.toml` commit's date and the time its last whole-crate job was filed.
The job is queued only when it can be sent to the VPS, so `STUDIO_MUTANTS_REMOTE` must name
the host. Both lanes, the PC's and the VPS's, take its shards, but only the VPS lane runs
those of the extra pass, and both take any other job's shards first. A finished whole-crate
job, the rolling job's or one `just mutants` queued, lands in `mutants.rolling/<crate>/` of
the tree the driver runs from, the crate's earlier one set aside as `<crate>.old`:

- `result.json` holds the run's exit code and its missed, untested, rechecked and starved
  mutants. The starved ones were caught only by a test stopped at the 180-second limit on
  this PC, where other work may have starved it, so look at their logs before trusting the
  catch;
- `shard-<k>/` holds each shard's results;
- `recheck/`, there when this PC reran survivors on the full suite as the job finished,
  holds that rerun's results and logs;
- `recheck-extra/`, there when it reran extra survivors in Windows-only code, holds their
  outcomes and the lines still missed; `log/` under it holds each starved catch's test
  output;
- `launched_from.txt` holds the commit it ran from.

Triaging its survivors ends with `just mutants-checked <crate>`, which moves the closure's
diff past that commit. A driver that was stopped resumes from its folders at its next start.
Each lane runs the scripts it started with: one started before diff jobs existed would
run a diff job as a whole-crate job. So after a merge that changes `scripts/mutation/`,
the lead restarts this PC's driver and runs `just driver deploy`, which reinstalls the
VPS lane and restarts it (a shard running there starts again). A restart goes:

1. `just driver hold --lane both`, then wait until neither lane runs a shard (`just driver
   status`).
2. `just driver stop`. It kills the process running `scripts/mutation/driver.py run` itself,
   with whatever runs under it, and waits until `guard.lock` is free. The detached start
   puts shells, `just` and a PowerShell above that process, and stopping one of those alone
   leaves the driver running and holding `guard.lock`: the next start then refuses with
   "another driver holds guard.lock".
3. Start it again, detached as above, its old log first moved aside.
4. `just driver deploy`, then `just driver release --lane both`.
When the VPS is needed for `just gates-remote` before a push, the VPS lane's hold
file frees it without stopping the driver. Each lane has one: while it exists, the lane
finishes the shard it is running and takes no new one, and once it is deleted the lane goes
on. The VPS lane's is `~/studio-driver/hold-vps` on the VPS. The PC lane's is `hold-pc` in
the driver's folder (`%LOCALAPPDATA%\4cc-studio\driver`), and it also stops the PC from
queuing a crate. A held PC lane still fetches the shards the VPS lane ends and finishes
each job whose shards are all done, unless the job's finish reruns survivors on this PC:
those only Windows can test, and, once the coverage map has come, those of this PC's shards
(above). Such a job waits until the hold is deleted, since the rerun would build on the PC
the hold keeps free.
`just gates-remote` and `just remote` make the VPS lane's hold
themselves, wait for its running shard to end, and delete the hold they made or took over when
they end.
`just gates-wsl` does the same with the PC lane's hold, but does not wait
for the lane's running shard: a shard can run for hours, and this PC has the room to build
beside it, as the Windows gates do. Each of these runs writes its process into the hold it
makes. A hold it finds already there stays when it was made by hand (empty) or by a run still
going; one naming a process that no longer runs was left by a run that ended without deleting
it (killed, or its deletion failed), so the run takes it over. Otherwise a lane's hold is made with `just driver hold` and deleted
with `just driver release`, each taking `--lane pc`, `vps` or `both` (the default); `just
driver status` shows whether each lane runs and is held, and how far each queued job has
got, then the changed crates the rolling job would run next, each with how long its last run
took and the running total. A hold a run left behind stops the VPS lane until another run takes it over, which may
be hours away, so `just driver status` gives it a line of its own, naming the process and
the command that deletes it, and the lead's watcher probes for that line.

**When the maintainer's PC is suspect, the heavy runs go to the VPS.** Four
`MEMORY_MANAGEMENT` bugchecks there (the last during a run, all four in `rustc.exe` at one
kernel site) once moved them until third-party drivers were removed; the switch stays for the
next time, and is off now. The switch for the mutation runs is this PC's lane's hold
(`hold-pc`, above). While it exists, this PC's lane claims no shard and queues no rolling
job, so the VPS lane runs every shard of a job sent there. A job that stays here (a crate in
`LOCAL_ONLY_CRATES`) and a finish that reruns survivors here wait until the hold is deleted.
While the switch is on, the lead's checks run through `just remote`
and `just gates-remote`, and a sidekick's `cargo check`, test and clippy runs all go through
`just remote`; only `cargo fmt` stays local.
`just gates-remote` runs `just gates` on the VPS against a snapshot of
the working tree (`scripts/mutation/remote_gates.py`: the working tree is sent and cloned
there, after the VPS lane's running shard has ended; the transient service `studio-gates`,
memory-capped and CPU-idle, runs them synchronously). The VPS's `just` is installed in
`~/.cargo/bin` at this machine's version, as cargo-mutants is (through
`scripts/mutation/install_cargo_mutants.sh`, CONTRIBUTING "Mutation runs"). Its rustup's default
toolchain is the one `rust-toolchain.toml` pins, set again with each bump (`rustup default
<version>`): outside the clone nothing else picks one. `cargo-about` 0.9.2 is in `~/.cargo/bin` too
(the release workflow's version, `--features cli`), so `just remote just release <version>`
packs a Linux bundle there, into the clone's `target/dist`. A bundle built on the host
asks for a newer C library than the release workflow's (glibc 2.39 where the workflow
builds on Ubuntu 22.04), so it serves a test, never a release: a Linux bundle handed to a
member comes from WSL ("A hand-given build"). Its Python has Pillow from
Debian's `python3-pil` package (11.1.0 on Debian 13, where CI installs the pinned 12.3.0
through pip): `just test` runs the drafts tooling's tests, which read images through it, and
without it the recipe stopped there with the tests after it unrun. psutil comes the same way,
from `python3-psutil` (7.0.0 where CI pins 7.1.0): the process-tree tests of `run_tests.py`
read processes through it, and the VPS lacked it from their commit until 2026-11-28, unseen
while the checkpoints ran `--local`. A package added to CI's `pip install` line is installed
here too, from Debian's package. The lead uses
`just gates-remote` for its review gates while the switch is on, and a sidekick's runs go
there one command at a time, `just remote cargo test -p <crate>` (`cargo` or `just` only; a
brief says so, and that the run refuses while other gates use the clone, to wait and
retry). Measured on 4.y-sub (b3b4a): gates 4 min 11 s cold (peak 8.7 GiB),
1 min 23 s incremental; a 15-mutant diff 330 s wall.

**The VPS's production Fluxer instance comes first.** The VPS lane runs each shard, extra
shard and coverage map as the transient system service `studio-shard` (`sudo -n
systemd-run`) with no swap and a `MemoryMax` of the host's available memory at its start
less 1 GiB (`REMOTE_MEMORY_RESERVE`; `just gates-remote`'s unit gets the same), not a
constant raised by hand each time the maintainer frees memory on the host: a measured cap
takes what is free without asking and leaves the host its margin. cargo-mutants' builds are capped by its jobserver,
`REMOTE_JOBSERVER_TASKS` tasks (the host's CPU count while unset), passed on its command line,
since cargo ignores `-j` under a jobserver. The extra pass and the coverage map build outside
cargo-mutants. The extra pass tests `REMOTE_EXTRA_JOBS` mutants at once there. It runs only
the tests covering each mutant, so its time goes to builds, which run nearly serially and
leave CPUs idle; a third job would fill them, but each job builds in a copy of its own, and
on `save_editor` three copies' build folders beside the coverage map's filled the host's
disk, so the pass keeps two. Each build gets its
share of the CPUs (`--build-jobs`, a share of `REMOTE_JOBSERVER_TASKS` when it is set). The
coverage map builds at `.cargo/config.toml`'s `build.jobs`, two fewer than the CPUs.

This PC's lane has no memory cap, and no free-space floor on C:, where its copies build: a
runaway mutant there runs until its test times out, and what it does can be undone. Each is built only
once a run here fills this PC's memory or C: (`MUTLIMITS`).

Under the memory cap, a runaway mutant is OOM-killed inside the unit and counts as caught; `OOMPolicy=continue`, so that kill does not stop
cargo-mutants; `CPUWeight=idle`, because `nice` cannot keep a `user.slice` process off
Fluxer's CPU under cgroup v2. An uncapped run once filled the host's RAM and swap
(`display_name` with `i *= 1`, a loop that grows a `Vec` forever), and the global OOM killer,
which could as well have picked Postgres, took the test. A shard whose `memory_events`
counts an `oom_kill` leaves `oom_kills.txt` beside its results once fetched: a mutant whose
test the kernel killed counts as caught. Each shard also keeps its peak (`memory_peak`). A
peak at the cap is the cgroup's page cache being reclaimed, not a kill, so it changes
nothing by itself. When a build is killed at the
cap, the job's finish counts its mutants untested and the job fails, and the fix is then
memory freed on the host (the maintainer's) or a lower
`REMOTE_JOBSERVER_TASKS`; past one task, the crate joins `LOCAL_ONLY_CRATES` in
`scripts/mutation/mutants.py`, whose jobs are never sent to the VPS (the rolling job passes
such a crate over, and its other jobs run on this PC, extra pass included). The VPS lane
builds under its `tmp/` on disk (`~/studio-driver/tmp`), and the remote gates under
`~/studio-mutants/tmp` (`REMOTE_TMPDIR`), not in the host's `/tmp`: that is a
7.8 GiB tmpfs, cargo-mutants' default place for its two copies of the tree, so each copy's
`target/` (4 GiB with egui linked) lived in the unit's memory and the per-mutant rebuilds of
1-2 GiB tipped it over the cap. The build copies' size, not the build's memory,
is what to look at first when a killed build shows up again. To free the VPS, the lead makes
the VPS lane's hold (above) and waits for its running shard to end. The VPS itself is never
stopped: it hosts a production service.

**An agent starts `mutants-diff` detached too:** `python ~/.claude/tools/run_detached.py <log>
just mutants-diff ...`, one command per run, never as the harness's background command. The
harness ends a background command at two hours, and the processes it started with it. A
`mutants-diff` stopped that way loses no mutant, since its jobs run on in the driver, but
their results then stay in the driver's `done/` folder and never reach `mutants.diff/`. A
detached run outlives the harness and ends its log with `exit N`; the lead waits on that line.

## The scratch folder

This section names this project's scratch folders and tools, and how its builds and mutation
runs are cleaned up; what any project's scratch folder asks is the development cycle's.

**`.tmp/` holds one folder per subphase, inside its phase's folder** (`phase_04/4_17/` for
every 4.17 slice's briefs, reports, diffs, logs and probes; a release's steps under
`release_0_0_1/`, `release_0_0_2/`; a named folder of no one step in its phase's folder when it
has one, else in `topics/`). The top level keeps only what a path names from outside: `lead/`
(the lead's live notes and handover), `sidelead/` (the sidekick launcher's), `reference/` (cup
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
release or in-game build) go under `../4cc-studio-temp/<name>`. A slice's worktree has its
`.tmp/` copied to main's `.tmp/worktrees/<folder>/` before it goes, and a release's or an
in-game build's worktree goes, as a review's does, once its work is done. None but the
pipeline's `gate` ("How the work runs") is kept for reuse: a new one at the commit in question
is quick to add.

**The history was rewritten twice.** It was reworded and force-pushed on 2026-11-04 (old refs
in `refs/archive/pre-reword/`), and rewritten again from 2026-12-01 on and force-pushed on
2026-12-16 (old tips in `refs/archive/pre-2026-12-16/`): a clone or worktree made before holds
the old history, so it refetches and never merges it back. A whole-crate mutation run launched
from a commit the second rewrite replaced names the old one, which `just mutants-checked`
refuses as no ancestor of HEAD: the crate is recorded from a run launched since.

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
- a review: `review_sweep.py <diff>` (the honesty and design sweeps' patterns over the added
  lines), `pure_move_check.py <base> <dir>` (a move changed no code line), `removed_asserts.py
  <base> [<tree>]` (each removed line that reads as an assertion), `clones.py` (repeated code
  shapes, for the design-health pass; with `--diff <base>`, the copies a diff makes, for the
  design sweep) and `acceptance_ids.py <ID or prefix>...` (a scenario's definition, citations
  and manual checks);
- a release: `win7_imports.py <exe>` (imports Windows 7 lacks) and `bloat_compare.py <old>
  <new>` (two `cargo bloat --crates` tables);
- the bundled fonts: `cut_flex.py` and `symbols_used.py` (`resources/fonts/README.md`);
- a save or a binary: `unwesys.py` (inflate WESYS-wrapped files) and `strings.py`;
- a capture: `crop.py`;
- a console check: `conpty_run.py` (runs a command under a real terminal).

Each says its usage in its docstring.

**An archived run keeps its summary, not its logs.** A run archived (in
`.tmp/<subphase>/mutants_<step>_<what>/`, before
the next run sets it aside) copies only `result.json`, each cargo-mutants shard's `*.txt`
and `outcomes.json` (`shard-<k>/mutants.out/`) and each extra shard's `*.txt` and
`outcomes_*.tsv` (`shard-<k>/extra_mutants.out/`), never the per-mutant `log/` trees: those
are what reproduce a survivor, and a survivor is reproduced by re-running its mutant, not by
reading a week-old log. Whole-folder copies once grew `.tmp/` to 17 GB.

Each run on this PC
builds in copies under one fixed parent, `%TEMP%\studio-mutants` (`LOCAL_TMPDIR`), so one
antivirus exclusion covers every run. A driver shard builds in `cargo-mutants-source-*.tmp`
copies of its job's `source/`; a Windows recheck first extracts its snapshot there to
`source-*` and builds in such copies of it; the extra pass builds in `extra-mutants-*`. All
are deleted when the run ends normally; a killed run leaves its copies behind (some with a
multi-GB `target/`), and this PC's driver deletes them at its next start.
`scripts/mutation/rm_mutant_copies.py` does it by hand, while no run is going.

When Defender's CPU is high during a run, the maintainer records a minute of
it in an administrator PowerShell, `New-MpPerformanceRecording -RecordTo
C:\Data\Downloads\mp.etl` (Enter stops it), and `Get-MpPerformanceReport -Path
C:\Data\Downloads\mp.etl -TopFiles 15 -TopProcesses 10 -TopExtensions 10` names what it
scanned, to compare with the exclusions, `(Get-MpPreference).ExclusionPath`.

`.cargo/mutants.toml` sets `gitignore = true` so the copies leave out `.tmp/`
and `target/`: without it each copy carried all of `.tmp/`, and two runs died of a full disk.
The logs alone are large: a `pes_savefile` whole-crate run once left about 20 GiB (5.6b:
8.9 GiB local, 11 GiB fetched from the remote half), and the crate's next run sets them aside
as `mutants.rolling/<crate>.old`.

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
Before each run, `just pipeline` runs it on main and the gate; a tree is cleared only when its
`target/` holds more than `pipeline.py`'s `TRIM_GB`, so neither needs it by hand.

Before a pause of days, when only mutation runs will build, the gate's and main's `target/`
can go whole: `python scripts/builds/clear_for_pause.py main gate` lists what it would remove,
and `--apply` removes it. It keeps the test timings
(`run_tests_times.json`) and packed archives, and refuses a target a running process uses
(113 GB on 2026-11-24).

**On the VPS the project leaves the host 2 GiB of free disk** and may hold the rest: the
host's production service runs but is used by nobody, so the 40 GB the project's folder was
once held to no longer applies, and nothing bounds the folder itself. The remote gates, and
`just pipeline --remote` before them, pass a guard first (`remote_refusal`):
it empties `~/studio-mutants/tmp` (`REMOTE_TMPDIR`, the remote gates' temp dir), where a test
that removes its folder at its end leaves it when it fails, then refuses when the disk has
under 48 GiB free (`REMOTE_FREE_FLOOR`: a `save_editor` half that started with 35.4 GiB free
filled the disk on 2026-11-22, its tests' leftovers growing with each caught mutant, so the
floor is that start plus a third, 2 of it for the host's system). The VPS lane empties its
own `tmp/` when it starts, and before and after each shard and each job's coverage map, and
takes no shard below the same floor.
The refusal prints what `~/studio-mutants` holds: the cleanup below frees
the clone's build cache, usually most of it, and when that cannot lift the floor the
maintainer is asked.
Before the guard, the folder once held 50 GB (28.6 of them test leftovers, 27 the Save
editor's pid-named copies of a fixture save), the disk was at 99% and a half lost five
mutants.

**The clone's build cache**, `~/studio-mutants/tree/target`, is removed by
`scripts/mutation/remote_clean_target.sh` (its header has the two ssh lines: a dry run first,
then `--delete`), which refuses while the gates run, or while a `cargo` or `rustc` process
builds in the clone's tree. `just
gates-remote` runs it when the whole gates end: their 30 GB cache left 42 GB free, under the
floor, so every next pipeline was refused (twice on 2026-11-23), and the gates now start cold.
The lead runs it by hand when the guard refuses with a cache left by `just remote`. Claude Code's auto-mode classifier refuses the two ssh lines unless the project's
`.claude/settings.local.json` allows them, which it does on the maintainer's machine, each
exactly as the header writes it.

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
it lands or is uncertain; the rest of the run stays unread. While the game runs, a
PES 18-21 check holds every cargo command on the machine (the lead's builds and gates
included); the brief says which game, so the lead knows when to wait.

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
keep the PC light. A pipeline holds slots only through its recipe lines: a `--remote` or
`--local` one holds none while its checkpoint waits on the driver, and a plain one's Linux
gates hold one while they build in WSL. A sidekick compiles for under a third of its run, so it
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
tests, a release build). `scripts/mutation/mutants.py` starts cargo-mutants lowered. A job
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
session: `~/.claude/tools/overseer_live.py <session> --work 4cc-studio-temp/overseer_live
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

**Closing a phase** takes the development cycle's four steps; here each means:

1. **Converge**, against the phase's plan sections and its acceptance IDs. The lead's
   design-health pass runs over the phase's crates, and beside the design sweep ("Lead and
   sidekick") it holds:
   - every `pub` item listed with the consumer that justifies it: a crate, the CLI, the
     bindings, or a plan section naming one;
   - `just mutants-closure` (`mutants-diff`, the extra kinds included, over what each crate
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
   are measured together, one `just mutants-diff` as each review loop starts, over its slices
   (`CONTRIBUTING.md` "Mutation runs"). Neither run holds the work up: the next phase starts
   while a run is under way, and the closing phase keeps its row open until the run's
   survivors are triaged and their tests land. The whole-crate runs are not part of the
   close: the rolling job runs them one after another ("Mutation runs and the VPS"), and each
   one's survivors are triaged when it ends.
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
   and the test count from the gates' last run, in words for someone who has never opened
   `docs/`: it is the first page a visitor reads.

**Cutting a release.** A release whose phases are still open gets the converge and its
design-health pass over what it ships, before the cut. One part of that pass never holds a
0.x.x cut: the closure run over its crates. Every slice a release ships had its `mutants-diff`,
which tests the mutants of the lines it changed. During 0.x.x the project releases, then
patches what the closure finds afterwards: a hobby project's previews can afford the
concession, and its members get fixes sooner than a release held for the run would give them.
The run comes after the cut, and its survivors' tests go into the next release, or a patch
when a survivor hides a real bug. From 1.0.0 on, the closure's survivors are triaged before
the cut.

The maintainer approves the release's `CHANGELOG.md` section before every cut, on main or a
side line. The lead drafts it from the `[Unreleased]` lines, and the cut, its version bump
included, starts only after the approval.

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
`vgl27`, its version `<next>-vgl27.<n>` (`0.0.3-vgl27.1`), which opens the Compiler and the
Export upgrader on its sidebar (`plans/core/gui.md` "Sidebar", ST-SIDE-11). Its commit also
sets `TAG_PREFIX` to `vgl27-v`, as a side line's does, and no such tag is ever published, so
the update check
never offers it main's release: a pre-release ranks under its release (`0.0.3-vgl27.1` under
`0.0.3`), and taking that release would lock the two tools again. A new VGL build merges main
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
scanner, any fixture or golden file, any measurement.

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
(`CONTRIBUTING.md` "Placement") as its first step, a pure move. A brief for a script copies
`CONTRIBUTING.md`'s "A test fails, it never hangs" bullet. A brief's `Draft:` lines name a file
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

**This project's part of the skill's maxims.** The development cycle's briefing method states
its maxims for any project; the three paragraphs below say what three of them mean here.

**Where a behaviour is stated.** A search for the texts a change makes false covers the spec
and plan sections, the help topics, the message catalog's
rows, tooltips and other UI strings, the comments the app writes into `settings.toml`,
`config.toml` and `materials.toml`, the fixtures' READMEs, docstrings and comments. For a
behaviour a member sees there are two more, the Acceptance scenario and the draft function
that state it: a ruling that changes such a behaviour names both in a line of its own, or
says why they stay. A change to a name the window shows (a stat's, a label's), or to a rule a
message, a help topic or a catalog row states (which files a step packs, what a finding
means), pastes, in its brief, the hits of a search for the old name or rule across `crates/`
and `docs/`, each to update or keep: the tests that fail list only the lookups, never the
comments and scenarios that state the old name.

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
only tracked files, and every step runs even after one fails.

- The **honesty sweep** searches the diff for `#[allow`, `#[expect`, `#[ignore`, `.ok();`,
  `let _ =`, `drop(` on a `Result`, `unwrap_or_default`, `unwrap_or(`, and a `while` or
  `loop` in a test with no bound (`CONTRIBUTING.md`: a test fails, it never hangs), an
  `.expect(` outside tests whose message does not say why it holds (`CONTRIBUTING.md`), and a
  script test's wait bounded other than by 120 seconds in a shape `just wait-bounds` does not
  read (its docstring lists them). It also reads each test citing a GUI scenario for the call
  that draws the window (a frame, a click): a test that only builds the view's model is a
  unit test, so it loses the citation or gains the drive, and no gate can tell the two apart.
- The **design sweep**, over the tests as over the production code, searches for: a test
  that repeats another's scene or checks instead of sharing a helper (`clones.py --diff
  <base>` lists each copy the diff makes); `impl .* for` (does
  the trait have two real implementors?); `dyn `; `_ =>` on one of our enums; `== Engine::`
  or `!= Engine::` (a test against one engine, which a third would pass silently);
  `.clone()` or `.to_vec()` on bulk data; `as ` casts; two functions differing in a name and
  a branch; `pub` items with no caller outside the crate; a module past roughly a thousand
  lines that the diff grows, a test module included; a comment naming or alluding to a
  legacy tool outside a parity test (`Red`, `Blue`, `reference`, `add-on`, `Python`,
  `texconv`, `always`); a comment that does not stand on its own (`CONTRIBUTING.md` "A
  comment stands on its own"; `just comment-refs` reads the pointer forms; a citation in other
  words is this sweep's to find).
- The **removed assertions** are listed by `scripts/review/removed_asserts.py <base>
  <worktree>`; an assertion spanning several lines is found by its first line
  that reads as one, so one whose later lines alone went away is not listed.
- The **wrong versions** of each new test run through `scripts/review/perturb_check.py`
  (`COMMAND` `just cargo test -p <crate> ...`), every entry red, before the merge.
- The **mutation run**, `just mutants-diff <the parent of the first slice's merge>`, once per
  review loop as it starts, beside its first review round, is the one check that measures
  rather than reads: each survivor is an assertion never written. Every survivor is triaged
  per `CONTRIBUTING.md` "Mutation runs" before the surface closes, the missing tests going
  into the first round's fix slice.

When a review finds slop neither list names, the fix is a new entry here or in
`CONTRIBUTING.md`.

## Review rounds

A change is reviewed by a model of another family than the one that wrote it, as deep as a
defect in it would cost. This section says which of this project's surfaces are in which tier;
what a tier is, and when its rounds stop, is the development cycle's.

- **Tier 1**, what writes what the game or a member's save reads: a CPK's content, a converted
  model or texture, the savefile codec and its patch, an interchange file, the Export
  upgrader's output, the updater's swap, and the "Report a problem" bundle, which the maintainer
  debugs from, so a wrong one misleads the fix.
- **Tier 2**, other shipped code: a check and its messages, a view, the command line's surface.
- **Tier 3**, scripts, CI, documents, drafts, the mutation machinery and every gate.

**The vital scripts**, whose defect silently loses or misreports a measurement, which no gate
catches because the gates run through them: the mutation runs' `mutants.py`,
`mutants_diff.py` and `extra_mutants.py`; the test runner `run_tests.py`, `test_runner.py` and
`crates/dev/test_runner`;
`remote_gates.py`; `scripts/census/` and `scripts/library_parity/`; the release build's
`release.py`, `build_remapped.py` and `make_candidate.py`. Each change to one is reviewed.
Unreviewed, `mutants_diff.py` once deleted the previous run's results whenever two runs
followed each other. A test a change adds to one is shown to fail by
`scripts/review/perturb_check.py` (a list of perturbations, each with its test, applied and
undone one at a time), holding the few wrong versions the change's main path needs.

**The citation audit before every review round over code.** `just
citation-audit` (`CONTRIBUTING.md` "Citation audit": cached, so a run pays for changed pairs
only) runs first and its flags are ruled, so that no reviewer spends
concerns on a test that does not prove the scenario it cites. It sees only cited pairs: a rule
the spec states with no scenario of its own, or a test that passes because another rule gives
the same result on its fixture, is still the reviewers' and the mutation run's to find.

**What counts as a real input here.** A concern's input is real when a community export, the
game's own files or a save holds it, or the crate's own readers and operations produce it. A
ruling that rests on its absence names the count over the real exports (`scripts/census/`): a
loop was once called ended on a defect that 192 real number atlases reach.

**A surface is split** for a review at the crates' own boundaries: one crate, or a format
crate's `format/`, `ops/` and `check.rs`, each with its plan sections. At converge the surface
is one crate, or one coupled pair, never the phase.
