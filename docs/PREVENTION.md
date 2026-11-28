# Prevention: what went wrong, what could, and reviews of the cycle

> **Started, no review yet.** The maintainer started it on 2026-11-27 (`WORKLOG.md`,
> `CYCLE`). The log's second table takes rows from then on; its first stays empty until the
> backfill is written, and neither a review nor a look-ahead has run.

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

**Since** holds one row per prevention line, appended when the line is made, newest last. A
near miss gets a row too: a failure stopped by a dry run, a second look or luck, rather than
by a control. A cause with a second row has come back, which is what the review counts, so no
row is edited afterwards.

| Date | Cause | Step | What happened | Control (1 to 4 above, and where) | Near miss: what stopped it |
|---|---|---|---|---|---|
| 2026-11-28 | One home for a fact | Cycle review | The briefing skill's rewrite as maxims dropped three clauses and nine kinds of case, because the lead shortened the old text from its sense instead of ticking each rule off against the new one | 4: a rewrite of a rules text gets another family's coverage review, old against new, before it replaces the old one (`WORKLOG.md`, `CYCLE/reading`) | |
| 2026-11-28 | Run the brief's premises | Gates | Five tracked script tests are named by no justfile recipe, so nothing runs them; the justfile lists the script tests by hand, and a test missing from it had been found twice in reviews | None yet: a test that every tracked test file is named there, or excepted with a reason, is a worklog step (`CYCLE/testlist`) | A second look, while the rule about that list was being written down |
| 2026-11-28 | Text a cold reader cannot apply | Cycle review | Twelve sentences of the same rewrite passed the lead's own readings with a word that had no owner or a name that did not cover its rule | 4: a text of the lead's own is read by another family with the reading rule's questions, as reviewer briefs already ask | |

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
