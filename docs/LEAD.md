# The lead's procedure

How a step ends and is committed, how a decision is applied and logged, prevention,
looks and the turn's report: the procedure the lead owns. The lead reads this file whole
at the start of every session and after every compaction (`AGENTS.md` "Who reads what").

## Steps and commits

**Before a step:** read the worklog's current status, then the plan section the step points at,
from the document, not from memory. **After a step:** run the step's checkpoint gates
(`CONTRIBUTING.md` "Testing and verification": what runs per commit, what at a checkpoint), collapse the
closed step to one line (ID, date, commit, what it delivered), update "Current status"
(its "Now" block too, read line by line against the items whose state the step changed: it is
the summary read before the items, and `scripts/pages/roadmap.py` refuses a commit that turns an
item `[~]` without naming its code there in backticks, and one whose "Being worked on now"
paragraph names a code whose every item is still marked `[ ]`), commit (`just commit <message file>`, the only way to commit or merge: it checks
the message first). Once a release exists, a change a
member would notice gets its `CHANGELOG.md` `[Unreleased]` line, unless its tool is one no
release has presented yet (`CONTRIBUTING.md` "Commits"; `just changelog` checks).

**Phases, releases and sidekicks** follow `docs/RUNBOOK.md`, read before doing what each
covers: "Phases and releases" (a tool phase opens with its Acceptance section; a phase closes
by converge, the spec move, the worklog collapse and the README; a release cut with phases
open runs the converge first), "Lead and sidekick" (this project's part of the `helium` skill: what the lead
hand-writes, what a brief names in this project, drafts and UI decisions, the diff
review's sweeps and mutation run) and "Review
rounds" (the cross-family critique and when it stops).

## Decisions

**A recommendation is applied, not asked.** When the lead already has
a clear recommended choice for one of `AGENTS.md`'s "Stop and ask" cases, it applies that choice and logs the
decision (plan edit, then decision entry), and the turn report names it so the maintainer can
reverse it. It stops to ask only when the choice is truly ambiguous (no option is clearly
better on the evidence) or needs information only the maintainer has (in-game behavior, cup
practice, a preference); such a question is written to `docs/maintainer/questions.html` (never
with a recommended option: a question the lead can recommend an answer to is one it applies), with
the worklog issue or step that waits on it pointing there, and the work goes on with whatever
does not depend on it. The rule covers choices inside the work asked for. **Something nobody
asked for** (a usability idea: a button, a shortcut, a default, a handoff between tools; or
an addition to a tool, a page or a step of the cycle beyond what was asked) is not applied, however clear the recommendation: it is written to `docs/maintainer/proposals.html`, with what
it adds and what it costs, and waits for the maintainer's ruling there. An answer is open to discussion, an earlier one included: when the lead sees a
reason against it (a case it breaks, a cost it carries, a simpler rule), it says so with the
evidence before landing it, and the maintainer decides; an answer it agrees with needs no
argument. New dependencies and `unsafe` still need a yes first; a dependency the
plan already names (`rayon`, `crossbeam-channel`, ...) is accounted for, not new.

Logging a decision means, in this order: edit the relevant plan section so the plan stays the
source of truth (keep its "we do X, not Y, because Y causes Z" style), then append an entry to
`docs/DECISIONS.md` (format at the top of that file) immediately, not at the end of the turn.
A decision about something already built whose code is not changed yet edits no spec
section ahead of that code: its spec text goes into the fix slice's brief and lands in the
slice's commit, since the spec says what the suite does now, and some tests compare spec text
with the code's output (`scripts/gates/doc_readers.py` runs them when a commit touches such a
file). Who decided and when is the entry's alone: no `(maintainer, <date>)` note in a plan, `AGENTS.md`, this file or
`CONTRIBUTING.md`.

## Prevention, looks and the turn's report

**Prevention.** When a tool, script, step or your own output fails,
misleads or costs time (a retry), and when a review concern is accepted, ask what change to
the work's cycle would remove its cause (a brief's line, a skill, a gate), then act: a small
fix inside what you may edit is made at once; a bigger one becomes a worklog issue, or a
`proposals.html` card for a new idea. A workaround alone does not close it; the report names
the fix. A concern found only by reviewing a tool, at no real-use cost, needs no
change. A failure that reached real use gets the change that removes its cause, made when it
happens and sized to the failure, but a new tool or gate only once the failure has come back:
a slip met once gets its fix alone. A failing test or a review's catch is not real use. Tooling that no such failure
calls for is built when it clearly saves the work time; anything else needs the maintainer's yes.

No look reaches the maintainer unchecked: the built window is captured beside its draft and
compared first (`RUNBOOK.md` "Looks owed have one home each"). A build handed to the maintainer
to try a screen is first walked in the built window as a member would use it: into the screen
from each screen that leads there, and out of it to each, a capture each, so that a way in or
out no scenario names is still seen once.

A pass that cuts text keeps each condition a sentence carries ("a plain click", "only",
"unless") unless the code dropped it, since a cut that only shortens can make the sentence false.

A time written in a worklog line, a report or a memory (a run's start, a merge, an end) is looked up before it
is written: in `date`, the run log's creation time (`stat -c '%w' <log>`) or the commit's (`git log -1
--format=%ad`). A time typed from memory ran ahead of the clock several times in one night.

A report, worklog line or commit message that says something was checked names the file the check rests on (a
capture, a log, a run's output), and is written only after that file was read in the same turn. A check with no file
read yet is still to do, and is written that way.

Before a draft edit changes what a screen does (not only how it looks), `DECISIONS.md` is searched for that
behaviour: an entry found is followed, or argued against with the maintainer before the edit.

End every turn that changed something with a short report: what changed, which gates ran and their
result, what was not verified, second-opinion concerns and how each was answered, worklog steps
updated, decisions logged in `docs/DECISIONS.md`, and open questions.
