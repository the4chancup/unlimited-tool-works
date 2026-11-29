"""Draw docs/web/dev_cycle.html: how work moves through the project, from a plan to a release.

The stages and arrows are the tables below; edit them when AGENTS.md or RUNBOOK.md changes
the process. `scripts/commit.py` runs this script for every commit but a merge that changes
it, and for a merge whose conflicts are generated pages alone, this chart among them, and puts
the chart in that commit; `python scripts/pages/dev_cycle_map.py` runs it by
hand. Each row of the chart is one
participant (the maintainer, the documents, the lead, the sidekick, the reviewers, the checks,
the mutation runs), each column one stage, left to right.
"""

import html
import os

STAGES = ["Plan", "Accept", "Brief", "Build", "Review", "Measure", "Close", "Release"]

# (key, label, colour variable)
BANDS = [
    ("maintainer", "Maintainer", "--b-maint"),
    ("docs", "Documents", "--b-docs"),
    ("lead", "Lead", "--b-lead"),
    ("sidekick", "Sidekicks", "--b-side"),
    ("reviewers", "Reviewers", "--b-rev"),
    ("checks", "Tests and gates", "--b-check"),
    ("mutation", "Mutation testing", "--b-mut"),
]

# (id, label, band, stage column, row within the band from 0, what it is). A band is as
# tall as its rows. Review holds what reads the work and Measure what runs it: the three
# reviewers stand in one column, and so do the gates with the other runs, and the three
# mutation runs.
NODES = [
    ("directives", "Directives", "maintainer", 0, 0,
     "Rules and choices the maintainer sets; each lands in a plan, AGENTS.md or RUNBOOK.md "
     "and a DECISIONS.md entry, never in chat alone."),
    ("look", "Draft look", "maintainer", 1, 0,
     "No work starts on a tool's built UI until the maintainer calls its draft "
     "(docs/prototypes/) buildable. The lead's own UI choices reach the maintainer in the "
     "draft, or pictured on the UI decisions page, for a veto that blocks nothing."),
    ("answers", "Answers and rulings", "maintainer", 1, 1,
     "Answers on the questions page (in-game behavior, cup practice, preferences) and vetoes "
     "or approvals on the proposals page; an answer is open to discussion when the lead sees "
     "a reason against it."),
    ("ingame_ok", "In-game look", "maintainer", 5, 0,
     "The maintainer confirms what only the game can show; Edit mode suffices for most looks. "
     "The proof becomes a 'manual: checked' line in the worklog."),
    ("release", "Release and push", "maintainer", 7, 0,
     "Pushes and release cuts need the maintainer's OK, and a push is asked for only at a "
     "gated commit; the lead reads CI after it. A cut starts only once the maintainer has worked "
     "through the tasks page and approved or rewritten the release's CHANGELOG section. During 0.x.x "
     "a release does not wait for "
     "the closure mutation run: its findings ship in the next release or a patch."),
    ("plans", "Plans", "docs", 0, 0,
     "docs/plans/: the design of what is not built yet, its rationale ('we do X, not Y, because "
     "Y causes Z') and the open phase's Acceptance sections."),
    ("decisions", "DECISIONS.md", "docs", 0, 1,
     "Append-only: every choice made where the plan was silent, written right after the plan "
     "edit it explains."),
    ("acceptance", "Acceptance section", "docs", 1, 0,
     "Stable-ID GIVEN/WHEN/THEN scenarios for what a tool phase delivers, written just in time "
     "for that phase, never for the whole project up front."),
    ("questions", "Maintainer pages", "docs", 1, 1,
     "docs/maintainer/: the questions only the maintainer can answer, the proposals (usability "
     "ideas nobody asked for, unbuilt until ruled), the tasks waiting on the maintainer and the "
     "lead's UI choices, pictured for a veto, each a card with choice buttons."),
    ("worklog", "WORKLOG.md", "docs", 2, 0,
     "Where we are: the release's blocking path, the open steps with their verify criteria, "
     "the looks still owed in the game or the built window, and open issues. A step "
     "collapses to one line when it closes."),
    ("spec", "Spec", "docs", 6, 0,
     "docs/spec/: what the suite does now. A closed phase's sections move here from the plans, "
     "acceptance IDs included, as the behavior contract."),
    ("log", "CHANGELOG, README", "docs", 7, 0,
     "CHANGELOG.md's [Unreleased] entry for what a member would notice, and the README "
     "brought to the closed phase. The dated log is git log: an event is written in one "
     "place."),
    ("plan_write", "Plan and decide", "lead", 0, 0,
     "The lead writes plans and applies its clear recommendations (plan edit, then a decision "
     "entry); only a truly open choice goes to the questions page."),
    ("draft", "UI draft", "lead", 1, 0,
     "Anything a member sees is drafted first under docs/prototypes/, rendered and critiqued; "
     "a brief names the draft function it builds. The built window is captured beside its "
     "draft and compared before any look reaches the maintainer."),
    ("brief", "Brief", "lead", 2, 0,
     "One reviewable slice (about 500 lines at most): reading pointers, exact deliverables, a "
     "Verify list whose every check can fail, and a closing 'Errors hit' section. The "
     "release's blocking path is briefed first; two or three sidekicks run at once."),
    ("critical", "Correctness-critical code", "lead", 3, 0,
     "What the lead writes itself because its wrong version passes: fixtures, golden files, "
     "lints, CI, measurements."),
    ("diff_review", "Diff review and sweeps", "lead", 4, 0,
     "The lead reads the whole diff, reruns the tests, clippy, fmt and the gates that read "
     "text, and runs the honesty "
     "sweep (hidden failures) and the design sweep (code that passes and is worse)."),
    ("rulings", "Rulings", "lead", 4, 1,
     "Every reviewer concern is accepted or rejected with a reason. Being true is not enough: "
     "an accepted concern changes a real input's outcome, contradicts the code or a rule, "
     "names an outcome no test observes, or fixes a wrong fact. Its cause then gets a "
     "prevention line: a brief rule, a skill line, a gate or a review sweep."),
    ("commit", "Commit", "lead", 6, 0,
     "The changed crates' tests, clippy and fmt run, the worklog step collapses to one "
     "line, then scripts/commit.py checks the message and commits: the message is the log."),
    ("converge", "Converge audit", "lead", 6, 1,
     "Closing a phase: every plan section and acceptance ID checked against the code, then a "
     "design-health pass (sweeps, the closure mutation run, citation audit, pub items). "
     "Every gap becomes a new worklog step, and the phase stays open until those are done."),
    ("implement", "Implement, red first", "sidekick", 3, 0,
     "An Opus sidekick in its own worktree (real slices) or SWE-2 (small ones) implements "
     "the brief in the files it owns: each new test fails first on the old code, and it "
     "never commits."),
    ("report", "Report", "sidekick", 4, 0,
     "Per item the change, its test and red run, the Verify output, Contradictions with the "
     "brief, and 'Errors hit', every suppression declared."),
    ("rework", "Rework", "sidekick", 4, 1,
     "A rework brief resumes the same session: numbered findings, each with its location, fix "
     "and test. Two failed attempts make the brief suspect."),
    ("ingame_run", "In-game run", "sidekick", 5, 0,
     "A SWE-2 sidekick drives PES through the pad and OBS harness (scripts/ingame/), working "
     "through the worklog's pending looks, and writes its findings and captures to files "
     "for the lead and the maintainer."),
    ("swe", "SWE-2 rounds", "reviewers", 4, 0,
     "The free first layer, on every surface: rounds until one accepts fewer than five "
     "concerns (one round for scripts and documents). It runs again after a dearer "
     "layer's fixes."),
    ("argon", "Carbon rounds", "reviewers", 4, 1,
     "Gemini 4 Carbon High, the middle layer: better than SWE-2, much cheaper than Astra. "
     "Shipped code gets one paid round; only code writing what the game reads, or a member's "
     "save, gets both paid loops, with the few surfaces RUNBOOK.md adds. A Carbon loop "
     "still going after five rounds hands the surface to Astra."),
    ("astra", "Astra rounds", "reviewers", 4, 2,
     "GPT-6 Astra, the last layer, on what the cheaper ones could not see. Each layer loops "
     "until a round accepts fewer than five; a loop waiting for its reviewer's usage stays "
     "queued."),
    ("unit", "Unit & integration tests", "checks", 3, 0,
     "Each crate's tests, written red first; a test fails, it never hangs."),
    ("accept_tests", "Acceptance tests", "checks", 3, 1,
     "Tests citing a scenario's ID; the acceptance gate lists every ID no test or "
     "'manual: checked' line proves."),
    ("gates", "Gates", "checks", 5, 0,
     "just gates: fmt, clippy with warnings as errors, every test, line endings, comment "
     "references and doc pointers. just pipeline runs just checkpoint in a gate worktree, so "
     "main stays free to work in, over everything since the last gated commit, with "
     "mutants-diff, then the Linux gates in WSL. A pass moves the gated commit. It "
     "runs after merged slices and before a push is asked for."),
    ("citation", "Citation audit", "checks", 4, 0,
     "Flags tests whose cited scenario they may not prove; every flag is ruled before a crate's "
     "review."),
    ("parity", "Library parity vs Red", "checks", 5, 1,
     "A phase that changes the Compiler or the Export upgrader recompiles the library and "
     "diagnoses each new difference from Red's output."),
    ("census", "Census", "checks", 5, 2,
     "A format crate's close reads every file of its format on the machine, round trips and "
     "checks each, and tallies the outcomes. A kept index of the real exports answers a "
     "reviewer's 'does any file do this' in seconds, beside a control count."),
    ("ci", "CI on the push", "checks", 7, 0,
     "Every push runs just gates on Linux and on Windows, and a version tag builds the "
     "release's bundles with their checksums. just checkpoint-status prints its verdict on "
     "the pushed commit."),
    ("mdiff", "mutants-diff", "mutation", 5, 0,
     "Part of just checkpoint, over the commits since the last gated one, and run once as "
     "each review loop starts, beside its first round, over the loop's slices: each "
     "surviving mutant is an assertion nobody wrote. Each crate with a mutant on the changed "
     "lines becomes a job of the mutation driver, run ahead of the rolling job on the lead's "
     "PC, and on the VPS when it is sent there."),
    ("extra", "Extra mutant kinds", "mutation", 5, 1,
     "bool, call, literal, normalize and order mutants cargo-mutants does not make, run in "
     "every mutation run into the same survivor list: a diff run's over the lines it changed."),
    ("whole", "Whole-crate run (VPS, PC)", "mutation", 5, 2,
     "Every mutant of a crate, run as a job of the mutation driver with nobody waiting; its "
     "shards are shared between the VPS and the lead's PC when the job is sent there. "
     "Whenever the driver's queue is empty, it queues the crate checked longest ago, and "
     "just mutants queues one by hand. Its triage records the commit it ran from, where the "
     "closure run starts."),
    ("closure", "Closure run", "mutation", 5, 3,
     "mutants-diff over what each crate changed since its last triaged whole-crate run: twice "
     "per phase, in the lead's audit and at the close. The next phase starts while it runs."),
    ("triage", "Survivor triage", "mutation", 6, 1,
     "Each survivor is a missing test (into a fix slice) or an equivalent mutant, ruled once "
     "and recorded."),
]

# (from, to): the first one feeds the second.
EDGES = [
    ("directives", "plans"), ("directives", "decisions"),
    ("plan_write", "plans"), ("plan_write", "decisions"), ("plan_write", "questions"),
    ("questions", "answers"), ("answers", "plans"), ("answers", "decisions"),
    ("plans", "acceptance"), ("acceptance", "swe"), ("plans", "draft"),
    ("draft", "look"), ("look", "brief"),
    ("plans", "brief"), ("acceptance", "brief"), ("worklog", "brief"),
    ("brief", "implement"), ("brief", "ingame_run"),
    ("implement", "unit"), ("implement", "accept_tests"), ("implement", "report"),
    ("critical", "unit"), ("critical", "gates"),
    ("unit", "gates"), ("accept_tests", "gates"),
    ("report", "diff_review"), ("diff_review", "rework"), ("rework", "report"),
    ("diff_review", "commit"),
    ("commit", "worklog"), ("commit", "log"),
    ("commit", "swe"), ("swe", "argon"), ("argon", "astra"), ("astra", "swe"),
    ("swe", "rulings"), ("argon", "rulings"), ("astra", "rulings"),
    ("rulings", "rework"), ("rulings", "gates"), ("mdiff", "triage"),
    ("ingame_run", "ingame_ok"), ("ingame_ok", "worklog"),
    ("plans", "converge"), ("acceptance", "converge"), ("commit", "converge"),
    ("converge", "worklog"), ("converge", "astra"), ("converge", "closure"), ("converge", "citation"),
    ("converge", "parity"), ("converge", "census"), ("converge", "spec"),
    ("extra", "whole"), ("extra", "closure"), ("whole", "triage"), ("whole", "closure"),
    ("closure", "triage"), ("triage", "rework"),
    ("spec", "release"), ("converge", "release"), ("converge", "log"),
    # What a slice is built from and checked by.
    ("draft", "brief"), ("spec", "brief"), ("decisions", "brief"), ("brief", "critical"),
    ("acceptance", "accept_tests"), ("accept_tests", "citation"), ("citation", "swe"),
    # The reviewers between themselves, and what settles a concern.
    ("argon", "swe"), ("swe", "astra"), ("census", "rulings"), ("census", "spec"),
    ("rulings", "plans"), ("rulings", "decisions"),
    # The checkpoint: the commits since the last gated one, and the push it allows.
    ("commit", "gates"), ("commit", "mdiff"), ("unit", "mdiff"), ("unit", "whole"),
    ("gates", "release"), ("log", "release"),
    # The looks owed, and what the measurements send back.
    ("worklog", "ingame_run"), ("ingame_run", "worklog"), ("parity", "worklog"),
    ("triage", "worklog"),
    ("directives", "plan_write"), ("worklog", "plan_write"), ("converge", "extra"),
    # A push starts CI; its bundles are what a release publishes.
    ("release", "ci"), ("ci", "release"),
]

# The kinds of control, strongest first.
KINDS = {1: "Cause removed", 2: "Refusing check", 3: "Written rule", 4: "Review"}

# What guards each step, read when the cycle is searched for weak spots before they fail:
# by node id, (the costliest miss that can get through the step, whether that miss lasts, the
# controls that stop that miss as (kind, what)). A miss lasts when it is hard to undo or
# reaches members. A check that guards something else at the step is left out: listed,
# it would make the step look guarded against a miss it never stops. A lasting miss that
# only written rules and reviews stop, or that nothing stops, marks the step a weak spot.
GUARDS = {
    "directives": ("A rule set in chat alone, so later sessions work against it.", False, [
        (3, "the lead's rules: a ruling about the project goes to AGENTS.md, CONTRIBUTING.md "
            "or a plan, with a DECISIONS.md entry, never to the lead's memory")]),
    "look": ("Built UI work on a draft the maintainer never called buildable, done again "
             "once the draft changes.", False, [
        (3, "no built-UI work before the draft is called buildable; the worklog lists the "
            "buildable drafts")]),
    "answers": ("An answer that never reaches the plan, so the work goes on from the old "
                "text.", False, [
        (3, "an answer moves into the plan and DECISIONS.md, or a worklog note when it "
            "changes no plan, and its card leaves the page")]),
    "ingame_ok": ("A look confirmed in Edit mode that a match shows differently.", False, [
        (3, "Edit mode suffices but for an outfielder's second kit onward, which needs a "
            "match, and seasonal kit logos, which need the pre-match menu or a match")]),
    "release": ("A release cut from a commit the gates never passed: nothing makes the tag "
                "wait for them, and the release workflow builds whatever commit the tag "
                "names.", True, []),
    "plans": ("A plan section stating the wrong behaviour, built as written.", False, [
        (3, "work that changes behaviour is briefed from a plan section, and a "
            "contradiction stops the work"),
        (4, "review rounds on plan sections")]),
    "decisions": ("A choice with no entry, argued again in a later session.", False, [
        (3, "a decision entry follows its plan edit at once")]),
    "acceptance": ("A scenario no test cites, so its behaviour can break with the suite "
                   "green.", False, [
        (2, "the acceptance gate lists every scenario with no citing test or manual check "
            "line, and refuses them at a phase's close")]),
    "questions": ("A maintainer-only question decided by the lead, or parked and "
                  "forgotten.", False, [
        (3, "a maintainer-only question goes to the questions page the moment it is "
            "parked")]),
    "worklog": ("A step kept out of the worklog, so a compaction loses it.", False, [
        (2, "handover_state_sync.py refuses a bullet of the handover's running and next "
            "lists naming no worklog item"),
        (3, "every code named to the maintainer is a worklog item from then on")]),
    "spec": ("A spec sentence the code no longer bears out, read by the next plan and the "
             "help.", False, [
        (3, "a change of behaviour lists the texts that state the old one"),
        (4, "the converge audit, plan sections against the code, before they move into "
            "the spec")]),
    "log": ("A CHANGELOG line that misstates a change, or a change members would notice "
            "with no line: either reaches members in the release notes.", True, [
        (3, "the changelog's headings rule and the readings of member-facing text"),
        (4, "the maintainer approves the release's CHANGELOG section before a cut")]),
    "plan_write": ("A recommendation applied where only the maintainer could choose: the "
                   "game's behaviour, cup practice, a preference.", False, [
        (3, "AGENTS.md \"When the plan has gaps\""),
        (4, "the turn report names each applied choice, for the maintainer to reverse")]),
    "draft": ("A built window that departs from its draft unseen.", False, [
        (3, "the built window is captured beside its draft at each state the look names, "
            "and at the tool's first open, and compared before any look reaches the "
            "maintainer"),
        (4, "the maintainer's run of the tasks page")]),
    "brief": ("A brief naming a function that does not exist, or leaving out a path the "
              "change reaches.", False, [
        (3, "the briefing skill's maxims: search, don't recall; walk every path; run the "
            "brief's premises"),
        (4, "the diff review")]),
    "critical": ("A wrong fixture or golden file, or a test of the lead's own that passes on "
                 "a wrong version, so a wrong output passes every test after it.", False, [
        (3, "the lead writes them itself, with real identities and values copied from an "
            "authoritative source or a real file"),
        (3, "before the review round of a script test the lead wrote, the likeliest wrong "
            "versions of the code it tests go through perturb_check.py, and each must turn "
            "the test red"),
        (4, "review rounds")]),
    "diff_review": ("A test that cannot fail, or a failure a suppression hides, passes the "
                    "review.", False, [
        (3, "the honesty and design sweeps"),
        (4, "mutants-diff's survivors on the changed lines, each triaged: a line no test "
            "checks leaves its mutants alive"),
        (4, "for a script's tests, perturb_check.py, which refuses a perturbation its "
            "test stays green under, when the reviewer runs it")]),
    "rulings": ("A real defect rejected as an edge case.", False, [
        (3, "an accepted concern names its reach, and a possible edge case the code does "
            "not settle goes to the maintainer")]),
    "commit": ("A detail of the maintainer's private life in a commit, kept by the history "
               "once pushed.", True, [
        (3, "nothing personal in a tracked file or a commit message, and a slip is "
            "scrubbed from history before a push"),
        (4, "commit.py prints a warning naming a personal line, and the commit goes on")]),
    "converge": ("A phase closed with a requirement missing or untested.", False, [
        (2, "the acceptance gate's strict mode refuses every scenario with no citing test "
            "or manual check line"),
        (4, "the converge audit by a reviewer of another family")]),
    "implement": ("A new test that already passed on the old code, so it proves nothing.",
                  False, [
        (3, "each new test fails first on the old code, its red run in the report"),
        (4, "mutants-diff's survivors on the changed lines, each triaged")]),
    "report": ("A report claiming a red run or a pass it never saw.", False, [
        (3, "the report pastes the failing assertion and the output"),
        (4, "the lead reruns the tests and reads the whole diff, which shows a false pass "
            "but not a red run that never happened")]),
    "rework": ("A rework that fixes the site named and not its siblings.", False, [
        (3, "a fix names every site of the same shape, from a search"),
        (4, "the next review round")]),
    "ingame_run": ("The maintainer's own save written over by the game itself, after a "
                   "change confirmed in Edit mode: the scripts refuse only their own "
                   "writes.", True, [
        (3, "a run that changes a save backs it up first, and a look is never confirmed "
            "in Edit mode")]),
    "swe": ("A round that read less than its surface, taken for a full review.", False, [
        (3, "a surface past the reviewer's window is split, and a report's first lines are "
            "read before ruling")]),
    "argon": ("A round ended by a command it may not run, read as a clean round.", False, [
        (2, "duck.py refuses a Carbon brief naming a git, cargo, just or python command in "
            "backticks"),
        (3, "a Carbon brief names no command to run, even as a description: a diff it "
            "needs is a file in its folder")]),
    "astra": ("A round blocked from reading, taken for a review.", False, [
        (3, "a report's first lines are read before ruling")]),
    "unit": ("A test that hangs, or asserts nothing.", False, [
        (2, "the test runner stops a unit or integration test past the time limit in "
            ".config/nextest.toml and fails it; a doc test has no limit"),
        (4, "mutants-diff's survivors on the changed lines, each triaged")]),
    "accept_tests": ("A test citing a scenario it does not prove.", False, [
        (4, "the citation audit's flags, each ruled")]),
    "gates": ("A test or gate that silently stops running, so its failures go unseen.",
              False, [
        (3, "the justfile names each script test by hand, and nothing checks that list "
            "yet")]),
    "citation": ("A flagged citation never ruled.", False, [
        (3, "every flag is ruled before a crate's review")]),
    "parity": ("A new difference from Red's output called intended without a census.",
               False, [
        (3, "a difference is intended only once a census of the real exports shows ours "
            "right for each")]),
    "census": ("A census over a subset of the files, read as covering them all.", False, [
        (1, "a query of the census index prints a control or scope count beside every "
            "count, so none stands alone"),
        (3, "a census of a format's files gets a control count of its own")]),
    "ci": ("A red CI run on main that nobody reads.", False, [
        (3, "the lead reads CI after a push, and the handover stamps the pushed commit's "
            "result")]),
    "mdiff": ("A mutant left untested, counted as caught.", False, [
        (2, "the checkpoint keeps its gated commit when mutants-diff leaves mutants "
            "untested; mutants-diff leaves out a crate in no driver job, as save_editor is "
            "until its tests are lightened")]),
    "extra": ("A kind of extra mutant that stops being made, so its survivors go unseen.",
              False, [
        (2, "the tests of the extra mutants' scanner")]),
    "whole": ("A run that fills a disk and stops every other job.", False, [
        (2, "the driver's VPS lane claims no shard below its disk floor, and a remote run "
            "refuses a disk under it"),
        (3, "on this PC, which has no floor, the lead's watcher warns under 40 GB free")]),
    "closure": ("A closure run that misses a crate's changed lines.", False, [
        (2, "the closure run fails for a crate with no record of its last whole-crate "
            "run, but passes over a crate in no driver job")]),
    "triage": ("A real survivor ruled equivalent, so its assertion is never written.",
               False, []),
}


def weak(node_id):
    """A step whose miss lasts, with neither a removed cause nor a refusing check to stop it."""
    _, lasting, controls = GUARDS[node_id]
    return lasting and all(kind >= 3 for kind, _ in controls)

LEFT, TOP, COL_W, BOX_W, BOX_H, ROW_TOP, ROW_STEP = 150, 40, 205, 176, 30, 14, 40
BOW = 0.18
WIDTH = LEFT + len(STAGES) * COL_W + 10
BAND_ROWS = {key: 1 + max(n[4] for n in NODES if n[2] == key) for key, _, _ in BANDS}
BAND_H = {key: ROW_TOP + rows * ROW_STEP - 2 for key, rows in BAND_ROWS.items()}
BAND_Y = {}
HEIGHT = TOP
for key, _, _ in BANDS:
    BAND_Y[key] = HEIGHT
    HEIGHT += BAND_H[key]
HEIGHT += 10

ids = [n[0] for n in NODES]
assert len(ids) == len(set(ids)), "a node id appears twice"
spots = [(n[2], n[3], n[4]) for n in NODES]
assert len(spots) == len(set(spots)), "two nodes share a place"
for source, target in EDGES:
    assert source in ids and target in ids, f"unknown node in edge {source} -> {target}"
assert len(EDGES) == len(set(EDGES)), "an edge appears twice"
for n in NODES:
    assert n[2] in BAND_Y and 0 <= n[3] < len(STAGES) and n[4] >= 0, n[0]
    assert len(n[1]) * 6.5 <= BOX_W - 8, f"label too long for its box: {n[1]}"
assert set(GUARDS) == set(ids), "a step without its guards, or guards for no step"
for key, (_, _, controls) in GUARDS.items():
    assert all(kind in KINDS for kind, _ in controls), key


def box(node):
    _, _, band, col, sub, _ = node
    x = LEFT + col * COL_W + (COL_W - BOX_W) / 2
    y = BAND_Y[band] + ROW_TOP + sub * ROW_STEP
    return x, y


CENTER = {n[0]: (box(n)[0] + BOX_W / 2, box(n)[1] + BOX_H / 2) for n in NODES}


def border(cx, cy, dx, dy):
    """Where the ray from a box's centre along (dx, dy) leaves the box."""
    scale = min(BOX_W / 2 / abs(dx) if dx else float("inf"),
                BOX_H / 2 / abs(dy) if dy else float("inf"))
    return cx + dx * scale, cy + dy * scale


svg = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" '
       f'width="{WIDTH}" height="{HEIGHT}" font-family="Segoe UI, sans-serif">',
       '<defs><marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" '
       'markerHeight="6" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" '
       'fill="context-stroke"/></marker></defs>']
for i, stage in enumerate(STAGES):
    x = LEFT + i * COL_W + COL_W / 2
    svg.append(f'<text class="stage" x="{x:.0f}" y="{TOP - 14}" font-size="13" '
               f'text-anchor="middle">{html.escape(stage)}</text>')
for key, label, colour in BANDS:
    y, band_h = BAND_Y[key], BAND_H[key]
    svg.append(f'<rect class="band" x="0" y="{y}" width="{WIDTH}" height="{band_h - 4}" '
               f'rx="2" style="fill: var({colour})"/>')
    svg.append(f'<text class="band-label" x="12" y="{y + band_h / 2 + 2:.0f}" '
               f'font-size="13">{html.escape(label)}</text>')
for source, target in EDGES:
    (ax, ay), (bx, by) = CENTER[source], CENTER[target]
    # Bowed to the left of its direction, not straight: a straight arrow along a row ran
    # through the boxes between its ends, and two arrows between one pair overlapped.
    cx = (ax + bx) / 2 + (by - ay) * BOW
    cy = (ay + by) / 2 - (bx - ax) * BOW
    sx, sy = border(ax, ay, cx - ax, cy - ay)
    ex, ey = border(bx, by, cx - bx, cy - by)
    svg.append(f'<path class="edge" data-from="{source}" data-to="{target}" '
               f'd="M{sx:.1f},{sy:.1f} Q{cx:.1f},{cy:.1f} {ex:.1f},{ey:.1f}" fill="none" '
               f'stroke-width="1.2" marker-end="url(#arrow)"/>')
svg.append('<g>')
for node in NODES:
    key, label, _, _, _, about = node
    x, y = box(node)
    miss, _, controls = GUARDS[key]
    guards = "\n".join(f"{KINDS[kind]}: {what}." for kind, what in controls) or (
        "Nothing stops it.")
    svg.append(f'<g class="node{" weak" if weak(key) else ""}" data-name="{key}" '
               f'data-label="{html.escape(label)}" data-about="{html.escape(about)}" '
               f'data-miss="{html.escape(miss)}" data-guards="{html.escape(guards)}">'
               f'<title>{html.escape(label)}: '
               f'{html.escape(about)}</title><rect x="{x:.1f}" y="{y}" width="{BOX_W}" '
               f'height="{BOX_H}" rx="2"/><text x="{x + BOX_W / 2:.1f}" y="{y + 20}" '
               f'font-size="12" text-anchor="middle">{html.escape(label)}</text></g>')
svg.append('</g></svg>')

PAGE = """<!doctype html>
<!-- Generated by scripts/pages/dev_cycle_map.py: do not edit this file by hand, since the next run
     overwrites it. Change the script's tables: scripts/commit.py redraws this page in the commit
     that changes them. -->
<html lang="en"><head><meta charset="utf-8"><title>Unlimited Tool Works: the development cycle</title>
<style>
/* Dark by default; the button switches to light, remembered in this browser. */
:root { --page: #1b1d21; --text: #e2e2e2; --soft: #a8abb0; --hint: #7d8187;
  --b-maint: #4a3b22; --b-docs: #2e3034; --b-lead: #3b3352; --b-side: #24394f;
  --b-rev: #26402c; --b-check: #42292c; --b-mut: #233f42;
  --band-label: #c4c7cc; --edge: #9a9da3; --edge-rest: 0.3; --stage: #c4c7cc;
  --box: #2a2d33; --box-line: #9aa0a8; --box-text: #ececec;
  --uses: #4c9aff; --usedby: #f0a040; --code: #2a2d33; --line: #5f636a;
  --weak: #e8704a; }
:root[data-theme="light"] { --page: #fff; --text: #222; --soft: #444; --hint: #888;
  --b-maint: #fbecd6; --b-docs: #eeeeee; --b-lead: #e8e0f5; --b-side: #dcecf9;
  --b-rev: #e2f3e4; --b-check: #f8e0e0; --b-mut: #dcf2f1;
  --band-label: #444; --edge: #7a7a7a; --edge-rest: 0.22; --stage: #444;
  --box: #fff; --box-line: #555; --box-text: #222;
  --uses: #1f6fd1; --usedby: #d9822b; --code: #f0f0f0; --line: #aaa;
  --weak: #c0392b; }
body { font-family: "Segoe UI", sans-serif; margin: 24px; color: var(--text);
  background: var(--page); }
h1 { font-size: 20px; margin: 0 0 6px; }
p { margin: 4px 0; font-size: 14px; color: var(--soft); max-width: 1100px; }
code { background: var(--code); padding: 0 3px; border-radius: 2px; }
#theme { position: absolute; top: 24px; right: 24px; font: inherit; font-size: 13px;
  color: var(--text); background: var(--code); border: 1px solid var(--line);
  border-radius: 2px; padding: 3px 10px; cursor: pointer; }
.band { opacity: 0.55; }
:root:not([data-theme="light"]) .band { opacity: 0.35; }
.band-label { fill: var(--band-label); font-weight: 600; }
.stage { fill: var(--stage); font-weight: 600; }
.edge { stroke: var(--edge); opacity: var(--edge-rest); transition: opacity .1s; }
.node rect { fill: var(--box); stroke: var(--box-line); }
.node text { fill: var(--box-text); }
svg.focus .edge, svg.focus .node { opacity: 0.12; }
svg.focus .edge.uses { opacity: 1; stroke: var(--uses); stroke-width: 2; }
svg.focus .edge.usedby { opacity: 1; stroke: var(--usedby); stroke-width: 2; }
svg.focus .node.on { opacity: 1; }
.node { cursor: pointer; }
.node.weak rect { stroke: var(--weak); stroke-width: 2; stroke-dasharray: 5 3; }
.node.pinned rect { stroke: var(--uses); stroke-width: 2.5; }
#about { min-height: 2.8em; font-size: 15px; color: var(--text); width: WIDTHpx;
  max-width: none; }
#about b { margin-right: 6px; }
#guards { white-space: pre-line; min-height: 4.2em; width: WIDTHpx; max-width: none; }
h2 { font-size: 16px; margin: 18px 0 4px; }
ul { margin: 4px 0; font-size: 14px; color: var(--soft); }
#about .hint { color: var(--hint); }
.key span { display: inline-block; width: 22px; height: 3px; vertical-align: middle;
  margin: 0 4px 0 14px; }
.key .uses { background: var(--uses); } .key .usedby { background: var(--usedby); }
.key .weak { height: 0; border-top: 2px dashed var(--weak); }
</style>
<script>
// Before the body draws, so a light choice never flashes dark first.
if (localStorage.getItem("crate_map_theme") === "light")
  document.documentElement.dataset.theme = "light";
</script></head><body>
<button id="theme" type="button"></button>
<h1>Unlimited Tool Works: how work moves from a plan to a release</h1>
<p>Each row is one participant and each column one stage, and every arrow points from a step
to one it feeds. The maintainer is the person who runs the project. The lead, a Claude
session, plans, writes briefs, reviews the work and talks to the maintainer. Sidekicks, other
AI sessions, implement the briefs two or three at once, starting with the steps the next
release cannot go out without. Up to three reviewers from different model families critique
each piece of work, cheapest first, and the more a defect in it would cost, the deeper it is
reviewed. Tests, gates and mutation runs measure what reading cannot. Details live in the
repository's <code>AGENTS.md</code>, <code>docs/CONTRIBUTING.md</code> and
<code>docs/RUNBOOK.md</code>.</p>
<p class="key">Click a step to keep it highlighted and add it to the page address
(<code>#brief</code>); click it again to let go. Arrows:<span class="uses"></span>what it feeds
<span class="usedby"></span>what feeds it
<span class="weak"></span>a weak spot</p>
<p id="about"><span class="hint">Hover over a step to see what it is.</span></p>
<p id="guards"></p>
SVG
<h2>Weak spots</h2>
<p>Hovering over a step also shows the costliest miss that can get through it, and what
stops that miss. There are four kinds of guard, strongest first: the cause removed, a
refusing check (a script or gate), a written rule, and a review. A step is a weak spot
when its miss lasts (it is hard to undo, or reaches members) and neither a removed cause
nor a refusing check stops it. Its box is dashed.</p>
<ul>WEAKSPOTS</ul>
<script>
const themeButton = document.getElementById("theme");
function labelTheme() {
  const light = document.documentElement.dataset.theme === "light";
  themeButton.textContent = light ? "Dark theme" : "Light theme";
}
themeButton.addEventListener("click", () => {
  const light = document.documentElement.dataset.theme !== "light";
  if (light) document.documentElement.dataset.theme = "light";
  else delete document.documentElement.dataset.theme;
  localStorage.setItem("crate_map_theme", light ? "light" : "dark");
  labelTheme();
});
labelTheme();
const svg = document.querySelector("svg");
const edges = [...svg.querySelectorAll(".edge")];
const nodes = [...svg.querySelectorAll(".node")];
const about = document.getElementById("about");
const hint = about.firstElementChild;
const guardsLine = document.getElementById("guards");
let pinned = null;
// Leaving a box waits before the map falls back to the pinned one (or to none): moving
// from one box to the next crossed the gap between them, and the whole map flickered.
const HOVER_OFF_MS = 150;
let leaving = null;
function show(name) {
  for (const edge of edges) edge.classList.remove("uses", "usedby");
  const node = nodes.find(n => n.dataset.name === name);
  if (!node) {
    svg.classList.remove("focus");
    about.replaceChildren(hint);
    guardsLine.textContent = "";
    return;
  }
  svg.classList.add("focus");
  const on = new Set([name]);
  for (const edge of edges) {
    if (edge.dataset.from === name) { edge.classList.add("uses"); on.add(edge.dataset.to); }
    if (edge.dataset.to === name) { edge.classList.add("usedby"); on.add(edge.dataset.from); }
  }
  for (const other of nodes) other.classList.toggle("on", on.has(other.dataset.name));
  about.innerHTML = "";
  const title = document.createElement("b");
  title.textContent = node.dataset.label;
  about.append(title, node.dataset.about);
  guardsLine.textContent = "Costliest miss: " + node.dataset.miss + "\\n" +
    node.dataset.guards;
}
function pin(name) {
  pinned = nodes.some(n => n.dataset.name === name) ? name : null;
  for (const node of nodes) node.classList.toggle("pinned", node.dataset.name === pinned);
  show(pinned);
  const address = location.href.split("#")[0] + (pinned ? "#" + pinned : "");
  history.replaceState(null, "", address);
}
for (const node of nodes) {
  node.addEventListener("mouseenter", () => {
    clearTimeout(leaving);
    show(node.dataset.name);
  });
  node.addEventListener("mouseleave", () => {
    leaving = setTimeout(() => show(pinned), HOVER_OFF_MS);
  });
  node.addEventListener("click", event => {
    event.stopPropagation();
    pin(node.dataset.name === pinned ? null : node.dataset.name);
  });
}
document.addEventListener("click", event => {
  if (!event.target.closest("button, a")) pin(null);
});
const fromAddress = () => decodeURIComponent(location.hash.slice(1));
window.addEventListener("hashchange", () => pin(fromAddress()));
pin(fromAddress());
</script></body></html>
"""

weak_spots = "".join(f"<li><b>{html.escape(n[1])}:</b> {html.escape(GUARDS[n[0]][0])}</li>"
                     for n in NODES if weak(n[0])) or "<li>None.</li>"
page = (PAGE.replace("WIDTHpx", f"{WIDTH}px").replace("SVG", "".join(svg), 1)
        .replace("WEAKSPOTS", weak_spots, 1))
OUT = "docs/web/dev_cycle.html"
with open(OUT + ".new", "w", encoding="utf-8", newline="\n") as f:
    f.write(page)
os.replace(OUT + ".new", OUT)
print(f"wrote {OUT}: {len(NODES)} steps, {len(EDGES)} arrows")
