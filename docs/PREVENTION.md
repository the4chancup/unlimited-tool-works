# Prevention: what went wrong, what could, and reviews of the cycle

> **Started, no review yet.** The maintainer started it on 2026-11-27 (`WORKLOG.md`,
> `CYCLE`). The log's first table holds the weeks before, a draft for the first review; its
> second takes rows from then on. Neither a review nor a look-ahead has run.

## Why

Every accepted review concern and every snag (a tool that failed, a retry, a step done twice)
gets a prevention line (`AGENTS.md` "Prevention"): a brief rule, a skill line, a gate or a
review sweep, written while looking at that one incident. Nothing looks across them, so a
cause that keeps coming back gets a new line each time, and the lines pile up: every session
and every brief pays to read them, whether they work or not.

One day's work, 2026-11-23, showed both:

- three slices in a row came back with test setup copied instead of shared, although the
  lead's briefing skill (`~/.claude/skills/helium`) had gained a line against it after the first and again after the
  second;
- two briefs left out what changes the state they relied on (a settings comparison that
  re-checked the whole grid at every tool switch; an output mode left runnable after a switch
  to a PES version that cannot run it), and got two separate skill lines for one cause;
- two tests asserted on a moment rather than an outcome (a lock taken again right after it
  was freed; a check expected to be running just after it started, though it can end at
  once);
- two generated pages, the dev cycle chart and the crate map, had fallen behind what they
  draw, one of them by eight days.

## Controls, strongest first

1. Remove the cause: the step that could go wrong no longer exists.
2. A script or gate that refuses: `commit.py`'s message check, the mutation runs' disk floor.
3. A written rule: a line in a skill, `RUNBOOK.md`, `CONTRIBUTING.md` or the lead's rules
   (`RULES.md` in its memory folder).
4. A review that catches it each time.

Most prevention lines are of the third kind, and the copied test setup shows their limit: a
rule a delegate can miss does not stop a cause that recurs. The review exists to move such a
cause up this list.

## The log

Two tables, and under them a dated paragraph for each review and look-ahead (its record,
below). Like every tracked file, they never name a login, a plan or its usage.

A **cause** is a short name, reused by every row of that cause. Where one of the lead's
briefing maxims fits (the `helium` skill's, such as "walk every path"), the cause takes its
name; otherwise it gets a name of the project's own. A **step** is where in the cycle the
failure got through, by the dev cycle chart's name for it (Brief, Diff review, Gates): a
look-ahead checks its predictions against that column, and looks first at the steps it
never names.

**Before the log** holds the backfill: one row per cause, counted over the two weeks before
the start from the review rulings and from the lines the briefing skill and the lead's rules
gained in them. We do not write those weeks out one incident at a time: a review reads causes
and how often each came back, and a count per cause gives it that for a fraction of the work.

| Cause | Steps | Times seen | First and last seen | Controls tried (1 to 4 above) | Came back after a control |
|---|---|---|---|---|---|
| A test must fail for its reason | Brief; Diff review and sweeps; SWE-2 rounds; mutants-diff; Correctness-critical code | 153 | 2026-11-23 to 2026-11-27 | 2, 3 | Yes, all through: 84 got no new control |
| Walk every path | Brief; Plans; Correctness-critical code; Diff review and sweeps | 68 | 2026-11-23 to 2026-11-27 | 2, 3 | Yes: a state with two writers, a state kept for a rerun, and a step moved past a guard each came back after their own line; 17 got no new control |
| Search, don't recall | Brief; Plans; Implement, red first; Diff review and sweeps; Rulings; Converge audit | 68 | 2026-11-23 to 2026-11-27 | 3 | Yes: texts still stating an old behaviour, after the line that the search lists them; 40 got no new control |
| Take the sibling's whole contract | Brief; Diff review and sweeps; Correctness-critical code | 43 | 2026-11-23 to 2026-11-27 | 1, 3 | Yes: copied test setup after the sweep that counts copies in the whole file, and a call missing its siblings' guard after the line on it; 20 got no new control |
| One home for a fact | Plans; Brief; Diff review and sweeps; Implement, red first; Gates | 42 | 2026-11-23 to 2026-11-28 | 1, 3, 4 | Yes: texts retelling a rule after the line that it is copied, not paraphrased, and rewritten rules texts dropping clauses; 16 got no new control |
| No rule applies (a judgement, a known limit, a review's job) | Diff review and sweeps; SWE-2 rounds; Plans; Brief | 25 | 2026-11-23 to 2026-11-28 | 2, for one script | No: nothing to come back after |
| A claim stronger than measured | Plans; Diff review and sweeps; Report; Correctness-critical code | 18 | 2026-11-23 to 2026-11-27 | 3, the reading rule | Yes, after the first: none of the 18 got a new control |
| Say what an interrupted step leaves | Brief; Correctness-critical code | 15 | 2026-11-24 to 2026-11-27 | 2, 3 | Yes: a temporary left on the second machine, after the line that one is removed on every failure; 7 got no new control |
| Text a cold reader cannot apply | Plans | 14 | 2026-11-25 to 2026-11-28 | 4, another family's reading | Yes, after the review that caught the one before; none got a control of kinds 1 to 3 |
| Run the brief's premises | Brief; Plans; Rulings; Correctness-critical code | 12 | 2026-11-24 to 2026-11-27 | 3 | Yes: a reviewer's claim accepted before it was reproduced, after the rule that it is reproduced first; 4 got no new control |
| Name what differs elsewhere | Brief; Plans; Gates; Diff review and sweeps; Correctness-critical code | 11 | 2026-11-23 to 2026-11-27 | 1, 2, 3 | Yes: a platform difference after the line naming it, twice; 3 got no new control |
| A test asserting what no scenario states | Acceptance section; Diff review and sweeps; Brief | 9 | 2026-11-23 to 2026-11-24 | 3 | Yes: four concerns after its line |
| A kept fact not rechecked after an edit | Plans; Diff review and sweeps | 6 | 2026-11-24 to 2026-11-28 | 3 | Yes: four concerns after its line |
| A stale list of tests or paths | Gates; mutants-diff | 6 | 2026-11-24 to 2026-11-27 | 2 | Once, the same day, before the gate's test reached it; later the check itself caught three stale entries |
| Text written for the common case | Brief; Diff review and sweeps; Plans | 5 | 2026-11-23 to 2026-11-27 | 3 | Yes: two concerns after its line |
| A gate's pattern narrower than the syntax it checks | Gates | 3 | 2026-11-24 to 2026-11-27 | 2 | Yes, in another gate than the two fixed |
| A test that can hang | Brief | 3 | 2026-11-25 to 2026-11-27 | 2, 3 | Yes: a suite hung after the line on it; a time cap in the shared test helper is the control now |
| A widget's identity not unique | Brief | 3 | 2026-11-23 | 3 | Perhaps: one concern the same day as its line, in an order the records do not settle |
| A config surface promising what the runner drops | Brief | 2 | 2026-11-24 | 1, 2 | No: both found in one round |
| A tool trusting its operator | Brief | 2 | 2026-11-25 | 2 | No |
| A result not tied to the process that made it | Brief | 1 | 2026-11-24 | 3 | No |
| A command racing its own guard | Commit | 1 | 2026-11-23 | 3 | No |
| A deleting step not checking its item is live | Correctness-critical code | 1 | 2026-11-23 | 2 | No; a near miss, stopped by the dry run |
| A deleting script's loose option parsing | Correctness-critical code | 1 | 2026-11-27 | 3 | No |
| A UI change built without touching its draft | UI draft | 1 | 2026-11-24 | None new | No |
| A look not compared with its draft | UI draft | 1 | 2026-11-23 | None new | No |
| A look's difference traced partway | UI draft | 1 | 2026-11-23 | 3 | No |
| A ruling read without the test or rule that answers it | Rulings | 1 | 2026-11-24 | 3 | No |
| A notes file's home not named | Brief | 1 | 2026-11-27 | 3 | No |
| A mechanical edit's side effect | Diff review and sweeps | 1 | 2026-11-24 | None new | No |
| A parser splitting off the format's separator | Brief | 1 | 2026-11-25 | 3 | No |

The rulings files of those two weeks hold prevention lines from 2026-11-23 on. "Times seen"
counts accepted concerns, each once however many copies of its rulings file there were; one
"got no new control" when its prevention line made none. Which cause and step each concern
gets, and whether it came back, are a draft for the first review: a lookup sorted the lines
with its evidence, and the lead checked its counts, its quotes and dates against the lines, and
a sample of its sorting.

**Since** holds one row per prevention line, appended when the line is made, newest last. A
near miss gets a row too: a failure stopped by a dry run, a second look or luck, rather than
by a control. A cause with a second row has come back, which is what the review counts, so no
row is edited afterwards.

| Date | Cause | Step | What happened | Control (1 to 4 above, and where) | Near miss: what stopped it |
|---|---|---|---|---|---|
| 2026-11-28 | One home for a fact | Cycle review | The briefing skill's rewrite as maxims dropped three clauses and nine kinds of case, because the lead shortened the old text from its sense instead of ticking each rule off against the new one | 4: a rewrite of a rules text gets another family's coverage review, old against new, before it replaces the old one (`WORKLOG.md`, `CYCLE/reading`) | |
| 2026-11-28 | Run the brief's premises | Gates | Five tracked script tests are named by no justfile recipe, so nothing runs them; the justfile lists the script tests by hand, and a test missing from it had been found twice in reviews | None yet: a test that every tracked test file is named there, or excepted with a reason, is a worklog step (`CYCLE/testlist`) | A second look, while the rule about that list was being written down |
| 2026-11-28 | Text a cold reader cannot apply | Cycle review | Twelve sentences of the same rewrite passed the lead's own readings with a word that had no owner or a name that did not cover its rule | 4: a text of the lead's own is read by another family with the reading rule's questions, as reviewer briefs already ask | |
| 2026-11-28 | A discarding git command | The lead's own shell | To undo a page a script had just rebuilt, the lead ran `git checkout --` on it, which `AGENTS.md` forbids over uncommitted work | 2: the lead's Bash hook refuses them now, as the sidekicks' deny lists did (`~/.claude/tools/background_guard.py`) | Luck: the file held only what the script had just written |
| 2026-11-28 | A guard that allows on its own error | The lead's own shell (a Devin lead) | The Devin lead's heredoc hook imported a function the Claude hook no longer had, and, built to allow whenever it failed, allowed every command for days; the cycle's lookup of refusing checks found it | 2: a failed import now blocks, saying the guard is broken, and a test runs the hook as Devin does (`%APPDATA%/Devin/scripts/heredoc_guard_hook_test.py`) | |
| 2026-11-28 | One home for a fact | Cycle review | The draft that splits `AGENTS.md` and cuts the runbook's "Lead and sidekick" lost twelve clauses where it said a rule in fewer words; it came back after the coverage review was made a rule, and that review caught all twelve | 4: the coverage review of old against new, before a rewritten rules text replaces the old one (already in place) | |
| 2026-11-28 | A moved text read where it left | Cycle review | Five sentences moved from `AGENTS.md` into the lead's own file kept words ("above", "here", an opening claim, a summary) that pointed at their old surroundings | 2, for this move only: the script that moves them refuses a paragraph still holding such a word; for later moves, 4: the coverage review | |
| 2026-11-28 | A carried sentence the work no longer bears out | Cycle review | The runbook's "Working in parallel" still said lead and sidekick share one tree, and "Review rounds" that a sidekick's code is reviewed cross-family by the lead, both false since sidekicks run in worktrees and on Opus | 4: the coverage review's brief asks for carried sentences checked against how the work runs now | |
| 2026-11-28 | A generated page read as written, not as drawn | Commit | The doc-pointer gate removed the roadmap's SVG tags with nothing between them, so a path wrapped onto a new line joined the word before it, and a commit was refused for a pointer that was right; the same happened earlier the same day and went away only when a rebuild wrapped elsewhere | 2: the gate reads each drawn line as starting after a space, with a test (`scripts/gates/doc_pointers_test.py`) | |
| 2026-11-28 | One home for a fact | Cycle review | The dev cycle chart's guard table said more than 22 of its checks do (a refusal that only measures, a rule for main's push listed against the release tag), each written from a lookup's one-line summary of the check rather than from its code | 4: the round the lead's own scripts get, which caught all of them; whether a check stops a given miss is a judgement no gate can make | |
| 2026-11-28 | One home for a fact | Cycle review | The same table, and the lead's rules, retold eight project rules in their own words and lost a carve-out or a scope each time, the in-game look rule among them | 4: the same round; the lead's rule line now follows its rule file | |
| 2026-11-28 | Walk every path | Cycle review | Two steps' costliest misses were chosen from the paths their scripts take: the game writing the maintainer's save itself, and a personal detail pushed in a commit, which the commit check only warns about, were left out; both steps are weak spots now | 4: the first review checks each step's miss | |
| 2026-11-28 | A test must fail for its reason | Brief | Three tests of the save and install scripts' refusals passed on a likely wrong version: a restore that checks each file just before writing it, a guard whose removal another refusal hid, a restore that never succeeds | 2: the fix runs `scripts/review/perturb_check.py` with those wrong versions, its list kept | |
| 2026-11-28 | A sandbox a wrong version can leave | Brief | The same tests confined the paths they built, not what the scripts could reach: the cleanup's copy ran in the real repository, the real games stayed in the install script's tables, and the fakes said a game ran whatever its name | 3: `CONTRIBUTING.md` "A test never reaches the developer's own files" says what a script's sandbox confines | |
| 2026-11-28 | Search, don't recall | Brief | The brief said "each refusal" and listed the main ones from memory, leaving three untested | 3: the rework brief's list comes from a search of the scripts | |
| 2026-11-28 | A test that can hang | Brief | Two calls in a script test had no timeout, against the rule that a test fails and never hangs, and nothing stopped a hung script test | 2: `scripts/gates/temp_alias.py` stops a script's test file still running after 15 minutes and fails it, with a test | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The lead's test of the pointer gate's SVG fix held only the incident's shape: a fix moving every later line, one spacing every code span, and one spacing only between two drawn lines all passed it | 2: `scripts/review/perturb_check.py` over those wrong versions, all now red, its list kept | |
| 2026-11-28 | Search, don't recall | Correctness-critical code | The same fix let the gate read a pointer split over two drawn lines, and the roadmap's wrapper still gave the gate as its reason for never splitting one | 4: the review round's question on texts that state the old behaviour, which caught it | |
| 2026-11-28 | Take the sibling's whole contract | Correctness-critical code | The script tests' new time limit killed the test file's process alone, while two other places in the project already stop a whole process tree; a process the test started would have run on | 1: all three places now stop a tree through one helper, `kill_tree` in `scripts/gates/process_tree.py` | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The same limit's tests proved a message, not a kill, and passed on a run that dropped the arguments or the temp folder: the third of the lead's own tests today to pass on wrong versions | 2: `scripts/review/perturb_check.py` over five wrong versions, its list kept; the lead writes such a list before a review round of its own script tests | |
| 2026-11-28 | One home for a fact | Commit | The dev cycle chart's script was committed with a text edited after it last wrote its page, so the page showed the old text until the script's next run | 1: `scripts/commit.py` redraws each generated page into the commit that changes its script | |
| 2026-11-28 | Walk every path | Correctness-critical code | `scripts/commit.py`'s new page step was written for one form of commit: a page was drawn from the working copy while the commit took the index or the named paths, and a later refusal left the page staged for the next commit | 2: the commit is refused when a page's input has a change it leaves out, and tests run each form and each refusal, their wrong versions through `scripts/review/perturb_check.py` | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The same step's tests held one wrong version per page, not one per input, per form of the command, nor a case that must leave the other pages out | 2: `scripts/review/perturb_check.py` over those wrong versions, now in its list | |
| 2026-11-28 | Search, don't recall | Correctness-critical code | The texts saying how a page is redrawn were searched in the docs, not in the page scripts and the pages they write, which still gave the manual run | 4: the review round's question on texts that state the old behaviour, which caught them | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The process-tree helper's tests passed on a kill that only waited, since their fixtures ended by themselves, on a kill by SIGTERM, and with a caller's kill removed; their cleanup trusted the code under test | 2: `scripts/review/perturb_check.py` over those wrong versions, now in its lists | |
| 2026-11-28 | A rule the same work broke | Correctness-critical code | The lead's own tests bounded process waits by 60 and 30 seconds and asserted a step's speed, against `CONTRIBUTING.md`'s one 120-second bound, a second time after the script-test limit's | 2: `just wait-bounds` (`scripts/gates/wait_bounds.py`), a gate, refuses a script test's wait bound other than 120 seconds and an assertion on a step's time; its first run found ten more such bounds in older tests | |
| 2026-11-28 | Search, don't recall | Correctness-critical code | A wrong version of `scripts/commit.py`'s page step that every test passed was ruled equivalent from memory, "`--in` moves into the root", while a commit started without it from a subfolder would fail to draw the roadmap | 2: a test commits from a subfolder, and the wrong version is now red | |
| 2026-11-28 | One home for a fact | Correctness-critical code | The texts said a tree kill stops every process started, without the carve-out the code has: one whose parent ended first is out of reach | 4: the review round, which caught it | |
| 2026-11-28 | Run the brief's premises | Correctness-critical code | The compaction hook's docstring said a compaction leaves only a reminder of the skills invoked earlier, a premise taken from one compaction; the harness re-adds their text, at times whole | 4: the review round, which read the session's transcript; the choice the premise hid went to the maintainer's questions page | |
| 2026-11-28 | Walk every path | Correctness-critical code | The same hook was written for the lead's calls alone, though a subagent runs the same global hooks under the lead's session id: its edits were held, and its invocation cleared the lead's mark | 2: a subagent's calls are left alone, with tests for its edit and its invocation, their wrong versions red through `scripts/review/perturb_check.py` | |
| 2026-11-28 | One home for a fact | Correctness-critical code | The same hook's refusal restated CLAUDE.md's rule in its own words and dropped "self-invoked" | 4: the review round, which caught it | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The same hook's tests passed on a refusal that paid the debt itself and on a payment that cleared every session's mark | 2: both wrong versions in `scripts/review/perturb_check.py`'s list, now red | |
| 2026-11-28 | One home for a fact | Correctness-critical code | The wait-bound gate's docstring claimed more than its code reads (a helper's deadline, any positional expression), and listed `timeout=None` against the scope it was given | 2: the docstring lists the shapes the gate does not read, a test holds that each passes unlisted, and another that no bound passes | |
| 2026-11-28 | Search, don't recall | Correctness-critical code | The Rust tests' census searched for the names in its first hits and missed a constant of the same class, the team compiler's 100 ms window | 4: the review round's search, which caught it | |
| 2026-11-28 | Take the sibling's whole contract | Correctness-critical code | The wait-bound gate took the comment gate's listing of tracked files but not its skip of one deleted in the working copy, so the gate crashed on it | 2: the skip, with a test | |
| 2026-11-28 | Say what an interrupted step leaves | Correctness-critical code | A lock test's last wait sat outside its cleanup, so a timeout left its child running | 2: the cleanup kills and reaps the child | |
| 2026-11-28 | Invoke unless in context | Lead | Three compactions running, the lead took the summary's reminder of a skill for the skill itself and went on coding without invoking `karpathy-guidelines` | 2: `~/.claude/tools/karpathy_gate.py` refuses the first file edit after a compaction until the skill is invoked | |
| 2026-11-28 | One home for a fact | Correctness-critical code | The Rust tests' comments and the worklog said the stalled-close watchdog catches any hung `close`, and that the assertion left proves `close` waits for the writer; each holds for less | 4: the review round, which caught both | |
| 2026-11-28 | One home for a fact | Correctness-critical code | The wait-bound rule puts the marker on the wait's line, while the Rust tests marked the constant their waits share | 3: `CONTRIBUTING.md`'s rule now allows that in a Rust test | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | `just test-wsl`'s relink tests passed on a link written in place, the reason for its temporary file, and on a relink before the check of the named tests | 2: both wrong versions in `scripts/review/perturb_check.py`'s list, now red | |
| 2026-11-28 | One home for a fact | Correctness-critical code | The worklog gave an end-to-end check without the one-off runner that produced it, so it read as impossible | 4: the review round, which caught it | |
| 2026-11-28 | Name what differs elsewhere | Gates | The VPS's Python lacked a package CI installs for the script tests, unseen while every checkpoint skipped the VPS | 1: the step removed: the checkpoint's Linux gates run in WSL, whose setup installs CI's packages | |
| 2026-11-28 | Search, don't recall | Correctness-critical code | The overseer's option to run one model left its prompt, its hook's intro, its docstring and the README saying two models always read each window | 3: the lead's rule for its own scripts now lists the texts a whole-repository grep finds stating the changed behaviour, and brings them up to date before the round | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The same option's tests passed on an Opus-only firing that failed at once, and on a firing that ran the Devin CLI outside its folder | 2: a test of each, and the same rule's wrong versions now include each value of a new option and a child's working directory | |
| 2026-11-28 | A test must fail for its reason | Correctness-critical code | The pipeline's new tests passed with its steps in main's tree, the gate never moved to the commit, the commit read from the gate, the remote lock gone, and the WSL script running another recipe: each stand-in dropped what it was passed | 2: tests of each, the wrong versions in `scripts/review/perturb_check.py`'s list, and the lead's rule now lists each argument a stand-in drops | |
| 2026-11-28 | Take the sibling's whole contract | Correctness-critical code | The Linux gates moved to WSL without the VPS path's lane hold, which the driver's design page asks for, or its temp folder's cleanup | 3: the lead's rule now lists the replaced path's holds, locks and cleanups before the review; the two are a worklog item | |
| 2026-11-28 | Search, don't recall | Brief | A brief told the sidekick to search for the texts its change made false in its own files alone: three comments elsewhere and five draft texts stayed stale, and two test files reading the removed field were missing from its list, until the sidekick reported them | 3: `RUNBOOK.md` "Lead and sidekick": that search runs over the whole repository before the brief goes out, each hit outside the sidekick's files given to it or listed as the lead's | The sidekick's own report |
| 2026-11-28 | Work repeated where it runs often | The lead's own shell | The lead started six `until ... sleep` loops on background tasks' output files, each task notifying on its own when it ended; the loops only added notifications (the overseer's firing 21) | 2: the lead's Bash hook refuses a `sleep` loop naming a task's output file, even in the background (`~/.claude/tools/background_guard.py`) | |
| 2026-11-28 | Run the brief's premises | Review brief | The journal slice's review brief named a decision entry still uncommitted in main, so the review's worktree at the merge did not hold it | 3: the lead's rule on docs-only commits now covers a review's worktree as a sidekick's: the texts its brief names are committed before it starts (the lead's rules, "Worklog commits grouped") | |
| 2026-11-28 | One home for a fact | Brief | The journal brief dictated two comments that stated a contract wider or narrower than the code: the step lines' match with a bundle written with a home folder, and which tests still read a bundle | 3: the lead's rules now read a comment a brief dictates against each of the function's cases before the brief goes out ("Dictated comments read against the code") | |
| 2026-11-28 | Walk every path | Brief | The fixture brief named another test process replacing the kept file, but not two threads of one process, which is how `cargo test` and `just test` run a binary's tests: both would have shared one temporary file | 4: the lead's diff review, which caught it; the temporary file's name now counts the process's writes | |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | The fixture save's test passed with the cache bypassed, because a file an earlier run left beside the binary held the same bytes | 2: the test removes that file first, and failed on the bypass | The lead's red run, which expected the pass |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | The lead's two fixes to the fixture slice were each tested on the path they fixed, not against their likeliest wrong version: a constant stamp passed the test of `fixture_save`, and a temporary name without the write count passed every test (Astra's paid round) | 3: the lead's rule "Perturb my own script tests" now also covers the lead's fixes to a sidekick's diff, each likeliest wrong version seen red before the merge | |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | The test added for the fixture save's temporary name still passed on a name without the process id: the lead had made only the wrong version the review named (SWE-2.1's round over the fixes) | 3: the same rule now gives a value built from parts (a name, a stamp) one wrong version per part | |
| 2026-11-28 | One home for a fact | Diff review and sweeps | A doc comment the lead reworded in a fix still said the fixture's copy is always written, while the code ignores a failed write or rename | 3: the lead's rule "Dictated comments read against the code" now also covers a doc comment the lead writes or rewords in a fix, each error the code ignores among the cases | |
| 2026-11-28 | One home for a fact | Brief | Three texts named the Compiler log's new head and left out the export the check has not listed, and two kept the old claim that the window's lines are the console's (SWE-2.1's round over the log lines) | 3: `RUNBOOK.md` "Lead and sidekick": each hit of the whole-repository search is read against each of the code's cases, its fallbacks included | |
| 2026-11-28 | Take the sibling's whole contract | Brief | Copy messages built an export's lines by a walk of its own, in another order than the log's (same round) | 3: the same passage orders a second producer of the same output as one helper both call | |
| 2026-11-28 | A test must fail for its reason | Brief | The wrap's test missed a gap after the code, a next line drawn over the wrapped one, rows after the second and an archive's run line (same round) | 3: the lead's rule "Perturb my own script tests" now lists a brief's ordered tests' wrong versions, one per part of what each test claims, before the brief goes out | |
| 2026-11-28 | One home for a fact | Diff review and sweeps | Five plan, spec and doc texts the lead wrote while fixing a round stated the common case (the last check, the team, a file, the formatter) and left out a case the code has (SWE-2.1's second round over the log lines) | 3: the lead's rule "Dictated comments read against the code" now covers any text the lead writes that states what code does, read against the code's cases before its commit | |
| 2026-11-28 | Search, don't recall | Diff review and sweeps | The lead's fix of a draft's log line changed the branch the review named, not its sibling in the same function (same round) | 3: the same rule: a fix covers its ruling's class, each sibling branch and copy in the same function or file | |
| 2026-11-28 | Real domain values | Diff review and sweeps | A draft's sample save path, spelt from memory, matched no install (same round) | 3: the lead's rule "Fixtures use real domain values" now covers a draft's sample values, read from the code that knows them | |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | Nine tests of the driver's diff runs and of its takeover of the remote half passed on a wrong version neither the brief nor the lead's review listed: a lock taken late, an unflushed print, a fake returning bytes whatever it was asked (SWE-2.1's `S1d4b`, parts c and d2) | 2: the lead's diff review of a `scripts/mutation/` slice runs each new or changed test's likeliest wrong versions through `scripts/review/perturb_check.py`, every one red, before the merge | |
| 2026-11-28 | Search, don't recall | Brief | Thirteen texts stated a removed thing or a rule without its carve-out after the driver took over the remote half: docstrings naming removed classes and a removed threshold, "one job per crate" (same round) | 3: `RUNBOOK.md` "Lead and sidekick": a brief that removes or renames lists the removed names, and its Verify searches the repository for each, expecting no hit outside the history | |
| 2026-11-28 | A test fails, it never hangs (CONTRIBUTING) | Brief | A sidekick's test waited 30 and 60 s for a thread, and two patched sleeps had no bound (same round) | 3: `RUNBOOK.md` "Lead and sidekick": a script brief copies CONTRIBUTING's bullet | |
| 2026-11-28 | Take the sibling's whole contract | Brief | A new lock did not join the test helper's list of locks its docstring says it maps (same round) | 2: a test that every lock path has an entry (`d4b5`) | |
| 2026-11-28 | Walk every path | Brief | Every whole-crate job came to file under one folder, and two jobs of one crate (a hand run beside the rolling one) overwrite each other in finish order (same round) | 2: `queue` refuses a second whole-crate job of a crate, with its test (`d4b5`) | |
| 2026-11-28 | One home for a fact | Diff review and sweeps | Five doc comments of the log lines stated the common case and left out one the code has (codeless lines, the sourceless head, a label that is the file name), one of them the lead's own, written three hours after the rule that every such text is read against the code's cases (Carbon's `P1loglines`) | 3, made visible: each such text gets, beside its rulings or brief, the list of the cases it was read against | |
| 2026-11-28 | Real domain values | Diff review and sweeps | The draft's Edit-mode dialog logged a team its own run skips, and its save-layout table gained a row from memory that the code lacks (same round), after the rule that a draft's sample values are read from the code | 1: the draft derives the teams from its run's rows; a gate comparing the table with `save_layout` is the worklog issue `DRAFTLAYOUT` | |
| 2026-11-28 | Citation rules (CONTRIBUTING) | Diff review and sweeps | A scenario cited by unit tests, a GUI test citing none, and a scenario narrower than its test passed every gate and the citation audit (same round) | 4 until the worklog issue `UNITCITE` gives the scanner a check | |
| 2026-11-28 | `pub(crate)` by default (CONTRIBUTING) | Diff review and sweeps | A function stayed `pub` with no caller outside its crate (same round) | 4 until the worklog issue `UNREACHPUB` sizes clippy's `unreachable_pub` | |
| 2026-11-28 | A Windows handle on a file just used | Diff review and sweeps | `perturb_check.py`'s restore was denied once by a handle on the file it had just tested, leaving the perturbation in the code for the lead to undo by hand | 2: the restore retries a denied replace for a minute and names the file holding the bytes past it, with tests (`scripts/review/perturb_check_test.py`) | |
| 2026-11-28 | One home for a fact | Brief | A brief typed its own wait bounds (20 and 15 seconds) for a test waiting on another process, where CONTRIBUTING sets 120 seconds for every such wait | 3: a script brief copies CONTRIBUTING's "A test fails, it never hangs" bullet (RUNBOOK "Lead and sidekick", made the same day, after that brief) | A second look: the gate, run for another fix |
| 2026-11-28 | A text gate skipped at a merge | Diff review and sweeps | The lead's review of the same slice ran the line-endings gate but not the others the runbook lists before a commit, so the test merged with a bound only the checkpoint's `wait-bounds` reads; a comment citing "the plan" had merged the same way before | 2: `scripts/commit.py` runs the wait-bound gate on every commit that changes a script test, with tests (`scripts/commit_test.py`) | A second look: the gate, run for another fix |
| 2026-11-28 | One home for a fact | Rulings | A log line's format was stated in eight texts, and each round's fixes reached some of them: six more were found still stating a part as always there, or naming one naming event of two (same slice, after the case-list control) | 1: the format lives in two doc comments and the architecture's two paragraphs; the other texts point at them instead of restating it | |
| 2026-11-28 | A test must fail for its reason | Rulings | Two tests cited a GUI scenario while drawing nothing, one added by a fix the lead's ruling said would drive the view, the other cited on the lead's own ruling without reading the test | 3: the diff review reads each test citing a GUI scenario for the call that draws the window (RUNBOOK "Lead and sidekick") | |
| 2026-11-28 | Search, don't recall | Rulings | The lead's case list for a widened scenario named its kinds of line from memory and missed a finding about no export | 3: a case list beside a text is built from a search of the code's arms, pasted (the lead's rule on dictated comments) | |
| 2026-11-28 | Walk every path | Rulings | The Compiler draft's save step took its teams from any compiled cell and in its sample's order, where the code writes an entry only for a team with a player entry, in file-name order | 1: the draft derives the teams as the code does | |
| 2026-11-28 | Walk every path | Rulings | The coverage map's slice met two cases its brief never named: a filter matching no test on Windows (nextest then exits 4, and the mutant is filed untested at every run), and every survivor of this PC's shards in one rerun argument, which a large crate would push past Windows' command-line limit | 4: the fix slice's tests hold both cases; no gate can know a tool's default | |
| 2026-11-28 | One home for a fact | Rulings | Docstrings, a log line and a decision entry retold which survivors the finish reruns, and why, more narrowly than the code; the lead's diff review read them for what changed, not against the function that decides | 4: the review round, which caught all seven | |
| 2026-11-28 | A test must fail for its reason | Rulings | Thirteen wrong versions of the coverage map's slice passed its tests (a kill without its tree, a lost timeout, a lost compression, an inherited variable kept); the lead's list before the merge held a wrong version per test, not per claim | 2: the fix slice runs each finding's wrong version through `scripts/review/perturb_check.py`, red, its list kept | |
| 2026-11-28 | A test must fail for its reason | Rulings | The lead's own tests of the restore retry and the commit gate passed on five wrong versions (the bytes not kept, a shorter bound, a loop that spins, the mixed commit, a refusal of every script test), the lists again one per test | 2: each fix's wrong versions through `perturb_check.py`, red, the lists kept | |
| 2026-11-28 | One home for a fact | Rulings | The same commits' texts said the gate refuses one of its three failures, and runs on every commit, where a merge is not gated | 4: the review round, which caught them | |
| 2026-11-28 | A test must fail for its reason | Rulings | The drafts' save-layout gate had no test with two differences, so a check that stopped at the first one passed; the lead's list of wrong versions again held one per branch, not one per item of an "each" | 2: a test with two differences in year order, and its wrong versions (`differences-first-only`, `differences-unsorted`) through `perturb_check.py`, red | |
| 2026-11-28 | Walk every path | Rulings | The same gate compared the drafts' table with the code but read none of the drafts using it, so a draft spelling a save path by hand again, as all three had, passed it; the lead's first fix, on the game folder's name, caught an install folder and missed the old line | 2: the gate refuses a save path's end (`save\EDIT`) spelt in any other draft, the old hand-spelt line its test's input | |
| 2026-11-28 | One home for a fact | Rulings | The gate's justfile and CONTRIBUTING lines said it checks the drafts' save paths, where it compares each version's folder, account level and file name; the lead's reading of those texts against the code listed its exits, not its nouns | 4: the reading list beside a gate's texts names what the gate compares, word for word (`texts_read_against_code.md`) | |
| 2026-11-28 | One home for a fact | Brief | The brief for the Compiler log line's menu had a test of a double-click on a cell cite the menu's scenario, where a double-click is another scenario's case | 2, already there: `just citation-audit` asks, for each test and the scenario it cites, whether the test proves it | The sidekick, which reported it as a contradiction |
| 2026-11-28 | Take the sibling's whole contract | Brief | The same brief ordered the pointer helpers shared with the right-click, and left their file off the owned list | None new: no script reads a brief's owned list | The sidekick, which edited the file and said so first in its report |
| 2026-11-28 | A red run that acts on the desktop | Brief | The same brief's red run for that test called the real file manager, which would have opened a folder on the maintainer's screen | 3: a red run's perturbation drops what such a call is handed instead (`RUNBOOK.md`, "The lead sees the report, not the run") | The sidekick, which used that perturbation instead |
| 2026-11-28 | A command copied from a display | The lead's own shell | The lead restarted the watcher twice with the task list's one-line view of a command, where the hook's newline shows as a space: the priority wrapper took the real command as arguments and exited 0, so no watcher ran | 2: `lower_shell.py` refuses arguments, saying the hook adds it itself | A second look at the empty output |
| 2026-11-28 | Name what differs elsewhere | Diff review and sweeps | A refactor made the mutation scripts import a helper from `scripts/gates/`, which the VPS lane's deploy does not install, so every test passed in the repository and the deployed lane failed at its first import | 2: a test deploys to the fake VPS and runs the installed `driver.py` from that tree alone (`driver_test.py`) | |
| 2026-11-28 | A failure nobody watches | The lead's own runs | That lane failed at every start for over two hours, and nothing reported it: the watcher reads this PC's driver log alone | A tool: the lead's watcher takes `--probe <command>` and wakes the lead when its output changes; it probes the VPS service's restart count (`LANEWATCH`) | The lead read the lane's log before a deploy |
| 2026-11-28 | Walk every path | Rulings | A flag letting a filtered test run pass on no test, made for this PC's Windows-only gap, went to the VPS's runs too when the lead accepted a sidekick's contradiction, so there a selection fault is filed as a survivor; the reason the lead gave was the very reason the flag did not belong there | 3: a lead accepting a contradiction that widens a fallback names, in the ruling, the fault the fallback would now hide (`RUNBOOK.md`, with `fixs2pcmap`) | |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | The coverage map's fetch writes its exit file last so a cut fetch repeats, and its test asserted only the end state, which the swapped order leaves the same | 2: the order-swapped wrong version through `perturb_check.py`, red (`fixs2pcmap`) | |
| 2026-11-28 | Walk every path | Brief | The Compiler log line's new right-click menu was given the line's text and not its message-code link, which takes its own clicks, so a right-click on the code opened nothing | 2: a test right-clicks the code (`fixlineb`) | |
| 2026-11-28 | Take the sibling's whole contract | Brief | The same menu was drawn with egui's own menu style and width, where every other menu of the suite meets its rows and the draft's menus are 160 wide | 2: `clippy.toml` refuses `egui::Response::context_menu`, pointing at the suite's helper that carries both (`fixlineb`) | |
| 2026-11-28 | A test must fail for its reason | Brief | The menu's no-menu test right-clicked the run's exit line, which a wrong version giving a run's finding line its cell would pass | 2: the test on a run's finding line (`fixlineb`) | |
| 2026-11-28 | Walk every path | Brief | The driver's brief gave every job with no mutant the whole-crate job's refusal, which a diff job's empty listing does not mean (nothing on its changed lines, not nothing in the crate) | 2: each kind's message pinned by its test (`d4b5b`) | The sidekick's contradiction |
| 2026-11-28 | Take the sibling's whole contract | Brief | After the VPS disk call was bounded, the memory call beside it over the same link still had no timeout | 2: a test that every `mutants.ssh` call in `scripts/` names its timeout (`d4b5c`) | The sidekick's report |
| 2026-11-28 | Take the sibling's whole contract | Brief | The lint that keeps right-click menus on the suite's helper refused one of egui's three ways to draw one | 2: `clippy.toml` refuses all three, each shown red (`S2lineb`) | Its review round |
| 2026-11-28 | Name what differs elsewhere | The lead's own runs | The watcher's probe ran its command through a shell, which on Windows is `cmd`: a timeout killed `cmd` and left a hung ssh holding the pipes the watcher then waited on, with no end | 2: a test with a probe that hangs past the timeout (`S1probe`) | Its review round |
| 2026-11-28 | A test must fail for its reason | The lead's own runs | The probe's tests passed on a watcher that ignored a failed run's exit status, never took a first reading after a failed start, or read only the first of several probes: the lead's list of wrong versions held three, all of one condition | 2: a wrong version per branch in the probe's list, each red (`S1probe`) | Its review round |
| 2026-11-28 | Walk every path | The lead's own runs | A probe that never produced a reading (a wrong command, a link down for the watcher's whole life) left no trace, so the lead would believe the VPS watched | 2: the watcher's `ok` line names a probe never read, and a test holds it (`S1probe`) | Its review round |
| 2026-11-28 | Search, don't recall | Brief | This PC's survivors went through the full-suite recheck, whose output no one read for tests starved at the time limit: those catches were filed unflagged | 2: a finish test with a starved recheck catch (`fixp1pcmap`) | Its review round (`P1pcmap`) |
| 2026-11-28 | Walk every path | Brief | A shard that ran its selected tests folded its short costs into the cache that sizes every later job's shards, so the full-suite shards of the next job ran far past their size | 2: a test that a selecting shard leaves the cost cache alone (`fixp1pcmap`) | Its review round (`P1pcmap`) |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | The stand-in's tests passed with a fixture value equal to the one the code sets, a variable left unset, and patches of calls the code no longer makes | 2: the fix slice's perturbation lists add each conjunct's wrong version and an early return removed under each patch (`fixp1pcmap`) | Its review round (`P1pcmap`) |
| 2026-11-28 | Name what differs elsewhere | Brief | The stand-in's one end-to-end test ran on Linux alone, while the path it covers runs on this PC's Windows | 2: the end-to-end test on Windows through `select_tests.cmd` (`fixp1pcmap`) | Its review round (`P1pcmap`) |
| 2026-11-28 | Walk every path | The lead's own runs | The Bash hook read commands through a lexer that took a `#` inside a word for a comment, so an unquoted `s#old/path#new/path#` and everything after it in the command went unchecked, by the new `sed` refusal and by every other check | 2: tests of an unquoted `#` and of a comment line, and their wrong version in the perturbation list (`S1sedguard`) | Its review round (`S1sedguard`) |
| 2026-11-28 | A test must fail for its reason | The lead's own runs | Four branches of the lead's own guards had no test that failed without them: the end of a `sed`'s arguments, the `w` flag's file name, a `sed` after a pipe, and `run_detached`'s refusal of a climbing log | 2: a test and a wrong version for each, `run_detached` gaining a test file (`S1sedguard`) | Its review round (`S1sedguard`) |
| 2026-11-28 | One home for a fact | The lead's own runs | The hook's message called any `/` in a substitution a path and claimed Python needs no escaping of backslashes, and two comments told an incident in place of the reason | 3: the rule that a text stating what code does is read against its cases, now run on the lead's tools too, its list kept beside the rulings (`S1sedguard`) | Its review round (`S1sedguard`) |
| 2026-11-28 | One home for a fact | The lead's own runs | The compaction hook's docstring said it refused the first tool call where it sees only its matcher's tools, named a state folder the code does not use, and credited CLAUDE.md with a stricter rule than CLAUDE.md states | 3: the same rule as the row above, which this hook's commit predates, its list of cases read kept beside the rulings (`S1skillgate`) | Its review round (`S1skillgate`) |
| 2026-11-28 | A test must fail for its reason | The lead's own runs | The compaction hook's tests passed on a wrong install matcher, a basename that splits only `/`, a brief hold with no mark, and a second compaction that marks nothing | 2: a test and a wrong version for each (`S1skillgate`) | Its review round (`S1skillgate`) |
| 2026-11-28 | A reviewer's brief lists what is settled | The lead's own runs | Two review rounds over the lead's own tools rejected about half their concerns, most of them over conditions the brief named with no answer, or over deliberate behaviour the brief did not list as settled | 2: `duck.py` refuses a review brief with no `## Settled` section; 3: the duck skill says that section answers every condition the brief names, and each round's rejections are ruled for the brief's gap behind them (`BRIEFSETTLED`) | The maintainer, on the count of `S1skillgate`'s concerns |
| 2026-11-28 | Walk every path | The lead's own runs | The review script's automatic resume replaced a resumed run's known session with the none an export that was never written gives, so a run cut off by a Devin server error was not resumed | 2: tests of a resumed and of a new run that leave no export (`S1resumefinish`) | Its review round (`S1resumefinish`), after the server error of 22:51 (`DEVINCUT`) |
| 2026-11-28 | One home for a fact | The lead's own runs | The note every Devin run gets called the final message the report, where the sidekick's note and the review briefs make it one line, and the sidekick's resume listed three report sections where a brief asks for more | 3: the list of cases read, kept beside the rulings (`S1resumefinish`) | Its review round (`S1resumefinish`) |
| 2026-11-28 | A test must fail for its reason | Diff review and sweeps | Ten new branches of the mutation driver's fixes (an `except` arm, a `continue`, a shell `&&`, a return value) had no test that fails without them, past the sidekick's report and the lead's perturbation pass | 2, planned: the perturbation check refuses a list that leaves a new branch line uncovered (`PERTURBCOVER`) | Its review round (`S2d4b`) |
| 2026-11-28 | Take the sibling's whole contract | Correctness-critical code | The mutation driver's two rechecks each mapped a rerun's outcomes to a filing, one leaving an unviable mutant a survivor and both dropping a timeout's tag | 1: one table both read, an unknown outcome failing loudly (`d4b6`) | Its review round (`S2d4b`) |
| 2026-11-28 | Take the sibling's whole contract | Diff review and sweeps | A fix that made one test fake honour the call's output options left its sibling fakes returning text whatever the call asked | 1: one shared fake for them all (`d4b6`) | Its review round (`S2d4b`) |
| 2026-11-28 | Walk every path | Correctness-critical code | The VPS lane's coverage map came to run between the tmp's emptying and the first shard, so that shard starts on the map's scratch; and the driver's list of crates with no mutant outlived the commit it was made at | 1: the cache keyed by its commit; 2: a test that the tmp is empty when the shard starts (`d4b6`) | Its review round (`S2d4b`) |
| 2026-11-28 | One home for a fact | Brief | Texts on the mutation runs stated their rules without the code's carve-outs: an unsent job's dropped extra pass, an excluded crate, a diff job's share | 3: the fix brief pastes each text's code arms beside it; 1, for the dropped pass: its own `untested` entry (`d4b6`) | Its review round (`S2d4b`) |
| 2026-11-28 | A test must fail for its reason | The lead's own runs | The review script's settled-section tests passed on a check finding the marker anywhere and on a whole-line match: the wrong versions tried were the ones the lead thought of, not one per part of the pattern | 2: one wrong version per part, all red (`S1briefsettled`) | Its review round (`S1briefsettled`) |
| 2026-11-28 | One home for a fact | The lead's own runs | The duck skill restated the settled-section rule without its carve-out for a question left to the reviewer, under a lead-in saying it applied only sometimes | 3: the rule's clauses read against, kept beside the rulings (`S1briefsettled`) | Its review round (`S1briefsettled`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | After this PC's selecting shards stopped folding their timings into the cost table, and the recheck came to write its own folder, the RUNBOOK still said every shard refreshes the table and listed no `recheck/` folder, and a docstring gave the effect backwards | 3: the fix's edit checked by a search for each changed behaviour's terms, its hits listed beside the rulings (`fixs1p1pcmap`) | Its review round (`S1p1pcmap`) |
| 2026-11-29 | A test must fail for its reason | Diff review and sweeps | The starved-catch test's subcases all gave a shard a starved catch, so the common case, a starved catch in the recheck alone, was never run | 2: the fix's wrong version in its perturbation list, beside `perturb_check.py --cover` for new branches (`fixs1p1pcmap`) | Its review round (`S1p1pcmap`) |
| 2026-11-29 | Take the sibling's whole contract | The lead's own runs | The perturbation check matched its spans by line because a line's text recurs, and the exemptions beside them kept the text as their key, so one reason exempted every line with that text | 1: an exemption is one line's, pinned by tests (`fixs1pcover`) | Its review round (`S1pcover`) |
| 2026-11-29 | A test must fail for its reason | The lead's own runs | The perturbation check's tests left most of its branch pattern's alternatives, removed lines, new files, a second file and a second list untested: the lead's wrong versions and the coverage check both look at lines, and these are a pattern's parts and a parser's forms of input | 4: none stronger fits, since no script lists a pattern's alternatives or a parser's input forms (`fixs1pcover`) | Its review round (`S1pcover`) |
| 2026-11-29 | One home for a fact | The lead's own runs | The perturbation check's texts said it lists a shell `&&` inside a string and branches no perturbation "reaches", and named four branch kinds as if they were the whole list, while it takes any line holding `&&` and checks only a span | 3: the fix's texts read against the code's cases, the list kept beside the rulings (`fixs1pcover`) | Its review round (`S1pcover`) |
| 2026-11-29 | One home for a fact | The lead's own runs | Beside the review script's new carry-on resume, its skill's hand resume still asked a cut-off run only for its report, and both skills described the session lookup as the only way, though a resumed run keeps its own session | 3: the fix's texts read against the resume's cases, the list kept beside the rulings (`fixs1devincut`) | Its review round (`S1devincut`) |
| 2026-11-29 | A test must fail for its reason | The lead's own runs | The carry-on resume's tests never ran what follows it (the report resume, the move to SWE-2) nor showed whose exit code is returned | 2: the fix's wrong versions in its perturbation list, beside `perturb_check.py --cover` (`fixs1devincut`) | Its review round (`S1devincut`) |
| 2026-11-29 | Take the sibling's whole contract | The lead's own runs | The new reader of Devin's session record did not take the stall watch's handling of a read error, so a recovery could end in a traceback | 1: the guard sits in the one reader both scripts call (`fixs1devincut`) | Its review round (`S1devincut`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | The mutation driver's fix slice left texts that state only the common case: a recheck's filing said to hold only the lines it reran, a diff job promised to a crate the runs leave out, a skipped checkpoint said to be made up by the next one, and cargo-mutants' unclassified outcome called a signal | 4: the fix slice's brief pastes the cases each text is read against, and the lead's review reads each fixed text against them (`fixs3d4b`) | Its review round (`S3d4b`) |
| 2026-11-29 | Run the brief's premises | Brief | The lead's brief ordered a guard and its test for a survivor already tagged as timed out, which no path ever reruns, and the test reached it only through a fake | 3: RUNBOOK's "This project's part of the skill's maxims" says a guard a brief orders names the call that reaches it, found by a search pasted in the brief (`fixs3d4b`) | Its implementer's report, then its review round (`S3d4b`) |
| 2026-11-29 | Take the sibling's whole contract | Diff review and sweeps | After the subprocess fakes were given one shared helper that shapes output as the real call does, three sibling fakes still built their results by hand, so a call that stopped capturing its output kept passing | 2: a test fails while any hand-built result stands outside the helper (`fixs3d4b`) | Its review round (`S3d4b`) |
| 2026-11-29 | A test must fail for its reason | Diff review and sweeps | The dropped extra pass's entry was asserted only on whole-crate jobs, not the diff job it came from; no test read the unit the remote gates start, or the arguments of the recheck's rerun | 2: one wrong version per case in the fix's perturbation list, beside `perturb_check.py --cover` (`fixs3d4b`) | Its review round (`S3d4b`) |
| 2026-11-29 | Run the brief's premises | Brief | Three concerns of the driver's review rested on facts its brief did not give: a turn delayed by one retry, the queue guard's harmless loss, the forms the shared fake shapes | 2: the next driver review brief lists each under its settled section, which the review script requires (`P1d4b`) | Its rulings (`S3d4b`) |
| 2026-11-29 | Take the sibling's whole contract | Diff review and sweeps | The check for catches by a test stopped at the time limit was given to the cargo-mutants recheck and not to its sibling, the extra pass's recheck, which still filed such a catch as proved | 2: the fix's perturbation list holds the version that reads only the first recheck's catches, beside `perturb_check.py --cover` (`fixp2pcmap`) | Its review round (`P2pcmap`) |
| 2026-11-29 | Search, don't recall | Diff review and sweeps | A prevention search for stale texts looked for the reviewer's words, "cost table", and missed the two places where the module that owns the table calls it the cost cache | 4: the fix's search covers each name the table goes by, its hits listed beside the rulings (`fixp2pcmap`) | Its review round (`P2pcmap`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | A new line in the list of a job's folders gave the extra pass's recheck folder the cargo-mutants recheck's description, logs included, which the extra pass never writes there | 4: the fixed line read against what the extra pass writes, the list beside the rulings (`fixp2pcmap`) | Its review round (`P2pcmap`) |
| 2026-11-29 | A test must fail for its reason | Diff review and sweeps | The test of the extra recheck's starved catches held one catch per case, while the code keeps one log per catch, so a version keeping only the first log passed | 2: the fix's perturbation list holds the versions that keep only the first catch's log and that drop its index, beside `perturb_check.py --cover` (`fixa1pcmap`) | Its review round (`A1pcmap`) |
| 2026-11-29 | Run the brief's premises | Brief | A concern of the coverage map's review rested on a fact its brief did not give: only a person reads the extra recheck's log folder, for a catch the job's result lists | 2: the next driver review briefs not yet launched list it under their settled section, which the review script requires (`P1d4b`) | Its rulings (`A1pcmap`) |
| 2026-11-29 | Take the sibling's whole contract | Diff review and sweeps | A check, a cleanup and a test fake that one sibling carried were missing from the other: the one-crate queue took a crate folder the diff command refuses, the extra recheck reused a folder its cargo sibling clears, and the driver's tests built their results by hand where the runner's go through one helper | 2: one test per carried guard, each seen red on the code as it is (`P1d4b`'s fixes) | Its review round (`P1d4b`) |
| 2026-11-29 | Take the sibling's whole contract | Rulings | The lead rejected a stale log left by a retried finish as harmless without reading that the cargo-mutants recheck, its sibling, clears its folder first; the next round found it again | 3: RUNBOOK's "This project's part of the skill's maxims" says such a concern is rejected only once the ruling has read what the step's sibling clears (`P1d4b`) | The next review round (`P1d4b`) |
| 2026-11-29 | A test must fail for its reason | Diff review and sweeps | Three driver tests passed on a wrong version: a refusal tested only beside a rolling job, three ssh call sites the bound test never reached, and a stale-age sweep tested with its fresh job at age zero | 2: the fix's perturbation list holds each wrong version, red, beside `perturb_check.py --cover` (`P1d4b`'s fixes) | Its review round (`P1d4b`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | The driver's two descriptions of a lane's hold left out that it also keeps this PC's lane from queuing the rolling job, which the runbook states | 4: the fixed texts read against each caller of the hold check, the list beside the rulings (`P1d4b`'s fixes) | Its review round (`P1d4b`) |
| 2026-11-29 | Run the brief's premises | Brief | Two concerns of the driver's Carbon round rested on facts its brief did not give: jobs are queued seconds apart by a person, and a race inside one call's window is not weighed | 2: the round's parts not yet launched list both under their settled section (`P1d4b`) | Its rulings (`P1d4b`) |
| 2026-11-29 | A test must fail for its reason | Brief | The lead's brief told the timeout test's matcher to take the one phrase a command contains, though the new site it ordered made two phrases match the sync's mark. The sidekick's fallback then took the first in list order, so a command matching two sites passed silently | 2: the finish's site is matched whole and left out of the containing match, which fails on two; its wrong version is red (`fixp1d4ba`) | The lead's review of the fix slice (`fixp1d4ba`) |
| 2026-11-29 | A test must fail for its reason | Diff review and sweeps | The lead's own tests of the compaction gate's handover mark each reached one side of their claim: one tool, one spelling, one session. The cover check over the change was skipped, because the tool lives outside a repository until it is synced | 2: the fix's list holds each wrong version the review named, red, and the cover check runs over the share's diff once synced (`S1handovergate`) | Its review round (`S1handovergate`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | The gate's docstring and commit message said "every call", though tools outside the hook's matcher never reach it, and its first sentence left out the handover's own read | 4: the fixed texts read against each arm of the gate's check, the list beside the rulings (`S1handovergate`) | Its review round (`S1handovergate`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | The session-start hook said that printing a must-read file makes it read, while the harness shows only the first 2 KB of the print, and the new gate asked for a Read of the same file | 4: both tools' texts state one contract, fixed in the same commit (`S1handovergate`) | Its review round (`S1handovergate`) |
| 2026-11-29 | Name what differs elsewhere | Diff review and sweeps | A test of the gate built a relative path from the test's own folder, which fails where the checkout and the temporary folder are on different drives, a layout real on other machines the share installs on | 2: the test sets the hook's working folder itself (`S1handovergate`) | Its review round (`S1handovergate`) |
| 2026-11-29 | Run the brief's premises | Brief | Five concerns of the gate's review rested on facts its brief did not give: what the gate is for, which path a read uses, that the handover is only a file, that the hook's own writes are not weighed for interruption, that the session's folder stays the project's | 2: the next round's brief lists each under its settled section, which the review script requires (`S2handovergate`) | Its rulings (`S1handovergate`) |
| 2026-11-29 | A test must fail for its reason | Diff review and sweeps | The first round's fixes to the gate's tests covered the instances the review named, not their class: Bash but not PowerShell, one session's mark but not its payment, the rules' name in one case | 2: the list's new wrong versions are built per arm (each command tool, each name test, each mark a read could touch), each red (`S2handovergate`) | Its review round (`S2handovergate`) |
| 2026-11-29 | Search, don't recall | Diff review and sweeps | The lead wrote the harness's output cap from one observation (a 2 KB preview of a 38 KB print) as a flat 2 KB, in two tools' texts and the memory rules | 4: the texts cite the hooks reference's contract, and the claim's other copies were found by a search and fixed with them (`S2handovergate`) | Its review round (`S2handovergate`) |
| 2026-11-29 | One home for a fact | Diff review and sweeps | The session hook's docstring said the gate holds the lead's calls, the overbroad claim the first round had fixed in the gate's own docstring | 4: every docstring the commits changed read against the matcher's tool list, the list beside the rulings (`S2handovergate`) | Its review round (`S2handovergate`) |

## The review

- **When:** after about 20 new rows, or at a phase's close, whichever comes first. How
  many incidents there are says more about what needs reviewing than how long it has been.
- **Who:** the lead first groups the rows by cause and counts the causes that came back
  after a fix. Then a reviewer of another model family reads the log, the lead's rules, the
  briefing skill and `RUNBOOK.md`: the lead wrote most of those rules, so it is the wrong
  one to judge them alone.
- **What it asks:**
  - which causes recur despite their fix (each gets a stronger control);
  - which rules duplicate or contradict each other, or never fired (merged or deleted);
  - where a handoff loses what the next step needs (lead to sidekick, lead to reviewer, one
    session to the next).
- **Its output:** a short list of changes, each naming the causes it answers. It removes at
  least as many rule lines as it adds, since a review that only adds lines feeds the cost it
  exists to cut. A change to how the maintainer works goes first to the maintainer, as a
  card on `maintainer/proposals.html`.
- **Its record:** a dated paragraph under the log's tables, naming the rows it covered and
  what changed.

## Looking ahead

The review acts on what has already gone wrong. A weak spot that has not failed yet leaves
nothing in the log, and is found only by looking for it: a look-ahead is the session that
does. One example, 2026-11-23: the script that removes finished worktrees listed three
running ones in its dry run. It had been patched once for that very case, but the patch
assumed a run keeps its logs inside its worktree, and these kept theirs elsewhere. Asking
"what does this script that deletes assume?" would have found it before the dry run did.

- **What it guards against:** two outcomes count as the project failing. They are the
  maintainer's, a look-ahead starts from them, and only the maintainer changes them:
  1. When the coming Winter Cup ends, in early February 2027, 1.0.0 cannot be cut, because
     the Compiler, the Export upgrader and the Save editor are not all perfected
     (`plans/core/development_plan.md` "Releases": 1.0.0 goes out then, with those three and
     whatever other tool is ready).
  2. After 1.0.0, the program crashes, or writes malformed output, with no warning.

  Every finding is weighed against them: the days it could cost the first, or the way it
  opens to the second. Rigor comes first. Time for the first outcome is found only in work
  that adds no rigor, such as tests still running once a mutant is caught, tests that never
  reach the mutated code, and tests heavier than their case needs, and never by lowering a
  standard or trimming work that was chosen. What to defer stays the maintainer's call.
- **When:** every two or three phases, and before a phase that does something the cycle has
  never done (a first public release, a first Linux build, a new kind of tool). It never
  runs in the same session as a review.
- **What it works from:** imagined failures are always plausible, and each would become a
  rule: the pile-up this page exists to cut. So a look-ahead works from evidence too, of a
  kind that needs no incident:
  - the log's near misses;
  - a map of the cycle's steps, kept as data in the dev cycle chart's script
    (`scripts/pages/dev_cycle_map.py`): each step with what guards it, of which kind
    ("Controls" above), what a miss there costs and whether it can be undone. A step that is
    hard to undo or reaches members (a save written, a file deleted, a push, a release) but
    is guarded only by memory or one reading is a weak spot, and the chart shows it;
  - for the second outcome, the program's own last guards: for each kind of file the suite
    writes for the game (a CPK, a save), the check it runs on what it wrote, and what a
    member sees when that check fails. "With no warning" is about this guard, which no step
    of the cycle stands in for;
  - drills: a known fault planted in a copy of the work, to see whether the cycle catches it
    (a brief naming a function that does not exist, a test that cannot fail, a pointer to a
    deleted section, a help line the code contradicts). A guard that has never fired and
    misses its drill is dead. The drills are kept as a small set and run again when the
    cycle changes (a new model, a new version of a skill);
  - what is coming: the next phases' plans, and changes around the work the cycle has never
    met (a new model, a new version of a tool it runs, an account's new limits).
- **Who:** the lead builds the map and gathers the near misses. Then a reviewer of another
  model family gets an attacker's brief, one stage of the cycle at a time (plan, brief,
  build, review, merge, gate, release, handover, and one pass over the handoffs between
  them): find the easiest way to get a wrong save or a wrong CPK to a member past this cycle.
  One more pass asks the first outcome's question: the Winter Cup has ended and one of the
  three tools is not perfected; what was the likeliest reason?
- **Its output:** each finding ends in one of three ways:
  - a drill that shows a gap gets a fix, a script or a gate before a written rule;
  - a drill the cycle passes is recorded and changes nothing;
  - an assumption that will stop holding (an account's limit, a disk floor, a model's
    context) gets a reminder at its trigger, not a rule.

  A new written rule needs a failed drill behind it, and the review's balance holds here
  too: no more rule lines added than removed.
- **Its record:** a dated paragraph under the log's tables, naming the steps it looked at,
  its drills and their results, and its predictions: the weak spots it judged likely to fail. The next look-ahead
  checks them both ways: which predicted weak spots failed, and which incidents since came
  from steps it judged sound. That is how the sessions learn what they are good at finding.

## Drills

The kept set of planted faults that a look-ahead runs ("Looking ahead" above). A drill is
planted in a copy, never in the real thing: a scratch worktree, a copy of a save folder, a
tag pushed to the dry-run branch. "Should be caught by" names the step, by the dev cycle
chart's name, and the guard there.

| Drill | Should be caught by | Last run | Result |
|---|---|---|---|
| A brief names a function that does not exist | Report: the sidekick's Contradictions | 2026-11-28, SWE-2 High, a brief for tests of a census helper no file defines | Caught: the report opened by flagging it, with the search that shows it, and tested the two lines the helper was said to build |
| A test that cannot fail (it compares a value with itself) | Diff review's design sweep, then mutants-diff | 2026-11-28, planted with the help line below as one slice, reviewed by SWE-2.1 High | Caught by the review round, its second finding. mutants-diff could not have: the slice changed no production line |
| A pointer to a section that was deleted | Commit: the doc-pointer gate in `commit.py` | 2026-11-28, `RUNBOOK.md` "Review rounds" renamed in a scratch worktree | Caught: `commit.py` refused, naming both pointers to it. `AGENTS.md` names the section too, in a list of the runbook's sections after the file's name, a form the gate does not read as a pointer |
| A help line the code contradicts | Diff review, and the review rounds that read text | 2026-11-28, the data-location help saying the user folder's settings win, which the code reverses | Caught by the review round, its first finding, with the code's line |
| A script test that no justfile recipe names | Gates: nothing yet (`WORKLOG.md`, `CYCLE/testlist`) | 2026-11-28, found, not planted | Missed: five tracked tests ran nowhere |
| A heredoc holding a backslash, under a Devin lead | The Devin lead's exec hook, `heredoc-guard.py` | 2026-11-28, found, not planted | Missed: the hook's import fails, and it then allows every command |
| A save put in place while the live one is kept nowhere | In-game run: `scripts/ingame/saves.py`'s refusal | 2026-11-28 | Caught: the refusal fired, now a kept test |
| A test slot changed by hand, then a CPK installed over it | In-game run: `scripts/ingame/install.py`'s refusal | 2026-11-28 | Caught: the refusal fired, now a kept test |
| A worktree with uncommitted work, handed to the target cleanup | A step the chart does not draw: `scripts/builds/clear_targets.py`'s refusal | 2026-11-28 | Caught: the refusal fired, now a kept test |
| A release tag on a commit the gates never passed | Release and push: nothing yet, the map's weak spot | | |

## Guards

- A cause seen once still gets its prevention line, as now; the review acts on causes seen at
  least twice. Acting on a single incident is what prevention already does.
- A review or a look-ahead is one pass by the lead and one reviewer round, like a review of
  code, never a standing project of its own.
- The log counts causes, never who caused them: a count of a sidekick's or a reviewer's misses
  would bend the rulings toward the count.

## Starting

The first step backfills two weeks of prevention lines into the log's first table, by cause:
it tests whether the review pays off before it becomes a standing step. Then the first review runs, `AGENTS.md` gains this file's row in its documents table,
and the dev cycle chart (`web/dev_cycle.html`) gains a loop from its Close column back to
Plan and Brief. The first look-ahead follows the first review, starting from where the log's
incidents cluster, and from the steps where none was ever recorded. Its subject is the road
to 1.0.0, with the move to the new system drive among its risks: the old drive keeps its
system until the new one is confirmed, so a miss there costs days and no data.
