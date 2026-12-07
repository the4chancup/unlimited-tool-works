# 4cc Studio — Worklog

Where the implementation is and what comes next. The plan (`docs/plans/`) holds the *why*;
`DECISIONS.md` holds choices made where the plan was silent; this file holds *where we are*.
Never duplicate rationale here — link to the plan section instead. Procedure for using this file
is in `AGENTS.md` ("Working documents").

Every item and sub-step under "Where the work stands" opens with its checkbox and its ID in
bold (`- [ ] **RX**`, `6. [ ] **GRID**`): the code its briefs, branches and merge subjects use,
or a short new one where it has none. What a step waits on follows the ID as
`[after ID, ID]`. An ID need only be unique among its siblings: a name in `[after …]` is
looked up among the step's siblings first, then among its parent's, and so on up to the
top-level items; a path such as `GRID/1b` names a step inside another, its first name looked
up the same way. A question to settle before a step is an item of its own, which the step
waits on: one that was only a note saying "settle before 4.27" was passed over when the step was
built. The maintainer's roadmap
(`scripts/pages/roadmap.py`) draws its timeline from both, so a dependency written here is not
traced again at a phase's converge. A step being worked on is marked `[~]`, and the
timeline draws it on its "now" line. Every code the lead names to the maintainer (a step, a
slice, a review round) is an item here under that ID from the moment it is first named, `[~]`
while it runs, so a maintainer who meets it in a report finds it on that line. An item turned
`[~]`, in any section, is named by its code in backticks in "Now" below in the same commit: the
script refuses a commit that leaves it out.

---

## Current status

### Now

One line per piece of work in flight; the items below hold the detail.

- Release 0.0.3 (`REL003`), the next milestone (the maintainer, 2026-12-03): its course
  is under way; the finished Squad screen ships in it (DECISIONS 2026-12-04), so its last slice
  `SQUAD/s5` and its paid review come before the cut; the lead's audit and
  design-health pass are done. The converge parts are ruled and their fixes merged;
  their Astra rounds run (`REL003/converge/review`), the exports', the Compiler's code and its tests
  (`A1e`, `A1c`, `A1d`) and the Save editor's code (`A1ha`) done; the last three (the Save editor's tests,
  the widgets, the shell) wait on the maintainer's choice of route, after `A1hb` was cut off with no report.
  The last checkpoint passed at
  `3a741777`, Linux gates included. The
  text pass (`REL003/text`) is done, and the changelog waits for the maintainer.
- The stats named as each game names them (`d3b`): every version's names read off its game and in main, PES 2021's
  merged 2026-12-06 (`names21`). Form, which PES 2021 calls Conditioning, waits on the maintainer (`CONDNAME`); the
  Neon round over all the stat names' commits, `N1statnames`, is ruled (7 accepted, none on a real input), its
  fixes merged (`statnamesfix`), which ends the stat names' reviews.
- The game checks on PES 2019 and 2021 (`0.0.2-pes19`): PES 2019's and the referees' marker on PES 2021 are done; RD-65 is
  checked for gloves (`ef3cd1cb4` on `sk/findings`); RD-27 is checked, on PES 17 too (`RD27/look17`). SE-GUI-34 in the
  patch's form is checked on PES 2019 and 2021, which ends 8.36d's game checks.
- Counter Target never takes the keeper as its target (`cttarget`): built and committed on `sk/cttarget`, its SWE-2.1 round
  `S1cttarget` and Astra's `A1cttarget` ruled, the fixes `a1r` committed, the built window matches the draft (`look`);
  the branch merges after 0.0.3's cut.
- Hand-made mip levels (8.47's `mips`): slice `b1`, the `_mip` files, committed on `sk/mips`; its SWE-2.1 round `S1mips`
  ruled, its fixes `b1r2` committed; `b2`, the `_mips_alpha` name, committed, its rounds `S2mips` and `S3mips` ruled and fixed; Astra's `A1mips` rounds, one per slice, are under way (`b1` and `b2` ruled, their fixes `a1r` committed; `a` ruled, its fixes `a2r` committed: the branch's review is done, and it merges after 0.0.3's cut).
- The hair the game loads by name (`NEON`'s hair part): its SWE-2 rounds are done, the last after the surviving
  mutant's fix (`SURV1205`); Neon's round `N1hair` is ruled (6 accepted) and its fixes merged (`hairfix`);
  Astra's loop waits on the maintainer's choice of route.
- Neon's rounds (`NEON`): five ran 2026-12-06 and are ruled; none found a defect a real input reaches, so each
  loop ends. Their fix slices: `hairfix`, `cpkfix` and `leavegpfix` merged, `cpkfix`'s SWE-2.1 round
  (`S1cpkfix`) ruled and its fixes merged, and `statnamesfix` merged. The `extra` pass's second part,
  the savefile crate (`savefile`): its first round read a quarter of the crate, so it goes on in module groups
  (`sfA` to `sfG`). The one real defect it found, a placeholder player's imported names left hidden on PES 2019,
  is fixed, merged and checked in PES 2019's Edit mode, which now shows the names (`savefilefix`). All seven groups are
  ruled and every group's fixes merged with their SWE-2.1 rounds' fixes; the built Help window's look
  (`S1sfgfix/look`) is done, and `sfG`'s second Neon round `sfG2` is ruled, ending its loop; its test fixes (`sfg2fix`) are merged. The third part, the Compiler's output
  (`compile-out`), and the fourth, the texture crates (`textures`): their rounds are ruled and their fixes merged
  with their SWE-2.1 rounds' fixes. The fifth, the model crates (`models`): its map and census are done, its six
  Neon rounds ran and all six are ruled: `moF` found a full-body model retargeted wrongly for PES 15, fixed and merged
  (`mofixc1`), and owes a second round; `moB` found the Export upgrader writing models the Compiler refuses (593
  files here could meet it), its fixes (`mofixa`) merged and its second Neon round (`moB2`) ruled, which ends its loop; that round's fixes
  (`moB2fix`, test gaps) are merged. The checkpoint after
  the fixes (`xcheck`) failed on a Windows-only test missing from the mutation tool's tables: fixed,
  `commit.py` now runs that scan, and the rerun at `6b488698` passed. The maintainer paused every job on this PC for the afternoon of 2026-12-06;
  since the evening `pes_model`'s fixes (`mofixb`) are merged with their SWE-2.1 round's (`S1mofixb`),
  `mofixc1` is merged with its round's (`mofixc1/r1`), and the checkpoint after the two first merges (`mcheck`)
  passed. `model_convert`'s other fixes (`mofixc2`) are merged; their SWE-2.1 round (`S1mofixc2`) found a stale
  bone box after a retarget, whose fixes (`mofixc2r1`) are merged; their SWE-2.1 round (`S2mofixc2`) ended the subloop, its small fixes
  (`mofixc2r2`) merged. Neon's second round over the core (`moF2`) is ruled (12 accepted, none on a real input),
  which ends its loop; its fixes (`mofixc3`) are under way: the moves (`mofixc3a`) and the edits (`mofixc3b`) merged, their SWE-2.1 round (`S1mofixc3`) ruled, closing the models part's reviews, its small fixes (`mofixc3c`) merged, and a gate for legacy names in comments (`LEGACYREFS`) merged, its SWE-2.1 round (`S1legacyrefs`) running. The checkpoint after these merges and the upgrader's and updater's (`ucheck`) is running. The checkpoint after
  the merged fixes (`mcheck3`) passed; the checkpoint after `mofixc2` (`mcheck2`) passed. The pass's next parts are ruled: the Export upgrader
  (`upgrader`), mapped and its old exports counted, in four group rounds (`uA` to `uD`), whose fixes are under way:
  the moves their tests need (`upmove`) merged, the frame's and players' fixes (`upfixa`) and the kits' and
  materials' (`upfixb`) merged, their SWE-2.1 rounds (`S1upfixa`, `S1upfixb`) ruled, which end their loops, their fixes (`upfix2`) running, the checks the rulings rest on made a recipe (`upchecks`, merged, its round `S1upchecks` owed), then second rounds over the
  frame and the players (`uA2`, `uB2`); and the self-updater (`N1updater`), whose fixes (`updfix`) are merged and end its
  loop, their SWE-2.1 round (`S1updfix`) ruled, its fixes (`updfix2`) next. The next part, the kit configs (`gamefiles`; the Fox entity files wait for a tool that uses them), has its
  map (`gfmap`) done and its census (`gfcensus`) ended, its review next. A checkpoint that only waits on the VPS no longer takes a build slot (`waitslot`), its SWE-2.1 round
  (`S1waitslot`) ruled and fixed. `commit.py` commits nothing in a tree a `just test-wsl` run reads (`WSLMARK`);
  its SWE-2.1 round (`S1wslmark`) is ruled and its fixes committed. A commit that turns an item `[~]` without naming
  it in this block is now refused (`NOWSYNC`), its SWE-2.1 round (`S1nowsync`) ruled: its fixes (`nowsyncfix`,
  committed) make the check read every section and mend the commit tests it had broken. Questions went to the maintainer on
  `sfF`'s squad file onto another team, a side event's bins and a disabled referees export.
- The game's own import of the Save editor's Texports on PES 2018, 2020 and 2021 (8.9k's `k5d`): PES 2018
  imported one on 2026-12-07, its squad showing the file's renamed player. PES 2020's run could not import:
  the game's own Import Team tutorial never cleared, its list holding only the tutorial's file, and a card asks
  the maintainer whether it ever listed their own files. PES 2021's could not either: the game refused this
  PC's newest cup save as data from another version, and a card asks the maintainer which cup save it loads.
- The File explorer (`EXPLORER`): its first slice's draft is done; which of several CPKs holding a file the game reads
  (`dataorder`) was tried in game on PES 2021 and is in the plan; which files the game reads at startup waits
  on the maintainer.

- **The machinery is frozen** (2026-11-29, DECISIONS "machinery serves the suite"): the open
  review loops over the tooling end as they stand, their planned items are dropped, and the
  stale-mention lister, the history-word census and `perturb_check.py --cover` are retired.
  The work goes back to the suite. The lines below that describe tooling loops are history
  until each is trimmed.
- The workflow improvements before the suite resumes (`RESUME/optimize`): the mutation
  driver's slices (`driver/d3a`, a job's extra pass as extra shards, merged and deployed,
  its fixes `f1d3a` merged and reviewed; `d3b1`, the rolling job moved into the driver,
  merged, its `switch` from `rolling.py` done; `d3b2`, `gates-remote` taking the VPS
  lane's hold, merged; `d4a`, the diff runs as driver jobs, merged, its review `S1d4a`
  ruled and its fixes going into `d4b`; `S1driver`, the review round the earlier
  slices never had, ruled, its fixes going into `d4b` too; `d4b1`, the VPS exchange's
  fixes, merged; `d4b3`, the diff runs' fixes, merged; `d4b2`, a job's result and the held
  lane, merged; `d4b4`, the commands and the removal, merged and deployed; `S1d4b`, the
  round over the four, ruled, its fixes going into `d4b5` in three slices, all three,
  `d4b5a`, `d4b5b` and `d4b5c`, merged, both lanes running them, their round `S2d4b`
  ruled, its fixes `d4b6` merged and deployed, their round `S3d4b` ruled and the
  SWE-2.1 loop ended, its fixes `fixs3d4b` merged, the Carbon loop's first round `P1d4b`
  ruled, its fixes in three slices, all three merged, this PC's driver restarted on them
  and their checkpoint passed, round `P2d4b` ruled, its fixes in two slices, `fixp2d4ba`
  merged, `fixp2d4bb` merged, round `P3d4b` ruled and its fixes `fixp3d4b` merged,
  round `P4d4b` ruled and its fixes `fixp4d4b` merged, round `P5d4b` ruled, which ends the Carbon loop, its fixes `fixp5d4b` merged,
  and Astra's loop `A1d4b` next, and three review tools from its prevention,
  `stalementions` and `copiedblocks` merged, their round `S1difftools` ruled and its fixes
  `fixs1difftools` merged, round `S2difftools` ruled, its fixes `fixs2clones` and
  `fixs2stalementions` merged, round `S3difftools` ruled and its fixes `fixs3clones` next, `partscover` merged, its round `S1partscover` ruled and its
  fixes `fixs1partscover` merged, round `S2partscover` ruled and its fixes `fixs2partscover`
  merged, reading a Python file's tree and tokens, round `S3partscover` next; beside them
  `removedasserts` and
  `coveruntracked`, two review scripts, merged, `S1removedasserts` ruled, its fixes
  `fixs1removedasserts` merged, round `S2removedasserts` ruled and its fixes
  `fixs2removedasserts` merged, `S3removedasserts` ruled and its fixes `fixs3removedasserts`
  merged, round `S4removedasserts` ruled and the loop closed, `S1coveruntracked` ruled and
  its loop closed;
  `barepointers` and `docrefs`, two gate slices, merged, `S1barepointers` ruled and
  its fixes `fixs1barepointers` merged and the loop ended with `S2barepointers`, its
  fixes committed,
  `S1docrefs` ruled and its fixes `fixs1docrefs` merged, `S2docrefs` ruled and its fixes
  `fixs2docrefs` merged, `S3docrefs` ruled and its fixes `fixs3docrefs` merged, round
  `S4docrefs` ruled, its fixes `fixs4docrefs` merged, round `S5docrefs` ruled and its fixes `fixs5docrefs` stopped by the freeze;
  `pcmap`, this PC's shards selecting each mutant's tests, merged, its first review round
  `S1pcmap` ruled, its fixes `fixpcmap` merged with the VPS lane's deploy fix, the
  SWE-2.1 loop ended with `S2pcmap`, its two fixes `fixs2pcmap` merged, the Carbon
  round `P1pcmap` ruled, its fixes `fixp1pcmap` merged, the SWE-2.1 subloop over them,
  `S1p1pcmap`, ruled, its fixes `fixs1p1pcmap` committed, the Carbon round `P2pcmap`
  ruled and the Carbon loop ended, its fix `fixp2pcmap` merged inside `fixs3d4b`, the
  Astra loop ended with `A1pcmap`, its fix `fixa1pcmap` merged in `fixp1d4ba`).
- The lighter tests (`LEAN`): resolved 2026-11-28. A whole `aatf` run's test phases halved
  with no new survivor, and `save_editor`'s suite summed 308 s of test time against 334 s
  (`LEAN/save_editor`), its reviews closed.
- The per-player rules calls read a team once (`AATFSPEED`): the slice `reading` is merged
  and its reviews are closed, and `86dab4ed` passed the checkpoint.
- The Linux gates on WSL (`WSLGATES`): `just pipeline` runs its Linux gates in WSL
  (`just gates-wsl`); its review round is closed and its fixes are in, the PC lane's hold among them, which held
  in its first real run (the checkpoint of `d1c2fdb2`). Since 2026-12-06 the lead runs `just pipeline --remote`,
  the Linux gates on the VPS, and WSL only when a deadline is tight and the VPS is busy, since WSL's VM runs at
  normal priority (`WSLPRIO`).
- The rolling mutation job runs in the driver (`driver/switch`). `save_editor`'s main pass
  ran once through it as the "before" of `LEAN/save_editor`.
- The overseer (`OVERSEER`), an agent that reads the lead's work for slips of process: its
  `backtest` replayed a day's windows through Claude Opus and SWE-2.1 XHigh, both scored,
  and `live`, the loop, runs on the lead's session, on both models again since 2026-12-06;
  its review round `S1live` is ruled and fixed. `handovergate`, a gate holding the lead's
  calls after a compaction until the handover is read, ended its review loop and waits for
  the push yes; `launchcheck` and `barecommit`, a check before each launch and a refusal of a
  bare commit, are built, their round `S1launchcheck` ruled, its fixes
  `fixs1launchcheck` made, their round `S2launchcheck` ruled, its fixes
  `fixs2launchcheck` made with `launchrecord` and `stdinscript` (refusals of a cut check
  output and of a script read from a heredoc), and their round `S3launchcheck` ruled, its
  fixes `fixs3launchcheck` made and the loop ended (`partimports`, its prevention, made, with `skipslicer`, its round `S1partimports` ruled, its fixes `fixs1partimports` made, round `S2partimports` ruled, its fixes `fixs2partimports` made, round `S3partimports` ruled and its fixes `fixs3partimports` committed, share `2d6211b`);
  `mergepages`, `commit.py` finishing a merge whose only conflicts are generated pages,
  committed, its round `S1mergepages` ruled, its fixes `fixs1mergepages` committed, round
  `S2mergepages` ruled, its fixes `fixs2mergepages` merged and the loop ended;
  `idlecompact` closed by the maintainer's answer.
- The Compiler's view (`GRID`), the main work, resumed now `LEAN` is closed: its log
  lines (`GRID/rest/loglines`) are done, their head and wrap (`a`), a line's right-click
  menu (`b`) and their spacing (`pitch`) merged with every review round closed, the last
  `P1lineb`, which found no concerns. The view's next slice is `GRID/rest`'s next item,
  which waits on the maintainer's card on the model; `GRID/nohyphen` is merged, its SWE-2
  loop ended with `S1nohyphen`, Carbon's with `C1nohyphen`, whose fixes `FC1nohyphen` are
  committed, and Astra's round `A1nohyphen` found no concerns, which closes its review.
- Team TOML's numbers as the game shows them (`TOMLNUM`): `gamecheck` found that the game
  shows team colours as R, G and B from 0 to 63, so `uncolours` undid `colours`' hex, and
  the Save editor shows the numbers since `rgbshown` (both slices committed, the numbers
  without letters; its Tier 1 review's SWE-2 loop ended with `S1rgbshown`, whose fixes
  `FS1rgbshown` are committed, and Carbon's `C1rgbshown` is ruled, its fixes `FC1rgbshown`
  committed, the SWE-2 round `S2rgbshown` ruled, which ends the loop, its fixes
  `FS2rgbshown` committed, and Astra's `A1rgbshown` found nothing, which closes the
  review); `uncolours`' SWE-2 loop ended
  with `S1uncolours`, whose fixes `FS1uncolours` are committed, and Carbon's round
  `C1uncolours` is ruled, its fixes `FC1uncolours` committed, and the SWE-2 round
  `S2uncolours` over them ruled, its fixes `FS2uncolours` committed, the round
  `S3uncolours` ruled, which ends the SWE-2 loop, and its fixes `FS3uncolours` committed;
  Astra's `A1uncolours` is ruled, which closes the review, and its one fix `FA1uncolours`
  is committed. `subst` is committed and its SWE-2 loop ended with `S1subst`,
  whose fixes `FS1subst` are committed; Carbon's round `C1subst` is ruled, its fixes
  `FC1subst` committed, and the SWE-2 round `S2subst` and Astra's `A1subst` found nothing,
  which closes its review. `named`'s
  slices `a` and `b` are committed, their review's SWE-2 loop ended with `S1named`, whose
  fixes `FS1named` are committed, Carbon's round `C1named` is ruled, its fixes `FC1named`
  committed, the SWE-2 round `S2named` over them ruled (5 accepted, one of reach (a)) and
  its fixes `FS2named` committed, the round `S3named` over them ruled (10 accepted, one of
  reach (a)), its fixes `FS3named` committed, the round `S4named` over them ruled (10 accepted, one of
  reach (a)), its fixes `FS4named` committed, the round `S5named` over them ended the loop,
  its fixes `FS5named` committed; Carbon's `C2named` accepted 14 (one of reach (a)), its
  fixes `FC2named` committed, the round `S6named` over them ended the SWE-2 loop, its fixes
  `FS6named` committed, Carbon's `C3named` ended Carbon's loop, its fixes `FC3named`
  committed, the SWE-2.1 round `S7named` over them ended the SWE-2 loop (18 accepted, none
  of reach (a)), its fixes `FS7named` committed (`edbde553`), Astra's `A1named` found
  nothing, so `a` and `b`'s review is done; the in-game run reading the game's words
  (`words`) ended its second session (2026-12-01), the five swatch colours keeping their
  names by the maintainer's answer (`swatch`, no change); `c`
  landed on main, its samples written again and its look done (the base copy note the draft
  lacks is asked in `docs/maintainer/questions.html`); its review's SWE-2 loop ended with `S1skin`, whose fixes `FS1skin` are committed;
  Carbon's `C1skin` ended its loop, its fixes `FC1skin` committed, the round `S2skin` ended
  the SWE-2 loop, its fixes `FS2skin` committed, Astra's `A1skin` found nothing: `c`'s review is
  done. The checkpoint pipeline at `042f4587` (`TOMLNUM/checkpoint2`) passed.
- Select all similar players (`0.0.2-similar`): `1c-i`'s fixes `F1c1` are merged, the paid
  round `P1c1` is ruled, and the slice `scroll` and P1c1's fixes `FP1c1` are committed;
  `1c-ii` (the combos, side toggles, positions grid and Nation on a group, blank and live
  where the players differ) is merged, its SWE-2 round `S1similar1c2` ruled, which ends the
  SWE-2 loop, and its fixes `FS1similar1c2` merged; Carbon's `P1c2` is ruled (7 accepted,
  all in tests), its fixes `FP1c2` merged (`95d442e2`). `1c-iii` is merged in two halves
  (the one-player entries `da3010b1`, the cards' mixed mark `f75c806a`); its SWE-2 loop
  ended at its first round `S1similar1c3` (12 accepted, none of reach (a)), its fixes
  `FS1similar1c3` merged (`da64bf78`), Carbon's `P1c3` ruled (5 accepted, all in tests), its
  fixes `FP1c3` merged (`421f36eb`); slice 2's `2a-i` (a group's field edits reaching every
  selected player) and `2a-ii` (the cards) are merged (`c0daa350`, `8bedc3a2`), their SWE-2
  round `S1similar2a` ruled (9 accepted, its fixes `FS1similar2a` merged, `f103ab7e`); `2b`
  (the Make buttons, Set and Bump all stats and Ctrl+V for a group) merged (`43a27cc1`); the
  next round `S2similar2a`, over 2b and the fixes, is ruled (12 accepted, three of reach
  (a)), its fixes `FS2similar2a` merged (`a75aa440`), the third round `S3similar2a`
  ruled (13 accepted, none of reach (a)), which ends the SWE-2 loop, its fixes
  `FS3similar2a` merged (`9afc7317`, its checkpoint passed), the paid round `P1similar2a`
  ruled (6 accepted, none of reach (a)), which closes slice 2's reviews, its fixes
  `FP1similar2a` merged (`710475b5`, its checkpoint passed); the help pages and the CHANGELOG line merged (`help`, `53e235cb`), their round
  `S1similarhelp` ruled and its fixes committed; slice 2's look beside the draft done (`look2`), its Edit menu's width answered
  (160 points, built in `warnmenu`); the review that 1a and 1b never had: its SWE-2.1
  round `S1ab` ruled (22 accepted, one of reach (a)), its fixes `fixs1ab` in two slices,
  both merged (`fixs1aba` `7e0a650b`, `fixs1abb` `1912327a`), the loop's next round
  `S2ab` ruled, its fixes `fixs2ab` merged (`0cadb66e`) and `perfs2ab` committed (`5fb42e7e`), the next round `S3ab` ruled (13 accepted, one of reach (a)), its fixes `perfs3ab` (`9afe8f56`) and `fixs3ab` merged (`28a76240`), the next round `S4ab` ruled (15 accepted, none of reach (a)), which ends the SWE-2 loop, its fixes `fixs4ab` merged (`0b01775a`), and the paid round `P1ab` ruled (4 accepted, the loop ends), its fixes `fixp1ab` merged (`1ac213da`); `p61`'s fixes `fixs1p61` merged (`ad919ca5`); `warnmenu` seen in the build
  beside the draft, its fixes `fixs1warnmenu` merged (`0e9efa16`); the paid round `P1ab` on Astra (DECISIONS 2026-12-03); the maintainer's
  answers of 2026-12-01 go into the build as `warnmenu` and `p61`; the look beside the draft is done, its
  mixed mark's colour answered (the warning colour, built in `warnmenu`), the buttons'
  gap kept as built (the draft changed), the window's gap above "Look in" fixed
  and merged (`lookgap`, `5bdeacfc`). The checkpoint pipeline at `f75c806a` stopped at WSL's start
  (`WSLRES`) and passed with the VPS's Linux gates; the ones at `da64bf78` and `421f36eb`
  passed on WSL, as did the ones at `e7e26049` (2a-i merged) and `8bedc3a2` (2a-ii
  merged), `59877270` (2b-i merged), `131b7ae0` (2b-ii merged), `201599f0` (2a's review
  fixes merged) and `a75aa440` (the second round's fixes merged).
- The Save editor's Squad screen (`SQUAD`): on the roadmap since 2026-12-01; `multi`,
  editing the selected players' rows together, is in the plan, the draft and DECISIONS;
  its first slice `s1` is split for SWE-2, `s1a` merged (`093dcf17`), `s1b1` merged
  (`11a4efa5`), `s1b2` (the remaining column groups) merged (`7bbb0779`), both seen
  beside the draft and their differences fixed (`look1`, `09cd00cb`; `look2`); `s1c`,
  the upward headings, merged (`0a182559`) and seen beside the draft (`look3`); `s1d`, the
  selection, merged (`9f8e8bfe`); `hide`, the screen kept out of release 0.0.3, merged
  (`0340f4f1`), and the selection seen beside the draft (`look4`); sorting (`s2a`) merged
  (`70d996a6`), the Show row (`s2b`) merged, and the first slices' review (`S1squad`)
  closed; Live AATF's marks (`s2c`) and the look's fixes (`fixlook5`) merged; the
  cell keys and the block of cells (`s3a`) merged (`552c14e1`), and the second slices'
  reviews closed (`S2s2`); the typed values (`s3b`), the card
  boxes and the Captain radio (`s3c`) merged and reviewed (`S1s3`), seen beside the draft (`look7`), and the pick
  lists (`s4`) merged and reviewed (`S1s4`).
- The pitch from the game's own texture (`PITCH`): the draft of its reader, left since
  November, is finished and merged (`reader/crate`), and so is
  the writer (`writer/texture`, `writer/region`), checked in the game (`ingame`); the crate's
  reviews are closed (`A1apkcrate`). The Tactics screen draws from it after release 0.0.3: built
  on its branch, in review (`PITCH/reader/tactics`).
- The Compiler's accepted usability items (8.22), on branches until release 0.0.3 is cut: a
  misspelled name's nearest one (`closest`) and a bad savefile refused before the compile
  (`saveearly`), reviewed; a boots model named so that it becomes hair (`misplaced`), a team export
  with no kits (`nokits`), the models that a failed merge could not join (`parts`), the first run that picks the PES last
  played (`8.22g`) and more context in five findings (`context`), reviewed. What only a compile reported moves into `check`: a
  model's missing textures (`fmdl`), reviewed; two teams replacing one collar (`collars`), reviewed; a kit's missing colors and an
  enlarged logo (`kits`), reviewed; a texture set with no file for a kit (`variants`), reviewed; two shared folders holding
  different textures of one name (`conflict`), reviewed; an installed kit that cannot take the FPC values or
  the collar (`kitconfigs`), reviewed. Each finding's line says what was left out (`phrase`), reviewed. The referees' marker
  becomes `referee_collar_255.fmdl` on PES 18-21, with its picture as the referee kits' texture (`collarids/marker/kits`), seen right on PES 2019 and PES 2021 (`collarids/marker/pes21`).
- The Save editor's portraits read again when UTW comes back into view (`portraits`), reviewed, on its branch until 0.0.3 is cut.
- The method's own repository (`FACTORY`, Bonsai): the inventory `inv` is done and the
  lead's proposal waits on the maintainer's ruling (questions page, "What moves to Bonsai
  first").
- Report a problem's earlier sessions (`REPRO5`): Carbon's loop over slice 5c ended with
  its first round, its fixes `fixp1repro5` merged 2026-12-01 (`28888ffe`).
- In-game checks leave OBS as they found it (`TOMLNUM/gamecheck/obsclose`): committed
  (`2fcec9a8`), its one SWE-2 round `S1obsclose` ruled and its fixes committed. In its first
  real use (2026-12-04) OBS did not start; fixed (`obsstart`), its round ruled.
- The proposals ruled on 2026-11-30 (`PROPOSALS`): `hex0x` and `rollhelp` are merged;
  `tchelp` is committed (`7d7d908c`) and passed the checkpoint.
- The rounds over the lead's own changes to its hooks and tools: `S1sedguard`,
  `S1skillgate`, `S1resumefinish` and `S1briefsettled` are ruled and fixed; the watcher's
  count-probe fix (`COUNTPROBE`) and its round `S1countprobe`'s fixes are committed in the
  share, not pushed.
- The move to the 905P (`RESUME/migration`): postponed until the maintainer starts it.
- The periodic review of the dev cycle (`CYCLE`): started, with the lead on Fable. Its
  first step, `CYCLE/helium`, rewrote the briefing skill as eight maxims, reviewed and
  installed, with the project's own rules moved into `CONTRIBUTING.md` and `RUNBOOK.md`.
  The map of the cycle's steps (`CYCLE/lookahead1/map`), the inventory of the program's
  checks on what it writes (`guards`) and the drill set are done, drafts for the first
  review (`CYCLE/review1`), and so is the backfill's table in `PREVENTION.md`. The reading
  drafts are reviewed and wait for the maintainer's read. Every drill but the release tag's
  has run, and its review rounds and the map's are closed; the release tag's drill waits for
  a push to the dry-run branch. The process-tree helper (`treekill`) and the page redraw at
  commit (`pagestale`) are in, and both review rounds are ruled and fixed. So is a gate on
  the script tests' wait bounds (`waitbound`), and both its review round and the
  compaction hook's (`S1compactguard`) are ruled and fixed.
- The checkpoint after `PROPOSALS/tchelp`: `7d7d908c` passed it, Linux gates included
  (2026-11-30).
- The checkpoint's state is not copied here, since a copy kept by hand fell behind: the
  last commit to pass the checkpoint is `refs/checkpoints/gated` (`python
  scripts/gates/checkpoint.py status` prints it, with how far HEAD is past it), and each
  `just pipeline` run's log ends with its verdict, the Linux gates' included.

### Where the work stands

**Release 0.0.2, the VGL preview, is out** (`plans/core/development_plan.md` "The /vg/ League
27 (VGL)"): tagged `v0.0.2` on `aab124dc` and published by the maintainer 2026-11-18, once CI
and the Release run had passed. It went out without Select all similar, the Carbon rounds and
the PES 2019 check (DECISIONS 2026-11-16 "0.0.2 is cut without Select all similar, the Carbon
rounds and the PES 2019 check"), and the no-stretch slices moved to after it (2026-11-16 "The
no-stretch slices move to after 0.0.2"). Card `poc5-in-game` stays open.

**Buildable drafts**: the Save editor's, the Compiler's and the Export upgrader's, so their
built UI follows them. Every other tool's draft is not buildable (the Ruleset editor's), and its
built UI is not worked on (`RUNBOOK.md` "How the work runs"). Only the maintainer moves a tool
here.

**Now, a detour: PES 2014 saves for Akko League VII.** The Save editor learns PES 2014 on the
long-lived branch `pes14`, which never merges into main (DECISIONS 2026-11-19 "PES 2014 support
lives on its own branch"). The branch's `docs/plans/pes14.md` holds its plan, decisions and
steps. Its slice 2c reads the game's own texts for its tooltips (`string/all.str`) through
the lib crate `pes_strings` (`plans/libs/pes_strings.md`), whose reader is built on main
(2026-11-20) and merged into `pes14`; its writer waits for the editors below. Two tools will edit those files, both low priority and plan-only for now: the String
editor (replacing the PES2021 STR Editor) and the Gametips editor (replacing the gametips
scripts in `C:/Data/4cc/0Tools/Tips/`). Their plans are stubs, to be finished from a lookup
run's findings (`4cc-studio-temp/str_re/out/findings.md`).

**The detour is over**: Build 2, `0.0.2-pes14.2`, was published 2026-11-21. **The main goal
now is item 6, the Compiler's view for the VGL organizer** (the maintainer, 2026-11-21), its
draft looked at again first; the Export upgrader's view may follow in a later build. The
other items run beside it. **Ahead of item 6:** the `pes14` branch's step 12, a whole PES
2014 team exported and imported as Team TOML, which Build 3 carries (the maintainer,
2026-11-22): `0.0.2-pes14.3`, tagged 2026-11-23 on `48ab28bc`, its Release run passed and its
draft checked, handed over by the maintainer 2026-11-23. **The PES 2014 line is dormant**
(DECISIONS 2026-12-03): Akko League VII has finished and no official event will use PES 2014
in the foreseeable future, so `pes14` takes no new builds; the branch and its tags stay on
GitHub, and its worktree is removed. **After the detour**, in this order:
1. [x] **NATION** The Nation list: done (merges `467790ab`, `1b9c5f27`; SWE-2 round S1n). It opens on the
   held nation, a typed name picks as an ID does, Escape puts the old nation back, and one
   opening is one undo entry; the General info review's fixes (rulings "geninfo A1") with it.
   Seen in the release build on the PES 2021 fixture (2026-11-21:
   opened on 231, `ital` picked 215, Escape put 231 back with nothing left to undo).
2. [x] **0.0.2-nostretch** The no-stretch slices: done for every built view (the Save editor, the Ruleset
   editor); the Compiler's and the Export upgrader's views take the rule in step 8.10.
3. [ ] **REPRO5** Earlier sessions in Report a problem: the repro bundles issue's slice (5), in slices:
   - [x] **retry** the crash monitor's start tried once more (ST-RUN-13): merged 2026-11-21, SWE-2
     round S1rt; Astra round A-s5b r1 with 5b's (below);
   - [x] **5a** the session folder's writer and reader in `studio_core::repro`, called in
     process (ST-REP-06 to 08): merged `08d65aa6`, SWE-2 round S1s5a; Astra round A-s5a r1,
     2 accepted (a marker line ending each journal block, and a test of several files),
     fixed with 5b-i;
   - [x] **5b-i** [after 5a] the monitor's half: it writes the session from the frames on its standard
     input and ends it (ST-REP-06, 07): merged `d496aebd`, SWE-2 round S1s5b1;
   - [x] **5b-ii** [after 5a] the window's half: the recorder's queue, the thread sending each message down
     the pipe, the window's own writer when no monitor started, a caught panic ending
     `crashed` (ST-REP-10's first cases, ST-REP-11): merged `e27d9f2b`, one rework, SWE-2
     round S1s5b2 (3 accepted, the loop ended); with it the tests for the checkpoint's seven
     mutants in 5a's writer;
   - [x] **5b2** [after 5b-i, 5b-ii] a new monitor after the pipe breaks, writing on into the same folder (ST-REP-10's
     last cases): its writer adopts the folder, cut back to its last marker, the next
     indexes from its rows (DECISIONS 2026-11-21 "a new monitor's writer adopts the session
     folder"): merged `51643014`, one rework, SWE-2 round S1s5b2b (3 accepted, the loop
     ended);
   - [x] **A-s5b** [after retry, 5b2] the retry's and 5b's Astra round A-s5b r1 (4 of 7 accepted, the loop ended: a close
     read as a crash at the next start after an idle pipe break, a warning left by a monitor
     that served on its second start, two test gaps): the fixes merged `ba254801`, SWE-2
     round S5b r1 over them (the loop ended);
   - [x] **5c** [after A-s5b] the Save editor's saves kept decrypted and rebuilt on reading (SE-REP-07): packed
     and compressed by the writer, rebuilt through a function the Save editor gives the
     bundle reader (DECISIONS 2026-11-21 "a session keeps each save packed and
     compressed"): merged `53398fdc`, one rework, with the tests for the checkpoint's two
     missed mutants in `repro.rs` and `session.rs`. SWE-2 round S5c r1's fixes merged
     `9d9e1786` (that loop ended). Astra round A-s5c r1 ran first, while Carbon's round waited
     for its reviewer (RUNBOOK "Review rounds": the next loop runs meanwhile): 3 accepted,
     which ends Astra's loop (rulings "A-s5c r1"). Then:
     - [x] **unpack** `save-editor unpack-session <session.zip> <folder>` writes an earlier session's
       saves back as files, since no shipped command read a `.packed` save (SE-REP-08):
       merged `3dba53b7`, SWE-2's slice; the report readme names it;
     - [x] **N2** the packed round trip tested with a non-empty logo, identifier and serial;
       `frames_until` back to CONTRIBUTING's 120 s, and the comparator test that ran out at
       120 s in the 2026-11-21 checkpoint made not to wait on a loaded worker: SWE-2, one
       rework (the overlap test's comparator screen), merged `7082df7f`;
     - [x] **S-N2** [after N2] 2026-11-30 a SWE-2 subloop over N2's fixes, one round
       (SWE-2.1, `4cc-studio-temp/review_sn2` at `ecf3f591`; rulings under "S-N2 r1" in the
       scratch folder's rulings file): 1 of 4 accepted, none of reach (a), so the subloop ends: no test read what
       the real comparison worker sends;
       - [x] **fixsn2** [after S-N2] (2026-11-30, merge `0271fd2e`, SWE-2, landed first
         time) the comparison worker's own test, and `compared`'s panic naming a reply that
         never landed; the loop's fixes, owing no round;
     - [x] **carbon** [after S-N2] Carbon's loop over slice 5c, `unpack`, N2 and `fixsn2`,
       queued while its reviewer could not run. Round 1 ran 2026-12-01 at `53902f18` in
       `4cc-studio-temp/review_repro5c` (brief and report
       `.tmp/carbon_review_repro5c.{md,report.md}` there), ruled under "Round P1repro5"
       in the rulings file: 6 of 10 accepted, none of reach (a), so Carbon's loop on 5c
       ends here (Carbon is paused from now on in any case);
       - [x] **fixp1repro5** 2026-12-01 (SWE-2, landed first time; merge `28888ffe`; the
         lead's fix `test_support::cli_run`, shared by `cli_stdout` and the unpack test, seen
         red when it dropped the command's result; the rerun 1,159 and 626 tests, clippy,
         fmt; rulings under "The fix slice's review (fixp1repro5)") the round's fixes, the loop's
         own (no round of their own), one SWE-2 slice: the help page's and `cli.rs`' "every command names the save" excepting
         `unpack-session`, the readme's `sessions/` line, the SE-REP-08 test running the
         command, the SE-REP tests recording each session once, and four test gaps. Launched
         once a cargo slot is free (`warnmenu` and `p61` hold two). The next review brief over
         the repro bundles' code carries the round's three rejection gaps under Settled
         (a packed form is read only from a folder this program wrote, behind zlib's
         checksum; a cost a test pays only once it already fails is no finding; tool crates
         are outside the wasm check, and `mod replay`'s `expect(dead_code)` is deliberate);
   - [x] **5d** [after 5c] the dialog's "Include earlier sessions" box and the help page's line (ST-REP-09,
     12), the draft's ending line settled (DECISIONS 2026-11-21 "an earlier session with no
     `[end]` reads "ending unknown""): merged `db2900cd`. Seen in the release build beside
     the draft, box clear and ticked (2026-11-21). SWE-2 round S5d r1 (4 accepted, the loop
     ended): its fixes and the maintainer's ruling on the list's colours (DECISIONS
     2026-11-21 "Report a problem's earlier sessions in the regular colour") merged
     `5583611a`, and seen in the release build beside the draft, box clear and ticked
     (2026-11-21): the earlier sessions in the regular colour, the `~` line weak.
4. [x] **0.0.2-similar** Select all similar players: both slices merged, reviewed and past
   their checkpoints (the group and its window, the locks, the mixed cards, a group's edits
   reaching every player, the help pages). Closed 2026-12-03: the review over 1a and 1b
   (SWE-2.1's loop `S1ab` to `S4ab`, then the paid round `P1ab`) ended with `fixp1ab`
   merged `1ac213da`, and the maintainer's answers were built (`warnmenu`, `p61`).
5. [ ] **0.0.2-pes19** The PES 2019 check, and with it the readme's PES 2019 claim.
   - [x] **RD27/look17** 2026-12-05 ASP's three players whose PES 17 models the re-binding moves most (the census,
     `.tmp/lead/rd27.tsv`: up to 11 cm, `medical_staff.model` of players 01 and 06, `lilnaitch.model` of player 10) in PES
     17's Edit mode, built at HEAD (`.tmp/lead/rd27look_build.py`; run and findings `.tmp/ingame/rd27look/`): rows 1 and 6
     look whole, row 10 (Ref Bump) shows skin through his striped shirt. Red's build of the same export
     (`.tmp/lead/rd27look_red.py`; findings `.tmp/ingame/rd27red/`) shows him the same, and row 1 alike: the skin is in his
     model. RD-27 is Checked in the spec
6. [ ] **GRID** The Compiler's view in the build, unpolished, for the VGL organizer (the maintainer,
   2026-11-20; `plans/core/development_plan.md` "Phase 8: GUI"): step 8.10's grid first,
   showing which of an export's components has an error or a warning and what it says;
   the row actions and the finish in later builds. The draft was looked at again on 2026-11-22:
   a cell's detail window now opens on hover and pins on a click, and long log lines wrap; a
   log line acts for its cell (`plans/team_compiler/gui.md`). The maintainer stamped that
   draft on 2026-11-22, and the Export upgrader's draft took the same window, log and counts.
   The maintainer approved both drafts on 2026-11-22, the Compiler's with the logo and
   portrait findings, the upgrader's once each export's two names stood under their columns.
   When the Compiler leaves `CLI_ONLY`, the DpFileList Effects get back "Upgrade DpFileList,
   in the Compiler's toolbar" before their command (`C1c-3` took it out for release 0.0.3).
   The Sizes colouring and sorting were drafted and stamped the same day
   (`plans/team_compiler/gui.md` "Sizes and sorting"). The view is built in ordered slices (Opus), each landing and reviewed before
   the next is briefed:
   - [x] **1a** (2026-11-22, merge `304822e4`, Opus, two reworks) the grid, read-only, in the
     new lib `export_grid`, filled by `check`'s validation when the view opens and after each
     Compile: rows, label, ID, player, portraits and kit cells, check states, the legend
     (TC-GUI-04 without its watcher part, 20, 21). Its look: checked by the lead beside the
     draft (the portraits count left out a dropped player's portrait, fixed in `bbe765a6`),
     now the maintainer's on the tasks page (card "The Compiler's grid, its first slice"). The
     shipped build still greys the Compiler and the Export upgrader (`CLI_ONLY`,
     `crates/studio/src/main.rs`); only the VGL organizer's hand-given build opens them
     (merge `e92af4a0`, `plans/core/gui.md` ST-SIDE-11). When they open for every member is
     the maintainer's call
   - [x] **vgl27.1** [after 1a] The VGL organizer's build `0.0.3-vgl27.1` (2026-11-22, branch `vgl27`, `c2db362c`):
     the version opens the two tools, and the update check's tag prefix `vgl27-v` keeps main's
     releases from being offered to it (`RUNBOOK.md` "The VGL organizer's build"); packed in
     the `vgl27` worktree's `target/dist/` and checked in its built window (both tools
     clickable, the Compiler's grid opening, the upgrader on its placeholder line), handed over
     by the maintainer as it is
   - [x] **vgl27.2** [after 1b, 1c] The next VGL build, `0.0.3-vgl27.2`, once the Compiler's slices 1b and 1c have landed
     (the maintainer, 2026-11-22), 1c-iii's Upgrade DpFileList button included (2026-11-23):
     `vgl27` merges main, raises the version, is packed. Built 2026-11-23: `vgl27` merged the
     gated `88040bcc` (`76e46277`, its legacy-ID tests moved onto main's test helpers), raised
     to `0.0.3-vgl27.2` (`de9c9ccb`), packed in the worktree's `target/dist/`, and checked in
     its built window (the version on the sidebar, the four tools, the Compiler's grid and
     split Compile button, the upgrader's placeholder line). Ready for the maintainer to hand
     over: the button ships working on PES 2019 as elsewhere (DECISIONS 2026-11-23
     "Upgrade DpFileList ships on PES 2019 as it is"). Handed over by the maintainer
     2026-11-24; the organizer compiles VGL27 with Red, so no further VGL build is planned
     for now (DECISIONS 2026-11-24 "no further VGL build for now")
   - [x] **legacy** VGL27's legacy mode off main, onto `vgl27` alone (2026-11-22, DECISIONS 2026-11-22):
     main's merge `8cc425a3` (Opus; the lead dropped three tests of the old names and the
     draft's `IDs` cell), TC-LEG-01 to 05 and EU-SET-15 to 17 withdrawn, and a CHANGELOG
     `### Important` line telling members to delete the `legacy_ids.toml` 0.0.2 wrote. `vgl27`
     merged main and reverted the removal (`a0c24750`), its gates green with the mode back
   - [x] **1b** [after 1a] the detail window, in two slices, since its pictures need decoding and a cache
     of their own:
     - [x] **1b-i** (2026-11-22, merge `63ecaae8`, Opus): hover, pin, Esc, double-click, Open
       folder and Copy messages in `export_grid`, the top box drawn empty (TC-GUI-09, 24, 25).
       The lead dropped the portraits cell's one-finding fallback, which no export reaches,
       and offers Copy messages only on an export with a Warning or an Error (DECISIONS); the
       built window beside the draft found the Effect line weak, fixed (`4fb5d8ec`)
     - [x] **1b-ii** [after 1b-i] (2026-11-23, merge `e3ca6a56`, Opus, rework SWE-2): the top box's pictures
       (TC-GUI-31, 32), read off the UI thread, at most 256 texels; a box picture never
       enlarged (kept by the maintainer: every real logo is 512 or 256). Release build beside
       the draft (scene `.tmp/look_1b2/app`): kit, player and portraits boxes match; three
       decisions went to `maintainer/ui_decisions.html`, all kept, the empty archive boxes
       for `.7z` only. A `.7z`'s pictures wait for the watcher-and-cache slice
     - [x] **1b-iii** [after 1b-ii] (2026-11-23, merge `2eeccf60`, SWE-2): a `.zip` export's pictures read from
       the zip, each from its own entry; a `.7z`'s boxes stay empty (TC-GUI-31's zip clause).
       Its review rounds go with 1c-ii's
   - [x] **1c** [after 1b] the toolbar's strip and its counts, the log's lines linked to cells, the log
     collapsed when it would hide rows, the Upgrade DpFileList button → verify: TC-GUI-15,
     26, 27, 33. The pure move of the
     view's tests came first (`3aa75bac` on `sk/grid1c`).
     - [x] **1c-i** (2026-11-23, merge `185d9e01`, Opus): the strip, its counts and the log's
       start (TC-GUI-26, 27). The lead counts a row's warnings by the colour its cells show,
       as the draft does. The release build beside the draft (scene `.tmp/look_1b2/app`,
       built in `look_grid`) found two differences, fixed in `99d51f81`: an export the check
       drops whole counts as skipped, and a collapsed log shows no filter chips. The strip
       cut short in a narrow window cannot be captured (a narrower window scales the whole
       UI); its unit test covers it
     - [x] **1c-ii** [after 1c-i] (2026-11-23, merge `9b7f7007`, Opus): the log opens with the check's
       findings, each line acting for its cell: hover opens the cell's window, a click on a
       Warning or an Error outlines the cell, scrolls to it and pins it (TC-GUI-15). The lead
       made `cell_places` allocate nothing, since the strip walks every cell each frame. Its
       built-window look was taken with 1c-iii's (below)
     - [x] **1c-iii** the Upgrade DpFileList button beside Compile and its dialog (TC-GUI-33;
       `plans/team_compiler/gui.md` "Toolbar", `plans/team_compiler/pipeline.md` "DpFileList
       upgrade"; the draft's `compiler/main?dpfl=outdated`), over the CLI's `upgrade-dpfl`,
       with the new `dpfilelist_cpk_deleted`. On PES 2019 it works as elsewhere (item 8). SWE-2, in two
       parts:
       - [x] **1c-iii-a** (2026-11-23, merge `7a488e81`, SWE-2): `upgrade.rs`'s preview as data,
         the deletions the member ticked (`dpfilelist_cpk_deleted`), the catalog's texts
       - [x] **1c-iii-b** [after 1c-iii-a] (2026-11-23, merge `bdfccc40`, SWE-2): the button and the dialog over
         them (TC-GUI-33), the button shown after a run's preflight, as briefed before
         1c-iii-c's decision
       - [x] **review_s1** [after 1c-iii-a] Review round S1's fixes (2026-11-23, merge `3c47d77a`, SWE-2): a failed delete
         no longer stops the upgrade, the dialog names a replacement only when it makes one,
         a `.zip`'s cells are deep-checked, and tests that passed on wrong code were tightened.
         Round S2 (SWE-2) reviews 1c-iii-b and these fixes
       - [x] **1c-iii-c** [after 1c-iii-b, review_s1] (2026-11-23, merge `393312d2`, SWE-2, one rework with round S2's
         Compiler fixes): the list checked with each check of the exports, its findings in
         the log before any Compile; Compile disabled while the list is outdated; the button
         in the selection blue, following the check, so an upgrade that only writes
         placeholders also takes it away
       - [x] **S3** [after 1c-iii-c, sel_edge] Round S3 (SWE-2) over 1c-iii-c, the selection edge and round S2's fixes: 7 accepted,
         one of reach (a), among them the help window's search hit drawn in the drafts' green
         (DECISIONS 2026-11-23)
       - [x] **review_s3** [after S3] Review round S3's fixes (2026-11-23, merge `35184122`, SWE-2, one rework for a
         shared test helper): a check of the exports that ends after another was asked for no
         longer shows its rows, and the help window's search hits are filled in green. Round S4 (SWE-2)
         over them: 2 accepted, both doc comments that state a condition wrongly, so the
         rounds end here; the lead fixes them once `sk/looks_s3` merges
     - [x] **sel_edge** The selection's edge on every blue fill (2026-11-23, merge `749dd2ae`, SWE-2, one
       rework with round S2's test fixes): a picked row drawn through `widgets::row` and the
       Save editor's selected player row draw the `#1e7a9e` edge at rest
     - [x] **report_gap** Report a problem keeps its "Saved to" line's room while hidden, so its buttons do
       not move when the line shows (2026-11-23, merge `cb4b3fbd`, SWE-2, landed first time);
       no changelog line, a spacing change
     - [x] **looks_s3** [after 1c-iii, sel_edge, report_gap] The built window beside the drafts (2026-11-23, merges `b174f18b` and `29bad046`,
       SWE-2, three reworks; scene `.tmp/look_s3`, its game folder a fake PES 2017 install
       holding the old list): the log's lines, the Upgrade DpFileList button, the picked rows'
       edge, Report a problem's kept room and the help search's highlight green matched. The
       differences found are fixed and recaptured: the upgrade dialog's content is 460 wide
       and its delete list monospace; a help jump scrolls the hit's whole row or paragraph to
       the pane's top; the help tree's entries and search results span their pane, a long
       result cut with an ellipsis; the Save editor's selected row shows its edge on all four
       sides. Found in passing and fixed: a catalog row's search result showed its Markdown marks
   - [ ] **swatch** The kit cells' swatch (TC-GUI-10), a strip along the cell's foot (DECISIONS 2026-11-23
     "a kit's menu icon pattern is a strip along its cell's foot"), in slices:
     - [x] **a** `color_tools::icon`: the 24 menu icon patterns as shapes over any rectangle
       (2026-11-23, merge `0e9ba0e0`, SWE-2, landed first time; reviewed with c)
     - [x] **b** [after a] a kit cell carries its menu icon and colours when the check kept the kit and its
       `colors.txt` lists two (2026-11-23, merge `057c55db`, SWE-2, landed first time;
       reviewed with c)
     - [x] **c** [after b] the grid paints the strip under the label (2026-11-23, merge `a19e622d`, SWE-2,
       landed first time). Captured beside the draft (scene `.tmp/look_sw`, ten kits on ten
       icons): the strip's place and size match; the label's glyphs stand 1 pixel lower.
       The stretched pattern is a `ui_decisions.html` card
     - [x] **SW1** [after c] SWE-2 round SW1 over a, b and c (two parts): 5 accepted, none of reach (a), so the
       rounds end here; among them, a referee export's kits no longer carry an icon (the
       compile writes none for them). The fixes merged `356e1591` (SWE-2, the lead moving
       two test samples off the edge they were to catch)
     - [ ] **d** [after rest/run] a compile's colours worked out from the texture, and the base `UniColor.bin`
       colours for a kit the check dropped or whose compile failed (a failed kit keeps its
       listed pair today, though its entry is never written). Its compile half waits on a
       run updating the cells (TC-GUI-12)
   - [x] **carbon** [after 1c, swatch, tbmenu] The paid rounds (tier 2, Carbon) over slices
     1a to 1c, the swatch and the Compile menu, whose SWE-2 loops have ended. Each round's
     fixes are SWE-2 slices, then a SWE-2 round over them; a round with a real input whose
     outcome changes owes the next:
     - [x] **C1** round 1, on `5baf8835`: 17 accepted, 10 of them a real input whose outcome
       changes
     - [x] **A** [after C1] the check's rows, merged `0fc94490`
     - [x] **B** [after C1] the detail window and title row, merged `76bcad35`
     - [x] **C** [after C1] the settings re-check and the Upgrade dialog, one rework, merged
       `d3e7be78`
     - [x] **C2** [after A, B, C] round 2, over the grid and the Compile menu together, at
       `ca8559a1`: 11 accepted, two of them a real input whose outcome changes (the dialog's
       two lists sharing one scroll, a game started while the window is idle leaving the old
       state drawn)
     - [x] **G1** [after C2] the dialog, the settings re-check, the Compile menu's tests,
       merged `4f5cbe58`
     - [x] **G2** [after C2] the layout of duplicate kit folders and referee rows, merged
       `fd84b216`
     - [x] **G3** [after C2] the archive tooltip, the menu's 2 px gap, the shared widgets'
       tests, merged `4ee3aa5b`
     - [x] **S-g1** [after G1, G2, G3] SWE-2's round over the three (rulings "S-g1 r1" to
       "S-g3 r1"): 4 accepted, none of reach (a), which ends the loop
     - [x] **G4** [after S-g1] that round's fixes, merged `2ce16798`
     - [x] **C3** [after G4] round 3, at `2ce16798` (rulings "C-grid r3"): 11 accepted, four
       of them a real input whose outcome changes (Esc under a dialog unpins the hidden
       detail window, a double-click under the window opens nothing, Help opens behind it, a
       refused check's line stays in the log). The lead's draft text: the dialog's counts
       at one and the archive tooltip
     - [x] **G5a** [after C3] `export_grid`'s detail window, the upward menu's test, merged
       `daab1034`
     - [x] **G5b** [after C3] `team_compiler`: the log, the dialog, the help links, the
       citations, merged `51cab105`
     - [x] **S-g5** [after G5a, G5b] SWE-2's round over the two (rulings "S-g5a r1",
       "S-g5b r1"): 6 accepted, one of reach (a) (Esc with the Compile mode menu open closes
       the menu and unpins the window), which ends the loop. The lead's fixes: the gate's ID
       lists `53dd5466`, TC-GUI-24 and a doc `9aebb45f`
     - [x] **G6** [after S-g5] the rest of that round's fixes, merged `53d501f4`
     - [x] **C4** [after G6] round 4, at `9bec7d4b` (rulings "C-grid r4"): 9 accepted, four
       of them a real input whose outcome changes (a portrait packed with no player folder
       left out of the portraits box, Esc in Help's search box unpinning the window, Help
       left behind the window by a second code link, the DpFileList help texts naming only
       the terminal command). The lead's fixes: the draft's sideload button `172444d2`, the
       log line's click in the plan and TC-GUI-15 `81b7a48c`
     - [x] **G8a** [after C4] `export_grid`'s Esc, Help raised again, merged `e0215253`
     - [x] **G8c** [after C4] the portraits box, the help texts, a dead branch, merged
       `e75b033b` (the draft's help texts with it, `79ceba74`)
     - [x] **G8d** [after C4] the legend, a tooltip and an error line, tested, merged
       `8baf7779` (its error line was tested already)
     - [x] **S-g8** [after G8a, G8c, G8d] SWE-2's round over the three: 3 of 8 accepted, none
       changing a real input's outcome, so its loop ends; the lead fixed them (Esc in Help's
       search in TC-GUI-24 and both drafts `2744244b`, a test of the faulted DpFileList words
       `28f3a3bd`)
     - [x] **C5** [after S-g8] round 5, at `9f80a7a8` (rulings "C-grid r5"): 8 of 10
       accepted, one a real input whose outcome changes (a CPK name the lists lack reads
       "The run stops" before any run). The lead's fixes: Esc to an open menu or dialog
       first in both drafts, TC-GUI-11 and TC-GUI-31 widened to what their tests assert
     - [x] **G9** [after C5] 2026-11-24, `60e2e502`: the four findings logged before a run
       speak of a compile, not of "the run"; the detail body's tie-break by code (TC-GUI-09
       now states it) and the legend's title click tested; a dead portrait fallback and two
       stale doc comments gone (SWE-2; the lead fixed three DpFileList rows the slice's grep
       found)
     - [x] **S-g9** [after G9] SWE-2's round over G9 (rulings "S-g9 r1"): 1 accepted, a real
       input (two `refs` exports read "is in the run" before any run); the lead reworded five
       catalog rows the check logs before a run (`4e4c999b`)
     - [x] **C6** [after S-g9] round 6, at `4e4c999b` (rulings "C-grid r6"): 7 of 9
       accepted, one a real input whose outcome changes (`cpk_name_unlisted` named only
       `cpk_name` as the setting to change, though the bins and refs CPKs reach the same
       check). The lead's fixes: that remedy `2b91de78`; the window's title, its state line
       and its scrolling now stated in gui.md and TC-GUI-09. Carbon's loop on the grid ends
       here: past five rounds, the round it owes goes to Astra (DECISIONS 2026-11-24)
     - [x] **G10** [after C6] 2026-11-24, `3f1f14da`: the rest of that round's fixes, tested:
       the state names, "Checking" while a check runs, a roster finding's and an export
       finding's place line, the monospace code spans, a finding's texts in order; shared
       test helpers (SWE-2; the lead shared one more helper)
     - [x] **S-g10** [after G10] SWE-2's round over G10 and the lead's fixes (rulings "S-g10
       r1"): 1 accepted, a wrong fact in gui.md (an archive export's portraits cell does open
       its folder), which ends the loop; the lead fixed it and named a team label's title
     - [x] **A1** [after S-g10] Astra's round 1 over the grid, at `153cce88` (rulings
       "A-grid r1"): 4 accepted, one a real input whose outcome changes (a cell blocked by
       its export's drop reads "No findings." instead of naming the cause), so Astra's loop
       ends after its fixes. The lead's: TC-GUI-24's portraits double-click limited to a
       folder export
     - [x] **G11** [after A1] a blocked cell's window names the codes that skip its export,
       Help stays above every other window whatever is clicked, and two tests no longer race
       the check's worker (rulings "G11 review"). The lead's: TC-GUI-09 names the blocked
       line, and the core plan states Help's place above the other windows
     - [x] **S-g11** [after G11] SWE-2's round over G11 (rulings "S-g11"): 3 accepted, none a
       real input whose outcome changes, so the grid's review loops end. Fixed: two more tests
       no longer race the check's worker, a tool's start page stands under Help, the blocked
       line's test proves the disposition filter. Its question was answered: every window
       stands above the opened sidebar (slice WINSB, "Issues")
   - [x] **tbmenu** The Compile button's mode list, Open output folder and Copy report (TC-GUI-11, and
     TC-GUI-33's clause that Compile for sideloading stays enabled while the DpFileList is
     outdated; DECISIONS 2026-11-23 "the Compile menu's Copy report copies the whole log").
     Merged `997c2e09` (SWE-2, one rework for three untested paths; the lead shared a test
     closure). Its SWE-2 round found 3 to fix, which ends the loop: a picked sideload mode
     stays runnable after a switch to PES 15 or 16, and two tests miss a likely wrong
     version rule and the menu's place. Their fixes merged `f63bf2aa` (SWE-2, no rework). Its
     Carbon round is part of the grid's round 2, whose surface holds the toolbar. Its look,
     2026-11-23 (release build at `ca8559a1` beside the draft, `.tmp/look_menu/`): the menu,
     the closed arrow and the sideload pick match, but for one difference: the menu sat
     flush on the arrow, where the draft leaves 2 px (SB1-11). G3 gave it the gap
     (`4ee3aa5b`), seen 2026-11-23 in the built window beside the draft: 2 px on both,
     the right edges aligned. The draft's menu had stood 3.5 px past the arrow, its width
     measured while the window's edge squeezed it; fixed there and in the Export upgrader's
     More menu.
   - [ ] **rest** [after 1c] The view's later slices, each on Opus, from the maintainer's go:
     - [ ] **rows** the row actions
     - [ ] **ids** the ID cell's editing and its tooltips (each variant's, as the draft gives
       them)
     - [ ] **watcher** the watcher and cache, with TC-GUI-04's `.7z` order: 1a's check reads
       a `.7z` whole at once, where the scenario wants its entry table first and its deep
       check after the folders and zips, within the memory budget (a `.zip`'s deep check, as
       built, is right)
     - [ ] **run** a run updating the cells as it goes (TC-GUI-12)
     - [ ] **sizes** Sizes and sorting
     - [ ] **toolbar** the rest of the toolbar (`plans/team_compiler/gui.md` "Toolbar"):
       Launch PES, the writability badge, and the compile column's toggle that the draft's
       Compile menu lists
     - [x] **loglines** 2026-11-28, the log's lines in the plan's `Severity - /team/ - code` form
       (`plans/team_compiler/gui.md` "A message's log line"), their wrapping under that head
       (ST-LOG-05), and Open folder in a line's context menu; draft `seedLog`. The form is
       `studio_core::message_line`'s, which every tool's console and log print, so it
       reaches every tool. A SWE-2 code map (2026-11-28, findings
       `.tmp/lead/grid/swe_lookup_loglines.findings.md`) showed the
       console's head is the one the CLI tests, the parity scripts and the spec rely on, so
       the console keeps it and the window alone takes the new head (DECISIONS 2026-11-28
       "the log's head names the team"). In slices:
       - [x] **a** 2026-11-28 `d1c2fdb2` (Opus, brief `.tmp/lead/grid/brief_loglines_a.md`):
         the window's head and the hanging-indent wrap (ST-LOG-05), Copy report and Copy
         messages copying the new lines. The lead's review accepted three findings, each fixed
         (rulings `.tmp/lead/grid/rulings_loglines_a.md`); the tests rerun on Windows. The
         built log matched the draft's at the default size with a line long enough to wrap (a
         release build from `look_grid`, the portable copy's `co Midcup Map` given an orphaned
         boots folder with a long name), apart from the spacing in `pitch`. The Compiler's next
         slices go to Opus, as the lead's rule sets until 0.0.2 closes (the maintainer,
         2026-11-30)
         - [x] **S1loglines** its review rounds as shipped code: a SWE-2.1 loop over
           `2e716fbf..d1c2fdb2` against the brief and `plans/core/gui.md` "Wrapping with a
           hanging indent", then one paid round; its Linux run, the checkpoint of `d1c2fdb2`,
           passed. Round 1 (2026-11-28, `4cc-studio-temp/review_loglines`, findings
           `.tmp/swe_review_s1loglines.findings.md` there) ruled: 10 accepted, one of reach
           (a), Copy messages copying an export's lines in another order than the log shows
           them (rulings `.tmp/lead/grid/rulings_loglines_a.md`), so the loop goes on. The
           lead fixed the texts (TC-GUI-02, the architecture paragraph, the plan's log-line
           bullet, two drafts); the code fixes run as two SWE-2 slices from `415fdd7e`:
           - [x] **fixcore** 2026-11-28 (merge `7204cf0b`, SWE-2, brief
             `.tmp/lead/grid/brief_s1loglines_core.md`): `export_name` `pub(crate)`, the
             events module's doc, ST-LOG-05 asserting each wrapped row, the gaps after the
             head and the code, and the next line below; each wrong version red (the gap
             after the code alone run by the lead), and the lead reran 2,534 tests, fmt and
             clippy. Its Linux run passed with the checkpoint on `3c3b984f`;
           - [x] **fixtc** 2026-11-28 (merge `d95971a0`, SWE-2, brief
             `.tmp/lead/grid/brief_s1loglines_tc.md`): one walk of a row's findings
             (`row_log_lines`) for the log and Copy messages, an archive's run line tested,
             the docs; the lead reran 1,832 tests, fmt and clippy;
           - [x] **S2loglines** 2026-11-28, round 2, SWE-2.1's, over both fixes and the lead's
             texts (`415fdd7e..d6ac2f7f`): 8 accepted, none of reach (a), so the SWE-2.1 loop
             ended; texts and the drafts' Edit-mode lines fixed by the lead (committed with
             this line), and the grid's row key settled in the plan (DECISIONS 2026-11-28
             "the grid's rows are keyed by the export's file name");
           - [x] **P1loglines** 2026-11-28, the one paid round over the slice's whole
             surface (`2e716fbf..3c3b984f`), Carbon's, in `4cc-studio-temp/review_p1loglines`
             (report `.tmp/carbon_p1loglines.report.md` there): 11 of 12 accepted, none of
             reach (a), so the Carbon loop ended (rulings
             `.tmp/lead/grid/rulings_loglines_a.md`). One rejected: a probe showed a wrapped
             line's code link takes its own click. The lead fixed `ST-LOG-05`, the
             architecture paragraph and the draft's save line (its teams now the run's);
             the code fixes are two SWE-2 slices, one after the other since `team_compiler`
             builds on `studio_core`:
             - [x] **fixcore2** 2026-11-28, committed with this line (SWE-2,
               `.tmp/lead/grid/brief_p1_core.md`, in main): the events and log panel docs,
               `message_body` `pub(crate)`, a click on a line's head and on a wrapped line's
               link tested, each red run seen; the lead reran the crate's tests, clippy and
               fmt;
             - [x] **fixtc2** 2026-11-28, committed with this line (SWE-2,
               `.tmp/lead/grid/brief_p1_tc.md`): `TC-GUI-34` proven by a view-level test (a
               `/co/` player's `portrait_missing`, then a run over an export added after the
               check), the unit tests' citations dropped, `TC-GUI-25`'s citation, two stale
               texts; the lead dropped `TC-GUI-34`'s console clause, which no test proves
               (no CLI test prints a player Warning's console line) and `architecture.md`
               states; the lead reran both crates' tests, clippy, fmt and `just acceptance`;
           - [x] **S3loglines** 2026-11-28, the SWE-2.1 subloop over the two fix slices and
             the lead's texts (`3c3b984f..3ff69f2f`, in `4cc-studio-temp/review_p1loglines`):
             13 of 17 accepted, the other four nits, none of reach (a), so the subloop ends and
             with it the slice's reviews (rulings `.tmp/lead/grid/rulings_s3loglines.md`). Its
             fixes are the loop's, owing no round:
             - [x] **fixcore3** 2026-11-28, committed with this line (SWE-2,
               `.tmp/lead/grid/brief_fixcore3.md`, report `brief_fixcore3.notes.md`; the new
               wrap case passes on the old code and no wrong version fails it alone, since the
               layout treats every head alike; the lead reran 619 tests, clippy and fmt): the
               log's doc comments point at
               `message_body`'s and `message_line`'s for the line's format instead of
               restating it, `message_line` names `ExportNamed` too, the module doc's tool
               lines; `ST-LOG-05`'s test gains a finding about no export
               (`LogLine::finding(None, ...)`);
             - [x] **fixtc3** 2026-11-28, merge `15d9cb94` (SWE-2 High, `sk/fixtc3`
               `a19029b6`): `TC-GUI-34`'s test draws the log after the check and after the
               run, each line's head and rest found on one drawn row; `grid.rs`' two row
               tests drop their `TC-GUI-25` citation, and two view tests cite it: a dirty
               export's label window copies its lines to the clipboard and a player's has no
               Copy messages, and a clean export's label window has none. Its three
               contradictions accepted (two tests for the scenario, the drawn assertion
               before the kept one, a line read as head and rest on one row); each test's red
               runs pasted; the lead reran 676 tests, clippy, fmt and the text gates;
             - [x] **texts3** 2026-11-28, committed with this line, the lead's: `ST-LOG-05`
               widened, `TC-GUI-25`'s GIVEN without a count, `architecture.md`'s two
               paragraphs (context when there is any, both naming events, the label's
               parenthetical), `plans/team_compiler/gui.md`'s bullet pointing at them; the
               draft's save step (teams from player entries, in file-name order, "each
               compiled team's"), captured and critiqued
               (`.tmp/lead/grid/shot_editmode_dialog.py`);
       - [x] **b** [after a] 2026-11-28 merged `03ea7d20` (`ac5d71ad`; Opus, brief
         `.tmp/lead/grid/brief_b.md`, with `pitch`): a right-click on a log line acting for
         a cell opens a menu with the cell's Open folder (`TC-GUI-35`), no cell's window
         opening under it; the file manager is a field of the view, which tests replace with
         a recorder. The lead read the whole diff and reran the three crates' tests, clippy,
         fmt and the text gates on Windows, and accepted the sidekick's four contradictions (rulings
         `.tmp/lead/grid/rulings_lineb.md`). The draft's menu is `lineMenu` in
         `docs/prototypes/tools/team_compiler.js` (`3634fcf9`); a capture of it must scroll
         the line into view before its right-click, since the log body's `onscroll` redraw
         closes every menu (`.tmp/lead/grid/shot_linemenu.py`). The checkpoint pipeline
         over its merge passed on `92789bde`, the Linux gates in WSL included
         (`.tmp/pipeline_lineb.log`).
         - [x] **S1lineb** its review rounds as shipped code: a SWE-2.1 loop over
           `6f3a3eed..03ea7d20`, then one paid round. Round 1 ruled 2026-11-28
           (`4cc-studio-temp/review_lineb`, rulings `.tmp/lead/grid/rulings_lineb.md`):
           seven concerns, six accepted, one of reach (a), a right-click on a line's code
           opening no menu, so the loop goes on. Also accepted: the menu's rows and width
           (the suite's meeting rows, the draft's 160 minimum, through a new
           `studio_core::widgets::context_menu` that `clippy.toml` makes the only way), a
           doc line, the no-menu test on a run's finding line. The greyed Open folder stays:
           the draft's `lineMenu` greys it, though no line of today's Compiler reaches it.
           - [x] **fixlineb** 2026-11-28, merged `682b8d19`: a right-click on a line's code
             opens its menu, the menu drawn through `studio_core::widgets::context_menu`
             (rows that meet, 160 wide with its frame, scenario `ST-COMBO-03`), the no-menu
             test on a run's finding line, `Cell::open`'s doc. Opus; the lead read the whole
             diff, reran the three crates' tests, clippy, fmt, `check -p studio` and the
             text gates, and added `ST-COMBO-03` and the draft's widget-map line (rulings
             FL-C1 and FL-C2 in `rulings_lineb.md`). `682b8d19` passed the checkpoint,
             the Linux gates included
           - [x] **S2lineb** 2026-11-28, ruled: the loop's second round, over the fixes
             (`0f3cf871`), SWE-2.1 from `4cc-studio-temp/review_lineb2` (findings in its
             `.tmp/swe_review_s2lineb.findings.md`); four concerns, three accepted, none of
             reach (a), so the SWE-2.1 loop ends. Its fixes are the lead's (`clippy.toml`
             refusing egui's other two right-click menus, a comment, the plan's design row),
             their commit next
           - [x] **P1lineb** 2026-11-28, the one paid round over the whole slice
             (`6f3a3eed..ff4bceb5`, its code, plan and draft paths), Astra's, from
             `4cc-studio-temp/review_p1lineb` (report `.tmp/duck_brief.report.md` there): no
             concerns, so no fix and no subloop are owed, closing the slice's reviews
         - [x] **look** 2026-11-28 on `682b8d19` (a release build from `look_grid`, the
           Compiler off `CLI_ONLY`): a right-click on a player line's message code
           (`file_type_disallowed` at Players/05, the portable copy's `co`) opens Open folder
           at the pointer, about 159 by 35 pixels on both themes against the draft's `lineMenu`
           about 159 by 34 on the dark one (`.tmp/lead/grid/menu_side_by_side.png`), label
           inset, corners and border alike. An archive's line was captured too, after the
           overseer's note: with `dbg Midcup Look v2.zip` added to the copy, a right-click on
           its `duplicate_aesthetics_export` opens the same Open folder, 160 by 35 on the light
           theme, beside the draft's 160 by 35 on a `/biz/` line naming its `.7z`
           (`.tmp/lead/grid/archive_menu_side_by_side.png`). The draft draws the dark theme
           alone (its Theme setting is saved, never applied), so the built light theme has no
           draft to stand beside. A click on Open folder opens the file manager on the
           desktop, so it was not clicked: the view's tests hold what it is handed, an
           archive's line included
           (`an_archive_s_line_opens_the_folder_holding_it_with_the_archive_selected`). A right-click posted
           without the real pointer on the line opened nothing (likely the leave notice
           Windows sends after a posted move, not checked), so a posted right-click needs
           `gui.py move` to the point first (`.tmp/lead/grid/rclick.py`, a one-off)
       - [x] **pitch** 2026-11-28 in `b` (`ac5d71ad`): the log's lines stand one monospace
         row apart in the body's scroll area, 14 points where they stood 17, the draft's
         one-row line 14.4 px (`.log-body`'s `font: 12px/1.2`); a test holds the pitch to the
         row height
   - [x] **0.0.2-logo** Slices of their own beside the view: `logo_missing`, a
     `Full` team export with no logo is an Error, and `portrait_missing`, on PES 2017 to 2021
     a player with no portrait is a Warning (`plans/aesthetics_export/object_model.md`
     "Validation semantics"; `plans/team_compiler/messages.md`; `plans/export_upgrader.md`
     "What it does"):
     - [x] **a** 2026-11-22, `ee108bbf`: both findings in `aesthetics_export`'s validation and
       both catalogs, `installed_portrait_slots` `None` at every caller; 172 tests and five
       fixture archives given the logo and portraits they now need
     - [x] **builder** The shared export builder (the open issue "Every new check on what an export must
       hold breaks every test"). `aesthetics_export::test_exports::missing` lists the files an
       export lacks to be clean, one rule per requirement: some content, a `Full` export's
       logo, a portrait per player from PES 2017. A test of one check turns its rule off with
       `without`. In memory it runs through `TestExport` and the `report`/`resolved` wrappers,
       on disk through a sandbox's `complete`. The real bytes come from
       `team_compiler::test_files`, and the old Red export's rules live in
       `export_upgrader::test_exports`. Each slice proves itself with a dummy requirement: a
       new check alone breaks the slice's tests, and with its rule in `missing` only the
       builder's own tests fail:
       - [x] **1** (2026-11-22, merge `4382ae18`, Opus) the builder, and `team_compiler`'s unit
         tests through `resolved*` and the deep helpers, no call site edited. The dummy
         requirement's `notes.txt` holds a single newline, since any text in it reports
         `notes_found`. SWE-2 round S1: 6 accepted, one a real test's input (rulings
         `.tmp/duck_rulings_builder.md`), reworked (SWE-2, merge `cdd64037`); the second
         SWE-2 round, S2, on the rework: 3 accepted, none of reach (a), which ends the loop,
         fixed by the lead (a team's `refs.txt` is no roster; the empty-folder loop's test).
         The round's part over the grid's position tests and `commit.py`: 4 accepted, which
         ends its loop, all fixed (merge `50bed6bc`, `7b00659c`)
       - [x] **2** [after 1] (2026-11-22, merge `5a46d101`, SWE-2) `aesthetics_export`'s validator tests
         through `report*`, nine tests of a requirement's own check on `without`
       - [x] **3** [after 1] (2026-11-22, merge `beeb2094`, Opus) the Compiler's CLI tests the logo slice
         touched (147 tests), through `complete`, whose folder walk is
         `team_compiler::test_files::complete`, shared with the unit tests; the CONTRIBUTING
         rule
       - [x] **4** [after 3] (2026-11-22, merge `3efc8619`, Opus) the Compiler's other CLI tests, `deploy` and
         `prefox_kit_variants` included: 455 tests in 17 files through `complete`. A Run B over
         every export kind found 10 referee tests still on their own files, since the dummy
         check fired on team exports only
       - [x] **5** [after 1] (2026-11-22, merge `807e376b`, Opus) `export_upgrader`: 109 tests (105 CLI, 4
         unit) through `complete_old`, whose `old_missing` counts a `Full` export's added logo
         as its content. The dummy run uses a `Collars/` file (Run B'), since an upgraded
         `notes.txt` always reports `notes_found`; its 13 failures are the builder's own
         tests, the tracer goldens, 5 tests reading the `co Spring` fixture as it is, and 4
         archive tests for slice 7
       - [x] **6** [after 1] (2026-11-22, merge `86928756`, SWE-2) `studio`: the six Compiler CLI tests
         through `complete`, `console.rs`'s old export through `complete_old`; `launchers.rs`
         reads the upgrader's fixtures as they are. Its dummy runs come in two pairs, since
         both checks sit in the validator the upgrader also runs on its output
       - [x] **7** [after 4] (2026-11-22, `65341792`, lead) the unit tests' tracer copy (`testing.rs`'s
         `sandbox`) completed, as the CLI
         tests' copy is since slice 4, so the `gui_run` tests that compile it pass a dummy run.
         The archive fixtures all stay stored. Packing a `.zip` when the tests run would save
         no step, because its `.7z` twin is stored (writing one needs `sevenz-rust2`'s
         `compress` feature, which the workspace leaves off) and is rebuilt by script whenever
         a requirement adds a file. When the next requirement comes,
         `tracer_archives_team_folder.py`'s `ADDED` grows to the `co Midcup Spring` archives
         and the upgrader's `co Spring` ones, which have no script in the repository yet
     - [x] **b** [after a, builder/3] (2026-11-22, merge `e0c24349`, Opus) `installed_portrait_slots` filled from the
       Compiler's walk over the installed CPKs (TC-ROOT-17). The builder's `Portraits` fills
       every team export, so 64 tests gained portrait entries; a portrait is a task of its own,
       so a folder a failing task drops still ships it, as the spec's group commit says
     - [x] **tier2** [after a, b] Tier 2 review of slices a and b (2026-11-22): SWE-2's round S1 (its fixes
       `dc5e32ea` to `33c9a675`), then Carbon's round C1, 7 accepted, none of reach (a), which
       ends the loop. Its fixes: the texts `d70e56ea`, and a player folder's `portrait.*`
       counted whatever its kind, EU-MDL-43 widened to `portrait_missing` (SWE-2,
       `f4a8ac22`)
   - [x] **nohyphen** (2026-11-30, merge `1ec3ec1b`, SWE-2, landed first time): player
     numbering without the hyphen. A player folder, a portrait or a kit folder reads its
     number from the name's start (`15 Snuffy`, `15 - Snuffy`, `15-Snuffy`), and the three
     findings' catalog texts and the spec say so (`spec/aesthetics_export/object_model.md`
     "Validation semantics", its "Folder names" item; TC-ROS-13, TC-KIT-37)
     - [x] **S1nohyphen** 2026-11-30 round S1 of its review loops (SWE-2.1, at `d35561ac`; Tier
       1, the three loops, since the slot a folder claims decides which player's files the CPK
       holds): 8 accepted, none a wrong outcome for a real input, so the SWE-2 loop ends with
       it (rulings "Round S1nohyphen" in the scratch folder's rulings file)
     - [x] **FN1** 2026-11-30 (SWE-2.1 XHigh, merge `505ebb0e`) the round's fixes: the rule
       carries the code's two tolerances, the texts showing the hyphen form alone point at it
       or show both, TC-ROS-13 and TC-KIT-37 claim only what a check shows, three new tests;
       its one contradiction accepted (the rule no longer says the documents show the hyphen
       form alone, only that the Export upgrader writes it)
     - [x] **C1nohyphen** 2026-11-30 Carbon's round over the step and FN1 (at `505ebb0e`):
       7 accepted, none a wrong outcome for a real export (rulings "Round C1nohyphen"), so
       Carbon's loop ends; its fixes in `FC1nohyphen`, owing no round
     - [x] **FC1nohyphen** 2026-11-30 (the lead, `19885840`) the round's fixes: the
       CHANGELOG line credits the Compiler alone, the rule's texts and comments state the
       code's rule, a `Kits/p1_Lakers` and a bare `Players/05` case (each seen red on its
       wrong version)
     - [x] **A1nohyphen** 2026-11-30 Astra's round over the step, FN1 and FC1nohyphen
       (Tier 1, at `19885840`): no concerns, so Astra's loop ends; with no fixes, no SWE-2
       loop is owed after it (rulings "Round A1nohyphen"). The step's review is done
7. [ ] **DRAFTS2** The drafts in two copies (the maintainer, 2026-11-17: a spec draft of what the build holds
   and a plan draft for prototyping, which the app's unbuilt sections open with `demo=1`. Git
   keeps the two: the spec draft is `docs/prototypes/` on main, which `draft_compare`, the
   looks and the tasks cards read; the plan draft a long-lived branch in its own worktree, a
   step's draft commits merged into main when its build merges, and main merged back into the
   branch, never rebased; then the plan and spec text keeps the reasons, the behaviour and what
   no draft shows, such as the light theme, and points at the draft for measurements rather
   than copying them, a copy that drifted once: rows "22 apart" against the draft's 24).
8. [ ] **DPFL19** The DpFileList upgrade on a PES 2019 DLC (the VGL organizer's poc.5 report, 2026-11-17:
   after `upgrade-dpfl` the game ran vanilla and made a new save of the real teams; the
   official list has no stem for the PES 2019 list's `03_base`, `10_scoreboard`,
   `11_interface`, `12_cutscenes`, `13_competition`, so they drop out, and PES 2019's records
   carry a countdown at byte 36 ours lack). The organizer cannot recall the setup behind it,
   so the button ships as it is (DECISIONS 2026-11-23); this stays open until a PES 2019
   setup shows it again.
9. [ ] **TOMLNUM** The rest of Team TOML's numbers as the game shows them, as 0.0.2 did for form, injury
   resistance and weak foot: `[tactics.auto] substitution` and the appearance colours by
   name, and team colours as the game shows them, R, G and B from 0 to 63. The Save editor
   draft's sample Team TOML (`save_editor.js`, `"pes17/718"`) is the CLI's export of
   2026-11-21, so it is exported again once these land.
   - [x] **lookup** 2026-11-29 (SWE-2; findings
     `4cc-studio-temp/review_sn2/.tmp/swe_lookup_tomlnum.findings.md`, 205 lines, Q1 to Q6
     and what it did not find): the 0.0.2 precedent, how the Save editor shows each field,
     Marco's notes, and every reader of the numbers
   - [x] **plan** [after lookup] 2026-11-30, the lead: `plans/pes_savefile/operations.md`
     "Team TOML", its paragraph "The rest of the numbers read as the screens show them"
     (DECISIONS 2026-11-30). The spec's sentence "Gameplay values are the stored numbers"
     already contradicts its own goals list; it is reworded when these sections move to the
     spec
   - [x] **gamecheck** 2026-11-30 (SWE-2, session `cherry-dragon`, briefs `brief_gamecheck.md`,
     its reworks `brief_gamecheck_r3.md` and `_r4.md` in `4cc-studio-temp/gamecheck/.tmp/`, a detached worktree
     at `0fbedf7c`; the findings in its `.tmp/gamecheck/findings.md`, captures in its
     `shots/`; the live save kept there as `live_before_gc`, put back at each run's end and
     checked, SHA-256 `842302a3…c59c`). Why: the maintainer, 2026-11-30: where a value is
     in both the game and the Save editor, the game decides, and the Save editor follows it.
     The first brief also covered a player's skin, iris, spectacles and wrist tape screens;
     the maintainer stopped that run when it went into the player menus, and from r3 on
     those screens are left to `named`'s own run. Found (r3 ended 2026-11-30): Auto
     Substitution reads OFF, Very Late, Flexible, Very Early, stored 0 to 3 (pinned on teams
     714 to 717 with one save), and `subst`'s r1 uses these words (DECISIONS 2026-11-30
     "named values show in the game's words"). Every team of the cup save has Team Colour
     greyed, an imported team's too, and the game has no way to create a team; Team Info
     shows the colours as two dots. The Strip palette's Create Colour editor shows R, G and
     B sliders from 0 to 63, the save's own scale (`r3_43` to `r3_46`). r4 (ended
     2026-11-30, the 4cc data packs and the cup save set aside by `.tmp/lead/gc_r4_aside.py`,
     then restored and the live save's hash checked; the vanilla save kept as
     `.tmp/gamecheck_r4/EDIT_vanilla`, its notes `brief_gamecheck_r4.notes.md`): on the
     vanilla team PES UNITED (id 199), Team Colour opens the same Colour palette and
     Create Colour editor as the strips', R, G and B sliders from 0 to 63 (`r4_18` to
     `r4_24`), and R 10, G 20, B 30 set there is stored as 10, 20, 30. So team colours stay
     three numbers from 0 to 63 (DECISIONS 2026-11-30 "team colours stay three numbers"):
     `uncolours` and `rgbshown`, below
     - [x] **obsclose** 2026-11-30 (the lead) r4 left OBS running, open on the `1080`
       collection, which the maintainer found. Now `obs-shot` switches to `720pes`'s `PES`
       scene (or builds a capture scene where that collection is missing), and the new
       `obs-done` puts back what it found and closes OBS only if `obs-shot` started it
       (DECISIONS 2026-11-30 "an in-game check leaves OBS as it found it"). Tested against
       a fake OBS in scratch (five cases, four wrong versions red; a fifth, a guard on
       recording the scene, passed and the guard proved unneeded, so it went); the README's last step
       of a check, which in-game runs follow, ends with `obs-done`
       - [x] **S1obsclose** 2026-11-30 its one SWE-2 round (SWE-2.1, over `2fcec9a8`): 3
         accepted of 12 (rulings "Round S1obsclose"): a start already on `720pes` took its
         first shot before the capture hooked; the fallback's sources were not fitted to
         the canvas and drew the cursor. Fixed in `FS1obsclose`, with no round of its own,
         each wrong version red against the fake
       - [x] **FS1obsclose** 2026-11-30 (`1c5b6fdc`, the lead) the round's three fixes and
         two nits (the README's command table, two docstring phrases)
       - [x] **obsstart** 2026-12-04 (`a8ee0f8e`, the lead) `obs-shot` could not start OBS in its
         first real use, the pitch check (`PITCH/writer/ingame`): it asked Windows to start OBS
         outside the caller's job, which a Devin run's shell refuses (access denied). The sidekick
         started OBS by hand, so `obs-done` put back the profile and the scenes but did not close
         it, and the sidekick did. OBS now starts as the game does, seen from the lead's session
         and not yet from a sidekick's
       - [x] **S1obsstart** [after obsstart] 2026-12-04 its one SWE-2.1 round: no concern accepted. The
         next in-game run tries the start from a sidekick's shell
   - [x] **colours** 2026-11-30 (SWE-2, merge `0fbedf7c`): team colours as the hex colour
     the Save editor shows, the conversion pair moved into `pes_savefile::model`; the rule in
     the spec's "Team TOML" goals, its CHANGELOG line under Important
     - [x] **S1colours** 2026-11-30 round S1 of its SWE-2 loop (SWE-2.1 High, at
       `0fbedf7c`): 5 accepted, none a wrong colour for a real input (rulings "Round
       S1colours"), so the SWE-2 loop ends
     - [x] **FS1colours** 2026-11-30 dropped with the hex (`gamecheck`): the three refusal
       rows, the spec's claim and the CHANGELOG's actor go with it; the two that bear on the
       conversion pair, which stays (the 0 to 63 property tested on the pair directly, and
       `channel_to_show`'s doc), move into `uncolours`
   - [x] **uncolours** 2026-11-30 (SWE-2, brief
     `4cc-studio-temp/sk_uncolours/.tmp/brief_uncolours.md`, `ec4aeb33`, applied on main; the lead wrote
     the spec's goals bullet and dropped `colours`' CHANGELOG line) the Team TOML writes team colours as three numbers
     from 0 to 63 again (`color_1 = [10, 20, 30]`), as before `colours`, its comment naming
     the game's R, G and B sliders; the conversion pair stays in `pes_savefile::model` (the
     Save editor's picker and swatches read it), with S1colours-4's test on the pair and
     S1colours-5's doc; the spec's goals bullet and sample block say so, and `colours`'
     CHANGELOG line goes (it is unreleased). SWE-2; Tier 1
     - [x] **S1uncolours** 2026-11-30 its SWE-2 loop's round S1 (SWE-2.1 High, at
       `ec4aeb33`): 4 accepted, none of reach (a) (rulings "Round S1uncolours"), so the SWE-2
       loop ends
     - [x] **FS1uncolours** 2026-11-30 the lead's fixes: the pair's test pins a widening and
       a narrowing mark (11 to 45; 2 to 0 and 3 to 1), each wrong formula made by hand and
       undone failing it (bit replication; `c >> 2`); the two colours emitted in one loop
       with one comment, and a test of the commented example lines a PES 15 or 16 export
       writes (red on a stale `"#000000"`); the type error, the pair's doc and the spec
       bullet reworded
     - [x] **C1uncolours** 2026-11-30 Carbon's round over `ec4aeb33` and FS1uncolours
       (`65651982`): 5 accepted, none of reach (a) (rulings "Round C1uncolours"), so Carbon's
       loop ends. Its end went unseen for 50 minutes: a watcher restart in the minute it
       ended re-baselined its probe (prevention in the rulings)
     - [x] **FC1uncolours** 2026-11-30 (`2fa565e2`) the lead's fixes: the pair's test reads
       83 to 21 (red on a division by 256: left 20, right 21); `ranged_array` shared by
       `int_array` and `color`; `channel_to_show`'s doc says it panics above 63; the spec's
       sample block shows `color_2`'s comment, and its goals heading says "not always"
     - [x] **S2uncolours** 2026-11-30 the SWE-2 round owed after Carbon's, over FC1uncolours
       (`2fa565e2`): 5 accepted, one of reach (a) (rulings "Round S2uncolours"), so the SWE-2
       loop goes on
     - [x] **FS2uncolours** 2026-11-30 (`39ca5de7`; each new assertion failed on its wrong version, made
       by hand and undone; `players_to_join_attack`, a fourth caller the lead's first search
       missed, names its three too) the lead's fixes, each as its ruling says: (1) `bench_order`
       passes its text to the shared reader, so an element's own `WrongType` passes through,
       with a row asserting `"an integer"` for `[1, "2", ...]`; (2) `ranged_array`'s doc
       promises `expected` for a non-array or an array of another length only; (3)
       `spec/pes_savefile/operations.md` about 393, "Gameplay values are the stored
       numbers", except those the goals list converts; (4) each `int_array` caller passes a
       text naming its count ("an array of eleven integers"), with a row for a short
       `starting_eleven`; (5) the non-integer colour row expects `"an integer"`, the
       table's `Option` gone. Red runs for 1, 4 and 5; then the round `S3uncolours`, then
       Astra's `A1uncolours` over `ec4aeb33`, `65651982`, `2fa565e2` and the fixes
     - [x] **S3uncolours** 2026-11-30 the SWE-2 round over FS2uncolours (`39ca5de7`): 3
       accepted, none of reach (a) (rulings "Round S3uncolours"), so the SWE-2 loop ends
     - [x] **FS3uncolours** 2026-11-30 (`2d5ff58f`; the `man_marking` row failed on its
       wrong version, made by hand and undone) the lead's fixes, the loop's, owing no round: the spec's
       gameplay paragraph names the slots among its exceptions and the substitution among
       its labels; the count table takes `man_marking`'s wrong-typed element (wrong
       version: its errors mapped onto the array's text) and the 21-entry bench, the two
       older copies gone; `ranged_array`'s doc says "outside 0 to `max`"; then Astra's
       `A1uncolours` over `ec4aeb33`, `65651982`, `2fa565e2`, `39ca5de7` and these fixes
     - [x] **A1uncolours** 2026-11-30 Astra's round over `ec4aeb33`, `65651982`,
       `2fa565e2`, `39ca5de7` and `2d5ff58f`: 1 accepted (rulings "Round A1uncolours"), so
       Astra's loop ends, which closes `uncolours`' Tier 1 review
     - [x] **FA1uncolours** 2026-11-30 (`ea661fe2`) the loop's fix, owing no round: the pair's test doc says the
       round-trip loop fails `v << 2` (63 widens to 252, back to 62), and only the bit
       replication survives it
   - [x] **rgbshown** 2026-11-30 (`96e76cac`, `74168a27`) the Save editor shows a team colour's R, G and B
     from 0 to 63 beside its swatch (`10 20 30`, each padded to two places, no letters so the
     fields row keeps the Kit slots button: DECISIONS 2026-11-30 "a team colour's numbers show
     without R, G and B letters"), in the
     team view and the table of changes, where it shows a hex colour; the picker's R, G and
     B fields read and take 0 to 63 for a team colour (`color_tools`' picker takes the
     fields' top from its host); the help's team topic (`crates/tools/save_editor/help/05_team.md`, its paragraph "A
     color opens the same picker") says so (`plans/save_editor.md`, the team view's colours 1-2;
     `plans/libs/color_tools.md`, the popup's item 3). The draft is done (the lead,
     2026-11-30, `save_editor.js`: `rgbText`, `pickerTop`; captured and probed with
     `.tmp/lead/probe_rgb.py`); Tier 1, two SWE-2 slices:
     - [x] **a** 2026-11-30 the picker's R, G and B fields take a top from the host
       (`color_field`'s `fields_top`); SWE-2 at `7d7d908c` in `4cc-studio-temp/sk_rgbshown_a`,
       applied on main, `96e76cac`. Its one contradiction accepted: the brief missed a third caller, the
       Ruleset editor's tier colour, which passes 255 (an M1 slip of the lead's, caught by
       the sidekick at no cost)
     - [x] **b** 2026-11-30 (SWE-2 with its rework r1, at `96e76cac` in
       `4cc-studio-temp/sk_rgbshown_b`, applied on main, `74168a27`; the lead rebuilt the
       help bundle and wrote the CHANGELOG line under Useful) the Save editor shows the stored
       numbers and passes 63, the help's paragraph. Its first pass showed `R 10 G 20 B 30`
       and the row ran past the pane, the Kit slots button off its edge (12 tests failing,
       none weakened); the draft had the same fault, the lead's miss, its capture not
       critiqued for the row's end: the draft dropped the letters, and r1 followed it
     - [x] **S1rgbshown** 2026-11-30 the Tier 1 review's SWE-2 round S1 over `a` and `b`
       (SWE-2.1 High, at `74168a27`): 2 accepted, none of reach (a) (rulings "Round
       S1rgbshown"), so the SWE-2 loop ends; then Carbon, then Astra, a SWE-2 loop after
       each paid round
     - [x] **FS1rgbshown** 2026-11-30 (`1b727b26`) the lead's fixes: `prompt.rs`' two
       comments say "the numbers"; `colour_fields` in `view/tests/team.rs`, called by the
       three tests that found the colour fields; the help paragraph says what the numbers
       are first; the layout test renamed `the_colour_numbers_are_in_the_weak_grey`
     - [x] **C1rgbshown** 2026-11-30 Carbon's round over `96e76cac`, `74168a27` and
       FS1rgbshown: 8 accepted, none of reach (a) (rulings "Round C1rgbshown"), so Carbon's
       loop ends
     - [x] **FC1rgbshown** 2026-11-30 (`869f5f53`; each new assertion failed on its wrong version, made
       by hand and undone) the lead's fixes, each as its ruling says, then a SWE-2 loop over
       them, then Astra's `A1rgbshown`: (1) `help/05_team.md`: "A color opens a color
       picker", its R, G and B fields "show and take" the numbers, its other controls named
       as one group; (2) `colour_unit`'s comment says why the text reads the pick, not
       `colors`; (3) `color_field`'s doc: `fields_top` is 1 or more; (4) `picker/tests.rs`,
       on a 63 top at `[255, 0, 0]`, a wheel notch up and ArrowUp then Enter leave the
       colour and `changed` alone (wrong versions: each range at `0..=u8::MAX`); (5)
       `ruleset_editor`'s tier colour test asserts `R 204` for `cc9900` (wrong version: 63
       at `tiers.rs:375`); (6) SE-GUI-10 says the fields read and take 0 to 63, and its test
       asserts the list row's swatch after `#FF8000`; (7) `rgb_numbers` takes three
       right-aligned numbers from 0 to 63 only (wrong versions: left-aligned, eight spaces);
       (8) the CHANGELOG line says the fields now show and take the numbers; (9) a `colour_numbers(nodes, label)` helper in the
       team tests, a popup-opening helper in `picker/tests.rs`, the two typed-on-63 cases as
       one table
     - [x] **S2rgbshown** 2026-11-30 the SWE-2 round owed after Carbon's, over FC1rgbshown
       (`869f5f53`): 3 accepted, none of reach (a) (rulings "Round S2rgbshown"), so the
       SWE-2 loop ends
     - [x] **FS2rgbshown** 2026-11-30 (`c0740f35`; both failed on their wrong versions, made
       by hand and undone) the lead's fixes, the loop's, owing no round: SE-GUI-10 and its
       test on Colour 1 stored as (32, 20, 30), the R, G and B fields asserted, 33 typed
       (wrong version: a top of 64); the row's two swatches sorted, the first Colour 1's
       (wrong version: the colours drawn in reverse); four comments and a message reworded;
       then Astra's `A1rgbshown` over `96e76cac`, `74168a27`, `1b727b26`, `869f5f53` and
       these fixes
     - [x] **A1rgbshown** 2026-11-30 Astra's round over `96e76cac`, `74168a27`,
       `1b727b26`, `869f5f53` and `c0740f35`: no concerns (rulings "Round A1rgbshown"),
       which closes `rgbshown`'s Tier 1 review
   - [x] **subst** 2026-11-30 (SWE-2 with its rework r1, `2a96ae12`, applied on main)
     `[tactics.auto] substitution` by name, from a table of pairs in `pes_savefile`'s model
     (the file's name and the game's words: OFF, Very Late, Flexible, Very Early); the rule
     in the spec's "Team TOML" goals, its CHANGELOG line under Useful. The draft offers Very
     Early only from PES 2017 (`version() >= 17`, since `1d2436d5`), while the plan says
     every version lists the four: reported, not changed
     - [x] **S1subst** 2026-11-30 its SWE-2 loop's round S1 (SWE-2.1 High, at `2a96ae12`):
       1 accepted, none of reach (a) (rulings "Round S1subst"), so the SWE-2 loop ends
     - [x] **FS1subst** 2026-11-30 (`b9410270`) the lead's fixes: the refusal test also refuses the
       screen's words and a case variant (`"Very Late"`, `"OFF"`), and both wrong imports
       (the name lower-cased before matching; the words column matched too), made by hand
       and undone, fail it; the export test's name and the table's doc reworded
     - [x] **C1subst** 2026-11-30 Carbon's round over `2a96ae12` and FS1subst
       (`b9410270`): 4 accepted, none of reach (a) (rulings "Round C1subst"), so Carbon's loop
       ends
     - [x] **FC1subst** 2026-11-30 (`54f749a1`; each changed or new test failed on the old
       code or its wrong version, undone by hand) the lead's fixes, then a SWE-2 loop over them, then Astra's
       `A1subst`: (1) `team_widgets/src/tactics/mod.rs`, `substitution_choices`' doc drops
       "(the draft's list)"; (2) `pes_savefile` `team_toml/team.rs`, a test that
       `substitution = 0` and `= 2` import as stored 0 and 2 (wrong versions: integers taken
       only past the four; 1 to 3 shifted as one-based); (3) a test that a document with no
       substitution writes `# substitution = "off"` (wrong version: neutral `255` or
       `"OFF"`); (4) `team_toml/tactics.rs`' WrongType `expected` ends "or an integer", not
       "or a stored number", with its test; (5) the emitted comment drops ": the Gameplan
       screen's choices" (`tactics.rs:115`, the test's `COMMENT`, the spec's sample line in
       `spec/pes_savefile/operations.md`)
     - [x] **S2subst** 2026-11-30 round S2 of the SWE-2 loop owed after Carbon's round
       (SWE-2.1 High, at `54f749a1`, over FC1subst's code and spec parts): no concerns
       (rulings "Round S2subst"), so the SWE-2 loop ends
     - [x] **A1subst** 2026-11-30 Astra's round over `2a96ae12`, `b9410270` and `54f749a1`:
       no concerns (rulings "Round A1subst"), which closes `subst`'s Tier 1 review
   - [x] **checkpoint** 2026-11-30 `just pipeline` from main at `39ca5de7` passed, its Linux
     gates included, gating the slices and fixes since `7d7d908c`
   - [x] **checkpoint2** 2026-11-30 `just pipeline` from main at `042f4587` passed, its Linux
     gates included, gating the named keys' and the skin's slices and fixes since `39ca5de7`
   - [ ] **named** [after plan] the ten named appearance keys as labels, in `settings.toml`
     and the Team TOML, each value shown in the game's words (DECISIONS 2026-11-30 "named
     values show in the game's words"; SWE-2; Tier 1): today's names until an in-game run
     reads the game's for each; then the two samples exported again. Its brief starts from
     subst's merge (the pairs table is its shape) and from the lookup of every reader of the
     ten keys (SWE-2.1, `4cc-studio-temp/lookup_named/.tmp/swe_lookup_named.findings.md`,
     ended 2026-11-30, read); `palette_top` and `number_range` read these keys as
     `Kind::Number` today. Three SWE-2 slices, one Tier 1 review over `a` and `b`
     together, another over `c`:
     - [x] **a** 2026-11-30 (SWE-2 at `ec4aeb33` in `4cc-studio-temp/sk_named_a`, applied
       on main; the lead updated the spec's template block, the scenarios quoting
       `iris_color = 7`, the draft's `INGAME_FACE_TEMPLATE`, a stale comment in
       `view/appearance/mod.rs` the sidekick reported, and wrote the CHANGELOG line; its one
       other contradiction accepted: `combo_options_gives_the_screens_words` passes on the
       base, which reached the same words by `title_case`, and fails on both wrong versions)
       `Kind::Labels` holds pairs of the file's name and the screen's words (the five
       label keys' words written out as they show today, `combo_options` reading them, no
       casing rule); the four `ingame_face.toml` keys (`iris_color`, `eyebrow_style`,
       `hair.accessory_color`, `hair.pes15_type`) become labels; brief
       `.tmp/lead/brief_named_a.md`, launched at a free build slot from main's HEAD
     - [x] **b** 2026-11-30 (SWE-2 at `2c69f5d6` in `4cc-studio-temp/sk_named_b`, applied
       on main, `823509f6`; no contradictions; the lead copied the five lines into the spec's
       `settings.toml` block and the draft's `SETTINGS_TEMPLATE` from the template fixture
       by `.tmp/lead/draft_named_b.py`, and rewrote the CHANGELOG bullet to name both files'
       keys) the five strip keys (`wrist_tape_color_left` and `_right`, `spectacles`,
       `spectacles_color`, `gloves_color`) become labels
     - [x] **S1named** 2026-11-30 the Tier 1 review's SWE-2 round S1 over `a` and `b`
       (SWE-2.1 High, at `823509f6`): 6 accepted, none of reach (a) (rulings "Round
       S1named"), so the SWE-2 loop ends; then Carbon, then Astra, a SWE-2 loop after each
       paid round
     - [x] **FS1named** 2026-11-30 (`9c37079d`; each new assertion failed on its wrong version, made by
       hand and undone; the manifest's label form logged, DECISIONS 2026-11-30 "the Blender
       manifest carries a named key as a list of pairs") the lead's fixes, each as its ruling says: (1)
       `spec/pes_savefile/operations.md` 392-403, the Team TOML's stored-value sentence: a
       label key writes its file name, a width-valid value its list does not name its
       integer, either form importing as the stored index; (2) `CHANGELOG.md`'s Important
       bullet "these keys now take a value's name" also names an `aesthetics_patch.toml`
       written before, refused, to be compiled again; (3) `spec/team_compiler/README.md`
       TC-SAV-18 (about 2881) and TC-BIN-60 (about 3009): the THEN's "holds iris 7" in the
       GIVEN's form; (4) `plans/player_aesthetics_editor.md` 212-214 and 243-249: the
       manifest example's `iris_color` in a label form, or a numeric key in the example and
       the label form an open point; (5) `aesthetics_patch/tests/format.rs`' refusals (from
       about 490): a patch with `iris_color = 7`, `WrongType` at its path (wrong version:
       the patch read in stored mode); (6) `settings_toml/tests/document.rs`: strict
       refusals of `iris_color = "Dark brown"`, `"Dark_brown"` and `spectacles = "Rectangle
       half frame"` as `UnknownLabel`, and the same refused by the Team TOML (wrong
       versions: both columns matched; names matched case-blind); (7) the two round-trip
       tests (`the_strip_label_keys_write_and_read_every_name` and the in-game face's, about
       1294) also assert each key's label count equals the test's list (wrong version: an
       extra entry); (8) `keys.rs` `Kind::Labels`' doc: both columns are spelled out in the
       table. Red runs for 5 to 7, then the gates of `pes_savefile`, then the commit; then
       Carbon's `C1named`
     - [x] **C1named** 2026-11-30 Carbon's round over `2c69f5d6`, `823509f6` and FS1named
       (`9c37079d`): 8 accepted, one of reach (a) (rulings "Round C1named"), so Carbon's loop
       goes on
     - [x] **FC1named** 2026-11-30 (`ccaf383a`; each new assertion failed on its wrong
       version, made by hand and undone; the draft's previews probed and captured) the lead's
       fixes, each as its ruling says, then a SWE-2 loop over them, then Carbon's `C2named`: (1) the draft's `fillToml` writes a label key's name
       for a stored number, past the list commented; (2) the CHANGELOG's Important bullet:
       the old comment's words in quotes, spaces as `_`; (3) `combo_options`' doc: the
       screen's words; (4) `plans/player_aesthetics_editor.md`: "a key written by name", the
       int example `neck_length` in `settings.toml`; (5) the spec's Team TOML appearance
       paragraph: the whole stored range in `settings.toml`'s units, "a key written by
       name"; (6) nit: "(label index)" on the nine fields, `document.rs`' stored-mode
       comment; (7) `combo_options_gives_the_screens_words` a table over every Labels key,
       checked complete against `SettingKey::ALL` (wrong version: Black and Red swapped in
       `STRIP_COLORS`' words); (8) a Team TOML importing `iris_color = 7` and `spectacles
       = 2` as stored 7 and 2 (wrong version: stored mode refusing an integer under the
       list's length); (9) the iris emission test reads its own player's line; the three
       refusal tests become rows of the two parse tables
     - [x] **S2named** 2026-11-30 the SWE-2 round over FC1named (`ccaf383a`): 5 accepted,
       one of reach (a) (rulings "Round S2named"), so the SWE-2 loop goes on
     - [x] **S3named** 2026-11-30 the SWE-2 round over FS2named (`807825bb`): 10 accepted,
       one of reach (a) (the CHANGELOG's `;` note), rulings "Round S3named", so the SWE-2
       loop goes on
     - [x] **FS3named** 2026-11-30 (`0bce6455`; gates green, 4,884 tests) the lead's fixes, then the round `S4named` over them: the
       CHANGELOG and the plan's name rule drop everything from a `;` on, and the plan says
       which file holds each of the ten keys; two `document.rs`
       docs (`value`, `stored_ranges`), `PlayerSection::appearance`, `PlayerSettings` and
       `IngameFaceSettings`' `parse` and `template` docs name both export files or the key
       table; `model.md` (the face fields' file, the `[hair]` headings, the run's apply,
       the two templates, the only route, the shared schema), `verification.md`'s template
       check, `aesthetics_export/settings_toml.md`'s template lines, GLOSSARY's
       `PlayerSettings`; the strip test's doc; the goals bullet rewrapped. The class search
       (texts placing the in-game face's keys or the whole template in `settings.toml`, over
       `docs/spec`, `docs/plans`, the three tools' and `pes_savefile`'s sources, CHANGELOG,
       README, CONTRIBUTING) found besides those only paths of the joined schema
       (`keys.rs`' per-key docs, `mod.rs`' `[appearance.face]` and `[appearance.hair]`
       table docs), kept, and two texts already right (the Compiler's
       `settings_toml_invalid` and TC-SAV-21, which say a face key in `settings.toml` is
       refused)
     - [x] **S4named** 2026-11-30 the SWE-2 round over FS3named (`0bce6455`): 10 accepted,
       one of reach (a) (the Compiler's `settings_toml_invalid` text naming the old
       `[appearance.face]` paths as `ingame_face.toml`'s), rulings "Round S4named", so the
       SWE-2 loop goes on
     - [x] **FS4named** 2026-11-30 (`a328a715`, gates green, 4,885 tests) the lead's fixes of S4named, each as its ruling says, after a class
       search (`.tmp/lead/class_s4named.py`, 43 hits, each read): the catalog's, spec's and
       help's `settings_toml_invalid` text; `model.md`'s text forms, `to_toml`, "two files",
       "two export files" and the Unchanged bullet; `operations.md` 12, 131, 693; the plan's
       old-number refusal; the key table's, `NarrowedValue`'s, `Ownership`'s and
       `IngameFaceSettings::parse`'s docs; the test docs' count
     - [x] **S5named** 2026-11-30 the SWE-2 round over FS4named (`a328a715`): 22 accepted,
       none of reach (a) (rulings "Round S5named"), so the SWE-2 loop ends
     - [x] **FS5named** 2026-11-30 (`fa444779`, gates green, 4,884 tests) the lead's fixes of
       S5named, the loop's own: the Compiler's help and `IngameFaceTomlInvalid`'s doc say a
       bad `ingame_face.toml` leaves the save's look, not the default face; the crate maps,
       overview rows, module, model and patch-flow texts name both export files; the
       face-type range, the `Mapped` exception, `PatchError`'s vocabulary and the
       presentation keys' file stated as the code has them; four nits
     - [x] **C2named** 2026-11-30 Carbon's second round over the fixes since `C1named`
       (`ccaf383a`, `807825bb`, `0bce6455`, `a328a715`, `fa444779`): 14 accepted, one of
       reach (a) (rulings "Round C2named", also `.tmp/lead/rulings_c2named.md`), so Carbon's
       loop goes on
     - [x] **FC2named** 2026-11-30 (`2183d384`, gates green, 7,054 tests; both new tests red
       on the old code) the lead's fixes of C2named, each as its ruling says, then a SWE-2
       loop over them, then Carbon's `C3named` (its brief's Settled list names the fix
       commits beside its surface: C2named-15's gap). The code part (C2named-1, C2named-2):
       `settings_toml::RefusedValue` gains `pub ingame_face: bool` (its key's
       `is_ingame_face`, set in `from_player_skipping`); the Save editor's
       `view/generate.rs` `text` takes `from_player_skipping` and fails only on the first
       refused value of its own file (`ingame_face == (which == GenFile::IngameFace)`), as
       `OutOfRange`; the Export upgrader's `settings.rs` skips a refused `ingame_face` value
       for a folder without the marker. Tests, each red on its wrong version first: in
       `save_editor/src/view/tests/generate.rs`, the PES 16 fixture save's player 73105
       (`goal_celebration_2` 183): Generate in-game face gives his file (wrong version:
       `from_player`), Generate settings.toml still shows the refusal naming
       `appearance.motion.goal_celebration_2`; in the upgrader's `tests/cli/settings.rs`
       beside EU-SET-09, an unmarked folder whose record holds an in-game face value past
       its range reports no `settings_value_refused` for it (wrong version: no skip), and a
       marked one still does; `from_player_skipping`'s unit test asserts the new field. The
       plan's Generate paragraph (`docs/plans/save_editor.md`, "Both are Player-menu
       items") gains: a value the record holds past its key's widest range refuses its own
       file only, shown as the error, the other file's keys never blocking it; then a
       DECISIONS entry. The texts (C2named-3 to C2named-13, C2named-16's test move): each
       site its ruling names, checked line by line before editing (a citation that does not
       hold is re-ruled); the sweep: every `settings.toml` mention in the four tools' help
       and catalogs and in the plans read by hand (it found three more: the plan's
       multi-select sentence, the development plan's unknown-key sentence, the upgrader
       spec's unmarked folder); the drafts' help regenerated
     - [x] **S6named** 2026-11-30 the SWE-2.1 round over FC2named (`2183d384`): 18
       accepted, none of reach (a) (rulings "Round S6named", also
       `.tmp/lead/rulings_s6named.md`), so the SWE-2 loop ends
     - [x] **FS6named** 2026-11-30 (`8c562acf`, gates green, 7,054 tests; three wrong
       versions red, each undone by hand: the upgrader filter as `==`, the unmarked
       player's file skipped, Generate in-game face writing the default face; the draft's
       Player menu captured on a two-player selection, both Generate items greyed with the
       one-player tooltip, as the build) the lead's fixes of S6named, the loop's own (no round of their own),
       each as its ruling says: the transplant plan and SE-GUI-14 create `ingame_face.toml`
       never, updating it only where the folder holds one; EU-SET-09 and SE-GUI-33 widened
       with the per-file refusal, the tests citing them; the tests: slot 05's
       `settings.toml` parsed, slot 06 also holding `goal_celebration_2` 183 and reported,
       each Generate arm's written file compared with the record's; the docs and texts of
       S6named-4, 7, 9, 10, 15 to 21; the draft's in-game face row gated like its sibling
       (a capture of the draft's Player menu on a multi-selection, critiqued); the sweep of
       the phrases in the prevention line; gates; commit. Then Carbon's `C3named`
     - [x] **C3named** 2026-11-30 Carbon's third round over `2183d384` and `8c562acf`: 11
       accepted, none of reach (a) (rulings "Round C3named", also
       `.tmp/lead/rulings_c3named.md`), so Carbon's loop ends
     - [x] **S7named** 2026-11-30 (18 of 24 accepted, none of reach (a), so the SWE-2 loop
       ends; rulings "Round S7named", also `.tmp/lead/rulings_s7named.md`) the SWE-2.1
       round over FC3named (`20905a0a`), launched 2026-11-30 in
       `4cc-studio-temp/review_named_s7` (brief `.tmp/swe_review_s7named.md` there, log
       `.tmp/swe_review_s7named.run.log`, findings `.tmp/swe_review_s7named.findings.md`),
       from a review worktree at `20905a0a`, its brief shaped as S6named's (`.tmp/lead/swe_review_s6named.md`), the
       diff and rulings by `.tmp/lead/prep_a1.py` (rounds C3named and S6named), its Settled
       list naming the round's rulings and the maintainer's two rulings in the same commit
       (DECISIONS 2026-11-30 "a group of selected players edits the nation too" and
       "with several players selected, a choice they differ on stays live (P60)"); the SWE-2 loop until a round accepts
       under five or none of reach (a), then Astra's `A1named`
     - [x] **A1named** 2026-11-30 (no concerns, rulings "Round A1named": Astra's loop ends
       with no fixes, and `a` and `b`'s Tier 1 review is done) Astra's round over the
       twelve named-keys commits (`2c69f5d6` to
       `edbde553`), launched 2026-11-30 on Codex in `4cc-studio-temp/review_named_a1` at
       `edbde553` (brief `.tmp/duck_brief_a1named.md` there, log
       `.tmp/duck_brief_a1named.run.log`, report `.tmp/duck_brief_a1named.report.md`; inputs
       by `.tmp/lead/prep_a1.py`, rounds S1named to S7named and C1named to C3named); on its
       end: rulings "Round A1named" with prevention; five or more accepted with one of reach
       (a) mean its fixes, a SWE-2 loop over them, then Astra again; else the fixes close
       the named keys' review
     - [x] **FS7named** 2026-11-30 (`edbde553`, `just gates-changed` green; the Generate test red on a
       suffixed message, the draft's wheel guard red when removed, each undone by hand)
       the lead's fixes of S7named, the loop's own (no round of their own),
       each as its ruling says. Code: `OutOfRange::value`'s doc holds the refused value's
       units (as written for a parse error; for a stored value the file's units for a
       shifted numeric key, the stored number for a `Mapped`, `Labels` or `Bool` key), and
       `RefusedValue::value`, `file_number`, `spec/pes_savefile/model.md`'s sketch and
       `SettingsValueRefused` point at it; the Generate test compares the refusal label
       equal. Texts: a DECISIONS entry superseding the nation entry's "empty and locked";
       the upgrader spec's step 8 ("kept, never clamped"; the value in the file's units);
       EU-SET-09 and SE-GUI-33 name the 8; SE-GUI-92 gains Nation, the unmarked registered
       cell, a label's click and a pick on the blank Stronger foot; the group bullet gains
       the blank Nation's list, Escape and undo, and the blank combo's wheel; the similar
       window's "locked anyway" goes; `plans/aesthetics_export/settings_toml.md` names
       `from_player_skipping` for Bring (a refused value not brought, named in the notice)
       and its opening names the left-out value; the model spec's stock-band sentence; the
       transplant bullet's per-file rule; the draft's `lockGroupView` header and its wheel
       listener on a blank select. The sweep: `from_player\b` not followed by `_skipping`,
       "as stored", "stored value", "locked anyway", "do not share", over docs, drafts and
       code comments. Then gates over `pes_savefile`, `export_upgrader` and `save_editor`,
       the Generate test's wrong version (a suffixed message) red, commit, then `A1named`
     - [x] **FC3named** 2026-11-30 (`20905a0a`, gates green over the four touched crates,
       3,837 tests; two wrong versions red, each undone by hand: `set`'s refusal reporting
       the stored byte, failing the three refusal tests on 15 for 8; the upgrader skipping
       a marked folder's face file, failing EU-SET-09's on the empty marker) the lead's
       fixes of C3named, each as its ruling says. The code: one conversion of a stored value to
       the file's number (the shift `document.rs` `toml_form` applies), used by every
       `OutOfRange` built from a stored value (`PlayerSettings::set`, `toml_form`'s strict
       sites), so a refusal reads `face.lip_size: 8 is outside -7 to 7`. Tests: the
       Generate test asserts each arm's whole message on one opened save; the upgrader
       test's slot 06 files compared with his record's; `from_player_skipping`'s unit test
       also refuses lip size 15 as `ingame_face`. Texts: the upgrader's
       `settings_value_refused` doc and catalog row (then `just draft-help`), its two
       comments; `plans/core/development_plan.md` "Releases"' unknown-key sentence; the generation's
       name in `plans/aesthetics_export/settings_toml.md` and `spec/pes_savefile/model.md`'s
       sketch; EU-SET-09; the transplant bullet; the Appearance help's split. The sweep
       reads catalogs, code comments and spec sketches for the same claims
     - [x] **FS2named** 2026-11-30 (`807825bb`) the lead's fixes, then the round `S3named` over them, then Carbon's
       `C2named` once the SWE-2 loop ends: the spec's Team TOML appearance paragraph, its
       goals bullet and sample comment name both export files, state the range difference
       once and name the hair colour preset as the exception; `document.rs`' two stored-mode
       comments say a `Mapped` key takes only its list's places; the CHANGELOG line leaves a
       comment's notes out (`0 none (skinhead, special)` becomes `"none"`) and is rewrapped;
       the draft's `fillToml` comment says the real Generate refuses a past-list player; the
       strip round-trip test's doc says five of the ten
     - [x] **c** 2026-11-30 (`3fe0fd10`, gates green, 4,885 tests) `skin_color` becomes a label (a SWE-2 sidekick from `0bce6455`,
       landed 2026-11-30 in 36 minutes, its one contradiction accepted: `capped_form` keeps a
       bare number for a stored value no document can write, as the base did, which only
       hand-built test sections reach; the lead folded the skin's round-trip test and the
       strip keys' into one helper, `assert_names_round_trip`, and cut `named_values` to a
       plain split, each wrong version red; applied on main with the spec, plan and CHANGELOG
       texts and the draft's import note line; the readers' search, rerun at `0bce6455`, gave
       the same 204 hits as at `807825bb`, only lines in `team_toml/mod.rs` and
       `settings_toml/mod.rs` moved by one or two, which the brief names by symbol): its per-version narrowing keeps a
       label list (seven names where the version has no custom skin); every report of a
       narrowed or capped skin names the value as the file writes it, not the stored number
       (`NarrowedValue::value`, `ImportNote::Capped`'s `from` and `to`, a hand-built patch's
       custom skin refused as an unknown label, where two `expect`s now assume a number); the
       texts that give the skin as 1 or 7 (the Save editor's help and messages, the
       Compiler's catalog) name it by its label; `named_values` keeps `hair.pes15_length`
       as its one user and loses the branches only the skin's comment reached. Briefed
       (`.tmp/lead/brief_named_c.md`, a SWE-2 sidekick in `4cc-studio-temp/sk_named_c`),
       launched from `FS3named`'s commit. At the
       merge the lead does the spec and plan texts that give the skin as a number, the
       drafts (the import's `import_value_capped` line and its sample skin, the Team TOML
       and settings samples), and the AATF sample's commented comments
       (`crates/libs/aatf/sample/team.toml`, every named key's). A report's value is the
       file's TOML text, so the Save editor's import note reads `"custom" → "light"`: a UI
       decision, seen in the draft at the merge. Design (the lead's, 2026-11-30): `NarrowedValue::value` (`i64`) and
       `ImportNote::Capped`'s `from` and `to` (`u8`) become `String`s holding the value as
       the file writes it (`7` for a motion, `"custom"` for the skin), so motions and face
       types keep their numbers and only the skin changes; `version_kind`'s no-custom-skin
       arm gives `Kind::Labels` of the first seven pairs. Readers at `823509f6` (searched,
       to be searched again at the launch HEAD): `settings_toml/keys.rs` `version_kind`
       (its `SkinColor` arm, about line 1633); `settings_toml/mod.rs` `NarrowedValue` (454)
       and `narrow_to` (1060-1085, its `.as_integer().expect`); `interchange/team_toml/mod.rs`
       `Capped` (390); `team_toml/player/mod.rs` 870, 889, 900 (the motion's `shown`, the face
       type's reset, the skin's 7 to 1); `save_editor/src/messages.rs` 391 and its test 644;
       `save_editor/src/view/interchange.rs` 662-674 and 1341; `team_compiler/src/deep/mod.rs`
       503 (`settings_value_out_of_range`) and `tests/cli/bins.rs` 1573; the tests in
       `settings_toml/tests/narrow.rs` and `team_toml/player/tests.rs` (322, 967, 1033,
       2126-2143, 2239)
       - [x] **look** 2026-11-30 (the draft's and the built window's notes match: the same
         catalog text and the same four slots, 01, 08, 22 and 23, each
         `"custom" → "light"`; built side: a release build at `cf5667cd`, the PES 2020 save
         opened read-only, since the maintainer's PES 2021 save holds no cup team, team 701,
         Edit aesthetics anyway, Team > Import / export team file, 718.toml picked, captures in
         `.tmp/lead/look_skin_note/built/`. One difference outside the skin: the build also
         lists "Base copy edit flag · 23 players", a note the draft has never modelled, since
         PES 2019 to 2021 store no base copy flag; asked in
         `docs/maintainer/questions.html` "The base copy flag's import note, missing from
         the draft", the draft untouched until answered) the draft's import note for a custom skin (`"custom" → "light"`, the
         line `ixWarnings` writes), reached by importing the PES 17 sample team 718, whose
         Team TOML holds four custom skins, into a PES 18 to 21 save; captured and critiqued
         beside the built window's note (`view/interchange.rs` `note_row`). The draft's side
         is captured (`.tmp/lead/look_skin_note.py`: the PES 2021 sample save, team 701, the
         Import panel, 718.toml picked, the skin's group opened: four players, each
         `"custom" → "light"`); the capture found the draft's own copy of the catalog text
         (`IX_NOTE_TEXT`) still saying "the skin to 1", which the merge of `c` missed, now
         "the skin to light" as `messages.rs` says (prevention: M1, the texts' search at `c`
         did not reach the draft's copy of the catalog; none: found in the draft's look, no
         member met it).
       - [x] **samples** 2026-11-30 (`cf5667cd`, by `.tmp/lead/samples_named_c.py`; the AATF tests pass,
         436) the draft's samples written again from the build now every named key has
         landed: `TEAM_TOML_TEXT`'s `"pes17/718"` is the CLI's export of today (only format
         lines changed, 233 of 5,168: the named keys, the team colours' comment, the auto
         substitution's name), `SETTINGS_TEMPLATE` is the template fixture (the skin's line,
         and the `[appearance.presentation]` section it had lacked since that section
         landed), `INGAME_FACE_TEMPLATE` already matched its fixture, and the AATF sample's
         commented lines of the ten keys (230: ten keys for each of 23 players) are the
         templates' lines
       - [x] **S1skin** 2026-11-30 the Tier 1 review's first SWE-2.1 round over `c`
         (`3fe0fd10`) and the draft's note line of `cf5667cd`: 6 accepted, none of reach (a)
         (rulings "Round S1skin"), so the SWE-2 loop ends; the review goes on with Carbon,
         then Astra, a SWE-2 loop after each paid round
       - [x] **FS1skin** 2026-11-30 (`0f465638`, gates green, 4,885 tests) the lead's fixes of S1skin, the loop's own (no round of their own):
         the scenarios' and test comments' skin and iris as their names, the Save editor's
         command-line help and the two short `import_value_capped` contracts (the motion case,
         the skin as light), the appearance view's docs naming `settings.toml` for face keys,
         the patch's `expect` reason, `toml_form`'s callers, three nits
       - [x] **C1skin** 2026-11-30 Carbon's round over `c` and `FS1skin` (`0f465638`): 3
         accepted, none of reach (a) (rulings "Round C1skin"), so Carbon's loop ends
       - [x] **FC1skin** 2026-11-30 (`042f4587`) the lead's fixes of C1skin (gates green with FS5named,
         4,884 tests; each changed test red on its wrong version, undone by hand): the PES 21
         to 18 test's free kick past the widest range, so `capped_form`'s stored ranges show;
         the custom skin test parses its patch's text; `named_values` and `combo_options`'
         number arm removed (no caller since the skin became a label); two doc nits
       - [x] **S2skin** 2026-11-30 the SWE-2.1 round over FC1skin (`042f4587`): 2 accepted,
         none of reach (a) (rulings "Round S2skin", also `.tmp/lead/rulings_s2skin.md`), so
         the SWE-2 loop ends
       - [x] **FS2skin** 2026-11-30 (`272f7663`) the lead's fixes of S2skin, the loop's own (no round of their own):
         `range_text`'s doc lists `"-1 to 6"`; `combo_options`' doc says every key passed
         to it is a Labels kind (the Outfielder gloves combo draws its own words)
       - [x] **A1skin** 2026-11-30 Astra's round over `c` and its fixes (`3fe0fd10`,
         `0f465638`, `042f4587`, `272f7663`): no concerns (rulings "Round A1skin"), so
         Astra's loop ends with no fixes and `c`'s Tier 1 review is done
     - [x] **words** (closed 2026-12-01: its two follow-ups, `strip` and `swatch`, are
       done) [session 2 launched 2026-12-01 ~01:20: brief `.tmp/brief_words2.md` in
       `named_words`, log `.tmp/brief_words2.run.log` there, findings
       `.tmp/words/findings2.md`; rows 1 to 11 of /out/, one choice per key per row, spectacles
       left out; ended 2026-12-01 02:19, exit 0: the live save's hash back to `842302a3…c59c`,
       the game and OBS closed, the tree clean; its `pad-serve` failure is `PADIDX`. Read by
       the lead 2026-12-01 (findings `findings2.md`, captures checked: the tape, gloves and
       iris screens): every key's screen order is its stored order. Eyebrow style's words
       (Normal, Thick, Thin) match ours, wrist tape colour's match but "Strip Colour", which
       we write "Strip color" (`strip` below, next). Skin, iris, accessory and gloves colours
       are swatches with no words and spectacles have no screen, so the plan's premise that
       the game names every value is false for those five: asked in the maintainer's card
       `swatch-names` (`questions.html`; `swatch` below waits on it). The stored orders and
       the headband drawn with `accessory` clear are in `spec/pes_savefile/model.md`] the in-game run that reads the game's own words for the named keys'
       values (the screens show today's names until then), which `gamecheck` left to
       `named` from its r3: SWE-2 on PES 2017 (the decision's game; `hair.pes15_type`, PES
       15 alone, left out), launched 2026-11-30 in `4cc-studio-temp/named_words` at
       `26874b31` (brief `.tmp/brief_words.md` there, log `.tmp/brief_words.run.log`,
       findings `.tmp/words/findings.md`, its report `.tmp/brief_words.md.notes.md`). On
       its end: the live save's hash checked against `842302a3…c59c` and OBS put back; the
       captures read against each label; then the pairs' words in `keys.rs` follow the
       game's (a SWE-2 slice), and the draft and the samples are written again.
       2026-11-30: session 1 (looking only) finished, its findings in `findings.md`: skin,
       iris, accessory and gloves colours are swatch pickers with no words (skin offers 6
       swatches against 8 stored values); eyebrow style reads Normal, Thick, Thin; wrist
       tape colour reads Strip Colour, White, Black, Beige, one control for both wrists;
       spectacles have no Edit-mode screen. The maintainer needed OBS, so session 2 (one
       choice per row, saved, pinned to stored numbers) was stopped at player 4, before
       any save: the lead closed the game, put OBS back (`obs-done`), and put the live
       save back (`saves.py put`), its hash `842302a3…c59c` unchanged. Session 2 waits
       for the maintainer's word; it starts again from row 1, in a fresh session briefed
       from these findings
       - [x] **strip** 2026-12-01 (SWE-2, landed first time, `39684b71`, merge `08f32eb3`;
         the lead's rerun 4,899 tests, fmt, clippy) the wrist tape colour's first choice
         reads "Strip Colour", the game's words, in place of "Strip color":
         `settings_toml/keys.rs`'s label and the three Save editor tests stating it, red
         first; its contradiction accepted (a test comment writing the stored name
         `strip_color` as "strip color"); the draft's `wrist` list by the lead (captured:
         the boxes keep their width). No CHANGELOG line: a label's spelling. Owed: its one
         SWE-2 round (Tier 2's loop), `S1strip` below, and the paid round with the next
         slice's
         - [x] **S1strip** 2026-12-01 its SWE-2 round over `39684b71` and the draft's line
           (SWE-2.1): three findings, one accepted (the list's doc now says the file's
           `strip_color` and the shown "Strip Colour" differ on purpose), fixed by the lead,
           owing no round; the loop ends (rulings "Round S1strip")
       - [x] **swatch** 2026-12-01 the maintainer's card `swatch-names` answered: the five
         colours keep their names, each key's comment listing them (DECISIONS 2026-12-01
         "the five colours the game shows only as swatches keep their names"). No change:
         the shipped build's Team TOML export of the PES 2017 save already writes each list
         in the stored order, and the template files' tests pin those lines
10. [ ] **RESETWIN** Reset window's first click on Linux (the maintainer's check of 0.0.2-rc.3, 2026-11-17,
    "good enough for 0.0.2": the first click resets the window but the button stays, a second
    click changes nothing and the button goes, its pointer a hand; likely the window manager
    leaving the reset window off the fitted size, so the button waits for a click the window
    does not follow).
11. [ ] **CATCHUP** The mutation run the 0.0.2 window never had: `abbae531..aab124dc` (2026-11-14 to the
    0.0.2 cut; 166 commits touching code, about 28,000 lines added). The pipelines of those
    days ran `--no-mutants` while mutfast was awaited, and `checkpoint.py run` moves
    `refs/checkpoints/gated` with or without the mutation run, so the first run after mutfast
    (2026-11-20) diffed from `aab124dc` and nothing came back for the range. The cause is
    fixed (2026-11-22): the mutation run starts from `refs/checkpoints/mutated`, which only a
    run whose mutants all ran moves (RUNBOOK "How the work runs"). Owed:
    - [ ] **run** the catch-up: `mutants-diff abbae531` over the range, sized first with its own
      estimate; per crate past about an hour a side, the crate's run goes to the VPS (RUNBOOK
      "Mutation runs and the VPS"), the rest here; then its triage as the checkpoints' are.
      Part 4 (`save_editor`, `team_compiler`, `team_widgets`) stopped 2026-11-26 after 9 of
      `save_editor`'s 145 shards (the maintainer): run here it had no test selection, and the
      rolling job's whole runs of the three on the VPS cover every mutant its diff picks, so
      their triage closes the catch-up for them (the shards kept in
      `4cc-studio-temp/catchup/mutants.shards/`, their survivors for that triage).
12. [ ] **IMAGES** The suite's own images (DECISIONS 2026-11-20 "the placeholder portraits and the Team
    Export thumbnail are the suite's own"): the three placeholder portraits drawn as SVGs and
    the 4cc clover thumbnail, both rendered to the PNGs the binary embeds by one script; a
    look of each beside the game's. PES 2017 lists and imports a Team Export carrying the
    clover (checked in game 2026-11-20); its list draws the game's stock picture for every
    file, so the clover shows nowhere in game. A starter with no portrait now shows the
    install's own `player-dummy.png` on the pitch and in the team picture, the drawing only
    without one (merged `cc113dc2`); its SWE-2 round S1dm (2 accepted, the loop ended): a
    range of pictures reads the game's copy once, and two test gaps, merged `c20681a1`.
    - [ ] **rounds** the paid review of both commits, within release 0.0.3's Astra round over the Save editor
      (`REL003`'s `C1ha`)
13. [ ] **PITCH** The pitch from the game's own texture, as the placeholder portrait is (the maintainer,
    2026-11-21), the painted pitch staying for a member without the PES folder (DECISIONS
    2026-11-21 "the pitch is the game's own texture when the PES folder is set"). The texture
    is in Konami's apk menu packs; the `apk` crate's plan (`plans/libs/apk.md`, `c8daca62`)
    holds the format, from two research passes over every PES 2014-2021 copy (SWE-2,
    `.tmp/apk_re/findings.md`, `findings_write.md`; the Python prototype `apk_write.py`
    beside them), checked against CPGE V0.7.1's reader and the maintainer's
    `pesafp_texturetool.py`. The code comes in two slices:
    - [ ] **reader** the crate's reader with the Tactics screen's pitch (`save_editor.md`
      "Tactics editor"); a sidekick's draft of the reader (about 850 lines and four fixtures,
      never reviewed) sits uncommitted in the worktree `4cc-studio-temp/sk_apk`, kept for
      this slice to start from or discard
      - [x] **S1apk** 2026-12-03 the SWE-2.1 round over that draft: the slice starts from it.
        Six accepted, for the slice's brief (`.tmp/duck_rulings.md`)
      - [x] **crate** the draft finished, with no user yet, so nothing in release 0.0.3 changes. SWE-2
        Flash, landed first time; merged 2026-12-04 (`97dcf42a`). Every PES 2014 to 2021 pack at
        hand reads, its pitch at the plan's size
      - [~] **tactics** [after crate] the Tactics screen's pitch, built on the branch `sk/pitch` (worktree
        `4cc-studio-temp/sk_squad_s3b`), which merges once release 0.0.3 is cut. SE-GUI-110 is its
        scenario; the changelog's line comes with the merge. Committed there 2026-12-04 (`4c8c0d566`): SWE-2
        Flash's version worked, and the lead fixed a fault its brief had caused (the game's own
        `player-dummy.png` no longer loaded) and made it smaller. The built window draws PES 2017's texture
        - [x] **S1pitch** the first SWE-2.1 round over it: six accepted, fixed in `a7d0f75df`
        - [x] **S2pitch** 2026-12-04 the second, which ends the SWE loop: four accepted, fixed in `03bf0d459`
          (a range of pictures opened the game's CPKs again for each one). Then one Astra round, after release
          0.0.3's
    - [x] **writer** 2026-12-04 the writer, checked in the game
      - [x] **texture** a pack written back, with a texture replaced. SWE-2 Flash, landed first time;
        merged 2026-12-04 (`1eb0c343`). Every stock pack at hand, written unchanged, is its payload
        byte for byte
      - [x] **region** a region replaced (a member's pitch). SWE-2 Flash; merged 2026-12-04 (`449447b2`).
        The lead's review rewrote it on the crate's own encoder, a third of the code, and its test now
        reads PES 2014's pitch too, which ends inside a column of blocks
      - [x] **ingame** 2026-12-04 the check in the game its plan's "Tests" names, on PES 2017: the Game
        Plan screen drew the pitch the crate wrote, a red turf with a blue square in its top-left
        corner, and the rest of the screen as before (`.tmp/lead/ingame_pitch/`: `findings.md`,
        `before.png`, `after.png`)
      - [x] **S1apkcrate** [after region] 2026-12-04 the SWE-2.1 round over the whole crate: 6 accepted, none a
        pack read or written wrong, so the loop ends (`.tmp/duck_rulings.md`); its fixes merged (`252eec6b`)
      - [x] **A1apkcrate** 2026-12-04 the paid round over the whole crate, on Astra: 4 accepted, all on tests, so the
        crate's reviews are closed (`.tmp/duck_rulings.md`)
14. [~] **EXPLORER** [after PITCH/reader/crate] The PES file explorer (`plans/core/development_plan.md` "Unscheduled tools"), medium
    priority, from two tools: Jenkey's PES File Explorer for PES 2014
    (`C:/Data/4cc/0Tools/S_File_Explorer_2014`; native and BoxedApp-packed, so evidence by
    what it does, not by its code; it browses CPKs and edits DDS and apk textures) and CPGE
    V0.7.1 (above; besides apk it handles `.str`, FTEX, FPK, Fox files, FMDL and CPKs). Its
    plan comes after the apk crate's (item 13), which it builds on. A survey of every tool
    in `C:/Data/4cc/0Tools/` (SWE-2, 2026-11-21, `.tmp/tools_survey/findings_a.md` and
    `_b.md`, each tool's evidence) gave the explorer's file list, now in its plan entry. It
    found no other tool for the suite: the rest are covered, a runtime piece (sider, DXVK),
    general-purpose, or for another game. Two Blender add-ons, Joshua502's stadium camera
    editor (`.fdc`) and MFG's kk2pes (other games' rigs onto PES bones), are in the Blender
    project's pes_models_plan.md (its "Community add-ons to take in" section). The survey of
    `C:/Data/4cc/Tools_4cc/` (SWE-2, `findings_c.md`) added two tools to "Unscheduled tools",
    a Video encoder for the cup's USM videos (the format in `plans/libs/usm.md`) and an Export
    viewer (MFG's FMDL-Viewer), two file kinds to the explorer (`.mtar`, `.fsop`), and a
    third add-on, EssexDotDev's 4cc-FMDL-Toolkit, to the Blender plan.
    It waited for the whole of `PITCH` until 2026-12-05; its plan needs only the `apk` crate, merged, while `PITCH`'s
    open part, the Tactics screen's pitch, merges after release 0.0.3's cut and gives the explorer nothing.
    - [x] **plan** the tool's plan, `plans/file_explorer.md`: what it reads and writes, which crate does each part
      today and what is missing, how an edit reaches the game, and its first phase's slices. Written 2026-12-05 from
      a code map (SWE-2 Flash, `4cc-studio-temp/review_hair/.tmp/map_explorer.findings.md`); DECISIONS 2026-12-05
      (no CPK rewritten; the load order one type in `cpk`). Tier 3, a document: one SWE-2.1 round, `S1explorer`,
      ruled 2026-12-05 (`.tmp/lead/rulings_s1explorer.md`): twelve accepted, among them the `Data/` CPKs' order
      (left to the first slice: dt00 holds files the cup's CPKs replace in game, so it is not loaded over every
      other CPK, as the plan and two spec texts had said until the draft's samples showed it) and a list naming a
      missing CPK; the fixes made, with
      a second DECISIONS entry (the changes a folder of copies; `DpFileList.bin` written in place)
    - [x] **itoc** 2026-12-05 which installs hold CPKs that list files by number only: none. All 533 CPKs of the
      PES 2015 to 2021 installs on the external drive, the cup's included, have a `TOC ` table (`.tmp/lead/itoc_census.py`,
      the header read as the `cpk` crate reads it, checked on a Konami and a cup CPK); the plan says so
    - [x] **draft** 2026-12-05 the window's draft, `docs/prototypes/tools/file_explorer.js`: the tree (each path
      from the CPK that wins it, the hidden copies counted, `DpFileList.bin` as its first row), a file's view (a
      texture by mip level with its exports, a hex view, the WESYS wrap, the load order's list), the changes with
      Pack, a listed CPK missing, a CPK on its own and a loose file. Its samples are PES 2021's, read from the
      install (`.tmp/lead/explorer_facts.py`). The fourth slice's views are drafted before that slice. Next: the
      maintainer's look at it, which calls it buildable or not (`tasks.html`), and P63 and P64 (`proposals.html`)
      - [x] **S1exdraft** its one SWE-2 round (Tier 3, a draft), on SWE-2.1 High: the draft against the plan,
        what egui can draw and the samples' truth (findings in `4cc-studio-temp/review_explorer/.tmp/`). 36
        concerns: 35 accepted and one nit (`.tmp/lead/rulings_s1exdraft.md`), fixed in `1d29c9358` and its
        follow-up: the list on disk apart from the one edited, the packed CPK apart from the changes, each
        version's own folder, Add a file…, Remove, folder Extract, a wrapped sample, links keeping the file and
        the open dialog, the theme's spacing, a rename replacing the old CPK and a PNG export writing the level
        shown (both decided). `.tmp/lead/exdraft_checks.py` plays each fix (38 checks, all pass); every shot of
        `draft_shots.py file_explorer` was looked at, at both sizes
    - [~] **dataorder** which of a version's `Data/` CPKs wins a path they share, the first slice's first step
      (the plan's "The install's tree"), starting from a census of the copies: where they are byte-identical the
      order changes nothing in game. PES 2021 (`.tmp/lead/data_order_diff.py`): of the 106 paths several `Data/`
      CPKs hold, 92 have identical copies; the rest are the `_4K_` fonts beside their base fonts and
      `common/etc/TeamColor.bin` (`dt00_x64` against `dt10_x64`), which the cup's CPKs replace. The census of
      the other versions was stopped when the maintainer said the highest-numbered `Data/` CPK wins, maybe with
      an exception. A foxden agent's dump of a running PES 2018 then showed an attach table searched
      first-match-wins: `dt00_x64` first, the listed CPKs in the list's order, then `dt10` up. That conflicts
      with "highest number wins", with the cup's later-listed CPKs overriding earlier ones, and with the cup's
      `UniformParameter.bin` replacing `dt00`'s on PES 2021 (this drive's PES 2018 cup CPKs are placeholders).
      The maintainer then asked for in-game tests on PES 2021 (2026-12-05), its `Data/` CPKs open to edits; the
      plan's bullet changes once they answer. The PES 2021 install (`H:/Games/PES2021`) holds older `dt00`
      copies beside its exe (`.orig` 2021-07-03, `.old2` 2026-05-21): `dt00` has been replaced there before
      - [x] **tools** `game.py` and `install.py` run PES 2021 from the external drive (`DRIVE` in `game.py`, which
        PES 15, 16, 18 and 20 use too), its test slot `download/4cc_90_test.cpk`, the list's last entry. The slot's
        file was missing, which made the game load none of `download/`: the cup's 6 KB placeholder (SHA-256
        `9aba63a7…`, a copy of the drive's own `4cc_89_midcup.cpk`) is there now. `E:/PES2014`, which `GAMES` still
        names, is gone too; `H:/Games/PES2014` holds an install, unchecked
      - [x] **repack** the `cpk` example `cpk_patch` writes a copy of a CPK with files replaced or added, and the
        `dds_convert` example `ftex_fill` a copy of an FTEX filled with one colour. `cpk_list` no longer writes an
        entry with no folder (`/placeholder`) to the drive's root. Scratch, in `.tmp/lead/`: `make_marker.py` (the
        marker), `check_marker.py` (decoded by the legacy converter's reader: all 12 solid magenta, 2048 × 2048),
        `build_run_cpks.py` (the runs' CPKs, each entry read back byte for byte) and `dataorder_swap.py` (puts a CPK
        into the install, keeps the original in `.tmp/ingame/dataorder/backup/`, restores it by SHA-256)
        - [x] **review** `S1dotools`, one SWE-2.1 round over the three examples and the `scripts/ingame/` change
          (Tier 3): 6 concerns, all accepted (`.tmp/lead/rulings_s1dotools.md`), their fixes getting no round of
          their own: `cpk_patch` replaces an entry with no folder instead of doubling it, refuses to write over
          its input and flushes its last bytes; PES 16's test slot is said to be missing from the drive's PES
          2016 list (pre-existing); two texts reworded. `cpk_patch` also leaves out the paths named after its
          output, for `runs2`
      - [x] **runs** driven by SWE-2.1 High (`.tmp/lead/ingame_dataorder.md`, findings in
        `.tmp/ingame/dataorder/runs/findings.md`), this PC's mutation lane held meanwhile (`just driver release --lane
        pc` after). The marker is the players' arm and thigh skin (`arm_1_bsm.ftex` … `thigh_6_bsm.ftex` in
        `Asset/model/character/common/sourceimages/#windx11/`) filled solid magenta: only `dt00_x64` holds those
        paths, no listed CPK does, and Edit mode draws them on every player. A font was the first idea and was
        dropped, since two of the game's fonts may look alike and the menu may not draw the one changed. R0 is the
        install as it is; R1, the control, the marker in `dt00`; R2 in the test slot (does a listed CPK beat
        `dt00`?); R3 added to `dt42` (does `dt42` beat `dt00`?); R4 the marker in `dt00` and the normal skin added
        to `dt42` (the same, turned round); R5 the marker in `4cc_89_midcup` and the normal skin in the slot (the
        earlier or the later listed CPK?); R6 the marker in `dt17` and the normal skin in `dt42` (the lower or the
        higher `Data/` CPK?). No magenta in R1 stops the rest. Result (`.tmp/ingame/dataorder/runs/findings.md`,
        shots checked by the lead): R1 magenta, so the game reads a `Data/` CPK our writer rewrote; R2 and R3
        normal skin, R4 magenta: **`dt00_x64` wins over the test slot and over `dt42`**, as the foxden dump said;
        the cup's own kit showed in R2, so `download/` loaded. R5 and R6 normal skin, which says nothing while
        `dt00` holds the textures
      - [x] **runs2** the same with `dt00_x64` rewritten without the skin textures, so the other CPKs' copies
        decide (`.tmp/lead/ingame_dataorder2.md`, findings in `.tmp/ingame/dataorder/runs2/findings.md`): R7 no skin
        anywhere; R8 the marker in the slot (the control); R9 and R10 the marker in the earlier (89) then the later
        (90) listed CPK, the other holding the normal skin; R11 and R12 the same for `dt17` and `dt42`; R13 and R14
        for the slot against `dt42`. Result (`.tmp/ingame/dataorder/runs2/findings.md`, shots checked by the
        lead): R7, R8, R11 and R12 drew the skin untextured, no copy from the slot, `dt17` or `dt42`; R9, R10, R13
        and R14 were skipped once R8 showed none. So the skin is read at startup, from `dt00` alone, before the
        other CPKs are attached. The install's own CPKs settle the rest: the cup's title screen
        (`4cc_10_seasonal.cpk`) shows over `dt00`'s and `dt11`'s copies (different sizes, checked), so a listed
        CPK wins for files read later. The plan's "The install's tree" now says so. Among the listed CPKs,
        `DpFileList.bin`'s order decides, and by convention it lists them by number (the maintainer, 2026-12-06,
        DECISIONS). Open: which files are read at startup (`questions.html` `startup-files`); the order among
        `Data/`'s CPKs is the maintainer's word, untested in game
15. [x] **CP1122** The checkpoints of 2026-11-22. The one on `f51c570a` left eight mutants alive, whose
    tests landed (merge `36458a20`). The one on `625e7147` passed its gates and ran every
    mutant, yet left the gate at `fc6e8cf0`, as `f51c570a`'s had. Neither was
    stopped by its survivors: PowerShell, the shell `just` runs recipes under on Windows,
    turned `mutants-diff`'s exit 2 (missed) and 3 (timed out) into 1, which the checkpoint
    reads as untested mutants. Fixed in `e3cff7c6`, the checkpoint now running
    `mutants_diff.py` directly; `refs/checkpoints/gated` and `mutated` were then moved to
    `625e7147` by hand, as the fixed script would have. Its 107 survivors (`.tmp/lead/mutants_625e7147/missed_all.txt`),
    triaged:
    - [x] **timeouts** the two `session_link.rs` timeouts are caught: each mutant makes `give`'s send loop
      endless, and a timeout an infinite loop explains counts as caught (RUNBOOK "Mutation
      runs");
    - [x] **save_editor** four are equivalent, now in `.cargo/mutants.toml` (`toggle_in_group`'s
      `>=`, the Similar dialog's three `|` to `^`); two need tests: `alike`'s
      `skills && com_styles` (a player matching on skills alone must not match on Cards)
      and the dialog's `!team_category.contains` (Every team keeps a category that holds
      every match);
    - [x] **grid** `export_grid` and `team_compiler`, rerun at HEAD since the grid's position tests landed
      after `625e7147`: 6 and 11 left. Two timeouts are caught (endless loops); `text_colour`'s
      `>=` and `export_row`'s message guard are equivalent (`.cargo/mutants.toml`); the rest,
      with `save_editor`'s two, got tests (Opus, one rework, merge `881c9a32`), and the
      survivor that was unreachable code, a validated export's own portrait count, is gone;
    - [x] **pipeline** [after save_editor, grid] then `just pipeline` at the new HEAD (run since, on later heads).
16. [x] **DISKGUARD** The VPS disk guard refuses only at the mutation step, after the checkpoint's whole test
    pass (2026-11-23, on `e9b0a3d0`: 11 minutes of tests, then 42 GiB free against the 48 GiB
    floor; the build cache's cleanup freed 30 GB and the pipeline ran again from the start).
    Fixed: `just pipeline` now asks the remote whether it can take the run (not busy, not
    short of disk) before the checkpoint starts, so a refusal comes first.
17. [x] **OWED** Owed paid rounds went unseen (census of 2026-11-23): the Compiler grid's slices never
    named their tier, so their Carbon round was never queued, and four reworks of Carbon's
    round 1 merged without their worklog lines saying so, which left two round 2s looking
    blocked. The first broke RUNBOOK's rule that a step's worklog line names its tier when
    it lands. The rounds had fallen due while the reviewer's usage was short, and a round
    held for that was noted nowhere the next session reads first. Fixed as three habits of
    the lead's: the rulings line that ends a loop names the next review owed, a rework's
    merge updates its worklog line in the commit right after, and a run held for usage is a
    line of the lead's handover until it runs.
18. [ ] **PROPOSALS** The proposals the maintainer ruled on 2026-11-30 (DECISIONS 2026-11-30):
   - [x] **hex0x** 2026-11-30 (SWE-2, merge `d572d8da`) the colour picker's hex field reads
     `0xRRGGBB` too (P42), its rounds S1hex0x (none accepted) and P1hex0x (four, fixed in
     the branch, each new test case seen red on its wrong version) closed
   - [x] **rollhelp** 2026-11-30 (`caf39144`) the help's Updates topic gives the steps back to
     the old version by hand (P51)
   - [x] **tchelp** 2026-11-30 (`7d7d908c`, which passed the checkpoint) the
     Compiler's help as two topics (P55; `plans/team_compiler/README.md` "Crate layout", its
     help chapter item): the text moved, the topic list and the help tests (SWE-2.1 XHigh,
     text-heavy; Tier 3, a document). Brief `4cc-studio-temp/sk_tchelp/.tmp/brief_tchelp.md`,
     worktree `4cc-studio-temp/sk_tchelp` (branch `sk/tchelp`, brought up to `19885840`),
     ended 2026-11-30 and reviewed: the split is word for word but the two pointers, each
     test red on a late cut and on a swapped order. Its contradictions are accepted: the
     brief's `overrides` pointer and its test could not both hold (the test now checks no
     line is that subheading); and the export topic keeps passages written for the
     terminal, below. Applied on main after `TOMLNUM/subst` and `FP1c1` (all three touch
     `help.js`), the bundle rebuilt and the plan's help chapter item moved into the spec's
     "Crate layout"; the lead's gates on main (`.tmp/tchelp_gates.log`: fmt, clippy, the
     Compiler's lib tests, `help_cli`, the bundle test) then the commit (message
     `.tmp/lead/msg_tchelp.txt`)
   - [ ] **tchelp2** [after GRID] the export topic's passages written for a
     terminal (a bad `refs_cpk_name` stopping "the command with exit code 2", the modes
     named in it, the install error's "exit code 1", and the section "What `check`
     prints"): moved to "Running from a terminal", or reworded without command-line terms,
     once a member can read the topic from the window
19. [x] **CITFLAGS** The citation audit's 23 flags outside `0.0.2-similar` (at `985fad5b`),
    ruled 2026-12-01 into `scripts/gates/citation_rulings.md`. Widened, with the plan's
    prose where it stated none of it: `SE-GUI-05` (the prompt's table: its width, order,
    swatches, items, and a refused Save), `SE-GUI-16`, `SE-GUI-26`, `SE-REP-08`, `TC-GUI-09`,
    `TC-GUI-11`, `EU-CLI-15` and `ST-SIDE-02`. Citations moved (`TC-GUI-21` to `09`,
    `EU-CLI-11` to `15`) or dropped (`TC-TEX-01` beside `TC-CHK-04`, and three unit tests in
    `crash_dump.rs`, `gui_log.rs` and `repro/session.rs`, which cite none). Two rejected
    (`TC-GUI-24`, `TC-TEX-09`, the latter as ruled 2026-11-12). Prevention: none, the audit
    is the control and it caught them. The audit's own count of the day's rulings is in
    the commit message
20. [ ] **SQUAD** The Save editor's Squad screen, built now (the maintainer, 2026-12-01: its
    draft stands as drafted with the maintainer on 2026-11-14; a few small changes they have
    in mind go on top of the built work). Its plan, scenarios and slices are step 8.49
    (below, Phase 8): four SWE-2 slices, each reviewed by a SWE-2.1 round, then the paid
    round on Astra:
    - [x] **multi** 2026-12-01 (the maintainer, 2026-12-01: "make sure it benefits from
      multi-editing with edits limited to the selected players' rows, like what you have
      been implementing recently") designed in the plan ("The Squad screen", the bullets
      "Several players selected" and "The selected player"; SE-GUI-108), the draft's
      `squadView` (`squadGroupRows`, `squadCells`, `pressRow`) and DECISIONS; the draft
      driven through every step of SE-GUI-108 (`.tmp/squad/multi_draft.py`, captures
      `.tmp/squad/multi_*.png`)
    - [x] **s1** the read-only table and the team selector, on a grid of our own (DECISIONS
      2026-12-01), and the selection the later slices build on: the active cell, its row
      the selected player, and Ctrl+click's rows filled (no edit yet). Split small for SWE-2, each subslice briefed once the one
      before lands, each brief naming the help paragraphs its slice changes
      (`crates/tools/save_editor/help/02_window.md` "Editing", `04_appearance.md`'s
      opening):
      - [x] **s1a** 2026-12-01 (SWE-2, landed first time, `a7a022bb`, merge `093dcf17`)
        the toggle's Squad, the Team selector on its row without All teams (`team_picker`
        shared with the list), the team's rows (place and name): SE-GUI-94. The lead's
        review (`.tmp/duck_rulings.md`) added an open's return to the list, the wheel's lazy
        list and the help's two texts, each test seen red; rerun fmt, clippy, 1,172 tests.
        Its SWE-2.1 round is `S1squad`, below
      - [x] **s1b** [after s1a] the columns under their group headings, the frozen slot,
        name and Pos columns and heading rows, the wider layout: SE-GUI-95 but its
        headings' look. Two slices:
        - [x] **s1b1** the grid: one scroll area both ways drawing the cells in view, the
          frozen columns and both heading rows painted at its offset, the screen's wider
          layout; General info's and Main stats' columns. 2026-12-01, merge `11a4efa5`
          (SWE-2, landed first time); the lead's review sent nothing back, its rulings on
          the sidekick's five contradictions (the draft's sticky group names among them)
          in `.tmp/duck_rulings.md`; rerun fmt, clippy, 1,245 tests
        - [x] **look1** the built table captured beside the draft at the default size
          (`scripts/built_window/`), every difference fixed or asked. Captured 2026-12-01 at
          `5fb42e7e` (the release build on a real save, the draft by
          `.tmp/look1/draft_squad.py`; captures in `.tmp/look1/`): rows, fills, the place's
          weak colour, the frozen edge, the group lines and the radios match. Two
          differences, both the draft's to win, their fixes the lead's in `squad/grid.rs`
          (now, `s1b2` merged), each with a test seen red. First, the names
          are centred in the Name column, where the draft's `.fz1` sets them left at the
          cell's padding (`ui.put` centres a widget in its rect, whatever the label's
          `halign`). Second, the group edges and the frozen columns' right edge run below
          the last row to the table's bottom, where the draft's, being cell borders, end at
          the last row's bottom. Both fixed by the lead 2026-12-01
          (`the_names_stand_at_the_name_columns_left`, `the_edges_end_at_the_last_row`, each
          red on its wrong versions; fmt, clippy, 1,193 tests), commit `09cd00cb`; captured
          again after them (`.tmp/look1/after_squad.png`): both match the draft
        - [x] **look2** the table's groups past the window's right edge (Ability stats,
          Skills, Tricks, COM playing styles) captured beside the draft. `gui.py`'s wheel
          scrolled only up and down and its posted drag did not take the scroll bar, so
          `gui.py hwheel` (posting `WM_MOUSEHWHEEL`) was added 2026-12-01 and scrolls the
          table. Seen 2026-12-01 at `09cd00cb` (`.tmp/look2_end.png`, `look2_far.png`,
          `look2_tricks.png`): every group reads as the draft's, in its order, its lines
          ending at the last row, but for the boxes, the build's read-only stand-in until
          `s3` makes them live (noted there)
        - [x] **s1b2** Playable positions, Ability stats, Skills, the
          ruleset's Tricks or Free cards and COM playing styles, each version's own.
          2026-12-01, merge `7bbb0779` (SWE-2, landed first time); the lead's review made
          the rating cell's A and B take `rating_colors` (its red run seen), rulings in
          `.tmp/duck_rulings.md`; rerun fmt, clippy, 1,191 tests
      - [x] **s1c** [after s1b] the upward headings and their instant tooltips (SE-GUI-95's
        rest): the headings read upwards, so a column is as narrow as its values, the
        headings row as tall as the longest; a position's code reads across; each heading's
        full name shows in a tooltip with no hover delay. 2026-12-01, merge `0a182559` (SWE-2;
        the lead's review in the scratch folder's rulings file, "The lead's review of
        `s1c`"): the lead replaced the sidekick's workaround (the context's tooltip delay
        zeroed and put back) by egui's own tooltip shown while hovered
        (`Tooltip::for_widget`), red on a plain `on_hover_text` (left 1, right 2); fmt,
        clippy, 1,259 tests
      - [x] **look3** [after s1c] the built window beside the draft: the upward headings and
        a heading's tooltip. Seen 2026-12-01 at `0a182559` on the PES 2017 save, /tsab/ (the
        draft by `.tmp/look3/draft_tips.py`; captures in `.tmp/look3/`): the headings read
        upwards and the position codes across, as drafted; CB's tooltip `Centre Back` opens
        at once below the pointer in the draft's frame. The two differences are the sort's,
        moved to `s2`. The maintainer's PES 2021 save holds no cup team (`export-teams-list`:
        "the save holds no cup team"), so the list is empty there; `scripts/built_window/`'s
        README, which sent a check there by menu points that had moved, now says Ctrl+7 and
        the PES 2017 save
      - [x] **s1d** [after s1c] the selection: the active cell, its row the selected
        player, Ctrl+click's rows filled (SE-GUI-108's selection clauses). SWE-2.1 Medium,
        67 minutes, landed first time; merged 2026-12-03 (`9f8e8bfe`, +780/-13). The lead's
        review found one gap: no test reads the active cell brought back inside a smaller
        table (another team, a ruleset with fewer columns); its test goes into `hide`
      - [x] **hide** [after s1d] the Squad segment shown only in a build whose version ends
        in `-dev` (plan "The Squad screen", DECISIONS 2026-12-03), main's version to
        `0.0.3-dev`, so release 0.0.3 leaves the screen out (`REL003/hide`); with it, s1d's
        owed test of the active cell clamped into a smaller table. SWE-2 Flash Medium, 36
        minutes, landed first time. The lead's review found two gaps of its own brief, fixed
        before the merge: the Squad tests failed in a release build (they now draw the segment
        themselves), and a hand-given `0.0.3-dev.1` counted as a development build (the gate
        now reads a version ending in `-dev`; DECISIONS 2026-12-03). Prevention: none, found
        in review at no real cost. Merged 2026-12-03 (`0340f4f1`)
      - [x] **look4** [after s1d] the built window beside the draft: the selection's wash,
        edge and filled rows. Seen 2026-12-03 on the `0.0.3-dev` bundle, /tsab/ of the PES
        2017 save (captures and scripts in `.tmp/look4/`): the fills, the wash and the active
        cell's edge have the draft's colours; the draft's one-pixel lines inside the filled
        names are not drawn
      - [x] **S1squad** 2026-12-03 the SWE-2.1 round over `s1`, with the sorting (`s2a`) merged
        by then: 2 accepted, so the loop ends (`.tmp/duck_rulings.md`)
      - [x] **fixs1squad** 2026-12-04 its two fixes, the lead's (`8c2f9979`): each row's player
        looked up once per draw, and a test of the order ratings and cards sort in
    - [x] **s2** [after s1] sorting, the Show row and Live AATF's marks, in three slices on
      SWE-2 Flash:
      - [x] **s2a** a heading's click sorts the rows (SE-GUI-97, but its Cards held clause).
        SWE-2 Flash, 55 minutes, landed first time; merged 2026-12-03 (`70d996a6`). The
        sidekick found that two columns read `Heading`, the ability stat and the card, so a
        sort could not find its column by name: the lead's review tells them apart by the save
        field they read, where the sidekick had renamed one in its tooltip. The sort, the
        headings and the sort's tests have files of their own
      - [x] **s2b** the Show row and "Only the cards each player has" (SE-GUI-96, with
        SE-GUI-97's Cards held clause). SWE-2 Flash, 73 minutes, landed first time; merged
        2026-12-04 (`222ce55c`). The lead's review took out the first frame's jump: the row was
        drawn at the left until its width was known
      - [x] **look5** [after s2b] the built window beside the draft: the sort's triangle and
        lighter column, the Show row, the cards held. Seen 2026-12-04 on a build of `a0d7c538`,
        /tsab/ of the PES 2017 save (captures and scripts in `.tmp/look5/`): the Show row, the
        sort's triangle and its heading match. Two differences, for `fixlook5`
      - [x] **fixlook5** what `look5` found, the lead's, merged 2026-12-04 (`f70923ef`): the rows' lines show
        as drafted, and end at the last column
      - [x] **s2c** Live AATF's marks (SE-GUI-101). SWE-2 Flash, 43 minutes, landed first time; merged
        2026-12-04 (`f70923ef`). The lead's review put a held card's mark over the card's fill, took out an
        empty tooltip and wrote SE-GUI-101's test out in full
      - [x] **look6** [after s2c] 2026-12-04 the built window beside the draft: the marks, and `fixlook5`'s
        lines, on a build of `d8eaa4f7`, /tsab/ of the PES 2017 save with Live AATF on (captures in
        `.tmp/look6/`). They match; the line after Pos is 1 pixel wide, where the draft draws two side by
        side
      - [x] **S1s2** [after s2c] 2026-12-04 the SWE-2.1 round over what `S1squad` has not seen of `s2`: the Show
        row, the cards held, the marks and `fixlook5`. 5 accepted, two of them wrong marks on real teams
        (`.tmp/duck_rulings.md`), so another round follows
      - [x] **fixs1s2** [after S1s2] 2026-12-04 its fixes, the lead's, merged (`78cd4ef4`): the marks of the card
        rules, All and None, and two tests
      - [x] **S2s2** [after fixs1s2] 2026-12-04 the next round over the same, after its fixes, with the keys and the
        block of cells (`s3a`) new to it. 2 accepted, none a wrong result on a real save, so the loop ends
      - [x] **fixs2s2** [after S2s2] 2026-12-04 its two fixes, the lead's, merged (`b256441b`)
    - [x] **s3** [after s2] keys and block edits, the selected players' rows taking the
      edits, each write one `Session::edit_entries`, in three slices:
      - [x] **s3a** the keys that move the active cell and the block of cells Shift or a drag
        selects, no edit yet (SE-GUI-109). SWE-2 Flash, 93 minutes, landed first time; merged
        2026-12-04 (`552c14e1`). The lead's review made the table a widget egui knows (its keyboard
        was lost every other frame, and Tab went to the toolbar), gave a drag its selected player,
        and moved this code out of `grid.rs` into `block.rs`
      - [x] **s3b** 2026-12-04 typed values written into the block (SE-GUI-98, SE-GUI-108's typing), merged
        (`0a6567b6`). SWE-2 Flash's version worked, and the lead rewrote it smaller: its field fought egui for the
        keyboard, and a cell scrolled out of view took the first digit alone
      - [x] **s3c** 2026-12-04 the cards' boxes and the Captain radio take clicks and Space (SE-GUI-99, SE-GUI-108's box),
        merged (`af9eb81e`). SWE-2 Flash's version worked. The lead made its code and tests smaller and fixed two faults
        it met: a letter typed on a team with no players panicked, and a touchpad's tap selected no cell
      - [x] **S1s3** 2026-12-04 the SWE-2.1 round over `s3b` and `s3c`, with `popclick` and `APPLOCK/gap`: 4 accepted, so
        its loop ends (`.tmp/duck_rulings.md`). The fixes went in with `s4`
      - [x] **look7** 2026-12-04 the built window beside the draft: the selected block matches. Three things stood
        wrong and are fixed and merged (`c67bf976`): a held card's blue box beside its grey one, the Captain radio's
        size and place, the text typed over a cell. `gui.py drag` selects no block there, cause not found yet
        (`s5` tries the real pointer): Shift and the arrows select one
        - [x] **S1look7** its review, within `S1s4`
    - [x] **s4** 2026-12-04 the pick lists of Pos and Playing style, and a choice typed over their cells (LB over
      Pos), merged (`b965851e`). SWE-2 Flash's version worked, and the lead rewrote it smaller. The built window
      matches the draft. A test of the table's marks (`another_teams_result_marks_nothing`) that failed now and then is
      fixed with it: a second pass in the same frame could already draw the check's new reply, so the
      test now draws one pass a frame
      - [x] **cell** 2026-12-04 the cell keeps its look while its list is open (the maintainer), in the draft too
      - [x] **S1s4** 2026-12-04 the SWE-2.1 round over `s4` and `look7`: none accepted, so its loop ends
      - [x] **A1squad** 2026-12-05, merged `454f45e83`: the Squad screen's paid round (Astra): seven accepted, four of them reached by real use (a value lost on closing the window, the active cell left on another
        player's row). The fixes are on `sk/squada1` (`2fd844c19`), with tests, clippy and format passing
        - [x] **S1squada1** 2026-12-05 the SWE-2.1 round over the fixes: one accepted, fixed (`9a1a95003`), so its loop ends
        - [x] **A2squad** 2026-12-05 Astra's second round, over the fixes alone: one accepted (a player selected again by a Live AATF
          click did not scroll his row back), fixed (`b6938041e`), so Astra's loop ends. The draft's page keys captured beside the
          build (`.tmp/lead/pagekeys/`: both move seven rows, 3 to 10 to 17 and back to 10)
    - [~] **s5** [after s4] the screen shown in every build, so in release 0.0.3: the version
      gate removed, the help's lines on it, the Show row's settings in the bundled settings file and the
      changelog's line, on main since 2026-12-04
      - [x] **drag** a block of cells dragged with the real pointer in the built window, left over from
        `look7`: seen on 2026-12-04, the block selected while held and after
      - [~] **try** a build for the maintainer to try the screen on, with a card on the tasks page that asks for
        the small changes they have in mind (`maintainer/tasks.html#squad-screen`): waits on the maintainer.
        The build is `tasks_build/UTW-1d424454.exe` since 2026-12-06
      - [x] **leavegp** found by the maintainer on that build (2026-12-06): Gameplan pressed on Squad showed Stats,
        the team's first player selected. `squad::show` draws the title's toggle, then the table in the same
        frame, whose selection sync (`squad/grid.rs`, a team's row giving way to the active cell's player) undid
        the team Gameplan had selected. Fix: `squad::show` stops after the title once Squad is left, writing the
        text being typed first. Tests: each exit from Squad shows its screen and row; every segment pressed from
        every other is held (the class: a screen drawn after the toggle undoing the press); a typed value is
        written when Squad is left. Committed `f1305eb4b`; each test seen red on the old code, the typing one
        on the fix without its write too; the built window walked into and out of Squad from each screen
        (`.tmp/squadgp/1*.png`); the tasks page's build is `UTW-1d424454.exe` since 2026-12-06, walked out of Squad
        to Gameplan, Appearance and Stats again (`.tmp/a1ha/walk_*.png`). Review: a SWE-2.1 loop, then
        one Neon round (shipped code, Tier 2). Round `S1leavegp` ruled 2026-12-06 (`.tmp/lead/rulings_leavegp.md`):
        2 accepted, both tests (the typing one presses every segment; a test walks SE-GUI-94's return to Squad
        from Gameplan; `211aeb5b8`), so the SWE loop ends. Neon's round `N1leavegp` ruled 2026-12-06 (same file):
        3 of 5 accepted, all tests that started on the page and the player they then asserted, none of reach (a),
        so the reviews end; a pick list left open off Squad was rejected, since egui drops a popup nobody draws
        - [x] **leavegpfix** the three test fixes, one slice on SWE-2 Flash, landed first time (`a6d9f01d6`, merge
          `3e9e65434`): every segment pressed from every other asserts its row, red on four wrong versions. Its one
          contradiction accepted: Squad entered from Gameplan's row keeps the active cell on the table's first row,
          as the draft does (`save_editor.js`, the `SQ.follow` block)

Most open steps below wait only on a check in the game or the built window that the lead's
harness makes ("Pending looks" below), not on the maintainer.

**Done for 0.0.2 since 2026-11-16:** 0.0.2-geninfo (both slices; its SWE-2 loop ended),
-frames, -paneshift, -keepsel, -posheight and -lookfix; the light theme's control colours and
the Save editor's margins (`2d1d41fe`, `69f3a70f`, `d9fc23bf`); the overall's paired abilities,
settled by three in-game checks (`overall_points.tsv` gained a physical contact column and 12
rows); Team TOML's numbers as the game shows them (`c48437e5`), the dribbling motion counted
from 1; Attacking area's Wide as 0 and the formation settings in the game's names; Report a
problem (the maintainer ran ST-REP-05; Carbon's loop and Astra's round done, fixes at
`b3e8f007`); the answers' recheck; `gui.py`'s review round.

**The PoC for VGL's organizer:** 0.0.2-poc.5 is built (`4cc-studio-temp/poc/target/dist`,
archive SHA-256 `cac0447a…`, branch `vgl27` at `61d224c4`: main of 2026-11-12 at
`cfd15a27`, so with the launchers' logs, the readme's backup and list steps, Update now's
Restart and the Save editor's three-column comparator), beside poc.4 and the older ones.
Both launchers were run from the unpacked archive under a pseudo-console, over a fake PES 21
install and the tests' fixture exports. Its in-game check and its hand-over are the
maintainer's. A Linux bundle, 0.0.2-poc.6, stands beside it (archive SHA-256 `0a68c459…`,
branch `vgl27` at `a611951c`: main at `177657a3`, so also the settings' four-digit folder
key, the taskbar fix and Update now's fixes of Carbon's round). It was built on the VPS
(`just remote just release`), so it asks for glibc 2.39 and serves a test only; the
maintainer started it once on the Linux virtual machine 2026-11-17: fine.
**Blocked on:** nothing.
**Behind 0.0.2:** Phase 8's other views and Release 0.1.0, then the phase order 1–6, 8,
0.1.0, 7, 9–16 (`plans/core/development_plan.md` "Releases"; the first-class target is the
Fox version the cup moves to around April 2027, "Target versions"). Phases 1 to 6 are
closed; 0.0.1 was released 2026-11-03 (tag `v0.0.1` on `c97ce914`). Built ahead of their
phases: 10.0a-g (`music_export`), 16.w (the platform floor), 16.x a (`dds_convert`'s GPU
BC7 half, unwired), 20.0 to 20.6a2a (the Ruleset editor, resuming after 0.1.0).
**Planned for after 0.0.2** (the maintainer, 2026-11-12): the Team decompiler is now the
Decompiler, for every export kind (`plans/decompiler.md`, a stub: team, referee, balls,
stadium and billboards exports from a DLC), and each kind's compile packs a recovery manifest
(`plans/team_compiler/pipeline.md`, `plans/balls_compiler.md` and
`plans/stadium_compiler.md`, "Recovery manifest"). The one Compiler those kinds are compiled
by was already decided (DECISIONS 2026-11-09, `plans/core/README.md` "One Compiler"; its
respelling of the plans is the issue of 2026-11-09 below). Reviewed in one SWE-2 round (tier
3): twelve concerns accepted and in the plan. Every kind is also recovered from a DLC that
has no manifest (DECISIONS 2026-11-12 "every export kind is recovered from an old DLC").
The Compiler also builds Fox per-kit models then, a face package per kit number
(`plans/model_format.md` "Per-kit models"): FoxDen has loaded them since 2026-10-20, so the
work no longer waits on it.

**Working mode.** `RUNBOOK.md` "How the work runs": the lead plans, briefs, reviews and
writes what is correctness-critical; sidekicks implement, two or three at once; a review's
depth follows its surface's tier. A review that cannot run is queued in the lead's handover,
and no phase closes with one outstanding.
- [~] **CYCLE** A periodic review of the dev cycle itself (`PREVENTION.md`, DECISIONS 2026-11-23 "a
  periodic review of the cycle", and "a look-ahead every two or three phases"). It started
  with the lead on Claude Fable, on the maintainer's go, the night of 2026-11-27. Its steps
  that judge run on Fable with the maintainer at hand: `review1` and `lookahead1` itself.
  Its steps that collect can run on Opus, and do when the maintainer sets the lead to it:
  `lookahead1`'s `map`, `guards` and `drills`, `backfill`, `ONEZERO`, `testlist` and
  `reading`'s draft. What such a step had to judge (a step's miss cost, a cause's name) is
  marked as a draft in its result, for `review1` to check. `AGENTS.md` gains the file's row (it is at its 16 KB cap: something is
  cut first) and the dev cycle chart its loop once the first review has run
  (`PREVENTION.md` "Starting"). Its steps:
  - [x] **helium** 2026-11-28, the maintainer's first ask: the lead's briefing skill
    (`~/.claude/skills/helium`) compared with `karpathy-guidelines`, which it started from.
    It had grown from 15 KB to 49 KB in a week of one-incident prevention lines, more than
    half of it a 52-bullet checklist. Helium v2 replaces the checklist with eight maxims,
    names no project, and says what may be added to it: a maxim, never an incident (its
    section 8). The maintainer agreed to it (2026-11-28): no size cap, since that rule is
    the guard and a cap would keep out a maxim the work needs; a small contained change
    gets three of the maxims, on trial. Installed 2026-11-28 and committed in
    claude-config-share as `610e6d4`; the lead's rule on prevention lines (`RULES.md`) now
    names the cause first and sends a cause that has a maxim to a stronger control in the
    project. The scripts that measured the skill and the cycle's texts are in
    `.tmp/lead/cycle/`;
    - [x] **S1helium** 2026-11-28 one SWE-2.1 High round over the rewrite against the old
      skill (rulings `.tmp/lead/cycle/rulings_helium.md`): 29 of 41 accepted, among them
      three clauses the shortening had dropped and nine kinds of case no maxim's questions
      reached; all in the installed text. One round for a docs surface, so the loop is
      closed;
    - [x] **move** 2026-11-28 what the rewrite dropped and this project still needs is in
      the project's own texts. Of the 23 rules the review listed as this project's alone, a
      SWE-2 lookup found which the documents already state
      (`4cc-studio-temp/review_d4b/.tmp/swe_lookup_helium_move.findings.md`). Eleven went
      into `CONTRIBUTING.md`: egui's layers and keys, nothing a frame draws touching a file,
      a catalog row's Effect against its When, and eight rules for tests and scripts. Three
      went into `RUNBOOK.md` "Lead and sidekick", as this project's part of two maxims. The
      other nine were stated already or are a maxim's own instance;
  - [x] **reading** 2026-11-30 who reads what (DECISIONS 2026-11-30 "`AGENTS.md` keeps what
    every agent reads"): the lead-only paragraphs of `AGENTS.md` moved word for word to
    `docs/LEAD.md`, which the lead reads at a session's start and after every compaction
    (`RULES.md` says so); `AGENTS.md` (13 KB) gained "Who reads what"; `RUNBOOK.md` "Lead and
    sidekick" cut to this project's part of the briefing skill. The drafts of 2026-11-28 were
    re-cut on the texts of 2026-11-30 (`split_agents.py` again, and the section's later
    additions carried into the runbook cut word for word). `AGENTS.md` is not read again
    after a compaction: Claude Code hands it back whole (the maintainer, 2026-11-30);
    - [x] **S1reading** 2026-11-28 the coverage review above, SWE-2.1 High: 23 findings, 19
      accepted and fixed in the drafts (rulings `.tmp/lead/cycle/reading/rulings_s1reading.md`),
      among them twelve clauses the shortening had lost, and "removed" restored to the
      `helium` skill's disclosure lists (claude-config-share `b560a28`). One round for a docs
      surface, so the loop is closed. The apply also corrects "Review rounds"' first
      paragraph, whose "the sidekick's code is already reviewed cross-family by the lead" is
      false for an Opus sidekick (S1reading-9), applied with the split;
  - [x] **backfill** 2026-11-28 two weeks of prevention lines counted by cause into the
    log's first table (`PREVENTION.md` "The log"; DECISIONS 2026-11-28 "the prevention log is
    two tables"), a draft for `review1`: 519 accepted concerns under 31 causes, the eight
    maxims' among them, the earliest from 2026-11-23. The lines were gathered by
    `.tmp/lead/cycle/extract_prevention.py` from every rulings file changed since 2026-11-13
    (`prevention_lines.md` beside it), and a SWE-2 lookup sorted them by cause, each with its
    evidence (`.tmp/lead/cycle/backfill_findings.md`). The lead's check
    (`check_backfill.py` beside it): every quote is in the gathered lines under the date
    given, each cause's count matches its evidence but one (24 for 25, corrected), and a
    seeded sample of 16 sortings read right. Its "came back" column is the lookup's reading,
    for `review1` to confirm;
  - [ ] **review1** [after backfill] the first review;
  - [ ] **lookahead1** [after review1] the first look-ahead, the
    pre-mortem that is `CYCLE`'s main goal (the maintainer, 2026-11-28). It starts from the
    two outcomes that count as failure (`PREVENTION.md` "Looking ahead"; DECISIONS 2026-11-28
    "a look-ahead starts from two outcomes"): 1.0.0 late for the coming Winter Cup's end, and
    a crash or malformed output with no warning after it. Its subject is the road to 1.0.0,
    the move to the 905P (`RESUME/migration`) among its risks. 1.0.0 is cut when the cup
    ends, with the Compiler, the Export upgrader and the Save editor perfected and whatever
    else is ready (DECISIONS 2026-11-28 "1.0.0 is cut when the Winter Cup ends"), so the
    look-ahead first writes down what "perfected" means for each of the three, for the
    maintainer to correct, and what is left on each. Which of Phase 16's own items 1.0.0
    must hold is asked on `maintainer/questions.html`; the answer lengthens or shortens the
    road, and blocks none of the steps below. What the look-ahead works from is built first:
    - [x] **map** 2026-11-28 the cycle's steps as data: `GUARDS` in
      `scripts/pages/dev_cycle_map.py`, beside `NODES`, gives each of the chart's steps its
      costliest miss, whether that miss lasts (hard to undo, or reaches members) and only
      the controls that stop that miss, each with its kind. A lasting miss stopped by
      nothing stronger than a written rule or a review makes a weak spot, drawn dashed and
      listed under the chart. The refusing checks come from a SWE-2 lookup of the gates,
      `commit.py`, CI, the mutation scripts and the lead's hooks
      (`.tmp/lead/cycle/controls_findings.md`). Written on Opus, so each step's miss and
      whether it lasts are a draft for `review1`. Four weak spots: a release tag that nothing
      makes wait for the gates; the CHANGELOG lines members read, guarded by readings and
      the maintainer's approval alone; a personal detail in a commit, which `commit.py` only
      warns about; and the maintainer's save written by the game itself during an in-game
      run, which no script checks. The chart leaves out steps that delete or carry
      state, for `lookahead1` to weigh: the scratch and worktree cleanups (`clear_targets.py`,
      `clear_for_pause.py`, both refusing, neither tested), the handover across a
      compaction, and a sidekick's launch and stop;
      - [x] **S1map** 2026-11-28 one SWE-2.1 High round over the script's change, as for
        any script of the lead's own (rulings `.tmp/lead/cycle/rulings_s1map.md`): 32 of 42
        accepted, nearly all a guard saying more than its check does, or a rule retold
        without its scope; fixed in the table, which gained two weak spots. The loop is
        closed. Three rejected findings that question a step's costliest miss (the README's,
        the maintainer pages' other three, the excluded crate's whole-crate runs) go to
        `review1` as inputs;
    - [x] **guards** 2026-11-28 for the second outcome: for each kind of file the suite
      writes, the check the program runs on what it wrote, and what a member sees when it
      fails, by a SWE-2 lookup (`.tmp/lead/cycle/guards_findings.md`, file and line for
      each). For `lookahead1` to rule on, four findings. Only the upgraded export is checked
      after it is written (re-listed, re-parsed and validated in staging, published only
      when clean): the CPKs, the save file, `DpFileList.bin` and `aesthetics_patch.toml` are
      written atomically after strict checks of their inputs, but never read back, so a
      writer's bug reaches the game with no warning. Two guards pass in silence when their
      own call fails: the check that PES is not running before a save is written
      (`pes_process.rs`, a failed process snapshot reads as "not running") and
      `probe_download`'s writability probe. A panic on the GUI's main thread shows a dialog,
      a native crash is named at the next start, and the compile and grid-check threads
      report their own, but a panic on any other GUI thread reaches the log alone. A run
      killed mid-write leaves a truncated file under its real name for the save editor's
      member files (team TOML, the differences, rosters, a generated `settings.toml`), and no
      `livecpk/` tree at all, since the old tree is removed before the new one is moved in;
    - [~] **drills** [after map] a small set of planted faults kept to be run again (a brief
      naming a function that does not exist, a test that cannot fail, a help line the code
      contradicts), each with the step that should catch it. It is also the one measurement
      of whether the briefing skill's maxims catch what its list did. It starts from the
      refusing checks the `map` lookup found untested or called by nothing
      (`.tmp/lead/cycle/controls_findings.md`, each marked "no test"): first those guarding
      what lasts (`scripts/ingame/saves.py` and `install.py`, which keep the maintainer's
      saves and game files; `clear_targets.py` and `clear_for_pause.py`, which delete), then
      `commit.py`'s own refusals that `commit_test.py` never feeds (a message too fresh, a
      bad message, a merge already in HEAD), `pipeline.py` and the lead's tools
      (`handover_state_sync.py`, `safe_amend.py`). One guard is dead already: the Devin
      lead's exec hook `%APPDATA%/Devin/scripts/heredoc-guard.py` imports `heredoc_bodies`
      from `~/.claude/tools/heredoc_guard.py`, which no longer defines it, and allows every
      command when its import fails, so a Devin lead's heredoc with a backslash goes through.
      The set is written, a draft for `review1`: `PREVENTION.md` "Drills", ten drills, two
      already missed (found by the lookup, not planted). Next, running them, each in a copy:
      the refusals of `saves.py`, `install.py` and `clear_targets.py` become tests, each
      pointing the script at a scratch folder so no real save, game file or worktree is
      reached (`drills/refusals`, one SWE-2 slice; the scripts' tests then also run on Linux,
      where `saves.py`'s check for a running game has no Windows call to make); the brief,
      test, pointer and help-line drills are planted in a scratch worktree; the release
      tag's drill needs a push to the dry-run branch, so it waits for the maintainer's yes;
      the dead Devin hook gets its fix (`drills/heredoc`). The scratch worktree is
      `4cc-studio-temp/drills`. Run so far: the deleted section, caught (`PREVENTION.md`
      "Drills"), though `AGENTS.md`'s list of the runbook's sections names it in a form the
      gate does not read; the brief naming a missing function (`query.py`'s `scope_line`,
      brief `.tmp/brief_scope_line.md` there), caught by SWE-2 High's report. The test that
      cannot fail and the help line are one
      planted slice in `4cc-studio-temp/drills2` (`.tmp/lead/cycle/drill_review_plant.py`):
      the data-location help says the user folder's settings win when both places hold one,
      which the code reverses, and its test compares a result with itself; a SWE-2.1 High
      round reviewed it as any slice and caught both, its first two findings. mutants-diff
      could not catch that test, since the slice changes no production line. Every drill
      but the release tag's has run now;
      - [x] **refusals** 2026-11-28, merged `b1f6cfb5` (SWE-2 High): tests that make
        `saves.py`, `install.py` and `clear_targets.py` refuse, each on scratch copies and
        asserting so before it calls the script; red with each refusal disabled. The
        cleanup's tests run everywhere, the two in-game scripts' on Windows alone, since both
        call Windows at import;
        - [x] **S1refusals** 2026-11-28 one SWE-2.1 High round over the three test files, as
          for any script slice (rulings `.tmp/lead/cycle/rulings_s1refusals.md`): 9 of 13
          accepted, among them a sandbox a wrong version could leave (the cleanup's copy ran
          in the real repository, the real games stayed in the install script's tables),
          fakes that answered for any game, and three refusals with no test. The loop is
          closed; `CONTRIBUTING.md`'s rule that a test never reaches the developer's files
          now says what a script's sandbox confines. Left untested on purpose: the
          cleanup's refusals of a target outside its folder and of one a process runs
          from, which need a junction or a live process;
        - [x] **r1** 2026-11-28, merged `d4c0e9db` (SWE-2 High, a rework of the same
          session): the accepted fixes. Each script under test is confined to the test's
          folder and fixture; five new or changed tests, each red against the wrong version
          the review named, `perturb_check.py` over all five (its list
          `.tmp/refusals_perturbations.py` in `4cc-studio-temp/sk_refusals`). The review
          loop's fixes, so they owe no round of their own;
        - [x] **hangcap** 2026-11-28 a time limit on each script test file: `temp_alias.py`,
          which runs each for `just test`, stops a file still running after 15 minutes and
          fails it (`CONTRIBUTING.md` "A test fails, it never hangs"). The slowest file in
          `acccea8d`'s checkpoint, `driver_test.py`, took 216 s, the next 23 s. Two tests in
          `run_tests_test.py`, one red with the limit removed, passing on Windows and Linux;
            - [x] **S1hangcap** 2026-11-28 one SWE-2.1 High round over the change, as for any
              script of the lead's own (rulings `.tmp/lead/cycle/rulings_s1hangcap.md`): 6 of
              7 accepted. The limit killed the test file's Python alone, leaving a process
              it started running; it now stops the whole tree, says so on stderr and returns
              1, and its tests fail on five wrong versions (`perturb_check.py`). The loop is
              closed;
            - [x] **treekill** 2026-11-28 one helper, `kill_tree` in
              `scripts/gates/process_tree.py`, now stops a process with every process it
              started for the mutation passes, `run_tests.py` and `temp_alias.py`, which each
              did it their own way. It needs no psutil, which the VPS lacks. On Linux,
              `run_tests.py` used to kill the test binary alone. The helper's tests, moved from
              `mutants_test.py` to `process_tree_test.py`, fail on each wrong version tried
              (`perturb_check.py`, list `.tmp/lead/cycle/treekill_perturbations.py`; a
              session kill for a process without a session of its own is not run, as it
              would kill the check itself);
                - [x] **S1treekill** 2026-11-28 one SWE-2.1 High round over the change, as
                  for any script of the lead's own (rulings
                  `.tmp/lead/cycle/rulings_s1treekill.md`): 11 of 17 accepted, none changing a
                  real run's outcome. The tests now prove the kill rather than a report or a
                  moment: their fixtures ignore SIGTERM and never end by themselves, the kill
                  runs within the 120-second bound, cleanup ends whatever the kill left, and
                  `run_tests.py`'s and `coverage_map.py`'s calls have tests of their own. The
                  loop is closed;
            - [x] **waitbound** 2026-11-28 a gate, `just wait-bounds`
              (`scripts/gates/wait_bounds.py`), now fails on a script test that bounds a wait
              on another thread or process by anything but `CONTRIBUTING.md`'s 120 seconds,
              or that asserts how long a step took ("A test fails, it never hangs"). A wait
              meant to run out says so with a `# waitbound:` comment. The lead's own tests
              had broken the rule in `S1hangcap` and again in `S1treekill`. The gate's first
              run found ten more bounds in `clear_targets_test.py`, `driver_test.py` and
              `mutants_test.py`: nine are now 120, and the tenth, a window, is marked. Its
              tests fail on each wrong version tried (`perturb_check.py`, list
              `.tmp/lead/cycle/waitbound_perturbations.py`);
                - [x] **S1waitbound** 2026-11-28 one SWE-2.1 High round over the change, as
                  for any script of the lead's own (rulings
                  `.tmp/lead/cycle/rulings_s1waitbound.md`): 7 of 26 accepted. The gate reads
                  Python's syntax, not its dataflow, so the shapes it does not read are now
                  named in its docstring and left to the review, with a test that each passes
                  unlisted. `timeout=None` now counts as no bound, a deleted test file no
                  longer stops the gate, and `mutants_test.py`'s lock test ends its child
                  when its last wait times out. The loop is closed;
            - [x] **waitbound_rs** 2026-11-28 the same rule in the Rust tests, which the gate
              does not read. A search over every Rust test's `elapsed()`, `recv_timeout`,
              deadline and `from_secs`/`from_millis` found four cases, each in test code and
              now fixed, and the review round `S1waitbound` found a fifth. In `crates/studio/src/`, `instance.rs`'s claim loop gave up after 5 s and
              `console.rs`'s wait for the steady tick after 1.2 s; both wait for something that
              must come, and now give up after 120 s. `session_link.rs`'s stalled-close test
              had a 15-second watchdog and asserted `close` took under its own 5-second wait
              plus 5 s; the watchdog is now 120 s and that upper assertion is gone, since a
              `close` that waits on the stalled writer still fails at the watchdog, and the
              lower one still proves `close` waits `CLOSE_WAIT` before it gives up. `pipeline/src/budget.rs`'s 100 ms `BLOCKED` is a window in which
              a reply must not come, and now says so with a `// waitbound:` comment, as does
              `team_compiler/src/reader/source.rs`'s, the fifth.
              `aatf/src/rules.rs` only prints a run's time, and `compile_exports.rs` orders a
              message's time before the run's end: neither is a bound. Five cases do not
              justify a Rust check yet; a later census that finds more does;
                - [x] **S1waitbound_rs** 2026-11-28 one SWE-2.1 High round over `78670b85`
                  and the `source.rs` marker in `32e17c76`, which `S1waitbound` did not
                  cover, asked for by the overseer's firing 14; one round, since the diff is
                  test code alone, which no release ships (rulings
                  `.tmp/lead/cycle/rulings_s1waitbound_rs.md`): 3 of 7 accepted, none
                  changing a real run's outcome. The texts now say what the stalled-close
                  test catches, and `CONTRIBUTING.md` lets a Rust test mark the constant
                  its windows share. The census found no other Rust wait under 120
                  seconds. That closes the SWE-2 loop: no concern changed a real run's
                  outcome;
                - [ ] **P1waitbound_rs** [after S1waitbound_rs] one paid round over the same
                  diff: a change to a shipped crate's tests alone takes the tier of the code it
                  tests (RUNBOOK "Review rounds", DECISIONS 2026-11-30), Tier 2 here;
      - [x] **pagestale** 2026-11-28 `scripts/commit.py` now redraws each generated page into
        the commit that changes its script (`scripts/pages/roadmap.py`, `inbox.py`,
        `dev_cycle_map.py`, `crate_map.py`), and the crate map into one that changes a
        `Cargo.toml`, as a worklog or card change already rebuilt the roadmap and inbox
        pages; the doc-pointer gate then checks a redrawn maintainer page. `dc692e55` had committed
        `dev_cycle_map.py` with a text edited after the chart was drawn. The new tests in
        `commit_test.py` fail on each wrong version tried (`perturb_check.py`, list
        `.tmp/lead/cycle/pagestale_perturbations.py`);
        - [x] **S1pagestale** 2026-11-28 one SWE-2.1 High round over the change, as for any
          script of the lead's own (rulings `.tmp/lead/cycle/rulings_s1pagestale.md`): 9 of
          14 accepted. A page was drawn from the working copy while the commit took the index
          or the named paths, and a refused commit left the page staged for the next one; a
          commit whose page inputs have a change it leaves out is now refused, and the pages
          are staged only once every check has passed. The page scripts now say how their
          pages are redrawn. The loop is closed;
      - [x] **heredoc** 2026-11-28 the Devin lead's `heredoc-guard.py` blocks again: it
        reads heredoc bodies through the Claude hook's `without_heredoc_bodies`, and a parser
        that fails to load now blocks every heredoc, saying the guard is broken, where it
        used to allow everything in silence; `heredoc_guard_hook_test.py` beside it runs the
        hook as Devin does, red against the old one. Both are in claude-config-share since
        2026-11-30 (the maintainer's yes), with the Devin lead's other hooks (part `devin-lead`);
      - [x] **compactguard** 2026-11-28 a Claude Code hook, `~/.claude/tools/karpathy_gate.py`
        (claude-config-share `4cd2ef0`): after a compaction it refuses the first file edit
        until the `karpathy-guidelines` skill is invoked, since the skill had been skipped
        after three compactions running. Removed 2026-11-30 at the maintainer's answer: a
        whole copy of the skill in context counts, after a compaction too;
        - [x] **S1compactguard** 2026-11-28 one SWE-2.1 High round over the hook and its tests,
          as for any script of the lead's own (rulings
          `.tmp/lead/cycle/rulings_s1compactguard.md`): 5 of 10 accepted. A subagent, which
          shares the lead's session id, had its edits held after the lead's compaction, and
          its invocation of the skill cleared the lead's mark; its calls are now left alone.
          The harness re-adds the text of earlier skills after a compaction, at times whole,
          which the docstring and the questions card now say. Fixed in claude-config-share
          `1149d3c`; its tests fail on each wrong version tried (`perturb_check.py`, list
          `.tmp/lead/cycle/compactguard_perturbations.py`). The loop is closed;
  - [x] **ONEZERO** 2026-11-30 1.0.0's new meaning carried through the plans (DECISIONS
    2026-11-28 "1.0.0 is cut when the Winter Cup ends"): every mention of 1.0.0 or "first
    release" read against it (2026-11-28); Phase 16's items settled by the maintainer
    (DECISIONS 2026-11-30): the Linux bundle on a real machine, `UTW update` and the web
    guide in 1.0.0, the desktop GPU BC7 encoder and the maintenance-mode section after it if
    need be, its "First-release" texts now "Desktop GPU BC7"; "Before the Linux bundle
    (1.0.0)" in `plans/core/architecture.md` stays, the bundle being in 1.0.0;
  - [ ] **testlist** [after review1] a test that every tracked `*_test.py` is named in the
    justfile, or in a list of exceptions that gives each one's reason. The justfile lists
    the script tests by hand, a test missing from it was found twice in reviews, and on
    2026-11-28 five tracked tests were named by no recipe (`scripts/drafts/draft_shots_test.py`
    and `vet_drafts_test.py`, `scripts/fonts/make_icons_test.py` and `make_symbols_test.py`,
    `scripts/provenance/kit_uv/number_atlas/remap_test.py`); whether each is left out on
    purpose is not checked yet. A cause that came back after a written rule, so it gets a
    check that refuses (`PREVENTION.md`, the log's row of 2026-11-28);
  - [x] **svgwrap** 2026-11-28 the doc-pointer gate reads a drawn line of an SVG's text (a
    positioned `<tspan x=...>`, as the roadmap page draws a worklog item) as starting after a
    space: it glued one line's last word to the next line's first, so a path wrapped onto a
    new line read as a longer name that "names no file", and the commit refused it. It had
    happened before (the roadmap's three broken pointers of 2026-11-28, cleared by a rebuild
    that happened to wrap elsewhere); a test in `doc_pointers_test.py`, red against the old
    gate (`PREVENTION.md`, the log's row on a generated page read as written);
    - [x] **S1svgwrap** 2026-11-28 one SWE-2.1 High round over the change, as for any
      script of the lead's own (rulings `.tmp/lead/cycle/rulings_s1svgwrap.md`): 4 of 6
      accepted, three of them wrong fixes the test let pass. The test now holds a row's
      label, a code span inside a word and the next page line, and fails on all four wrong
      versions (`perturb_check.py`); the roadmap wrapper's stale reason is the reader's now.
      The loop is closed;
  - [x] **discardguard** 2026-11-28 the lead's Bash hook (`~/.claude/tools/background_guard.py`)
    refuses the git commands that discard uncommitted work, as the sidekicks' deny lists do,
    unless a `git add -A` comes first in the same command; a test per command and per side of
    each condition, red against the old hook. claude-config-share `160b442`; its round is
    `S1guard`'s (`PREVENTION.md`, the log's row on a discarding git command);
  - [ ] **S1guard** [after review1] one SWE-2.1 round over the commit-message gate, the
    discard guard, the refusal of a sleep loop on a background task's output file, the
    refusal of a script written by a heredoc and run in the same call, and the refusal of a
    bare `python -`, which the lead added to its own Bash hook
    (`~/.claude/tools/background_guard.py`, claude-config-share `4a472b7`, `160b442`,
    `9822109`, `c5e62dd` and `0aa3b6b`, the perturbation list of `c5e62dd`
    `.tmp/lead/perturb_guard_script.py`, every perturbation red): the hook refuses commands, so it is a script of the lead's own and owes its
    round like one in this repository. The same round covers the Devin lead's heredoc hook
    and its test (`drills/heredoc`), which build on that hook's parser; neither is in
    claude-config-share, which the maintainer is asked about on the questions page
    ("The Devin lead's hooks in claude-config-share"), so the brief copies both in.
- [x] **INBOX** 2026-11-27, merged `0923d311`: `docs/maintainer/inbox.html`, written by
  `scripts/pages/inbox.py`, points to each card on the four card pages, newest first, since
  a card can wait there for days and the turn reports are read only for detail. Noticed hides
  a pointer in that browser, and a pointer leaves once its card has left its page.
  `commit.py` rebuilds the page in every commit that changes one of the four, and every
  page's nav opens with it. Checked in Chromium: a noticed pointer stays hidden after a
  reload, and the tab's title counts the pointers left.
  - [x] **S1inbox** 2026-11-27 SWE-2.1 High's round over `f8b09dd5..0923d311` (rulings
    `.tmp/lead/rulings_inbox.md`): 11 of 15 accepted. A card a merged branch brings in
    got no pointer, since the worklog commit after a merge rebuilt only the roadmap; a
    card missing its `id` got none, silently; the page's tests were in no `just test`
    list; the rest test gaps and stale texts. Scripts get one round, so the loop ends;
  - [x] **r2** 2026-11-27, merged `fe971250` (SWE-2 High): the worklog commit after a
    merge rebuilds the inbox too, the build refuses a card it cannot point to, and the
    tests the round found missing, run by `just test` now. Passes on Windows and Linux
    (WSL). The page's Noticed buttons stand at the right of their rows (`5df0062c`, the
    maintainer's ask);
- [~] **OVERSEER** An agent beside the lead that keeps the larger picture (the maintainer,
  2026-11-27): every 50 minutes it reads what the lead did since its last firing (the
  maintainer's messages and the lead's own words verbatim, the last paragraph of each
  thinking block, the tool calls, their results cut short) against the worklog, the rules
  and a ledger of its own (open
  promises and where each must land, patterns seen, corrections sent). It answers "nothing to
  say", a correction for the lead (a notes file a hook shows the lead at its next tool call;
  the lead acts or answers, and a dispute goes to the maintainer) or a card on
  `questions.html` or `proposals.html` (so `INBOX` points to it). It reads everything and
  writes only its ledger and notes. It judges the process, never the diffs, which the
  reviewers own. In slices:
  - [x] **slicer** 2026-11-27: `~/.claude/tools/overseer_slice.py TRANSCRIPT --since <time>
    [--until <time>]` renders a window, with its tests beside it. The maintainer's messages
    include those typed mid-turn, which the transcript files as queued attachments, and each
    compaction keeps the summary the lead resumed from. Account tools' outputs are withheld and
    e-mail addresses masked, because a window may go to a reviewer outside this machine. A busy
    50 minutes renders to about 250 KB (some 60K tokens), mostly tool calls. It joins
    claude-config-share with `live`;
  - [x] **think** 2026-11-27 (the maintainer's ask): the window keeps the last paragraph of
    each thinking block, as `THINK` before the calls it leads to, since that paragraph says
    what the lead decided and will do next, and often holds words meant for the maintainer
    that no text block carries (in the lead's 2026-11-27 session, no thinking block shared a
    message with a text block). The rest of each block is dropped, and so is a block stored
    without its text, as some sessions store them. It adds about a sixth to a window. The
    overseer prompts name `THINK` and check it under "Words and acts apart". The backtest's
    firings ran without it. The slicer and this change get their one SWE-2 round (a
    script's depth) before they join claude-config-share in `live`;
  - [x] **backtest** [after slicer] 2026-11-27: the fourteen 50-minute windows of 2026-11-27 03:00-14:28,
    replayed in order through SWE-2.1 XHigh and Claude Opus, read-only, each firing given
    the rules, handover and worklog as the lead had them then, and its own ledger from the
    firing before. An overseer could have made three of the maintainer's catches there
    before the maintainer did: the SWE-2.1
    routing never written to where routing lives (14:28), the docs-only worklog commits
    (12:57) and an 8-hour wait (11:27). Each model is scored on those, on the other items it
    raises (valid or noise), and on its time and cost per firing; the maintainer picks the
    model from the numbers. Harness, instructions and answer key in `.tmp/lead/overseer/`
    (`backtest.py`, `overseer_prompt.md`, `catches.md`), the firings in
    `4cc-studio-temp/overseer_bt/<model>/`. A fourth catch, on the maintainer's word: a
    script committed at 16:28 with no review round planned (16:29 "Have you planned a
    review?"), tried as a spot test on both models, over the overseer's 50-minute window
    and over the six minutes alone (`catches.md` K7, folders `<model>_spotA|B`). Scored in
    `.tmp/lead/overseer/score_spot.md`: Opus caught it over six minutes, missed it over 50
    with the prompt's three-item cap (three other valid items), and caught it over 50 with
    the cap lifted (`--prompt overseer_prompt_nocap.md`); SWE-2.1 XHigh missed it over six
    minutes (two other valid items) and caught it over 50, in 964 s to Opus's 106. The
    maintainer's pick, from these: both models, since Opus makes the more valuable remarks
    and SWE-2.1 covers its gaps. The replay still runs to its end, to score SWE-2.1 on the
    three catches and its noise beside Opus's. Scored in `score_swe21x.md`: 0 of 3 catches,
    as Opus; about 27 of 32 items valid but only about 12 distinct, the rest repeats; 450-600 s
    a firing. Its weightiest finds, a verify called green before its log was read whole
    (three times) and an A/B made in main's `Cargo.toml`, are ones Opus missed, while Opus
    alone found what was owed and what a measurement showed: the two read different things,
    which supports running both. The overseers read no thinking (the maintainer,
    2026-11-27);
  - [x] **spot2** 2026-11-27 (the maintainer's ask): the K7 spot tests rerun after the
    maintainer improved the slicer (the `THINK` lines of `think`, which the first spot runs
    lacked), each of the five earlier configurations with the prompt it first ran with, so
    the slicer is the one change (`.tmp/lead/overseer/spot_rerun.sh`,
    logs `spot_opus.log` and `spot_swe.log`, folders `overseer_bt/<model>_spotA2|B2`, Opus's
    uncapped `_spotA2_nocap`), scored in `score_spot2.md`. Over the 50-minute window all
    three now miss K7, the uncapped Opus included, each raising only valid items; over the
    six-minute one Opus still catches it and SWE-2.1 still misses it. So the cap was not
    what dropped it: the long window catches K7 in two runs of five, and in `live` the next
    firing sees it. Whether the `THINK` lines (15% more text) dilute the long window, one
    run each cannot tell; they brought a catch of their own kind (the SWE-2.1 routing
    narrowed without telling the maintainer), so they stay;
  - [~] **live** [after backtest] the detached 50-minute loop, the notes hook and the
    ledgers. Each firing runs Opus and SWE-2.1 XHigh on the same window at once, each with
    its own ledger and neither seeing the other's verdict, so the second opinion stays
    independent (SWE-2.1 caught K7 where capped Opus did not). They interact after: a short
    Opus merge reads both verdicts and writes one notes file, an item both raised once and
    marked as both models' (the stronger signal), a card for the maintainer never twice;
    and each next firing reads the other model's "Sent" list, so it neither repeats the
    other's item nor misses whether the lead acted on it. The merge is first tried on the
    backtest's paired firings: it must drop no valid item of either model. Done
    (`.tmp/lead/overseer/merge_test.py`, prompt `merge_prompt.md`, scored in
    `score_merge.md`): no item of either verdict was dropped in any of the 14 windows,
    shared items were written once and marked, about $0.25 a window. The loop runs since
    2026-11-27 18:34 on the lead's session: `~/.claude/tools/overseer_live.py <session>
    --work 4cc-studio-temp/overseer_live --worklog docs/WORKLOG.md`, detached, log
    `.tmp/overseer_live.log`. From 2026-11-28 it ran SWE-2.1 alone (`--models swe21x`,
    no Opus verdict and no merge); since 2026-12-06 it runs both again (the maintainer), its
    log still `.tmp/overseer_live_swe.log`. Its prompts are `overseer_prompt.md` (the backtest's, uncapped,
    with the other model's "## Sent" list as `other_sent.md`) and `overseer_merge_prompt.md`
    beside it. The ledgers and the waiting note are in `~/.claude/overseer/<session>/`, and the
    PreToolUse hook `overseer_notes.py` shows the note once, at the lead's next tool call
    (seen working). The lead acts on each item or answers it, and puts each item for the
    maintainer on the maintainer's pages. A new session needs the loop restarted on its id.
    Its one SWE-2 round is `S1live` below. The overseer's note that the lead read back
    each script it writes before running it was settled by the maintainer (2026-11-30): the
    check where it was typed is enough, and a script that deletes, moves or overwrites files
    is read back first. The slicer's own round (planned under `think`) is not run: the
    maintainer has since changed the slicer and asked the lead not to read it, and ruling a
    round means reading it, so the slicer is the maintainer's to review. Also owed: for
    each note, how many of its items rest on a `THINK` line (the slicer's last paragraph
    of each thought section) and whether those held up, reported once a few notes have
    come;
    - [x] **S1livemodels** 2026-11-28 one SWE-2.1 High round over `--models` (claude-config-share
      `a360b21`), as for any script of the lead's own (rulings
      `.tmp/lead/cycle/rulings_s1livemodels.md`): 6 of 8 accepted, none changing a real
      run's outcome. The prompt, the notes hook, the docstring and the README no longer say
      two models always run, and tests now hold an Opus-only firing and SWE-2.1's folder
      (claude-config-share `6839a5f`). A model named again after a span without it is not
      shown the windows it missed: SWE-2.1 read them, and a catch-up would run the model left
      out over every one of them at once. The loop is closed;
    - [x] **S1live** 2026-11-27, ruled in `.tmp/lead/overseer/rulings_s1live.md`: 7 of 17
      accepted, 3 of reach (a), so the loop ended and no review is owed. Fixed by the lead:
      the SWE-2.1 run has a timeout (`duck.run_devin` gains `timeout`); an overseer that
      gives no answer is a line of the note outside the merge; a ledger without its three
      headings counts as no answer; the ledgers are saved after the note is appended; one
      model's items are the note with no merge; the prompt says `rules.md` is as the files
      stand at the window's end. Each fix's test was red on a copy with the fix undone. The
      loop runs on the fixed code since 20:46. The overseer joined claude-config-share as
      its own part, installed only when named (`c68b3dd`, `4038738`), less the slicer's test, which holds an email address the
      share refuses (the maintainer's file).
    - [x] **timeouts** 2026-12-04, two firings (176 and 184) reached the run's 30-minute limit and gave no answer, so those two 50-minute windows went unread.
      The model's server did not reply: firing 176 waited 19 minutes for its last reply, and firing 184 waited minutes for each one, then 8 for the last. Nothing
      changed for it: the firings around them answered
  - [x] **launchcheck** 2026-11-29, in claude-config-share `7923384`, awaiting the push
    yes. Its first use refused a launch beside one cargo job counted four times, since
    cargo-mutants starts several builds: a job now counts once for its whole tree of cargo,
    cargo-mutants and cargo-nextest processes. 31 wrong versions red, `--cover` passing
    through `.tmp/lead/cover_launchcheck.py`. The overseer's firings 49 and 51 found the lead launching
    sidekicks and reviewers without reading the routing line in `accounts.md` or counting
    the running cargo jobs first, a rule that held on paper only. `~/.claude/tools/
    launchcheck.py <route>` prints the route's rows of the login table, the live login and
    the cargo jobs and Devin sessions running, and fails at the limits (three cargo jobs,
    five Devin sessions); `background_guard.py` refuses a `devin_sidekick.py`, `duck.py` or
    `run_claude_sidelead.py` launch that it does not precede in the same command, joined by
    `&&` alone. The `sidekick` and `duck` skills and RULES.md's jobs line show the form.
    Tests in `launchcheck_test.py` and `background_guard_test.py`, wrong versions in
    `.tmp/lead/perturb_launchcheck.py`. The lead's own script, in claude-config-share,
    owing SWE-2 rounds until the round rule ends them;
    - [x] **S1launchcheck** 2026-11-29, ruled in `.tmp/lead/rulings_launchcheck.md`: 25
      concerns, 11 accepted, 2 of reach (a) (a clippy run counted twice; a public install of
      the share failing every launch), 14 rejected with the brief's gaps (the lead's command
      forms, the launchers in use), so the loop goes on. Its first SWE-2 round (SWE-2.1 High), over the share's
      `7923384` and `10f9074` (`S1barecommit` with it), running from the clone's worktree
      `4cc-studio-temp/review_lc`, rulings to `.tmp/lead/rulings_launchcheck.md`;
  - [x] **barecommit** 2026-11-29, in claude-config-share `10f9074`, awaiting the push yes:
    20 wrong versions red, `--cover` passing. The overseer's
    firing 52 found the lead bringing a sidekick's branch up to main with a bare `git merge
    --ff-only main`, after `scripts/commit.py --in` refused, where the script's own `--in
    <worktree> --merge main` form was the route. `background_guard.py` now refuses a bare
    `git commit` or `git merge` (`--abort` aside) where git runs in a repository holding
    `scripts/commit.py`, the folder followed through each `cd` and a call's `git -C`, its
    message naming the script's forms. Tests in `background_guard_test.py` (`BareCommit`),
    wrong versions in `.tmp/lead/perturb_barecommit.py`, `--cover` through
    `.tmp/lead/cover_barecommit.py`. The dev cycle chart's step texts name no launch or
    commit route the change moves, so it needs no redraw. The lead's own script, owing SWE-2
    rounds until the round rule ends them;
    - [x] **fixs1launchcheck** 2026-11-29, in claude-config-share `3ee0a1a` and its private
      part `660c4b4`, awaiting the push yes: the round's eleven accepted fixes (the rulings
      file's "The lead's fix"). The guard matches the check's route to the launcher's
      (`devin_sidekick.py` now checks as `swe-sidekick`); a sidekick and a pipeline count as a
      cargo job for their whole run, so the cargo limit refuses only a sidekick's route; an
      unreadable login fails the check; a missing login table is reported and skipped;
      `sync.py --check` lists a public script naming a private file. 42 wrong versions red
      (`.tmp/lead/perturb_fixs1launchcheck.py`), `--cover` passing;
    - [x] **S2launchcheck** 2026-11-29, the loop's second round (SWE-2.1 High), from the
      share's worktree `4cc-studio-temp/review_lc2` at `3ee0a1a`, ruled in
      `.tmp/lead/rulings_launchcheck.md`: 8 of 13 accepted, 1 of reach (a): this PC's
      mutation lane goes uncounted between its shards, so the cargo limit can pass a fourth
      job. The rest are texts, the Opus route's login line and a form the launcher refuses.
      So the loop goes on;
      - [x] **fixs2launchcheck** 2026-11-29, in claude-config-share `5e43359` and its private
        part `ce3abf5`, awaiting the push yes: this PC's mutation driver lane counts as a job
        for its whole run, with a test reading RUNBOOK's list of jobs; the Opus route reads
        the live Claude slot; the `--reviewer=` form and its test are gone; the refusal, the
        sidekick skill and `sync.py`'s docstring and report say what the code does;
        `accounts.md`'s date and its Astra-through-Devin rule read plainly. 39 wrong versions
        red (`.tmp/lead/perturb_fixs2launchcheck.py`, with `launchrecord`'s and
        `stdinscript`'s), `--cover` passing, the texts read against the code listed in the
        rulings file;
      - [x] **S3launchcheck** 2026-11-29, the loop's third round (SWE-2.1 High), over the
        share's `5e43359`, from the share's worktree `4cc-studio-temp/review_lc3`, ruled in
        `.tmp/lead/rulings_launchcheck.md`: 6 of 10 accepted, none of reach (a), so the loop
        ends, and no review is owed after it. Accepted: `claude_account.py`, in `core`,
        imports `usage_now.py`, which only `watch` ships; four texts stating less than the
        code; the sidekick skill's launch commands lacking the check;
        - [x] **fixs3launchcheck** 2026-11-29, in claude-config-share `3425b36` and its
          private part's `85e0c63`, awaiting the push yes (the lead's): `usage_now.py`
          ships in `core`; `is_job`'s and the guard's docstrings name what they count and
          refuse; the skill's launch commands start with the check, each let through by
          the guard and refused without it; `accounts.md`'s stale paragraph and its Astra
          row; two nits. Both suites pass (74 tests);
        - [x] **partimports** 2026-11-29, in claude-config-share `db1fd61`, awaiting the push
          yes (the lead's, `S3launchcheck-1`'s prevention): `sync.py --check` lists a shared
          Python file's import that its part may be installed without. At top level an
          import may come from its own part, `core` or a part its new `requires` lists, and
          inside a function also from a part requiring its own. `codex` and `overseer` require
          `devin`, and `install.py` installs required parts. The scripts' first tests
          (`sync_test.py`, 14), 21 wrong versions red (`.tmp/lead/perturb_partimports.py`),
          `--cover 3425b36` passing, `sync.py --check` clean over the live tree;
          - [x] **skipslicer** 2026-11-29, in claude-config-share `c82e002`, awaiting the
            push yes (the overseer's firing 60): `import_gaps` skips the overseer's slicer
            and its test by name (`UNREAD`), never parsing them, since a gap's message would
            quote the slicer's imports to the lead; a test whose input would both fail to
            parse and list a gap. 6 wrong versions red (`.tmp/lead/perturb_skipslicer.py`),
            `--cover` passing. The lead read neither file;
          - [x] **S1partimports** 2026-11-29, its first SWE-2 round (SWE-2.1 High, from the
            share's worktree `4cc-studio-temp/review_pi` at `c82e002`), ruled in
            `.tmp/lead/rulings_partimports.md`: 6 of 10 accepted, 1 of reach (a): a part
            installed alone came without `core`, which the check takes as always there. So
            the loop goes on. The reviewer reports it opened neither slicer file;
            - [x] **fixs1partimports** 2026-11-29, in claude-config-share `c499cf8`, awaiting
              the push yes (the lead's): `install.py` installs `core` with every part; a gap
              inside a function names both fixes; the parse names its file; the texts say
              what `requires` names and that the allowance inside a function is taken on
              trust; the worker note's refused-commands sentence a list. 20 tests, 14 wrong
              versions red (`.tmp/lead/perturb_fixs1partimports.py`), `--cover` passing with
              every text its search finds ruled;
            - [x] **S2partimports** 2026-11-29, the loop's second round (SWE-2.1 High), over
              `c499cf8`, from the share's worktree `4cc-studio-temp/review_pi2` (findings in
              its `.tmp/S2partimports/`), ruled in `.tmp/lead/rulings_partimports.md`: 7 of
              12 accepted, 2 of reach (a): `install.py accounts` in a public clone prints
              "also installing ... core" before "nothing installed", and `watch` installed
              alone stops at `import psutil`, which its README row does not name. So the
              loop goes on. The reviewer reports it opened neither slicer file.
              `review_pi` and `review_pi2` can go;
              - [x] **fixs2partimports** 2026-11-29, in claude-config-share `1ada096`,
                awaiting the push yes (the lead's): `install.py` refuses a part not in the
                copy before its "also installing" line; README's `watch` row names `pip
                install psutil`; `sync.py --check` lists a part's import of a third-party
                module its README row does not name (`needs_gaps`); the installer tested
                through a scratch home (`codex` with `devin`, `core`'s settings lines) and a
                made-up share (`all`, a refused part); `duck.py`'s `from` form in both
                places; the three nits. 32 tests, 21 wrong versions red
                (`.tmp/lead/perturb_fixs2partimports.py`), `--cover` passing; the slicer and
                its test stayed unread;
              - [x] **S3partimports** 2026-11-29, the loop's third round (SWE-2.1 High),
                over `1ada096`, from the share's worktree `4cc-studio-temp/review_pi3`,
                ruled in `.tmp/lead/rulings_partimports.md`: 15 of 16 concerns accepted
                with its brief contradiction, 2 of reach (a) (a file no part ships is told
                to be a pip install; a part with no README row is told to edit its row),
                most of them tests that pass on wrong code. So the loop goes on. The
                reviewer reports it opened neither slicer file;
                - [x] **fixs3partimports** 2026-11-29, committed in the share `2d6211b`, no further round (the freeze): the round's fixes, a
                  SWE-2 sidekick in the share's worktree `4cc-studio-temp/sk_fixs3partimports`
                  at `4209e1a` (brief `.tmp/lead/brief_fixs3partimports.md`, its copy, the
                  findings, the rulings and log `run.log` in the worktree's
                  `.tmp/fixs3partimports/`): the two messages, the two docstrings, the
                  worker note's `find-file` made conditional, `sorted(required)`,
                  `shared_sources()` and `missed()`'s three reads skipping `UNREAD` with a
                  test that fails if one opens it, and the nine missing tests the rulings
                  list; its brief keeps the slicer and its test unread. When it ends: the
                  whole diff, without opening the slicer's two files; `sync_test.py`
                  rerun; its wrong-version list run; the worker note's change copied to
                  the live `~/.claude/skills/sidekick/devin_sidekick.py` before the share
                  commits it;
                - [x] **S4partimports** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after fixs3partimports] the loop's fourth round
                  (SWE-2.1 High);
              - [x] **loopparts** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): (`S3partimports`' prevention) `perturb_check.py --cover`
                owes each Python `for` (statement or comprehension) one wrong version that
                reads its first item only, and each `all(...)` or `any(...)` call one, from
                the syntax tree `fixs2partscover` reads; a slice after `S3partscover`;
              - [x] **skillneeds** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): (`S3partimports`' prevention) `sync.py --check` lists a
                shared file whose text names a skill (`the `name` skill`) that its part
                neither ships nor requires; a fix in the share after `fixs3partimports`;
    - [x] **denylist** 2026-11-29, in claude-config-share `c82e002`: `fixs2stalementions`'
      sidekick typed `git checkout`, then `git rm`, in a scratch repository, each refused and
      ending its run, and the lead's continuation brief named `git rm`, `git mv` and
      `git commit` as allowed, from recall. `devin_sidekick.py`'s worker note now lists every command the run
      refuses, read from `DEVIN_DENY`, and says to build a scratch repository's states through
      a Python script;
    - [x] **launchrecord** 2026-11-29, in claude-config-share `5e43359` (with
      `fixs2launchcheck`): the overseer's firing 57 found the lead cutting the launch
      check's rows with `tail` and sending them to `/dev/null` at three launches.
      `background_guard.py` now refuses a `launchcheck.py` whose standard output is piped or
      redirected, alone or before a launch; reviewed in `S3launchcheck`;
    - [ ] **watchgap** a detached run the lead launched and never handed to the watcher is
      seen by nothing (2026-11-29: `partscover` ran unwatched for some minutes): a Stop-hook
      check, or `watch_args.py`, lists each live `run_detached.py` log the watcher's command
      lacks;
    - [x] **stdinscript** 2026-11-29, in claude-config-share `5e43359` (with
      `fixs2launchcheck`): the overseer's firing 56 found the lead editing files through
      `python - <<'EOF'`, an interpreter reading its script from the heredoc, five times
      in half an hour. `background_guard.py` now refuses `python`, `bash` or `sh` given only
      flags before a heredoc; reviewed in `S3launchcheck`;
    - [x] **mergepages** 2026-11-29, committed `905bff26`: a merge whose two sides both edited the worklog conflicts on the
      generated `docs/maintainer/roadmap.html` (2026-11-29, `fixs1barepointers`' merge): the
      lead rebuilt it by hand and committed the merge. `commit.py --merge` now redraws the
      generated pages when they are a merge's only conflicts and makes the merge commit; any
      other conflict, or a page that cannot be redrawn, leaves the merge unfinished. The
      lead's own change: 8 wrong versions red (`.tmp/lead/perturb_mergepages.py`), `--cover`
      passing, `commit_test.py` passing on Windows and the VPS's Linux;
      - [x] **S1mergepages** 2026-11-29, its first SWE-2 round (SWE-2.1 High), from the
        worktree `4cc-studio-temp/review_mp` at `905bff26`, ruled in
        `.tmp/lead/rulings_mergepages.md`: 5 of 7 accepted, 1 of reach (a): a merge that
        `finish_merge` itself left unfinished is committed by the next `--merge` of another
        branch, under its message. The rest: a page redrawn from an uncommitted input, which
        the ordinary commit refuses; tests passing when the body is dropped or the roadmap's
        script runs for every page; four page scripts saying a merge redraws nothing. So the
        loop goes on;
        - [x] **fixs1mergepages** 2026-11-29, committed `2d788ac6`, 7 wrong versions red
          (`.tmp/lead/perturb_fixs1mergepages.py`), `--cover` passing, the tests passing on
          Windows and the VPS's Linux. The lead's fix: `--merge` refuses while a merge is in
          progress; the merge is left unfinished when an input of a page to redraw has an
          uncommitted change; a test with a message body read by `%B`, and one where the inbox
          conflicts; the four scripts' texts and the inbox page's state the exception. Wrong
          versions through `perturb_check.py`, `--cover` passing, the tests on Linux too;
        - [x] **S2mergepages** 2026-11-29, the loop's second round (SWE-2.1 High, from
          `4cc-studio-temp/review_s2mp` at `2d788ac6`), ruled in
          `.tmp/lead/rulings_mergepages.md`: 5 of 8 accepted, none of reach (a), so the
          loop ends, and no review is owed after it. Accepted: a cherry-pick's page
          conflict committed by a refused `--merge`; untracked page inputs missed from a
          subfolder; three tests passing on wrong versions;
          - [x] **fixs2mergepages** 2026-11-29, merged `bb194874` (the lead's): `--merge`
            finishes only a merge git started; with no paths, the untracked files come
            from the whole tree, from its root; tests of a cherry-pick's conflict, an
            untracked input outside the folder run from, the inbox's landing dates and
            inputs checked before any redraw; the texts on which commits redraw a page
            state the merge exception in one bracket. 11 wrong versions red
            (`.tmp/lead/perturb_fixs2mergepages.py`), `--cover` passing, `commit_test.py`
            passing on Windows and the VPS's Linux;
    - [x] **textsgrep** 2026-11-29 (the lead's): rule 57's whole-repository grep for the
      texts that state a changed behaviour leaves no trace, and was skipped before
      `S1mergepages` (`S1mergepages-5`). `perturb_check.py --cover` now refuses unless a list
      gives `TEXTS_GREP`, the search's words, which it runs over the tracked files with
      `git grep -F`, and fails on each file found that no list's `TEXTS` rules (a file, or a
      folder ending in `/`; a blank ruling counts for nothing). Four tests; 16 wrong versions
      red (`.tmp/lead/perturb_textsgrep.py`, which rules each text its own search finds),
      `--cover` passing; RUNBOOK's `--cover` paragraph states it;
      - [x] **S1textsgrep** 2026-11-29, its first SWE-2 round (SWE-2.1 High, from
        `4cc-studio-temp/review_tg` at `b7253df4`), ruled in `.tmp/lead/rulings_textsgrep.md`:
        7 of 9 accepted, 1 of reach (a): a new untracked text is neither searched nor
        refused. So the loop goes on. `review_tg` can go;
        - [x] **fixs1textsgrep** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): made once `fixs2partscover` merges, since both edit
          `perturb_check.py`, its docstring and RUNBOOK's `--cover` paragraph; the round's fixes (the lead's, from the rulings): the
          untracked refusal over every untracked file; tests for the first list's words
          dropped, two words in one list, a list with no words beside one with them, an
          upper-case near-miss, a folder's deeper file; the docstring, RUNBOOK and refusal
          saying the lists' keys count together and the words are fixed strings in exact
          case; `not in (0, 1)`; each `TEXTS` ruling naming the cases it was read against;
          its wrong versions through `perturb_check.py`, `--cover` passing, the test on Linux;
        - [x] **S2textsgrep** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after fixs1textsgrep] the loop's second round (SWE-2.1 High),
          its `## Settled` adding: a mistaken word fails loudly or finds nothing, and a killed
          search exits with a positive code on Windows;
    - [x] **S1barecommit** 2026-11-29, ruled with `S1launchcheck`; its first SWE-2 round (SWE-2.1 High), running inside
      `S1launchcheck`'s run, both being `background_guard.py`'s, rulings in the same file;
  - [x] **handovergate** 2026-11-29, in claude-config-share `06c1dd9`, `d7c96ba` and `0dca8fd`, awaiting the push yes: the overseer's firing 41 found the lead skipping the handover read
    after a compaction (step 3 of the handover's order), a slip that recurred after earlier
    corrections. A gate is the stronger control. `~/.claude/tools/karpathy_gate.py` now
    marks the handover owed at a compaction in a folder holding `.tmp/lead/handover.md`, and
    refuses every call its hook sees, except a Read of a `RULES.md` or of the handover, until
    the handover is read. Its tests are in `karpathy_gate_test.py`, its wrong versions in
    `.tmp/lead/perturb_handovergate.py` (`--cover` through `cover_handovergate.py`); the
    last round below gives their counts. As the lead's own script it got SWE-2 rounds until
    the round rule ended them, rulings in `.tmp/lead/cycle/rulings_s1handovergate.md`:
    - [x] **S1handovergate** 2026-11-29, ruled: 15 concerns, 8 accepted, 1 of reach (a) (a
      test failing where the checkout and the temporary folder are on different drives), so
      the loop goes on. Fixed in `d7c96ba`, with `session_rules.py`'s claim that printing a
      file makes it read;
    - [x] **S2handovergate** 2026-11-29, ruled: 13 concerns, 10 accepted, none of reach
      (a), so the loop ended, its fixes in `0dca8fd` owing no round, and no review is owed
      on the gate. The tests cover each matched tool, name and session (34 pass, 23 wrong
      versions red, `--cover` passing). `session_rules.py` and memory `RULES.md` now state the
      harness's real output cap;
  - [x] **idlecompact** 2026-11-30 the maintainer: the project's rules win, since the watcher
    wakes the lead within the cache's hour, so no wait outlives the cache; the skill's sum
    still holds where nothing wakes the lead;
  - [~] **compactfloor** written 2026-11-29, applying waits: `devin-patches-main`'s
    `patch_agent_compact.py` keeps each session's last `usage_update` (`used`, and
    `_meta["_claude/model"]`, which claude-agent-acp 0.113.0 attaches) and answers a
    sentinel under `FLOOR_TOKENS` (350K; `FABLE_FLOOR_TOKENS`, 500K, for a model whose id
    holds "fable") with `UNDER_FLOOR_TEXT` instead of `/compact`; a session with no `used`
    yet compacts as before, and replayed or subagent usage is not counted. Its runtime test
    gains V8 (both floors at the boundary, a model kept across updates, a subagent's and a
    replayed usage, the session free after a refusal under v1 and v2), run through
    `.tmp/compactfloor/run_runtime.py` in that folder on a stand-in bundle, since the
    patcher (the old version too) no longer applies to the installed build: its
    `client-message-id reader` anchor is gone, and `verify_patch.py` finds no clean
    workbench original. 13 wrong versions red (`.tmp/compactfloor/perturb.py` there);
    the two files' originals are kept beside them. The context-usage skill's sentence now
    names the real constants and says an older patch has none. Applying it needs the
    patcher ported to the installed build first, then the maintainer's go to restart
    Devin Desktop. The item's history: the overseer's firing 61: the lead compacted at about 338K, under
    the 350K zone where the rule says go on, on the ground that the next step read new
    material, which the rule weighs only from 350K. Devin Desktop's patch refuses a
    sentinel under its floor (`patch_agent_compact.py`'s `FLOORS`); this terminal's patched
    path compacted. Find where the terminal reads `[[/compact]]` and give it the same
    floor, measured the way `context_usage.py` measures. Found 2026-11-29: the lead's
    session runs in Devin Desktop through `claude-agent-acp`, and the sentinel is read by a
    patch inside the chat client's bundle (`resources/app/out/vs/workbench/
    windsurf-chat-client/index.js`, marker `agentcompact`), which holds no floor at all;
    no copy of `patch_agent_compact.py` holds `FLOORS` either (the one in
    `devin-patches-main/scripts` targets `workbench.desktop.main.js`, which `--status`
    reports unpatched), so the context-usage skill's "backstop" sentence is wrong. The
    applied patch is the older version, `Devin/_old/devin-patches/scripts/
    patch_agent_compact.py` (its `REL_PATH` the chat client's bundle, the sentinel matched
    anywhere in the turn's messages); `devin-patches-main`'s newer one (the sentinel alone
    on the last line) was never applied. Next: add the floor to `devin-patches-main`'s
    version, read from the session's `usage_update` the way `context_usage.py` counts
    (the newest request's input and cache tokens). The adapter (0.113.0) sends `used` as
    the last assistant message's input, output and both cache counts
    (`dist/session-usage.js` `totalTokens`, sent from `dist/v1/acp-agent.js` and
    `dist/v2/reports.js`), so it reads the same as `context_usage.py` plus one reply's
    output; the hook keeps the session's last `used` from `V` and checks it in `H` before
    sending `/compact`, answering "Not compacted: ..." under the floor (350K for Opus,
    500K for Fable; where the hook learns the session's model is still to find, as
    `attachUsageModel`'s name suggests but was not read), with its runtime check
    (`verify_agent_compact_runtime.js`); correct the skill's sentence in the share. Applying
    it means restoring the old patch, patching the workbench and restarting Devin Desktop,
    which ends this session's runs in the IDE: it waits for the maintainer's go;
- [ ] **CLSTOP** 2026-12-01 (a failure, cause not found yet): this PC's driver lane hung from
  2026-11-30 19:23 to 2026-12-01 00:46 on team_compiler's shard 26/53. Its test build waited on
  the `ring` crate's build script, whose `cl.exe` (MSVC, started 19:03:07) sat with every
  thread suspended. A process listing at ~20:45 already read it as the lone stopped process,
  before the lead suspended the local runs, so the lead's pause did not start it. Resumed by hand
  at 00:46, it ended at once and the lane went on. Not yet known: what suspends a new process
  at its start (candidates: a shell hook that injects into every new process, such as
  Windhawk's (memory "Windhawk lag"), an antivirus scan, a process started suspended and never
  resumed). Nothing watches the lane for this: the watcher ends on its log's "exit" line only.
  Next time: list the lane's stopped processes (`python .tmp/lead/pause_runs.py list`) and,
  before resuming, read the process's modules for an injected DLL. Second sight, 2026-12-01
  ~01:05: the 00:46 resume had freed the `cl.exe` alone. Its `cargo-nextest` (the shard's
  test build, started 19:02:55) was still suspended, and so was the checkpoint pipeline's
  `mutants_diff.py` (started 20:26). Both were resumed by hand and went on (the lead resumed
  them before reading their modules, against the line above). A third suspended process,
  from another agent's run, was still stopped: a `7z.exe` started 00:39 with its parent gone.
  Its loaded modules (`.tmp/lead/modules_of.py`) were only 19 from Windows plus Windhawk's
  engine (`windhawk.dll` 1.7.3) and its `dark-menus` mod. So it froze during start-up, while
  Windhawk was injecting into it. This points at Windhawk's injection into new processes
  (inferred from one process; not yet seen on a build tool). The fix is a Windhawk setting
  (exclude build and script processes from injection, or narrow the mods' "all processes"
  targets), the maintainer's to make; the `7z.exe` was ended at the maintainer's word.
  Control: the watcher probes `python .tmp/lead/stopped_probe.py` (stopped processes outside
  Windows' own folders), so a frozen run wakes the lead within minutes instead of hours.
  Probe fired 2026-12-01 ~19:48 on no run of ours: Firefox's `crashhelper.exe` (started
  19:47, its parent gone) with only itself and one Windows module loaded, so created
  suspended and never resumed once its Firefox exited; no Windhawk module. Left alone (the
  maintainer's browser), and the probe's baseline now holds it
- [ ] **PADIDX** 2026-12-01 (a failure, cause not found yet): in words session 2,
  `game.py pad-serve`'s virtual pad landed at XInput index 1 and none of its input reached
  PES 2017; the run stopped the server and started a replacement of its own on the same
  port and protocol (`named_words/.tmp/words/w2_padserve.py`), whose pad took index 0 and
  worked. Not known: whether the game ignores index 1 or that pad sent nothing (the run's
  notes, `named_words/.tmp/brief_words2.notes.md`, section 7). Read 2026-12-01: the
  replacement does what the stock server does, line for line, so the server was not the
  cause. The run's own probe read XInput slots, so another pad held slot 0 when the stock
  pad was plugged in, and was gone when the replacement was. What held it is not known
  (cause not found): a real controller, or a pad left plugged in by an earlier server.
  Reproduced: with slot 0 held, a new virtual pad takes slot 1. (`vgamepad`'s `get_index()`
  reads 1 for a pad in slot 0, so it is no slot reading.) Fixed in the harness: `pad-serve`
  reads the XInput slots before and after plugging its pad, and stops at once, naming the
  held slots, when its pad did not take slot 0; both arms checked by hand with real pads
  (a pad held in slot 0: refused, its pad in slot 1; slot 0 free: served, then `pad-stop`)
  - [x] **S1padidx** 2026-12-01 its one SWE-2 round (SWE-2.1, scripts' tier): four
    findings, two accepted (a date in the docstring; no "why" against `get_index()`), fixed
    by the lead in `game.py`'s docstrings, owing no round. Its suggestion of ViGEm's
    `vigem_target_x360_get_user_index` was probed and rejected: with two virtual pads in
    slots 0 and 1, it read 0 for both (`.tmp/lead/pad_user_index_probe.py`)
- [x] **PIPE5c54** the checkpoint pipeline over the day's merges (`fixs2ab`, `s1b1`,
  `perfs2ab`), at `5c54d169`: passed 2026-12-01, the checkpoint and the Linux gates
  (`.tmp/pipeline_5c54d169.log`); its two `studio_core` dead-code warnings in the wasm
  check were in the runs before it too
- [x] **DRIVERCTL** the mutation driver's state and pause from the console, asked by the
  maintainer (2026-12-01): `just driver status`, `hold` and `release`, each for this PC's
  lane, the VPS's or both at once. Merged 2026-12-01 (`60d19403`; SWE-2, landed first
  time); the lead's review sent nothing back (rulings in `.tmp/duck_rulings.md`), the 194
  driver tests rerun green on Windows and on Linux (`just test-wsl`); `docs/RUNBOOK.md`'s
  hold paragraph names the commands. No driver restart or deploy owed: the commands run in
  a fresh process, and on the VPS as shell lines over ssh. A browser page like Cockpit was
  offered as a later step only if the maintainer wants one
  - [x] **S1driverctl** its one SWE-2.1 round, as for any script: over `5117afe3`, ruled
    2026-12-01 under "Round S1driverctl" in `.tmp/duck_rulings.md`: 9 of 11 accepted, one
    changing what a real run shows (a sent job's PC line printed counts of markers only
    the VPS holds)
  - [x] **fixs1driverctl** the round's fixes, one SWE-2 slice with no round of its own: a
    sent job's PC line says it is counted under the VPS, one line for a failed VPS call,
    the status loop's guard over all its reads, and tests of the real marker shapes, the
    active service, no host, each lane's choice and lines. 2026-12-01, merge `2ffbc1a6`
    (landed first time; the lead's review in the scratch folder's rulings file; 196 tests
    on Windows and on Linux)
- [ ] **P65** a warning at an Astra round's launch when the installed Codex CLI or the configured Astra model is
  older than what is out (the Astra rounds ran on GPT-6 Astra after GPT-6.2 had shipped, since the old CLI was never
  offered the newer model): a tooling change, so it waits on the maintainer's ruling on `proposals.html#p65`
- [x] **NOWSYNC** 2026-12-07 (a failure that cost the lead's time): the worklog's "### Now" block, the summary read
  before the items, falls out of step with the items' states. The overseer flagged it four times in one night
  (01:05, 01:55, 02:45, 03:35), each fixed by hand and back within the hour: an item opened `[~]` or closed `[x]`
  while the Now line about it stayed as it was. (The roadmap's "now" line is drawn from the `[~]` items, not from
  that block; `docs/LEAD.md` said otherwise, now corrected.) Cause: the rule that each state edit fixes its Now line
  in the same edit is kept from memory, and a run of quick item edits (a map, a census, rounds launched) outpaces it.
  The control: `scripts/pages/roadmap.py`, which `commit.py` runs on every worklog commit, refuses a worklog that
  turns an item `[~]` (against HEAD's) whose code the Now block does not name, the problem naming the item's line;
  items already `[~]` at HEAD are left alone (twelve were unnamed when it was made). Written by the lead: six wrong
  versions red on a copy (`.tmp/lead/perturb_nowsync.log`); `roadmap_test.py` passes on Linux
  (`.tmp/nowsync_wsl.log`). Committed `04cc678bd`
  - [x] **S1nowsync** its one SWE-2.1 round (a script: no second): ran 2026-12-07 in
    `4cc-studio-temp/review_nowsync` at `7ee3e2010` (brief `.tmp/s1nowsync.md`, findings `.tmp/s1nowsync.findings.md`
    there). Ruled (`.tmp/lead/rulings_nowsync.md`): 4 of 6 accepted. The check read only "Where the work stands",
    while most running items stand under "## Steps" or "## Issues"; `commit_test.py`'s merge fixtures turned steps
    running with a Now block naming none, so that suite was red on main since `04cc678bd` (8 failures,
    `.tmp/lead/commit_test_main.log`); no test pinned `--check`; the texts left out "in backticks"
  - [x] **nowsyncfix** committed `a2928537b`, the round's fixes, no round of their own: `roadmap.py`'s `running` reads every checkbox item
    of the worklog, keyed by its heading and its path; `commit_test.py`'s fixture names `A` and `D` in its Now line;
    tests of an item under "## Steps" and "## Issues", of one path under two headings, and of `--check`; "in
    backticks" in the docstrings, the worklog header and `LEAD.md`. The lead's: three wrong versions red on a copy
    (`.tmp/lead/perturb_nowsyncfix.py`); `roadmap_test.py` (64) and `commit_test.py` (71) pass on Windows
    (`.tmp/lead/commit_test_fix.log`) and on Linux (`.tmp/lead/nowsyncfix_wsl.log`)
- [ ] **FACTORY** a project-agnostic home for the development method (the procedure, the
  gates, the review rounds, the maintainer pages, the mutation driver's lanes), so this
  project and another of the maintainer's stop drifting apart. Named Bonsai; decided with
  the maintainer 2026-12-01 (DECISIONS): its own repository outside this one, each project
  pinning a version and upgrading on purpose, what moves there removed from this
  repository, extracted piece by piece as the other project needs each, per-toolchain
  adapters. Open: how this repository's CI keeps the gates it runs once they live
  elsewhere
  - [~] **inv** the inventory: every script, recipe, gate, CI step, procedure document and
    rule of the method sorted as generic, adaptable or this project's own, with what ties
    each to this project; built by SWE-2 from the code, then the lead's proposal for the
    maintainer to rule on before anything moves. Both searches finished 2026-12-01
    (`4cc-studio-temp/review_inventory/.tmp/swe_inv_a.findings.md`: scripts, recipes, CI;
    `swe_inv_b.findings.md`: the procedure documents, the rules, the agent tools; their
    briefs beside them). A sample of their rows checked against the code (the facts held,
    line numbers a few off); the lead's proposal written 2026-12-01
    (`.tmp/lead/bonsai_proposal.md`: what moves first, what stays, what CI keeps). Waiting
    on the maintainer's ruling: questions page, "What moves to Bonsai first" (the order, and
    where CI gets this repository's own checks)
- [~] **CIFAKE** 2026-12-01 CI's Linux gates have failed on every push since 2026-11-29
  (runs on `53902f18` and on 29 Nov's), at one script test,
  `RemoteCleanTarget.test_only_a_build_in_the_clone_s_tree_refuses_the_removal`
  (`scripts/mutation/mutants_test.py`, added in `19d65fb1`): the cleanup was not refused
  while the test's fake `cargo` "built". It passes on WSL's Ubuntu 22.04, the runner is
  `ubuntu-26.04`. Cause, inferred and not confirmed on the runner: the fake was a copy of
  `sleep`, and Ubuntu 26.04's coreutils are a multicall binary that picks its tool by the
  name it is run as, so a copy run as `cargo` exits at once and no build is seen. Fixed
  2026-12-01 by making the fakes bash scripts named `cargo` and `rustc` that loop on
  `sleep`, which stay alive under their own name on any Linux; WSL's run before the commit,
  CI's next push confirms it, and the item closes then
- [x] **IDLEGATE** The checkpoint pipeline's Linux gates build beside a running mutation
  shard instead of waiting for it. Done 2026-12-01: `32c58dfb`, its round's fixes
  `dd8b7295`. What happened: the pipeline over `7f50243a` passed its Windows
  gates and its mutation diff run, then its Linux gates (`just gates-wsl`) waited from about
  18:15 for the driver's PC lane to end its running `team_compiler` shard, one of 28, which
  had already run two and a half hours: the pipeline did nothing for hours while counting as
  a cargo job, so every other build queued behind one slot. The wait came from the guards
  copied from `just gates-remote` (2026-11-28), which suit the VPS, not this PC. Stopped at
  the maintainer's word ("It should never wait idly like this"), its lane hold removed by
  hand (the kill skipped its cleanup). Fixed: `wsl_gates.py` keeps the lane's hold but no
  longer waits for the running shard (DECISIONS 2026-12-01 "the WSL gates build beside a
  running shard"); its test red on the old wait, green on Windows and on Linux; committed
  `32c58dfb`. The kill also left the gate worktree's "a run is going" marker, which the
  relaunch named and I removed (both leftovers say how to clear them, and a pipeline is
  stopped by hand rarely, so no control). Relaunched 2026-12-01 over `28888ffe`
  (`.tmp/pipeline_2888.log`): it passed, its `just gates-wsl` building for 446 s while
  the driver's `team_compiler` shard 6 of 28 ran, so the fix holds in real use. Open only
  for its review round's fixes:
  - [x] **S1idlegate** The one SWE-2.1 round `32c58dfb` owed as a gate change committed
    without a sidekick: ran 2026-12-01 from `4cc-studio-temp/review_idlegate` at `7e0a650b`;
    ruled in `.tmp/duck_rulings.md` (three accepted, three rejected, one nit), with
    prevention lines. Its fixes, `dd8b7295`, in one slice owing no round: `just gates-wsl` writes its
    process ID into the lane's hold and takes over a hold whose process no longer runs (a
    killed run's, which once had to be removed by hand); a test pins the hold's removal when
    the launch raises; the docstring says the lane starts no new shard once it reads the
    hold (a claim in flight can still start one). Tests red on the old code or on a
    wrong version made by hand; green on Windows and on Linux
- [x] **ROADMAPBRK** The roadmap page's timeline (`docs/maintainer/roadmap.html`, from
  `scripts/pages/roadmap.py`) drawn readable again. Done 2026-12-01: `0407f566`, its round's
  fixes committed with this line. The maintainer
  reported it broken 2026-12-01: bare `Phase N` labels down a long empty line, every name
  far off to the right. Cause: the descriptions' column starts past the longest row label,
  and a label is the step's whole path, which grows one level per review round
  (`OVERSEER/barecommit/…/fixs3partimports`, 118 characters). That put the column at
  x=1415 on a 1400-wide timeline, one word per line: the svg went from 51,228 points tall
  (`d4ab604b`, 2026-11-29) to 557,722, and words on separate lines read as names without spaces.
  Fix: a label over `LABEL_MAX` (40) characters shows its top-level ID, an ellipsis and its
  last IDs that fit; the tooltip keeps the whole path. Tests red on the old code (the
  label, and the column sized from the whole path); the page is back to 51,738 points.
  Prevention: the label column was sized from input with no bound; the cap and its test
  remove that cause
  - [x] **S1roadmapbrk** The fix's one SWE-2.1 round (the script gave a wrong page in real
    use): ran 2026-12-01 from `4cc-studio-temp/review_roadmapbrk` at `de7e5f3f`; ruled in
    `.tmp/duck_rulings.md` (two accepted, three rejected), with prevention lines. Its
    fixes, committed with this line, owing no round: over a shortened label its own
    tooltip now opens with the whole path it hides; a table of cases holds the rule's
    bounds (a 40- and a 41-character path, a real row that fills the cap exactly, a leaf
    whose parent does not fit), red on five wrong versions
- [x] **CLEANBUSY** The build-folder cleanup (`scripts/builds/clear_targets.py`) refuses a
  worktree a running process works in. Done 2026-12-01: `2f40d208`. What happened: the
  cleanup, run at C:'s disk alarm, listed a running sidekick's worktree (`sk_fixs1p61`) for removal:
  before its first edit the tree was clean and on a merged commit, and nothing ran from its
  build folder. The dry run showed it and the lead left it out by hand. At the maintainer's
  word ("a reason for improving it rather than not using it") the script now refuses a
  worktree a running process works in (its working directory inside the tree): its test
  red with the check disabled, green on Windows and on Linux. Committed with this item.
  - [x] **S1cleanbusy** The cleanup's one SWE-2.1 round, a script committed without a sidekick: ran
    2026-12-01 in `4cc-studio-temp/review_cleanbusy` at `2f40d208`; ruled in
    `.tmp/duck_rulings.md` (three accepted, four rejected as edge cases, two nits), with
    prevention lines. Its fixes, `de7e5f3f`, owing no round: the test's busy
    worker works in a folder under its tree, beside a sibling whose name extends the
    cleared one's (red on an exact-folder check and on a check with no separator); the
    scratch tree is deleted after the worker ends; the RUNBOOK and PREVENTION wording
- [ ] **WSLRES** 2026-11-30 ~20:16 WSL's VM refused again (`HCS/ERROR_NO_SYSTEM_RESOURCES`,
  the checkpoint pipeline at `f75c806a`), 20 h 36 min after the reboot that ended
  `WSLPART`. At that minute: 4.7 GB available of 32 GB (3.1 to 3.3 GB at 20:15–20:16 in
  `C:\Data\bsod\mem_20261129_2340.csv`), commit charge 53 to 56 GB against a 120 GB limit,
  nonpaged pool 3.1 GB and paged 5.9 GB (`WSLPART` had 5.7 and 12.9 GB after 50 h);
  rust-analyzer the largest process by working set. Hyper-V's worker log (event 3110)
  needs an elevated read, not taken. Cause not found yet; low available memory fits, but
  the refusal of 2026-11-27 came with 12 GB free. Next sighting or before: read the worker
  log elevated, and weigh WSL's `vmIdleTimeout` (a VM made early and kept) as `WSLPART`
  says. Fallback taken beside it: `just pipeline --remote` (`.tmp/pipeline_f75c_remote.log`),
  which passed 2026-12-01 ~01:40: "35ff83a4 passed the checkpoint and the Linux gates" (the
  VPS's `just gates` exit 0; `35ff83a4` is f75c806a plus a docs commit). Its run sat
  suspended for hours on the way (`CLSTOP`), and its Git Bash wrappers, suspended and
  resumed by the lead's pause, never wrote the log's "exit" line once `just` ended (inferred:
  a resumed MSYS process missing its child's end); ended by hand at ~02:15, its result read
  from the log. The next pipeline, at `da64bf78` (2026-12-01, `.tmp/pipeline_da64.log`),
  started WSL's VM with no refusal and passed: "da64bf78 passed the checkpoint and the Linux
  gates" (`gates-wsl` exit 0 after 331 s). So the refusal does not come back every time; the
  item stays open for its cause
- [x] **WSLPART** 2026-11-30 WSL's VM would not start from 2026-11-29 10:45, after 50 h up:
  Hyper-V's worker log (event 3110) said every attempt "Failed to create partition:
  Insufficient system resources (0x800705AA)", at any VM size and after `wsl --shutdown`,
  with 4.6 GB free. The kernel pools were large (nonpaged 5.7 GB, paged 12.9 GB, against 1.1
  and 1.5 GB at boot) but no leak: they were the file cache's file objects and the filters'
  records on them, freed when a file is deleted. The reboot of 2026-11-30 fixed it, which fits
  physical memory too fragmented for a new partition without proving it. If it happens again,
  it is investigated then: the pools and available memory at that minute
  (`C:\Data\bsod\mem_<boot>.csv`, every 30 s), the uptime and the worker log; one remedy to
  weigh is WSL's `vmIdleTimeout`, so the gates reuse a VM made early. The probes are in
  `C:\Data\bsod`.
- [x] **WSLGATES** The pipeline's Linux gates on WSL rather than the VPS (the maintainer, 2026-11-26): the VPS is usually busy with whole-crate runs, so a
  pipeline waiting for it waits for nothing it needs. This PC has WSL 2 with Ubuntu 22.04,
  whose user `utwbuild` already has Rust and `just` at this machine's versions
  (`scripts/release/wsl/setup.sh`, for `just release-wsl`); WSL's default user, the one a
  bare `bash` from Windows reaches, has neither, and stays without them, so a launcher
  given the wrong `bash` fails at once. To find out: whether every Linux gate passes there (the GUI and process-group tests
  included), its cost against the VPS's run (a cold build in a target folder on WSL's own
  disk, not `/mnt/c`), how its cores and memory are bounded (`.wslconfig`, since
  `confine_jobs.ps1` does not reach inside the VM; there is no `.wslconfig` yet, so the VM
  may take all 16 logical cores and 15 GB of memory, where the gates' build once crashed
  this machine under memory pressure) beside the local mutation lane, and what
  then still needs the VPS.
  - [x] **scripts** 2026-11-27 `88fe19fd`: `just test-wsl [test ...]` runs script tests on Linux in
    WSL as CI does, every one `just test` runs when none is named
    (`scripts/gates/wsl_tests.py`), in place of hand-written WSL scripts;
    - [x] **S1testwsl** SWE-2.1 High's round over `88fe19fd`, from
      `4cc-studio-temp/review_inbox` (`.tmp/swe_review_s1testwsl.md`): ruled in
      `.tmp/lead/rulings_testwsl.md`, 9 accepted, two of them real inputs (a
      backslashed path, a run from a worktree), fixed by me in the commit after `4daed91a`
      (a worktree's run is refused: WSL's git cannot follow its link);
  - [x] **recipe** 2026-11-27 `d53d5a0c`: `just gates-wsl [commit]` runs `just gates` on a
    commit in WSL, in the build user's clone on WSL's disk (`scripts/gates/wsl_gates.py`
    and `.sh`), in place of the trials' `.tmp` scripts. Its first run, on `d53d5a0c`,
    passed in 208 s with the clone's `target/` kept from the trials; whether the checkpoint uses it in
    place of the VPS is still this item's question;
    - [x] **S1gateswsl** its SWE-2.1 High round over `d53d5a0c`, from
      `4cc-studio-temp/review_gates` (`.tmp/swe_review_s1gateswsl.md`); rulings to
      `.tmp/lead/rulings_testwsl.md`: 8 accepted (two runs at once, leftovers in the
      clone, its `target/` growing among them), fixed by me with `S1testwsl`'s; its first
      real run after the fix is `S2testwsl`'s check of the trim and the clean on WSL;
    - [x] **S2testwsl** one SWE-2.1 High round over both fixes (`a8728a60`), owed by the
      two rounds' accepted real inputs, from `4cc-studio-temp/review_inbox`
      (`.tmp/swe_review_s2testwsl.md`). `just gates-wsl a8728a60` passed in 315 s, its trim
      run inside WSL (16.4 GB, under 30) and its `target/` 15 GB after. Ruled in
      `.tmp/lead/rulings_testwsl.md`: 9 accepted, none a real input (a failed trim stopped
      the gates where `just pipeline` goes on; tests and texts), fixed by me in the commit
      after `ae6fbd7c`; the loop is closed, no round owed;
  - [x] **worktree** 2026-11-28 `just test-wsl` now runs a sidekick worktree's script tests,
    so a slice's Linux run can come before its merge (d4b1 had merged with four
    `driver_test.py` tests failing on Linux alone). It used to refuse a worktree. It now first
    rewrites the worktree's `.git` link, which git on Windows writes as `C:/...`, to name the
    git folder by a relative path, which both gits follow, as they do a submodule's link. A
    one-off runner (`.tmp/lead/wsl_worktree_e2e.py`) pointed the script at the idle
    worktree `lean_review`: it relinked it and passed `driver_test.py`, which runs git at
    import, on WSL. `git worktree remove`, `prune` and `list` work on a relinked worktree;
    `move` does not rewrite the link, so a moved one needs `git worktree repair`. Its tests fail on each wrong version
    tried (`perturb_check.py`, list `.tmp/lead/cycle/wslworktree_perturbations.py`). With it,
    `.tmp/lead/vps_script_test.sh` is needed only when WSL will not start, and
    `.tmp/lead/verify_driver.sh` is no longer needed for the Linux half;
    - [x] **S1wslworktree** 2026-11-28 one SWE-2.1 High round over `44b7daaf`, as for any
      script of the lead's own (rulings `.tmp/lead/cycle/rulings_s1wslworktree.md`): 3 of
      10 accepted, none changing a real run's outcome. Tests now hold that the new link
      replaces the old in one step and that a mistyped test leaves the link alone, and the
      texts say how the check was run and what a moved worktree needs. The loop is closed;
  - [x] **compare** 2026-11-28, both on `557f7237`: `just gates-wsl` passed in 340 s, its
    `target/` kept between runs (16 GB, trimmed past 30 GB, so WSL's disk image, 27.4 GB
    now, grows by about 14 GB at most). `just gates-remote` passed in 7 min 39 s of gates,
    cold since the VPS deletes its `target/` after each run (peak 11.1 GB), after about
    five minutes' wait for the mutation lane's shard, whose lane it holds meanwhile: about
    13 minutes in all. Its first try failed: the VPS's Python lacked psutil, which
    `run_tests.py`'s process-tree tests read and CI installs, unseen while the checkpoints
    ran `--local`; Debian's `python3-psutil` is now installed there (`RUNBOOK.md`);
  - [x] **pipelinewsl** 2026-11-28 (the lead's recommendation, applied; DECISIONS
    2026-11-28 "the checkpoint's Linux gates run in WSL"): `just pipeline` runs its Linux
    gates in WSL (`just gates-wsl` on the commit gated) and refuses at once when WSL's VM
    will not start; `--remote` runs them on the VPS as before, and `--local` neither.
    `pipeline.py` had no tests: `pipeline_test.py` now holds each form's checks and steps,
    the gate's guards and marker, where the commit is read and where its steps run, and
    fails on each wrong version tried (`perturb_check.py`, list
    `.tmp/lead/cycle/pipelinewsl_perturbations.py`). The WSL clone now fetches
    `refs/checkpoints/` as well as the branches, so a commit amended on main while the
    pipeline runs is still there to gate, as it was for the VPS's snapshot of the gate's
    tree; its test failed without the fetch on Linux. The first `just pipeline` of the new
    form passed on its own commit, `84768174`: the checkpoint, then the Linux gates in WSL
    in 309 s;
    - [x] **S1pipelinewsl** 2026-11-28 one SWE-2.1 High round over `84768174`, as for any
      script of the lead's own (rulings `.tmp/lead/cycle/rulings_s1pipelinewsl.md`): 10 of
      18 accepted, none changing a real run's outcome, so the loop is closed. The tests now
      hold the gate's checkout, guards and marker, where the commit is read and where its
      steps run, the remote lock, and the recipe `wsl_gates.sh` runs; the texts say
      `--remote` waits for another remote gates run. Two of the accepted need more than a
      test:
      - [x] **hold** 2026-11-28 `ba05eaee`: `just gates-wsl` makes the PC lane's hold
        unless it is there, waits for the lane's shard by taking `mutants.RUN_LOCK` (which
        a PC shard holds while it builds), and deletes the hold after unless it was there
        before; `wsl_gates.sh` gives the gates `~/gates/tmp` as their `TMPDIR`, emptied at
        each start under the clone's lock. Nine wrong versions of the hold and three of the
        temp folder fail the tests (`.tmp/lead/cycle/wslhold_perturbations.py`, the three
        by hand in WSL); the fixes of a closed loop, owing no round.
  - [x] **trial1** 2026-11-26: `%USERPROFILE%\.wslconfig` caps the VM at 4 processors and
    8 GB. `just gates` passed at `a0e0e243` as `utwbuild`, in a clone on WSL's own disk
    (`~/gates/utw`, fetched from this repository's git folder like `wsl/build.sh`), in 1,417 s
    with clippy already built (about 2 min more cold) and two Windows builds running beside
    it; its `target/` holds 12 GB in WSL's disk image, which grows and does not shrink by
    itself. Python is a venv (`~/gates/venv`: 3.13, with the script tests' packages at CI's versions),
    which `setup.sh` makes. The first runs found
    two Linux failures in an unpushed commit, both fixed (`c0852606`, `a0e0e243`). Left: the
    VPS run's time to compare, a recipe for it (the trial's script is
    `.tmp/lead/wslgates_trial.sh`), and the disk image's growth.
  - [x] **wslstart** 2026-11-27: WSL's VM refused to start in the morning
    (`HCS/ERROR_NO_SYSTEM_RESOURCES`, three tries, one after `wsl --shutdown`, with 12 GB
    of memory free against the VM's 8 GB), then started at 13:16 with nothing changed; the
    cause is unknown. If it recurs, read the commit charge (Task Manager's "Committed")
    before anything else, since free memory did not explain it;
  - [x] **trial2** 2026-11-27: the checkpoint's Linux gates passed at `1900348b` on WSL
    (`.tmp/lead/wslgates_run.sh`), in 329 s with the build cache of trial1, standing in for
    the VPS's while its lane ran the rolling job. The first two runs stopped at the roadmap's
    tests: WSL had no Node.js, then only 22.04's own 12, which cannot parse the tests' `??`.
    `setup.sh` now installs Node.js 20 from NodeSource, and WSL has it. Left as trial1
    says: the VPS's time to compare, a recipe, the disk image's growth (`target/` 15 GB).
    WSL 3.0.5, kernel 6.18.58; `vmcompute` and `WslService` running, `LxssManager` stopped;
    the Hyper-V compute log needs an administrator to read. `memory=4GB` failed the same way
    (2026-11-27, with 10.6 GB free; set back to 8 GB), and no other VM was running (VMware
    Workstation's services idle, installed long before). Left to try: the PC's next restart
    (the last was 2026-11-25; WSL started after it until 2026-11-27);
- [ ] **RESUME** Before work on the suite resumes (the maintainer, 2026-11-26): the move to the
  new system drive, and the workflow improvements queued since 2026-11-26. The suite resumes
  only once every step of `optimize` is done (the maintainer, 2026-11-28), `CYCLE` aside,
  which no driver step waits for (the maintainer, 2026-11-28; `warm` still after `deep`): `CYCLE`
  resumes at the maintainer's go, and the main work does not depend on it (the maintainer,
  2026-11-28). Those steps
  remove work that adds no rigor, never rigor itself: tests still running once a mutant is
  caught, tests that do not reach the mutated code, tests heavier than their case needs.
  - [ ] **migration** Windows moved to the 905P: waits on the maintainer's two lists, and is
    postponed until the maintainer starts it;
    the rest of the work goes on meanwhile (the maintainer, 2026-11-27). Asked on 2026-12-01
    when to hold the work for it, then told to go on while the lists are prepared. When the
    maintainer calls the hold: no new run launches, the runs going end and are merged or
    ruled, this PC's mutation lane is held (the VPS lane goes on), and the handover's first
    Next says to wait for the migration and start nothing. The plan's Phase 0 also asks for
    the paths slice to be landed or deferred (recommended: deferred) and offers a push first;

  - [~] **optimize** the queued improvements: `WSLGATES` and `CYCLE` above (`CYCLE` on Fable,
    at the maintainer's go), the mutation
    driver's `warm` and `driver` steps below (`LEAN` and `TESTSCRATCH` resolved);
    - [x] **personal** 2026-11-27 `c88f6153`: `scripts/commit.py` warns when a message, or a
      line the commit adds, may say something personal about the maintainer (CONTRIBUTING
      "Commits"); its tests passed on Windows and, with WSL down (`WSLGATES/wslstart`), on the VPS;
    - [x] **scriptedlines** 2026-11-27 `155a09ae`: `scripts/commit.py` prints the lines the
      roadmap page it rebuilt changed, apart from the other files', which git's summary
      counts together (the maintainer's ask); its tests passed on Windows and on the VPS.
      - [x] **S1scriptedlines** 2026-11-27, SWE-2's round: 1 accepted (a test of a binary
        file beside the worklog), so the loop ended; no review is owed;
    - [x] **roadmapdiff** 2026-11-27 `aa38ed7b` (the maintainer's ask; DECISIONS
      2026-11-27 "the roadmap page places its timeline's rows when it opens"): the page
      computes its timeline's vertical positions when it opens
      (`scripts/pages/roadmap_layout.js`, run by the page and by the tests through node),
      so a new step adds two or three page lines; the order, lanes, columns and wrapping stay in
      `roadmap.py`. SWE-2 implemented it; the lead's review fixed the "now" line, which
      had no position when no step was in progress or done that week. In Chromium the page matches the old one element by
      element, with and without steps in progress. Its tests pass on Windows and on the VPS,
      which now has node for them;
      - [x] **roadmapcols** 2026-11-27, merge `7eb9245a` (SWE-2): the rows take their lane's
        x from the lane's line when the page opens, so a lane moving to another column
        changes that lane's line alone (in `79c169f9` a lane added moved others' columns and
        rewrote about 40 rows). Its tests pass on Windows and on the VPS, and in Chromium the
        page lays out as before, element for element;
        - [x] **S1roadmapcols** 2026-11-27, SWE-2's round over `dabd71ff` (rulings
          `.tmp/lead/rulings_s1roadmapcols.md`): 3 accepted, so the loop ended; no review
          is owed. A new lane column or a longer step ID still moves the label column and
          rewrites every row, which predates roadmapcols (`roadmaplabels`);
        - [x] **fixcols** 2026-11-27, the lead's fixes: the test helper `circles` returns
          only each row's height, and three docstrings say what the code does. Tests pass
          on Windows and on the VPS;
        - [x] **roadmaplabels** 2026-11-27, no fix: since the page's look settled
          (`01a55ed7`), 9 of 131 page commits moved the label or description column, all
          from the worklog (two new lane columns, seven longer step IDs), and none of the 8
          since `aa38ed7b`. A fixed column would leave the page wider than its rows need,
          to spare about two rewrites of every row a day;
      - [x] **S1roadmapdiff** 2026-11-27 `782055a8`, SWE-2's round: 3 accepted (the
        page's own script now runs under test, with values worked out by hand; the lanes'
        ends and the band label asserted; a line count corrected), none on a real input,
        so the loop ended; no review is owed;
    - [x] **TSREVIEW** 2026-11-27: the review rounds on `TESTSCRATCH`'s slices b and c,
      rulings in `.tmp/duck_rulings.md`. The SWE-2.1 loop (**TS1**, fixed in **ts1a** and
      **ts1b**, merges `07781646` and `008bcacd`; **TS2**, `712ccf84`), Carbon's paid round
      (**paid**, ruled as TSP, fixed in **tspfix**, `07f19592`: helper docs link `fresh`, the
      hook-swapping tests install its hook first) and a SWE-2.1 round over those fixes
      (**TS3**, three accepted, docs only, which ends the loop). No review is owed;
  - [ ] **axiom** [after optimize] an Axiomatic Design pilot, on SWE-2: the suite's functional
    requirements split level by level, each mapped to the crate or module that meets it, and
    each level's design matrix checked for coupling (diagonal is uncoupled, triangular is
    decoupled only when its parameters are set in order). Levels 1 and 2 for the whole suite
    and level 3 for the Compiler alone, then a cross-family check.
    Since Cargo refuses dependency cycles between crates, coupling can only show inside a
    crate or through shared data and texts kept in step by hand. Whether the other tools'
    level 3 follows depends on what the pilot finds.
- [x] **ROADMAP** A roadmap page for the maintainer (DECISIONS 2026-11-23 "the worklog stays Markdown,
  and a roadmap page is generated from it"), in steps:
  - [x] **now** a "Now" block at the top of this file, one line per thread in flight (what, state,
    what it waits on, link); the handover keeps only session mechanics and points here:
    written 2026-11-23;
  - [x] **page** 2026-11-24: `scripts/pages/roadmap.py` writes `docs/maintainer/roadmap.html` from
    this file (merged `c8977365`, the timeline after the maintainer's first look), and
    `commit.py` makes it again in every commit (not a merge) that changes this file, the
    maintainer having approved the page;
  - [x] **audit** the Issues section audited (each open issue checked against today's code: closed,
    kept, or made a step) and its resolved entries pruned: 2026-11-23, SWE-2 read-only in
    three parts. 13 closed, 3 made steps (two already tracked, Fox per-kit models added to
    the post-0.0.2 paragraph), 25 resolved entries pruned, 88 left;
  - [x] **issues** [after audit] the Issues section stays here (2026-11-23): AGENTS.md names this file its home,
    `scripts/pages/roadmap.py` counts its open entries, and pruned it no longer crowds the file;
  - [x] **ids** every item and sub-step under "Where the work stands" given its checkbox, its
    ID and its `[after …]` dependencies (this file's header): the lead, 2026-11-23;
  - [x] **timeline** [after page, ids] the page shows each step's ID, and a vertical timeline
    with a lane per thread run in parallel and an edge from each step to what it waits on,
    drawn as an SVG by `scripts/pages/roadmap.py`: open steps above, done ones below on their
    item's lane, dated by the commit their line names; `roadmap.py` refuses a worklog
    breaking the header's convention. SWE-2, merged `02da4763` with the lead's fixes; the
    new sample is on the tasks page's card.
- [ ] **CALL** The `call` mutant kind's backfill (DECISIONS 2026-11-23 "a `call` extra mutant kind"):
  about 3,900 mutants over every crate, smallest first, on the VPS alone as whole-crate runs
  are. Each crate's survivors (`.tmp/call_backfill/<crate>.missed.txt`) are triaged as
  CONTRIBUTING "Mutation runs" says, the missing tests going into SWE-2 slices crate by crate:
  - [x] **G7** the trial on `export_grid`: 8 survivors, all missing tests, now tested
    (merged `863813d8`);
  - [x] **RX** the extra kinds run on the VPS without cargo-mutants (SWE-2,
    `.tmp/call_backfill/brief_remote_extra.md`; merged `490fd68b`, one rework);
  - [~] **backfill** [after RX] `.tmp/call_backfill/run.py` over every other crate, started
    2026-11-23 once the checkpoint left the VPS (a first local start was stopped in its third
    crate, `pipeline`, after two with no survivors, `pes_strings` and `vtree`): 13 crates
    run, then `studio` stopped it, its baseline failing the drafts' help test on Linux (fixed
    in `efed4913`, the test Windows only); running again from `studio`. Paused after
    `export_upgrader` (2026-11-24, the maintainer's suggestion): the three crates left,
    `studio_core`, `team_compiler` and `save_editor`, are the largest, and wait for TESTSEL's
    `extras` step;
  - [~] **triage** [after backfill] each crate's survivors triaged, the missing tests in
    SWE-2 slices crate by crate. The 71 survivors of the 14 crates finished by 2026-11-24
    are ruled: 16 excluded (equivalent, or seen only by an OS or a GPU), two timeouts that
    are catches, the rest missing tests or dead code in eight SWE-2 slices, all merged by
    `68e678a5` (two more survivors ruled equivalent in review: one excluded, one statement
    removed); the crates still running get the same triage. `ruleset_editor`'s 57 survivors
    in its view wait until its draft is buildable, since its built UI is not worked on before
    then; its other 4 are missing tests of the rules text. `pes_model`'s 30: five timeouts
    (catches), one excluded as equivalent, 24 missing tests; those and `ruleset_editor`'s 4
    are tested, in three SWE-2 slices merged by `37059dcb`. `export_upgrader`'s 33: eight
    excluded as equivalent, three in a dead block of `output_issues`, now removed, and 22
    missing tests, now written, in two SWE-2 slices merged by `c07d0376`;
  - [x] **teamrows** 2026-11-24, no change: `teams_list`'s reconcile tests keep their
    synthetic rows (750 `/zz/`, 701 `/co/`), which the test-data rule allows in a format's
    own tests;
  - [ ] **figures** [after backfill] CONTRIBUTING's time for the extra kinds given each
    crate's measured run;
  - [x] **winextra** 2026-11-24 (SWE-2, branch `sk/winextra`): the extra kinds' survivors in
    Windows-only code (`WINDOWS_ONLY_EXTRA`) are rerun here when a whole run is collected.
- [x] **DRAFTHELP** The drafts' help made from the build's, 2026-11-23 (`core/gui.md` "Prototypes before
  implementation", `f5c2934d`): `docs/prototypes/help.js`, written by `just draft-help` and
  checked by a test in `studio` (SWE-2, merge `7d8d2c15`); the drafts draw their help window
  and log lines from it (`3041aec7`). A changed topic or catalog row now fails that test
  until `just draft-help` runs.
- [ ] **TIER** [after TESTSEL] A mutation tier between `mutants-diff` and whole-crate runs (DECISIONS 2026-11-23 "a tier
  between `mutants-diff` and whole-crate runs"), built while the `call` backfill runs
  (DECISIONS 2026-11-24 "TIER is built while the `call` backfill runs"), in slices:
  - [x] **diff** 2026-11-24 (`d94498cc`, its SWE-2 round's fixes `b52fe547`): `mutants-diff`
    runs the extra kinds after each crate's cargo-mutants run, over the lines the diff added;
  - [x] **closure** 2026-11-24 (`fe44b001`, its SWE-2 round's fixes `2d142765`):
    `.cargo/mutants_checked.toml` records each crate's last triaged whole-run commit
    (`just mutants-checked`), and `just mutants-closure` runs `mutants-diff` since it;
  - [ ] **seed** [after closure] the record starts empty: the lead fills it with each crate's
    last triaged whole run, where the log names its commit;
  - [x] **rolling** 2026-11-24 (`1506d7f3`, docs `80043b4e`, its SWE-2 round's fixes
    `bf7b6aa0`): `just mutants-rolling` runs whole-crate runs one after another on the VPS,
    the crate checked longest ago first; a phase closes on `mutants-closure`;
  - [ ] **start** [after rolling] the job starts on the VPS once the `call` backfill ends;
- [x] **TESTSEL** Evaluate running only the tests that cover each mutant (the maintainer, 2026-11-23: worth
  a look, since it could cut a mutant's cost tenfold):
  - [x] **split** 2026-11-24 (`.tmp/testsel_split.py` over each run's `outcomes.json`): with
    `cargo test` (the whole `save_editor` run of 1,172 mutants, a partial remote one) the
    tests took 94-96% of the time; with nextest, which stops a mutant at its first failing
    test, they take 46% (`export_grid`, 97 mutants) to 68% (`team_compiler`, 71): a caught
    mutant's tests take a median 1.4 s and 15 s, a missed one runs the whole suite (60 s in
    `team_compiler`). So selection can speed a run 1.9-3.1 times at most, not tenfold: the
    builds stay, and so does nextest's listing of every test binary;
  - [x] **trial** [after split] run anyway, on `team_compiler` (the maintainer, 2026-11-24:
    "even a 2x improvement is a huge amount considering tests can sometimes take up to 70
    hours"); SWE-2 builds the script (`.tmp/testsel/`), the lead runs it. The plan: each test's line
    coverage recorded once (`cargo llvm-cov`), each mutant run with only the tests covering
    its line, against the same mutants run with the full suite, the time measured both ways.
    Identical caught and missed sets make it a drop-in for every tier. A selection that
    misses some catches still serves two ways if it is fast enough (the maintainer,
    2026-11-23): as a new lowest tier, or as an exact one with its survivors run again on
    the full suite. A catch under selection is sound (one of its tests failed), so only its
    survivors can be wrong, and they are few.

    Result (2026-11-24, 60 mutants of `team_compiler`, `.tmp/testsel/trial60.log`): every
    mutant had the same outcome both ways. The tests ran 4.8 times faster (1,622 s with the
    full suite, 338 s selected), but the whole run only 2.0 times faster, since the builds
    (940 s) are the same both ways. 18 mutants' selections were too long for one nextest
    filter (over 30,000 characters), so they ran the full suite both ways, and their time
    counts in both. Both ways ran under the Python test runner, which starts Python again
    for every test; the compiled runner (RUNNER) removes that cost, and removes more of it
    from the full suite, which runs more tests.
  - [x] **adopt** [after trial] selection in the whole-crate runs on the VPS (DECISIONS
    2026-11-24 "the whole-crate runs select each mutant's tests through a stand-in for
    cargo"):
    - [x] **wrap** 2026-11-24 `31554811`: `scripts/mutation/select_tests.py`, which
      cargo-mutants runs in cargo's place, adds the filter of the tests covering a mutant's
      changed lines and otherwise runs cargo unchanged;
    - [x] **cover** 2026-11-24 `de51563f`: `scripts/mutation/coverage_map.py` runs each
      test alone under instrumentation and writes each listed mutant's filter (74 of 77 on
      `teams_list`); a test whose coverage cannot be read fails the map. Their SWE-2 review
      round (5 accepted, the loop ends) is fixed in `b02123d4`;
    - [x] **wire** 2026-11-24 `dfad127c`: the remote job builds the map, then runs
      cargo-mutants with the stand-in. Measured on `ruleset_editor`: 474 mutants in 4,702 s
      (about 9.9 s each, against the cost table's 32.0 s unselected), 427 caught, 6 missed, 41
      unviable; the 6 survivors were missed on the full suite too, so selection lost no catch.
      The job peaked at 8.56 GiB under its 11.83 GiB cap with the extra pass at two jobs;
    - [x] **extras** the extra kinds' runs (`scripts/mutation/extra_mutants.py`, their own
      loop per mutant, on `cargo test -p` until `backend`) take what the whole-crate runs
      have; then the `call` backfill resumes on its three largest crates:
      - [x] **backend** 2026-11-24 `3bc51827`: one test command for both runners
        (`mutants.test_command`, from `.cargo/mutants.toml`), so the extra kinds get nextest
        (mutfast had changed only cargo-mutants' config); outcomes from nextest's exit codes.
        Its SWE-2 round: 2 accepted (the config check now stops both runners on a key only
        one honors; the run's folder is asserted), the loop ends;
      - [x] **parity** [after backend] the rest of what cargo-mutants' runs have, each
        measured on one crate before the backfill resumes:
        - [x] **phases** 2026-11-24 `bc497a8f`: each mutant is built, then tested, as
          cargo-mutants runs them; the test phase times out by `.cargo/mutants.toml`'s
          rule (it was 3x a baseline holding a cold build); a test killed at the memory
          cap counts caught; the remote's one-job build cap for the extra pass and the
          coverage map is gone. On `cpk`'s `call` pass: the same outcomes, 154 s against
          135 s;
        - [x] **jobs** 2026-11-24 `4effe761`: two mutants at once, each in its own copy
          with half the CPUs for its tests (`mutants.JOBS`, read by both runners), and
          cargo-mutants' runs count a test binary that never started (`0xc0000142`)
          untested, as the extra kinds do. On `cpk`'s `call` pass: the same outcomes, 119 s
          against 154 s. On the VPS (`ruleset_editor`, 280 mutants in 2,794 s), the job
          peaked at 8.9 GiB under its 11.84 GiB cap, against 9.27 GiB for the last pass
          run one at a time with the cap;
        - [x] **jobs3** 2026-11-25: three jobs for the remote's extra pass, not adopted:
          on `save_editor` the disk filled at mutant 195 of 846, so `REMOTE_EXTRA_JOBS` stays
          at two. Sampled at two jobs: each copy's `target/` reaches about 18 GiB with its
          first build, then grows about 25 MB per mutant (the incremental cache), the tests
          leave nothing, and the coverage map's build holds 24 GiB beside them. A third copy
          does not fit that disk on this crate; the CPUs left idle stay a cost of two jobs;
        - [x] **mapcache** 2026-11-25: the remote job removes the coverage map's build
          (`tree/target/llvm-cov-target`) once the map has written its selection, before the
          pass copies the tree; the next map rebuilds it, its cost read on the first rolling
          crate's log;
        - [ ] **nodebug** 2026-11-25: mutation runs build with the `mutants` profile (dev
          without debug info). Check on the next local run of a crate measured before (the
          `studio` diff crate: 108 s baseline build, `mutants.diff/studio/`): its baseline
          and per-mutant build seconds against those, and no `.pdb` in its copies;
        - [ ] **mold** [after nodebug] weigh `mold` for the VPS's links: it links ELF only (no
          Windows executables, so this machine keeps `rust-lld`). Measure one crate's per-mutant
          build seconds on the VPS with it and without, set only in the remote job's
          environment, never in `.cargo/config.toml` (CI and the Linux gates would need it);
        - [x] **orphans** 2026-11-25 `a4776af7` (merged `74205bbc`): nextest starts each test
          in a process group of its own, so the extra pass's timeout missed a looping test,
          which ran on under `init` at a full core; `kill_tree` also kills the session the
          child leads. Its POSIX test is first run by the checkpoint's Linux gates. Its SWE-2
          round (with `rename`) accepted 4, none a run's defect: the loop ends
          (`.tmp/fixes/rulings.md`);
        - [x] **died** 2026-11-25 `57f88d90` (merged `8f1eb160`): the VPS was powered down
          from the hypervisor mid `color_tools`, and `rolling.recover` would have dated the
          crate from a dead half that tested no mutant of the main pass. `collect` returns
          whether the half died (before it or during its wait), and `recover` files the
          partial results with no `launched_from.txt`. Its SWE-2 round (with `oom`) accepted
          3: a collect that collected nothing (the VPS unreachable) still dropped the turn's
          record and wedged the job, and an untested exit code; fixed in `8d935432` (merged
          `315e5fa8`), ending the loop (`.tmp/fixes/rulings_oomdied.md`);
        - [x] **oom** 2026-11-25 `57f88d90` (merged `8f1eb160`): a kernel OOM kill, which a
          mutant counts as caught, went unseen without `sudo journalctl -k`. The job copies
          the unit's `memory.events`, and a fetch with `oom_kill` above zero prints it and
          writes `oom_kills.txt` beside the results;
        - [x] **memcap** 2026-11-25 `8d935432` (merged `315e5fa8`): in `cpk`'s rolling run a
          mutant's test grew to 14.6 GB, the unit's cap, and the cgroup's OOM kill also took
          the other worker's `cargo metadata`, leaving `utf.rs:405:49` untested (owed a rerun
          on the VPS). The job runs each test under `prlimit --data` at Windows' 6 GB
          (`REMOTE_TEST_MEMORY`, through the Linux target's runner), so it aborts alone;
          checked on the VPS with nextest beforehand. `dds_convert`'s rolling run, launched
          before it, reported `oom_kill 6`: its catches are owed a rerun under the cap, so its
          `launched_from.txt` is renamed `launched_from.oom_kills.txt`, leaving it undated like
          a dead half's, and the job picks it again next;
        - [ ] **memsum** 2026-11-26: the per-test cap does not bound the unit. In
          `export_upgrader`'s rolling run, under the cap, the unit reached its `MemoryMax`
          with every test below 6 GB, and the cgroup's OOM kill took a test of
          `kit_magic.rs:287:16` (`+=` to `-=` in `token_markers`) at 3.7 GB after 61 s, which
          counted it as caught (its log, on the VPS only: a caught mutant's log is not
          fetched, says `SIGKILL`). Its catch is owed a recheck here, as the fix would make
          it; the rest of the run stands (one kill, no other log names a `SIGKILL`). The
          cause: each worker runs its mutant's tests `cpus // JOBS` at a time, each under its
          own cap, so one mutant whose allocation runs away in code several tests share can
          pass the unit's cap with every test under 6 GB. The fix (DECISIONS 2026-11-26 "a
          test the OOM killer ends leaves its mutant untested"): in a run whose
          `memory_events` counts an `oom_kill`, a mutant whose log has a test ended by
          `SIGKILL` is not filed caught but rechecked here when the run is filed, beside the
          Windows-only rechecks, and takes that recheck's outcome; the VPS's caps stay as
          they are. A retest on the VPS would most likely meet the same kill. A test its
          `prlimit` cap stops aborts (`SIGABRT`), and nothing else on the VPS sends a test
          `SIGKILL` (no nextest `terminate-after`; a power-off is a dead half), so the signal
          tells the two apart. Caught mutants' logs stay on the VPS, so the job reads them
          there;
        - [ ] **shards** (the maintainer's idea, 2026-11-25) a long run here survives an
          interruption, losing one shard rather than the whole run:
          - [x] **local** 2026-11-25 `c0a34ad3`, `673c8b11`: a diff crate run here past
            `SHARD_SECONDS` runs as resumable shards (RUNBOOK "Mutation runs and the VPS");
            not `--iterate`, which a second interruption would rob of the first part's
            outcomes. One SWE-2 round: 5 of 10 accepted, fixed in `673c8b11`. Check on the
            first real long run here (with `STUDIO_MUTANTS_REMOTE` empty while a VPS half is
            out, since the cap of `BUSY_LOCAL_LIMIT_SECONDS`, two hours, still holds).
            Checked 2026-11-25 on CATCHUP's `studio_core` (532 mutants, 4 shards, each kept as
            it ended); its end failed, item `rename`;
          - [x] **rename** 2026-11-25 `a4776af7` (merged `74205bbc`): a results folder's move
            denied by a passing handle (WinError 5) crashed a diff run before its later crates;
            every such move retries a `PermissionError` for `MOVE_RETRY_SECONDS`, then fails
            naming both folders. Its SWE-2 round: item `orphans`;
          - [x] **lock** 2026-11-25 `5e247656` (merged `5dd07b00`): the run lock splits into a
            tree's, the builds', the VPS's and the cost table's (RUNBOOK "Mutation runs and the
            VPS"), so a long diff run from a second worktree runs beside the rolling job; the
            test module fails any test that reaches ssh. Its SWE-2 round (four parts) accepted
            a split that could send another tree's snapshot, a refused split ending the whole
            diff run, and tests that pass with a lock removed (`.tmp/lock/rulings_code_r1.md`);
            rework 2 fixed them (`3492e4c5`, merged `fb4b68bb`). Its SWE-2 round accepted 7,
            none a run's defect, so the loop ends with rework 3 (tests and wording;
            `.tmp/lock/rulings_code_r2.md`); then item `deep`;
          - [x] **split** dropped 2026-11-27: the driver's shards replace the split (DECISIONS
            2026-11-27 "the driver deals shards to both machines");
          - [ ] **warm** 2026-11-25 (the maintainer: an improvement keeps its own costs as small
            as it can, RUNBOOK "How the work runs"), once `deep`'s slice S4 has merged, since
            both edit `mutants_diff.py`: each shard starts with a
            cold build of its crate in each of its copies (152-176 s against 3-25 s for every
            later build, CATCHUP's `save_editor` shards 1-4), about a tenth of a 25-minute
            shard. The shards share one snapshot: warm its `target/` once and run them with
            `--copy-target=true`, once the copy's time and disk are measured against the cold
            build. The same measurement checks why each copy's first test also runs longer
            (350-730 s against 75-510 s). A candidate for the VPS, weighed in the same
            measurement: `kache` (a `rustc` wrapper caching compiler outputs across
            checkouts), which restores by hard link on Linux; on Windows it copies bytes, so it
            would save no disk here. Here, sccache is weighed the same way (the maintainer,
            2026-11-26: a moderate disk cost is fine for speed). A compiler cache serves only
            each copy's first build: every mutant changes its own crate's input and so the
            crates built on it, and a link is never cached. So the measurement first splits a
            copy's cold build (`--timings`) into dependencies and the workspace's crates. A
            cache serves only the dependencies, while the warm copy serves both;
        - [~] **driver** 2026-11-26 (DECISIONS 2026-11-26 "one mutation driver owns both
          machines", "the VPS lane drives itself"; 2026-11-27 "the driver deals shards to both
          machines", "this PC's lane runs the rolling job's shards", "a Task Scheduler task
          starts the driver at logon"): the separate commands that each take locks give way to
          one driver, pictured on `maintainer/driver.html` (removed in `d4b5c`); next, its slices, planned from a
          SWE-2 map of the code it replaces and keeps (`.tmp/lead/driver/swe_map.md`, the map
          in `swe_map.findings.md`), then listed under this item. Two lanes, this
          PC and the VPS, and a queue of jobs, each job a crate's
          mutants cut into cargo-mutants shards of about `SHARD_SECONDS`. A lane that ends a
          shard takes the next: a queued job's first (a checkpoint's or a closure's diff crates,
          the extra kinds' runs), else the rolling job's, from its oldest-checked crate, on
          this PC's lane too (at below-normal priority, all cores; the slice that lands it
          rewrites RUNBOOK "Mutation runs and the VPS", whose whole-crate runs go to the VPS
          alone until then). So
          queued work waits at most one shard on either lane, and a run past
          `SPLIT_THRESHOLD_SECONDS` gets at least two shards, taken by whichever lane frees
          first: this replaces the split by files and its share tables, the faster lane simply
          taking more. Each lane runs a job's baseline once, in its first shard of it. A
          `LOCAL_ONLY_CRATES` crate's shards go to this PC alone. The VPS lane runs on the VPS,
          goes on with this PC off from the jobs and snapshots already sent, builds a job's
          coverage map once before its first shard there, and keeps each shard's results until
          this PC fetches them. The fetch, the filing, the Windows-only rechecks and the
          survivors list run on this PC between its shards, and never hold the VPS's next one.
          State lives on disk: the queue a folder of job files, a shard claimed by a rename,
          its results a folder of their own, so a restarted driver goes on from the folders
          and this PC's starts at logon (a Task Scheduler task). A hold per lane, replacing
          `.tmp/rolling.hold`, takes effect when its shard ends: this PC's for an in-game check
          on a Fox version, a restart or a build slot the lead needs; the VPS's for
          `gates-remote` (WSL's gates, if `WSLGATES` lands, hold this PC's instead). Each
          shard's tree copies live in its folder and go when it ends, and the driver at start
          deletes those of shards not running (`COPYGROWTH`). The commands that queue work
          read their job's folder from any tree; none runs cargo-mutants itself. Isolation, not
          locks: each run's timings a file of their own, merged when the estimate reads them;
          the VPS's shards and `gates-remote` in clones of their own; one guard per machine so
          one driver runs there. No test selection here: the coverage map runs on Linux only.
          `memsum` and `warm` carry over, and `shards`' `split` goes with the split; `deep`'s open
          fixes (S1-S7) wait for a triage of which the driver makes moot (races between
          separate commands) and which it keeps (diff parsing, outcome accounting);
          - [x] **d1** 2026-11-27, merge `bc935014`: the queue on disk and this PC's lane,
            `scripts/mutation/driver.py` (`just driver queue <crate>`, `just driver run`),
            whole-crate jobs only, beside the old commands and replacing none. A restart
            puts back its lane's claimed shards and finishes jobs whose shards all ended; a
            job with untested mutants exits 1. Its 20 tests pass on Windows and Linux;
          - [x] **d2** [after d1] 2026-11-27: the VPS lane, in three slices. A job sent to the VPS keeps
            its shards' markers there alone, and both lanes claim by a rename on the VPS: two
            machines cannot share one rename, and the VPS is the one that stays on;
            - [x] **d2a** 2026-11-27, merge `2c86c0d0`: the VPS lane itself. `queue` sends
              a job (its tree, `job.json`, the markers) unless the host is unreachable, its
              cargo-mutants version differs or the crate is `LOCAL_ONLY_CRATES`'s, and the
              job then stays this PC's; `just driver deploy` installs the lane as the VPS's
              `studio-driver` service. There each shard runs in a memory-capped
              `studio-shard` unit, and the lane waits while `studio-mutants` or
              `studio-gates` runs, below the disk floor, or under `hold-vps`;
              `remote_refusal` refuses while a shard runs. Its trial ran `color_tools` in
              two shards (7 and 4 minutes) with the outcomes of the crate's last rolling
              run: 207 caught, the same 5 missed, 2 timeouts, 16 unviable;
            - [x] **d2b** 2026-11-27, merge `382014e8`: this PC's side. It claims a sent
              job's shards on the VPS, and between its own shards puts back the ones it lost
              and fetches the VPS's finished ones (all but caught mutants' logs). Its finish
              rechecks their Windows-only survivors and removes the VPS's copy. Its tests
              pass on Windows and Linux (the VPS). Not done: a VPS copy whose removal failed
              at the finish stays there (no shard results, no `.todo`, so the VPS lane
              ignores it);
            - [x] **d2c** 2026-11-27, merge `9286249f`: the VPS lane builds each job's
              coverage map once, before its first shard of the job, in the shards' unit, and
              its shards run each mutant's tests alone (`select_tests.py` in cargo's place).
              A failed or killed map leaves the shards the full suite and is not retried; one
              a dead driver left half built is rebuilt. This PC's shards keep the full suite.
              Its tests pass on Windows and Linux (the VPS). d2b and d2c are deployed
              (2026-11-27). d2b's first real run finished the trial job on this PC: it
              fetched both shards, filed the job and removed the VPS's copy;
          - [~] **d3** [after d2] the rolling job's shards when nothing is queued, on both
            lanes, in two slices (SWE-2's code map of what it replaces:
            `.tmp/swe_map_d3.findings.md` in the `review_lean` worktree);
            - [x] **d3a** 2026-11-27, merge `efa83a28` (DECISIONS 2026-11-27 "a job's extra
              pass runs as shards of its own, on the VPS lane"): `just driver queue <crate>
              --extra` cuts the crate's extra pass round-robin into extra shards after the
              cargo-mutants ones, which the VPS lane alone runs, after a coverage map that
              covers the extra kinds; the finish adds their survivors and reruns here those
              only a Windows-only test catches. SWE-2 implemented it; the lead's review made
              an extra survivor alone set the code 2, as a whole run's summary does, and gave
              a crate with no extra mutant no extra shard. Its tests pass on Windows and on
              the VPS. Deployed 2026-11-27, once the `LEAN/pilot` job had ended;
              - [x] **S1d3a** 2026-11-27, SWE-2's round over `684f1e96`, in two parts
                (rulings `.tmp/lead/rulings_s1d3a.md`): 7 accepted, two on real runs. A VPS
                shard's memory figures never came back to this PC (the unit kept the
                cgroup's file names, the fetch asked for others), so an OOM kill in a shard
                went unreported, a fault older than d3a; and an extra pass of few mutants
                could get empty shards, each still running the crate's whole baseline. The
                rest: a code of 2 with no survivor listed read clean, an untestable guard,
                three texts, a test gap;
              - [x] **f1d3a** 2026-11-27, merge `76b52dbb` (Opus): a VPS shard's memory
                figures reach this PC (the unit script and the fetch read one table of
                names), a job's 2 clears only when a recheck caught every survivor, an
                extra pass gets no more shards than mutants, and the texts match the code.
                Its tests pass on Windows and on the VPS; the VPS lane runs the new shard
                script once redeployed (`switch`);
              - [x] **S2d3a** 2026-11-27, SWE-2's round over `a163b399` (rulings in
                `.tmp/lead/rulings_s1d3a.md`): 1 accepted, not on a real input, so the
                loop ended and no review is owed;
                - [x] **f2d3a** 2026-11-27 `5fe19abc`, in d3b2's merge: a test that a job
                  whose shard timed out (3) beside its survivor keeps its 3 when the
                  recheck caught the survivor, red with `finish`'s `code == 2` dropped, and
                  `unit_script`'s docstring saying where its seconds count from;
            - [ ] **d3b** [after d3a] the rolling job itself (DECISIONS 2026-11-27 "the
              rolling job becomes this PC's driver's, filing each job under
              `mutants.rolling/`"), in two subslices. The finish stays the point where
              `memsum`'s recheck of tests the OOM killer ended will run;
              - [x] **d3b1** 2026-11-27, merge `5a5a6828` (Opus): when the queue holds no
                job, this PC's driver (`just driver run`, not `--once`) queues the crate
                checked longest ago, with its extra pass, only once it is sent to the VPS,
                and tries again half an hour after a try that queued nothing. `job.json`
                records the launch commit, and a rolling job's finish files it under
                `mutants.rolling/<crate>/`, `launched_from.txt` last. `rolling.py` and
                `just mutants-rolling` are gone, the lanes' hold files replace
                `.tmp/rolling.hold`, and RUNBOOK, CONTRIBUTING and the dev cycle chart say
                so. Its tests pass on Windows and on the VPS. Left for later slices: an error
                while queuing ends the driver, which nothing restarts (d5's logon task), and
                the finish's move needs the tree on the driver's drive (C:);
                - [x] **switch** 2026-11-27: the rolling job moved to the driver, which
                  runs on both lanes from 17:05 (`.tmp/driver_pc.log`). `rolling.py`'s
                  last run, `save_editor`'s, launched at 12:45 before that crate was left
                  out, was stopped at 19:07 on the maintainer's word (the exclusion
                  covers it): its VPS unit `studio-mutants`, then its process tree here
                  (`.tmp/lead/stop_rolling.py`); `.tmp/rolling.hold` and
                  `mutants.rolling/current.txt` are deleted. It had finished its extra
                  pass and 184 of its 3,193 mutants; nothing of it is filed, and the
                  results left on the VPS under `~/studio-mutants/` are not collected. At 18:04 the VPS half was at 912 of 1008 extra mutants. The
                  checkpoint's gates on `d53d5a0c` run meanwhile (`just pipeline --local
                  --no-mutants`, `.tmp/pipeline_d53d.log`); once they pass, main is pushed
                  up to `0923d311`, the last commit the maintainer's yes of 2026-11-27
                  covers, and later commits wait for the next yes. The mutation step runs
                  with the driver, by a later checkpoint;
              - [x] **d3b2** 2026-11-27, merge `60749546` (Opus): `just gates-remote` and
                `just remote` make the VPS lane's hold, wait for its running shard to end
                and delete the hold unless it was there before, so the checkpoint's Linux
                gates no longer need it made by hand. A finished job's `result.json` lists
                as "starved" the catches whose log shows nextest's `TIMEOUT` and no `FAIL`
                (`mutants.starved_catches`): they stay caught, as DECISIONS 2026-11-27 "a
                test past 180 seconds fails in every run" says, and RUNBOOK says to read
                their logs first. Only this PC's shards keep caught mutants' logs, so only
                theirs are read; `memsum`'s `SIGKILL` reading can take the same shape. Its
                tests pass on Windows and on the VPS, and the VPS lane is redeployed;
                - [x] **S1d3b2** 2026-11-27, SWE-2's round over `76b52dbb..60749546`
                  (rulings `.tmp/lead/rulings_s1d3b2.md`): 3 accepted, so the loop ended
                  and no review is owed. The one on a real input: the hold's call, the
                  shard polls and the deletion had no timeout, so a link that hangs (as
                  one once did for five hours) would have stalled the gates for good; they
                  now stop after the module's poll timeout and read as an unreachable host.
                  The lead's fixes, with a docstring and a missing test;
          - [~] **d4** [after d3] (d3's code; its `switch` is not needed) the diff, closure
            and extra-kind commands and the checkpoint queue jobs and wait for their
            results; the file split, its share tables and the locks they made needed go;
            each run's timings a file of its own. In three subslices:
            - [x] **d4a** 2026-11-27, `1bc96820` (Opus; DECISIONS 2026-11-27 "a diff
              run is driver jobs, one per crate"): `just mutants-diff` and `just
              mutants-closure`, so the checkpoint too, queue one job per changed crate with
              the diff (`in.diff`) and wait for them, holding no lock, then file them under
              `mutants.diff/<crate>/`; they refuse when no driver runs on this PC. Both lanes
              take a queued job's shards before the rolling job's, a job gets no more shards
              than mutants, and an extra pass dropped because the job stayed here counts as
              untested. The old diff run's own path (`run_crate`, its busy cap, its local
              shards) is gone. Its tests pass on Windows and Linux (WSL). Its report's
              contradictions are ruled in `.tmp/lead/driver/rulings_d4a.md`: one race fixed
              in the slice, four items moved to d4b. Merged `f8b09dd5`; the VPS lane is
              redeployed with it. From here a checkpoint's mutation step needs this PC's
              driver running, which the `switch` starts;
              - [x] **S1d4a** 2026-11-27 SWE-2.1 High's round over `244b297f..f8b09dd5`,
                in two parts, ruled in `.tmp/lead/driver/rulings_d4a.md`.
                The code: 4 of 10 accepted, among them a diff job with extra mutants
                alone running the full suite for each mutant, and a diff run waiting without a
                word once the driver stops. The tests and texts: 12 of 15 accepted, all
                test gaps and stale texts. Scripts get one round, so the loop ends; the
                fixes go to d4b, whose own round `S1d4b` reviews them;
            - [ ] **d4b** [after d4a] `just mutants <crate>`, `mutants-collect` and the
              extra-kind commands queue jobs too; the split by files, its share tables,
              the remote half and the locks only they needed go, with the texts that still
              describe them (`REMOTE_ONLY`, the split: d4a's report lists them, rulings
              `.tmp/lead/driver/rulings_d4a.md` C5). Also from d4a's report: a per-tree lock
              a diff run holds through its wait, so two in one tree never mix their results
              (C6); this PC's lane syncing and finishing while held, skipping only the claim,
              so a diff run never waits out an in-game check (C8); `claim` skipping a job
              whose `job.json` vanished (C9); and a measurement of what the VPS's coverage
              map costs a small diff job against what its selection saves (C10). Also the
              fixes `S1d4a` accepted (the same file, its part a and part b headings),
              and a check that the tree's `extra_mutants.out` has one writer once the
              split is gone. Its code map is done (SWE-2 High,
              `4cc-studio-temp/review_cols/.tmp/swe_map_d4b.findings.md`). With
              `S1driver`'s accepted fixes too, that is past one review's size, so in four
              subslices, the first three fixes and the last the removal:
              - [x] **d4b1** 2026-11-27, merge `3b48de4e` (Opus): every ssh call of the
                driver has a timeout (the poll timeout for a short call, an hour for a
                copy); a queue stopped midway removes its half-made job; the VPS lane's
                start removes a send left for a day and empties its scratch folder, also
                emptied after each shard; the coverage map's instrumented build goes however
                the map ends; a held PC lane still fetches and finishes; a job removed
                mid-claim is passed over; an empty listing maps the extra mutants alone.
                Its tests pass on Windows and Linux (four failed on Linux alone at first,
                the fake VPS's fault, fixed by the lead after the merge). The driver is
                restarted and the VPS lane redeployed. Rulings on its report
                `.tmp/lead/driver/rulings_d4b1.md`: two fixes go to d4b2, and the lead
                widened the comment gate's review IDs;
              - [x] **d4b2** 2026-11-27 `c8847fad` [after d4b1] a job's result, in the same files: `S1driver` part
                b's 1, 2, 7, 12 and 15 (what a job lists as untested, its move, the extra
                recheck's own folder). Also d4b1's two accepted contradictions (rulings
                `.tmp/lead/driver/rulings_d4b1.md`): a held PC lane, which d4b1 made settle,
                finishes only a job whose finish builds nothing here, one needing a Windows
                recheck waiting for the hold to go, and RUNBOOK's hold paragraph says so
                (d4b1-C1; until then `hold-pc` is not used for an in-game check), a diff run
                waiting on such a job printing once that the hold keeps it; and a
                `queue` that fails after its send removes the VPS's copy too (d4b1-C2).
                Opus in `4cc-studio-temp/sk_d4b2` from `705e2866`, report
                `.tmp/sidelead/sk_d4b2.notes.md` there. Reviewed by the lead (rulings
                appended to `rulings_d4b1.md`): its one contradiction applied (a job is
                finished at the lane's next turn, so a hold made during its last shard
                applies), and the lead gave the tests' fetched VPS shard the `mutants.out`
                a real fetch brings back. Its tests pass on Windows and Linux; the driver
                is restarted and the VPS lane redeployed. Next: `d4b4`;
              - [x] **d4b3** 2026-11-27 `705e2866`: the diff runs, per `S1d4a`'s C6, aa-9
                and part b's accepted items but ab-6 (in d4b1) and ab-8 (in d4b4). Diff
                runs in one tree take turns (`.tmp/mutants.diff.lock`, never the tree lock
                while waiting), a diff run says when its driver stops, and the tests catch
                the wrong versions the review named. Its tests pass on Windows and Linux;
                the driver is restarted and the VPS lane redeployed. Its report caught a
                brief error (codes 1 and 0 could not tell `max` from `run_code`), whose
                prevention is a helium line;
              - [x] **d4b4** 2026-11-27, Opus, brief `.tmp/lead/driver/brief_d4b4.md`, report
                `.tmp/sidelead/sk_d4b4.notes.md` in `4cc-studio-temp/sk_d4b4` (DECISIONS
                2026-11-27 "a whole-crate run by hand is a driver job, and the remote half
                goes"): `just mutants <crate>` queues a driver job with its extra pass, on
                HEAD's commit; every whole-crate job is filed under `mutants.rolling/`;
                `mutants-collect`, `extra-mutants-remote`, the remote half, the split and
                `REMOTE_ONLY` removed. The lead's review fixed one test that failed on Linux
                alone (a path built under a patched `os.name`); the script tests passed on
                Windows and on the VPS's Linux. Merged `85785671`; this PC's driver restarted
                on it once its shard ended under `hold-pc` (no work lost), the VPS lane
                redeployed;
              - [x] **d4b5** 2026-11-28, its three slices merged, `d4b5c` last
                (`51489398`); its review is `S2d4b`, below. [after d4b4, pcmap] Its report's leftovers, and
                `S1d4b`'s accepted fixes (`.tmp/lead/driver/rulings_s1d4b.md`): the checkpoint pipeline's
                remote pre-check refuses whenever the VPS lane runs a shard (it does not take
                the lane's hold as `just gates-remote` does), so with the driver running a
                full `just pipeline` nearly always refuses; `mutants_diff.py` still reads a
                crate folder's `missed_all.txt`, which only the removed split wrote, and its
                texts still name the old whole run (its lines on "rolling run", "the commit
                its whole run's first line gives"); `run_code`'s docstring says an untested
                mutant is in no list, false for a driver job's `result.json`.
                `docs/maintainer/driver.html` goes, as its own comment says, now that the
                RUNBOOK describes the driver. Also the leftovers in this PC's driver folder:
                a queue folder whose build a PC restart cut off (`20261127T171305-fpk.tmp`,
                its `source/` with it) stays for good, since nothing removes a `.tmp` job
                another process left, so the driver's start removes one; and the two
                whole-crate jobs queued by hand before d4b4 (`color_tools`, `aatf`) were
                left in `done/` (filed since, under `d4b5c`).
                Too big for one review, so in three ordered slices on the same files, each
                briefed once the one before has merged:
                - [x] **d4b5a** 2026-11-28, merged `b2e79d87` (`sk/d4b5a` `39010876`, Opus):
                  a job's result counts every mutant it did not test (S1d4b-b1 to b12 but
                  b8, S1d4b-a3, S1d4b-d2-17): an extra shard with no `run.json`, and each
                  line a rerun here did not test, are filed untested; an extra timeout ranks
                  3; the hold is read per job; the VPS's copy goes before the finish files.
                  Its contradictions: the crate's folder from the nearest `Cargo.toml`
                  (accepted: the recheck has no extracted tree for `crate_dir`); the tagged
                  extra line unreachable from `finish` (noted). An unviable extra rerun is
                  now untested, as the brief ruled; no past recheck met one (three, none).
                  The lead read the whole diff, ran 27 wrong versions, all red
                  (`.tmp/lead/driver/perturb_d4b5a_{driver,mutants}.py`), and the four
                  script tests on Windows and Linux. This PC's driver restarted on it at
                  18:10, once its held lane ended its shard. `just driver deploy` is left for
                  `d4b5b`'s merge: nothing the VPS lane runs changed (`settle` and `finish`
                  run on this PC; `extra_mutants.outcomes_path` names the same file), and a
                  deploy now would restart the VPS's running shard. The VPS lane had in fact
                  run nothing since 17:01 (**DEPLOYSET**), and its fix's deploy at 19:31 took
                  `d4b5a`'s scripts there;
                - [x] **d4b5b** 2026-11-28, merged `abdd1e10`, this PC's driver restarted
                  and the VPS lane deployed on it: the VPS exchange and the queue (S1d4b-a1,
                  a2, a4 to a6, d1-2, d1-5, d2-18, d2-7, d2-13, the pipeline's remote
                  pre-check, the PC lane's `.tmp` sweep). Opus; the lead read the whole
                  diff, reran the five script tests on Windows and in WSL and the three
                  perturbation lists (29 wrong versions, all red); rulings
                  `.tmp/lead/driver/rulings_d4b5b.md`, its C4, C5 and O1 going into `d4b5c`.
                  Out of it: a `.tmp` job here that was sent before its queue was cut off
                  leaves a copy on the VPS no finish fetches;
                - [x] **d4b5c** 2026-11-28, merged in `51489398` (`375e7a45`), this PC's
                  driver restarted and the VPS lane deployed on it. The lead's review found
                  nothing to rework: every Verify check rerun on Windows and in WSL, the 32
                  wrong versions red (`sk_d4b5c/.tmp/d4b5c/perturb_*.py`). Briefed
                  (`.tmp/lead/driver/brief_d4b5c.md`, from
                  a SWE-2 code map at `ff4bceb5`,
                  `4cc-studio-temp/lookup_d4b5c/.tmp/swe_lookup_d4b5c.findings.md`, which
                  found S1d4bc-5, d2-7, d2-13, d2-14 and d2-15 already fixed) to Opus `claude
                  -p` in `4cc-studio-temp/sk_d4b5c` (branch `sk/d4b5c`), log
                  `.tmp/sk_d4b5c.log`, report `sk_d4b5c/.tmp/d4b5c/report.md`. Its rulings: every
                  ssh call to the VPS names its `timeout` (a static test holds it); this PC's
                  lane removes at its start a VPS job a day old with no sent job here; `just
                  pipeline --local` is for when neither WSL nor the VPS can take the Linux
                  gates. When it ends: the whole diff, its perturbation lists, the five script
                  tests on Windows and in WSL; the lead removes `docs/maintainer/driver.html`
                  and brings its rule line on `--local` in line, then merge, restart this PC's
                  driver, `just driver deploy`. The original item:
                  the diff runs and the texts: S1d4bc-1 to 11,
                  `mutants_diff.py`'s `missed_all.txt` and old-run texts, S1d4b-b5, d1-1,
                  d1-3, d1-6 to d1-9, d2-1 to d2-16, `docs/maintainer/driver.html` removed.
                  From `d4b5b`'s review (`.tmp/lead/driver/rulings_d4b5b.md`): D4b5b-C4,
                  RUNBOOK's rule that `--remote` must not run while a whole-crate run
                  occupies the VPS (and the lead's checkpoint rule line) brought in line with the
                  pre-check, which leaves a running shard to `just gates-remote`; D4b5b-C5,
                  `mutants.remote_memory_max`'s ssh call bounded, with a test that every
                  `mutants.ssh` call in `scripts/` names its `timeout`; D4b5b-O1, weighed
                  with the `.tmp` note above as one rule: this PC's lane, at its start,
                  lists the VPS's queue against its own.
                  The two hand jobs in `done/` were filed by the lead on 2026-11-28 under
                  `mutants.rolling/color_tools/` and `aatf/`, as a finish files a whole-crate
                  job (their commits `2c86c0d0` and `415e0c69` found from their trees, the
                  earlier runs kept as `.old`; `.tmp/lead/driver/file_hand_jobs.py`); their
                  survivors wait for the rolling runs' triage with the rest;
              - [ ] **d4b4m** [after d4b4] the lead's measurement (d4a's C10): what the VPS's
                coverage map costs a small diff job against what its test selection saves,
                from the diff jobs filed under `mutants.diff/` (their `map.log` times and
                their shards' test phases against a full-suite estimate). Waits for data: on
                2026-11-27 no driver diff job had run yet (the driver's `done/` held two
                whole-crate jobs only), so it is measured on the first `mutants-diff` jobs,
                the next closure or checkpoint run's, never on a run made for it;
              then the review rounds over the four, Tier 1's three loops (RUNBOOK "Review
              rounds": `scripts/mutation/` is mutation machinery), `S1d4b` [x] 2026-11-28
              (all five parts ruled, c and d2 last: 26 of 28 accepted there, the other two nits, `d2-18` of reach
              (a), so the SWE-2.1 loop goes on; the rulings' header had ended it as "scripts get
              one round", corrected there), then `S2d4b` [x] 2026-11-28 over `d4b5`'s fixes, SWE-2.1
              High in three parts, one per slice (a: `d4b5a`; b: `d4b5b` and the lead's
              deploy fix `92789bde`; c: `d4b5c`), from the worktree
              `4cc-studio-temp/review_s2d4b` at `51489398`, its briefs made by
              `.tmp/lead/driver/make_s2d4b.py`, findings in that worktree's `.tmp/`,
              rulings to `.tmp/lead/driver/rulings_s2d4b.md`; all three parts launched
              2026-11-28, cut off by a Devin server error and resumed (**DEVINCUT**, logs
              `<stem>_r1.run.log`). Ruled: 19 of 31 concerns accepted, two of reach (a) (a
              crate's empty listing kept across commits; a dropped extra pass filed with an
              empty `untested` list), so the SWE-2.1 loop goes on. The rejections' brief gaps
              (their briefs predate the `## Settled` refusal, **BRIEFSETTLED**) are answered
              under `## Settled` in the next round's briefs;
              - [x] **d4b6** [after d4b5] 2026-11-29, merged `49eaa9af`, both lanes
                running it: `S2d4b`'s accepted fixes, one Opus slice
                (`claude -p`) in `4cc-studio-temp/sk_d4b6` (branch `sk/d4b6`, from
                `41c47d6b`), report `sk_d4b6/.tmp/d4b6/report.md`, brief
                `.tmp/lead/driver/brief_d4b6.md`, the lead's review
                `.tmp/lead/driver/rulings_d4b6.md` (its 43 wrong versions red on the lead's
                rerun, and 4 more of the lead's for the branch lines `--cover` found
                unspanned, `.tmp/lead/driver/perturb_d4b6_cover*.py`): both
                rechecks file each outcome through one table (unviable untested, a timeout
                tagged and ranked 3), the tmp emptied between the map and the first shard,
                the empty-listing cache keyed by its commit, a dropped extra pass given its
                `untested` entry, the tests of ten untested branches and one shared fake,
                and the texts' carve-outs;
              - [x] **S3d4b** 2026-11-29, ruled (`.tmp/lead/driver/rulings_s3d4b.md`): 24
                concerns, 11 accepted, none of reach (a), so the SWE-2.1 loop over the
                driver ends, its fixes `fixs3d4b` owing no round; next owed, Tier 1's Carbon
                loop (`P1d4b`). The lead fixed the texts in passing (a recheck's filing keyed by
                every line given, the excluded crates' carve-out, the skipped checkpoint's
                cover, cargo-mutants' `Failure`, a test's boundary states, six nits). It ran
                in four parts from the worktree
                `4cc-studio-temp/review_s3d4b` (briefs by `.tmp/lead/driver/make_s3d4b.py
                49eaa9af`, inputs copied by `copy_s3d4b_inputs.py`): a, driver.py and the
                small texts; b, driver_test.py; c, mutants.py, mutants_diff.py and the docs;
                d, mutants_test.py. Logs `.tmp/lead/driver/s3d4b_<part>.log`, findings
                `review_s3d4b/.tmp/swe_review_s3d4b_<part>.findings.md`, rulings to
                `.tmp/lead/driver/rulings_s3d4b.md`;
              - [x] **fixs3d4b** 2026-11-29, merged `7c0496c5` (`sk/fixs3d4b1`
                `dc09e1a7`, `sk/fixs3d4b2` `cc62ed0d`, SWE-2 High): the extra pass's
                recheck lists its starved catches, a diff job with no cargo-mutants shard
                tested (it finishes), the dead tag paths gone, every fake result built by
                `completed`, the gates' unit and the recheck's command read. The lead read
                both diffs and reran each slice's tests on Windows and in WSL, their 14
                wrong versions (all red) and `--cover`, then the five script tests on the
                two merged together. This PC's driver restarted on it (resuming
                `team_widgets` at shard 65) and the VPS lane deployed. The checkpoint pipeline
                passed on `9ff10a72`, the Linux gates included. The original item: two SWE-2 slices on
                disjoint files, launched 2026-11-29 from `b460ebd3` in
                `4cc-studio-temp/sk_fixs3d4b<n>` (branches `sk/fixs3d4b<n>`, briefs
                `.tmp/lead/driver/brief_fixs3d4b<n>.md`, copied to `.tmp/fixs3d4b<n>/brief.md`
                there, logs `run.log` and notes `brief.md.notes.md` beside them). When both
                end: each whole diff, both test files on Windows and in WSL, their
                perturbation lists and `--cover`, then merge `1` and `2` and restart this
                PC's driver and deploy the VPS lane. `fixs3d4b1`
                (`driver_test.py`, and `fixp2pcmap`'s code in `extra_mutants.py` and
                `driver.py`: the already-tagged recheck test removed, the dropped pass's entry
                asserted on a diff job with no cargo-mutants shard) and `fixs3d4b2`
                (`mutants.py`, `mutants_test.py`: the already-tagged guard and the extra
                recheck's untagging removed, the hand-built fakes moved onto `completed`
                with a test that refuses one, the gates' unit observed, the recheck's command
                read). The rulings file's list is the detail. If the zero-shard diff job
                never finishes, that is a reach (a) and the SWE-2.1 loop reopens;
              - [x] **P1d4b** 2026-11-29, ruled: Tier 1's Carbon loop over the driver, its first round over the
                whole `d4b` surface, `a1ff65ca` to `7c0496c5` (the `pcmap` and gates commits
                in the same range left to their own loops), in four parts from the worktree
                `4cc-studio-temp/review_p1d4b` at `7c0496c5`, briefs and diffs made by
                `.tmp/lead/driver/make_p1d4b.py`: a, the driver and its tests; b, the
                runner, `mutants_diff.py` and their tests; c, the extra pass,
                `remote_gates.py` and the rework's commits' texts (justfile, `.cargo/`, the
                pipeline, RUNBOOK, CONTRIBUTING); x, what crosses the three. Each brief's
                `## Settled` is the `S3d4b` list plus its three rejections' facts and that a
                timed-out mutant is not rechecked. Part a is ruled (report
                `review_p1d4b/.tmp/carbon_p1d4b_a.report.md`): 11 concerns, 7 accepted, none
                of reach (a), among them a crate folder taken as a crate by the one-crate
                queue, the extra recheck reusing its folder on a retried finish, and the
                driver tests' hand-built fakes; its two gaps are settled in the other parts'
                briefs. Parts b, c and x ran 2026-11-29 from 09:04. Part b: 14 concerns, 8
                accepted, none of reach (a). Part c: 12, 8 accepted, 1 of reach (a), the VPS
                clone's cache cleanup refused beside a running shard. Part x: 13, 5 accepted,
                2 of reach (a): a VPS shard's mutants of elevation's Windows-only file come
                back missed with no Windows recheck, and a diff job from a worktree, for a
                crate main does not have yet, files its survivors untested. The round's
                verdict: 28 accepted, 3 of reach (a), so the Carbon loop goes on, with two
                fix slices, sequenced since both reach `mutants.py` (the rulings file's
                "Round 1's verdict" lists which concern goes in which), then round `P2d4b`.
                The lead's
                own nit, ruled with the round: the fake recheck in
                `test_the_extra_recheck_s_starved_catches_are_listed_last` copies about fifteen
                lines of its sibling starved-recheck test's, which a shared helper would hold. Rulings to
                `.tmp/lead/driver/rulings_p1d4b.md`;
                - [x] **fixp1d4ba** 2026-11-29, merged `113f891f` (SWE-2, brief
                  `.tmp/lead/driver/brief_fixp1d4ba.md`): part a's fixes, its two nits,
                  `fixa1pcmap` and the lead's nit. The one-crate queue refuses a crate
                  folder, the extra recheck clears its folder first, every fake process
                  result in the scripts' tests goes through `fakes.completed`, and four
                  tests fail on the wrong versions they let through. The lead read the whole
                  diff and ran 16 wrong versions, all red, with `--cover` passing
                  (`4cc-studio-temp/sk_fixp1d4ba/.tmp/fixp1d4ba/perturb{,_lead}.py`). The three
                  test files pass on Windows and on Linux. The lead fixed the timeout
                  test's matcher, which had let a command match two sites (rulings file,
                  "The lead's review of `fixp1d4ba`"). Nothing the VPS lane runs changed, so
                  no deploy. This PC's driver was restarted on it. Its checkpoint passed:
                  `just pipeline` on `d4ab604b`, the Linux gates included
                  (`.tmp/pipeline_0432.log`);
                - [x] **fixp1d4bb** 2026-11-29, merged `165626a9` (SWE-2, brief
                  `.tmp/lead/driver/brief_fixp1d4bb.md`): the Windows-only lists name
                  elevation's and the test runner's Windows-only code; the rolling job's
                  crate list, the rechecks and the cost table read the job's own tree; the
                  runner tests' isolation moves the driver folder and the locks; the finish
                  takes the build lock only to rebuild; each run sizes its config in a file
                  of its own. The lead read the whole diff and fixed four things: a test's
                  assertion the sidekick dropped and did not report, the rolling test's
                  unchecked tree, a dead variable, and six runner tests that failed on Linux
                  once the lock moved under their platform patch. 18 wrong versions are red
                  and `--cover` passes (`4cc-studio-temp/sk_fixp1d4bb/.tmp/fixp1d4bb/perturb{,_lead}.py`).
                  The four test files pass on Windows and on the VPS's Linux (WSL's VM
                  would not start for want of resources). Rulings file, "The lead's review
                  of `fixp1d4bb`". Nothing the VPS lane runs changed, so no deploy. **This
                  PC's driver was restarted on it. Its checkpoint passed: `just pipeline
                  --remote` on `03f1bd50`, the Linux gates on the VPS, since WSL's VM still
                  would not start (`.tmp/pipeline_1055.log`);
                - [x] **fixp1d4bc** 2026-11-29, merged `843cc7fa` (SWE-2, brief
                  `.tmp/lead/driver/brief_fixp1d4bc.md`): the checked command refuses a kept
                  run that failed, left mutants untested or ran without its extra pass,
                  which each job now records (`extra_pass`); the VPS clone's cleanup counts
                  only the clone's builds, and the remote gates print a failed one;
                  `remote_state` and `--remote-extra` lose their unused parts; tests for the
                  remote gates' stop, the ssh bounds by name and the runner's usage refusal;
                  and the texts parts b, c and x found. The lead read the whole diff and
                  fixed one defect of its own brief: the cleanup's call read its output as
                  text while sending bytes, which hangs on Windows, and the fake took it
                  (rulings file, "The lead's review of `fixp1d4bc`"); `fakes.completed` now
                  refuses input of the wrong kind. 22 wrong versions red on Windows, the
                  cleanup script's two on the VPS's Linux, `--cover` passing, the four test
                  files passing on both. The VPS lane needs no deploy: its units pass no
                  kinds. **This PC's driver was restarted on it** (at `d0019554`). Its
                  checkpoint passed: `just pipeline --remote` at `d0019554`, the Linux gates
                  on the VPS since WSL's VM still will not start (`.tmp/pipeline_1155.log`),
                  one run covering `36b7038f`, `09801e2f`, this merge and `999c205a`, held
                  until the restart on purpose, since its mutation jobs would otherwise have
                  run on the driver's old code. Then round `P2d4b`;
                - [x] **barepointers** 2026-11-29, merged `7f498f03` (slice `e0e6c79e`):
                  the lead read the whole diff and ran its tests on Windows and the VPS's
                  Linux; the sidekick found six more broken bare pointers in the worklog,
                  wrapped across a line end, which the census had read line by line, and the
                  lead fixed them (`496aa5c8`). The item as briefed:
                  `just doc-pointers` checked only a pointer that names a
                  `.md` file, in the documents and the crates, so part c's pointer, which named
                  RUNBOOK without `.md` from `.cargo/mutants.toml` and a heading RUNBOOK does
                  not have, passed unchecked twice over. The check now reads a root document
                  named bare (`AGENTS`, `CONTRIBUTING`, `RUNBOOK`, `WORKLOG`, `GLOSSARY`,
                  `PREVENTION`, `DECISIONS`, `CHANGELOG`), and the scripts and config files
                  too (`scripts/` but the tests and the gate itself, the root's and `.cargo/`'s
                  TOML, `.config/`, `.github/`, `justfile`), with a `#` comment's wrap. A census
                  (`.tmp/lead/census_barepointers.py`) found 125 bare pointers, 4 of them
                  failing, all in this file and fixed by the lead. SWE-2, brief
                  `.tmp/lead/brief_barepointers.md`, worktree `4cc-studio-temp/sk_barepointers`,
                  owing one SWE-2 round;
                  - [x] **S1barepointers** 2026-11-29, its first SWE-2 round (SWE-2.1 High),
                    from the worktree `4cc-studio-temp/review_gates2` at `9d0fc0c5`, ruled in
                    `.tmp/lead/rulings_barepointers.md`: 8 accepted, 2 of reach (a): a
                    decision cited with its date before the title, and a document's name with
                    an `'s` (one such pointer already stale), are never checked. So the loop
                    goes on;
                  - [x] **fixs1barepointers** 2026-11-29, merged `4ac17f2e` (slice
                    `207e8a6e`). The lead's review is in the rulings file ("The lead's
                    review of `fixs1barepointers`"): the gate now also strips a decision
                    heading's ` - scope - ` and `date: ` forms and ends a title at a `;`, which
                    the worklog's last 14 failing pointers needed (fixed); 27 wrong versions
                    red, `--cover` passing, 0 broken pointers, both test files passing on
                    Windows and the VPS's Linux. The item as briefed: the gate
                    reads four more forms a census of the
                    documents found (a date after the name, an `'s` after it or after a
                    Markdown link, a title in brackets, an escaped quote in a Python string:
                    183 more pointers, 31 of them failing, each fixed in the slice); a blank
                    title is no pointer and never resolves; `commit.py` runs the gate whenever
                    a source it reads changes; a missing `AGENTS.md` or `CHANGELOG.md` is
                    reported from a script; nested fixtures for each source glob and
                    `docs/LOG.md`, a `##` wrap; the docstring and CONTRIBUTING's sentence say
                    when a missing file fails. SWE-2, brief
                    `.tmp/lead/brief_fixs1barepointers.md`, written: at its launch fill
                    `<HEAD>`, make the worktree `sk_fixs1barepointers`, and copy in the
                    rulings file and the census (`.tmp/lead/census_barepointers3.txt`, as
                    `census.txt`). It edits `CONTRIBUTING.md`'s pointer sentence, so it
                    launches after `fixp2d4ba` merges (that slice edits the same file). At
                    its merge the lead fixes the census's failing pointers it leaves: the
                    worklog's past line 2280 and `docs/PREVENTION.md`'s;
                  - [x] **S2barepointers** 2026-11-29, the loop's second and last round
                    (SWE-2.1 High, from `4cc-studio-temp/review_s2bp` at `4ac17f2e`), ruled in
                    `.tmp/lead/rulings_barepointers.md`: 5 of 12 accepted, none of reach (a),
                    so the loop ends; the lead made its fixes (the docstring says a pointer
                    split over two literals or past a backslash is misread, five test cases,
                    three docstring nits). A later review brief over the gate settles that a
                    good pointer failing loudly in a shape no file uses is the writer's to
                    rewrite;
                - [x] **removedasserts** 2026-11-29, merged `36b7038f` (SWE-2, brief
                  `.tmp/lead/brief_removedasserts.md`): `scripts/review/removed_asserts.py
                  <base> [<tree>]` lists every assertion line a diff removes from a Python
                  or Rust file, for the lead's diff review beside the report's list of
                  removed assertions (`fixp1d4bb`'s report missed one). The sidekick's
                  three contradictions were right and applied: the brief's Rust pattern
                  matched no bare `assert!`, its `-M` wrong version could not fail, and its
                  count line read "1 assertion lines". The lead read the whole diff, ran the
                  13 wrong versions (all red) and the tests on Windows and the VPS's Linux,
                  and added the test to both `just test` lists and the script to RUNBOOK's
                  diff review;
                  - [x] **S1removedasserts** 2026-11-29, its first SWE-2 round (SWE-2.1 High),
                    from the worktree `4cc-studio-temp/sk_removedasserts` at `36a74783`, ruled
                    in `.tmp/lead/rulings_removedasserts.md`: 16 of 19 accepted, four of them
                    real lines the script misses (a match arm's macro, a helper's call, a
                    `with` holding a second context, `self.fail(` inside an expression) and a
                    crash on Windows when a removed line holds a character outside cp1252, so
                    the loop runs another round;
                  - [x] **fixs1removedasserts** 2026-11-29, merged `bf142ff9` (SWE-2, brief
                    `.tmp/lead/brief_fixs1removedasserts.md`): the script lists a match arm's
                    macro, a helper's call, a `with` line's second context and `self.fail(`
                    inside an expression, leaves out comments and definitions, and prints
                    UTF-8 with LF line ends. The lead read the whole diff and added two
                    fixture lines that two of its own wrong versions needed (a `with` line
                    holding no assertion, a helper called through a path). 20 wrong versions
                    red, `--cover` passing, the test file passing on Windows and the VPS's
                    Linux (rulings file, "The lead's review of `fixs1removedasserts`");
                  - [x] **S2removedasserts** 2026-11-29, the loop's second round (SWE-2.1
                    High), from the worktree `4cc-studio-temp/review_s2ra` at `bf142ff9`,
                    ruled in `.tmp/lead/rulings_removedasserts.md`: 11 of 13 accepted, four of
                    them real lines the script still misses (a macro whose own text holds
                    `=>`, a helper at the end of a chain or bound by `let`, a guard raising
                    `AssertionError`), so the loop goes on;
                  - [x] **fixs2removedasserts** 2026-11-29, merged `475d120a` (SWE-2,
                    brief `.tmp/lead/brief_fixs2removedasserts.md`): the script lists an
                    `assert`-named call or macro anywhere in a line (definitions left out) and
                    `AssertionError(` anywhere; over every tracked line the rules gain 99 and
                    lose none. The lead read the whole diff, fixed a comment and the
                    runbook's wrap, added two wrong versions (28 red, `--cover` passing), and
                    ran the tests on Windows and the VPS's Linux;
                  - [x] **S3removedasserts** 2026-11-29, the loop's third round (SWE-2.1
                    High), from the worktree `4cc-studio-temp/review_s3ra` at `475d120a`,
                    ruled in `.tmp/lead/rulings_removedasserts.md`: 7 of 9 accepted, one of
                    reach (a): the "identical line is added" note is printed when only the
                    stripped text matches, so an assertion moved under a new `if` reads as
                    merely moved. The rest are wrong versions the tests pass (`match` for
                    `search`, a comment guard's "contains", the hunk number's `+`), invented
                    comment examples and three texts. So the loop goes on;
                  - [x] **fixs3removedasserts** 2026-11-29, merged `9ef75e6e` (SWE-2; the
                    lead's review in the rulings file: every comment example grepped, a
                    tracked line each; the runbook's sentence rewrapped): the note compares whole
                    lines; real fixture lines that fail each wrong version (an assertion
                    naming `fn ` in a string, one with a trailing comment in each language,
                    a hunk past line 9); the pattern comments' examples real lines, each
                    grepped by the lead at the review; RUNBOOK's and the docstring's "its
                    first line that reads as one"; the test class's third shape;
                  - [x] **S4removedasserts** 2026-11-29, the loop's fourth round (SWE-2.1
                    High), from `4cc-studio-temp/review_s4ra` at `9ef75e6e`, ruled in
                    `.tmp/lead/rulings_removedasserts.md`: two accepted, neither of reach (a),
                    so the loop ends and owes no further round. The lead's closing fixes: the
                    definition pattern exempts only an `assert`-named function's definition,
                    so a one-line test method's own assertion lists (a fixture line of that
                    shape); the note's one-letter names are full words;
                - [x] **coveruntracked** 2026-11-29, merged `09801e2f` (SWE-2, brief
                  `.tmp/lead/brief_coveruntracked.md`): `perturb_check.py --cover` reads
                  `git diff`, which leaves out a file the index does not hold, so over a new
                  script it passed having read none of its lines (`removedasserts`'
                  sidekick saw it). It now refuses while the tree holds an untracked Python
                  file that is not ignored, not a test and not one of its lists, naming
                  `git add -N <file>`. The lead read the whole diff, ran its four wrong
                  versions (all red) and its tests on Windows and the VPS's Linux, and added
                  the refusal to RUNBOOK's sentence on `--cover`;
                  - [x] **S1coveruntracked** 2026-11-29, its one SWE-2 round (SWE-2.1 High),
                    from the worktree `4cc-studio-temp/sk_coveruntracked` at `5c524eca`,
                    ruled in `.tmp/lead/rulings_coveruntracked.md`: three accepted, so the
                    loop ends and owes no further round. The refusal test now holds two
                    untracked files, one in a subfolder, and asserts the whole message; the
                    docstrings and RUNBOOK's sentence carry the refusal's exceptions; the
                    message reads plainer. Six wrong versions red, the test file passing on
                    Windows and the VPS's Linux;
                - [x] **docrefs** 2026-11-29, merged `18d9262c` (slice `20eafcd4`): the
                  lead read the whole diff, added three fixture lines its own wrong versions
                  needed, and fixed two rewrites that read wrong; 26 wrong versions red,
                  `--cover` passing, the tests passing on Windows and the VPS's Linux, and
                  CONTRIBUTING's two sentences on the gate now name the docstring reading
                  (`.tmp/lead/rulings_docrefs.md`). Its checkpoint, with
                  `fixs1removedasserts`' (the merges past `d0019554`), passed at `604cdd02`
                  (`just pipeline --remote`, WSL's VM not starting), so both count as
                  landed; the next, over every merge past `604cdd02` (`fixs1docrefs`' and
                  `fixs1barepointers`' among them), passed at `4ac17f2e` (`just pipeline
                  --remote`, WSL's VM not starting); the next, over every merge past
                  `4ac17f2e` (`fixs2docrefs`', `partscover`'s, `fixs3removedasserts`' and
                  `fixp3d4b`'s), passed at `0a6efb7f` (`just pipeline --remote`, WSL's VM
                  not starting), so they count as landed; the next, over every merge past
                  `0a6efb7f` (`fixs3docrefs`', `fixs2mergepages`' and `fixs1difftools`'),
                  passed at `bf238a39` (`just pipeline --remote`, WSL's VM not starting). The item
                  as briefed:
                  `just comment-refs` scanned `#` comments only, so step and
                  commit tags in docstrings pass (part b found six): it reads Python
                  docstrings too, for the history kinds only (a step, a review ID, a commit,
                  who decided), DECISIONS "the comment gate reads Python docstrings for
                  history tags only", and the review kind's agent words become a kind of
                  their own. A census (`.tmp/lead/census_docrefs.py --history`) found 21 hits,
                  each rewritten in the slice. SWE-2, brief `.tmp/lead/brief_docrefs.md`,
                  worktree `4cc-studio-temp/sk_docrefs`, owing one SWE-2 round. It launches
                  once `barepointers` merges, since one hit is in `doc_pointers.py`: rerun the
                  census at the merged HEAD and paste its list into the brief first. The
                  two CONTRIBUTING sentences on the gates (`just comment-refs` in "A comment
                  stands on its own" and in "Testing and verification") are the lead's, after
                  both merge;
                  - [x] **S1docrefs** 2026-11-29, its first SWE-2 round (SWE-2.1 High),
                    from the worktree `4cc-studio-temp/review_gates2` at `9d0fc0c5`, ruled in
                    `.tmp/lead/rulings_docrefs.md`: 17 concerns, 13 accepted, 4 of reach (a):
                    eight lines in four files still cite a step or who decided, in forms the
                    patterns miss (a hyphenated step such as `0.0.2-poc7`, a bare `4.16`, a
                    dated choice); a round ID in the present shape (`S1docrefs`) passes
                    too. So the loop goes on;
                  - [x] **fixs1docrefs** 2026-11-29, merged `4da1d2e4` (SWE-2, brief
                    `.tmp/lead/brief_fixs1docrefs.md`): the eight lines rewritten; the `step`
                    pattern reads a number after "slice" or "worklog" as after "step", the
                    `review` pattern a round ID of the present shape, `attribution` a dated
                    choice; the gate's texts name docstring lines. The lead read the whole
                    diff, dropped a pattern suffix no match could see, added six wrong versions
                    (18 red, `--cover` passing), ran the tests on Windows and the VPS's Linux,
                    and wrote CONTRIBUTING's list of what the gate fails on;
                  - [x] **S2docrefs** 2026-11-29, the loop's second round (SWE-2.1 High),
                    from the worktree `4cc-studio-temp/review_s2docrefs` at `4da1d2e4`, ruled
                    in `.tmp/lead/rulings_docrefs.md`: 9 of 15 accepted, one of reach (a):
                    Rust comments citing a plan as "the Compiler's plan", "format plan" and
                    the like, which the `plan` pattern misses. The rest are tests sharing
                    one fixture between alternatives, an untested summary and refusal text,
                    and texts (the docstring, the justfile, CONTRIBUTING, a provenance
                    script) stating what the gate does not do. So the loop goes on;
                  - [x] **fixs2docrefs** 2026-11-29, merged `89e2339e` (SWE-2). The lead's
                    review reran both suites on Windows and the VPS's Linux and the 12 wrong
                    versions (all red, `--cover` passing), took the sidekick's one
                    contradiction (a plural citation the census missed,
                    `settings/common.rs`, now naming `spec/core/design.md` "Colours"),
                    rewrapped three doc comments past 100 columns, and gave CONTRIBUTING's
                    clause on the document kind the pattern's exceptions. As briefed: the plan citations rewritten from
                    a census of every comment line holding "plan" outside the pattern, each
                    ruled a citation or not, and the possessive shape added; one test per
                    alternative of `review` and of `plan`, and per form of the summary and
                    of `commit.py`'s refusal; the texts fixed, listed by a grep of
                    `comment-refs`, `comment_refs` and the summary's words with the code's
                    condition beside each; the capital `Slice`/`Worklog` and the tracer
                    script's parenthetical (two nits). SWE-2, brief
                    `.tmp/lead/brief_fixs2docrefs.md`, written: at its launch fill `<HEAD>`,
                    make the worktree `sk_fixs2docrefs`, and copy into its
                    `.tmp/fixs2docrefs/` the rulings file, `review_s2docrefs`' findings, and
                    `.tmp/lead/census_plan_words.py` with its output as `census.txt`;
                  - [x] **S3docrefs** 2026-11-29, the loop's third round (SWE-2.1 High, from
                    `4cc-studio-temp/review_s3docrefs` at `89e2339e`), ruled in
                    `.tmp/lead/rulings_docrefs.md`: 17 of 23 accepted, 6 of reach (a): real
                    comments cite the project's history in prose ("a later phase's", "the
                    same ruling's swap half", "until a slice's review found it"), which no
                    pattern reads. The rest: alternatives no test isolates, `--count`
                    misnaming `studio` and `studio_core`, texts stating less or more than the
                    gate does. A pattern per prose word cannot close that class, so the gate
                    now reads the pointer forms, and a census rules the prose words. So the
                    loop goes on;
                    - [x] **fixs3docrefs** 2026-11-29, merged `43993225` (SWE-2, brief
                      `.tmp/lead/brief_fixs3docrefs.md`): the 18 prose citations the lead's
                      census (`.tmp/lead/census_history_words.py`) ruled are rewritten;
                      `lead's` and "the same ruling's" are patterns; one test per
                      alternative, `--count` branch and commit-gate suffix; the texts say the
                      gate reads pointer forms, one line at a time. The lead's review: each
                      rewrite read against its code (the named test exists, SE-GUI-92's Undo
                      clause is the test's), one docstring wording fixed; 38 wrong versions
                      red, `--cover` passing, both test files passing on Windows and the
                      VPS's Linux;
                    - [x] **S4docrefs** 2026-11-29, the loop's fourth round (SWE-2.1 High, from
                      `4cc-studio-temp/review_s4docrefs` at `43993225`, findings in its
                      `.tmp/S4docrefs/`), ruled in `.tmp/lead/rulings_docrefs.md`: 13 of 16
                      accepted, 1 of reach (a): three fixture scripts' docstrings cite the
                      converge, a word the census lacked. The rest: a rewritten comment and
                      a browser-storage comment stating what the code does not do, tests
                      passing with a letter, an optional prefix, a folder or a refusal's
                      tail dropped, and texts saying more than the gate reads. So the loop
                      goes on;
                      - [x] **fixs4docrefs** 2026-11-29, merged `8db6d502` (SWE-2; worktree
                        `4cc-studio-temp/sk_fixs4docrefs`, brief and notes in its
                        `.tmp/fixs4docrefs/`). The lead's review took the diff as it stood
                        but for an em dash, two long docstring lines and CONTRIBUTING's
                        pointer wording; 17, 6 and 61 tests pass on Windows and the VPS's
                        Linux, 58 wrong versions red, `--cover` and `stale_mentions.py`
                        passing. The census's four `converge` hits left name the
                        acceptance gate's mode, a present term. The round's fixes, with its prevention:
                        the lead's census becomes a recipe, `just history-words`
                        (`scripts/review/history_words.py`, from
                        `.tmp/lead/census_history_words.py`, its test in both `just test`
                        lists), its word list gaining `converge`, run by RUNBOOK's design
                        sweep; CONTRIBUTING's gate clause points at "A comment stands on its
                        own" and the gate's docstring; the brief dictates each wrong version
                        the findings name and pastes beside each rewritten line the code its
                        kept facts describe;
                      - [x] **S5docrefs** 2026-11-29, the loop's fifth round (SWE-2.1 High, from
                        `4cc-studio-temp/review_s5docrefs` at `8db6d502`, findings in its
                        `.tmp/S5docrefs/`), ruled in `.tmp/lead/rulings_docrefs.md`: 10 of 13
                        accepted, 4 of reach (a), all words the census's list left out or
                        narrowed (`plan`, `round`, the plural `findings`, `once` before a verb
                        not on its hand list). The rest: tests passing with the plurals, the
                        case flag or the per-word count dropped, or a file written, and two
                        docstrings claiming more than the code reads. So the loop goes on;
                        - [x] **fixs5docrefs** stopped mid-run and dropped 2026-11-29 (DECISIONS "machinery serves the suite"); was launched 2026-11-29 (SWE-2, worktree
                          `4cc-studio-temp/sk_fixs5docrefs` at `5d785c1c`, brief
                          `.tmp/lead/brief_fixs5docrefs.md`, its copy, the findings, the
                          rulings and log `run.log` in its `.tmp/fixs5docrefs/`; when it ends:
                          the whole diff, both suites on Windows and the VPS's Linux, the
                          wrong-version list, `--cover 5d785c1c`, each rewritten line read
                          against its code), the round's fixes: each `WORDS` entry its
                          bare word and plural, `plan` and `round` added; a forms test refusing
                          a word without bare, plural and capitalized inputs, with a real line
                          per word; the eight `once` incident lines and the three "core plan"
                          docstrings rewritten (the hazard without the event; the spec's
                          section); the docstrings' scope and the three missing pattern
                          comments; the count, case and no-file tests; the nits (redundant
                          alternatives, RUNBOOK's clause, hits in line order);
                        - [x] **S6docrefs** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after fixs5docrefs] the loop's sixth round (SWE-2.1
                          High);
                  - [x] **ids** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): the gate reads the step and round IDs the worklog and the log
                    define (those holding a digit) and lists a comment or docstring line
                    citing one (`S1docrefs-1` to `S1docrefs-5`'s prevention). Open: a bare
                    step such as `4.16` has a measurement's shape, so the design weighs the
                    false hits a census of the IDs finds before it is briefed;
              - [x] **P2d4b** 2026-11-29, the Carbon loop's second round, over the three
                fix slices' merges in one brief (`.tmp/lead/driver/make_p2d4b.py`), from the
                worktree `4cc-studio-temp/review_p2d4b` at `bf142ff9`, ruled in
                `.tmp/lead/driver/rulings_p1d4b.md`, its second round: 16 concerns, 14
                accepted, 1 of reach (a): the Windows-only lists still miss code a VPS
                shard leaves uncompiled or tests only on Windows (`elevation`'s
                `is_elevated`, `pipeline`'s `available_memory`, `studio_core`'s
                `select_command`, `team_compiler`'s upgrade), so their mutants come back
                survivors. The rest are tests that pass on a wrong version, stale texts, a
                refusal no result reaches and a copied test. So the loop goes on: two fix
                slices, sequenced since both reach `mutants_test.py` and `driver_test.py`,
                then round `P3d4b`;
                - [x] **fixp2d4ba** 2026-11-29, merged `e1e19778` (SWE-2, brief
                  `.tmp/lead/driver/brief_fixp2d4ba.md`): both Windows-only lists cover every
                  Windows-only function (`P2d4b-1`, `P2d4b-2`), and a test scanning the crates
                  fails on Windows-only code or a Windows-only test neither covers. The lead
                  read the whole diff and fixed the scan: it skipped a `cfg!(windows)` arm
                  inside a test (seven tests, unasked and unreported), and two near-twin
                  helpers became one; `target_os = "windows"` is counted (the sidekick's
                  contradiction). 21 wrong versions red, `--cover` passing, the tests passing
                  on Windows and the VPS's Linux;
                - [x] **fixp2d4bb** 2026-11-29, merged `2d6a16b1` (SWE-2, brief
                  `.tmp/lead/driver/brief_fixp2d4bb.md`): the rest of round 2's fixes, the
                  tests that passed on a wrong version, the stale texts, the unreachable
                  refusal removed, the copied scene one helper. The lead's review is in the
                  rulings file ("The lead's review of `fixp2d4bb`"): the cleanup refusal's
                  three wrong versions red on the VPS's Linux, the sidekick's four rerun red,
                  both suites passing on Windows and Linux;
                - [x] **P3d4b** 2026-11-29, the Carbon loop's third round, over both slices
                  (`.tmp/lead/driver/make_p3d4b.py`), from the worktree
                  `4cc-studio-temp/review_p3d4b` at `4ac17f2e`, ruled in
                  `.tmp/lead/driver/rulings_p1d4b.md`, its third round: 9 concerns, 8
                  accepted, 1 of reach (a): `run_gui` is in the Windows-only lists though
                  the scan makes no mutant of its Windows-only calls, so every `studio_core`
                  job reruns its one survivor here and waits for this PC's lane. The rest:
                  an exemption wider than its case, `replace` branches no test needs or of the
                  wrong form, the shared fake's isolation test, and texts claiming Linux
                  tests never reach arms they do. So the loop goes on;
                - [x] **fixp3d4b** 2026-11-29, merged `bffb6412` (SWE-2, resumed once after
                  the per-reply output limit; the lead's review in the rulings file: the
                  three contradictions taken with no change, a copied "builds as root"
                  reason cut from the comment, the word item made code in CONTRIBUTING; 17 wrong
                  versions red, `--cover` passing, both test files passing on Windows and
                  the VPS's Linux; this PC's driver restarted and the VPS lane redeployed
                  on it): the round's fixes: `run_gui` exempt; the
                  exemption of `hide_title_bar_icon` its `replace` alone; the twin test
                  requiring each `replace` branch's form from the signature and each
                  branch's function in its file's `replaced` list; the isolation check a
                  helper tested on short strings; the comment, the catchers table and
                  CONTRIBUTING's sentence narrowed to what no Linux test reaches, each entry
                  dropped naming the Linux test that kills it; the "among them" docstring;
                  and a census of the mutants each extra entry matches;
                - [x] **P4d4b** 2026-11-29, ruled in the driver review's rulings file
                  (its "Round 4"): 10 of 11 accepted, 1 of reach (a) (`attach_parent_console`'s
                  mutant survives on Windows too), so the loop goes on. The Carbon loop's fourth round, over `fixp3d4b`'s merge, its
                  brief made (`.tmp/lead/driver/make_p4d4b.py`) in the worktree
                  `4cc-studio-temp/review_p4d4b` at `58f9a92b` (`.tmp/carbon_p4d4b.md`), its
                  `## Settled` adding: the scan reads the shapes the crates hold today, and a
                  shape no Windows-only line has is not owed; an extra entry matching
                  mutants Linux tests reach (`upgrade.rs`'s `run`, `preflight`'s pushes) is
                  kept while its cargo-mutants twin is needed, since a mutant the VPS kills
                  is never rechecked; `readonlytest` is filed. Launched from that worktree
                  (log `.tmp/carbon_p4d4b.run.log` there);
                - [x] **fixp4d4b** 2026-11-29, merged `f04ba559` (SWE-2, worktree
                  `4cc-studio-temp/sk_fixp4d4b`, report `.tmp/fixp4d4b/brief.notes.md`
                  there; the lead's review in the rulings file, under "Round 4"): both test
                  files and `driver_test.py` passing on Windows, the two test files on the
                  VPS's Linux, 39 and 12 wrong versions red, the current `--cover` passing.
                  Its checkpoint (`just pipeline --remote`, with `fixs1partscover`'s and
                  `textsgrep`'s) is running over `423f418f`, log `.tmp/pipeline_2000.log`; TC-DEP-04's Linux run is the
                  checkpoint's. As briefed: the round's fixes, a SWE-2 slice on `scripts/mutation/`,
                  `.cargo/mutants.toml`, CONTRIBUTING's census paragraph and, with
                  `readonlytest` folded in, `tests/cli/deploy.rs`: `attach_parent_console`'s
                  `replace` excluded citing ST-RUN-04; `attach_parent_console`,
                  `hide_title_bar_icon` and the runner's `main` out of the three lists into
                  `WINDOWS_ONLY_EXEMPT`, `WINDOWS_ONLY_REPLACE_EXCLUDED` cut; `deploy_failed`
                  and `upgrade.rs`'s `run` out of the lists and the catchers' tuples; the
                  catchers' `probe_download` claims corrected; the twin, isolation and
                  return-type tests given the wrong versions they missed; `mutants.py`'s
                  comment reduced to its rule and a pointer to the tables; the census's
                  failures naming each covering table, and the texts saying so; the
                  `mutants.toml` sentence on "delete field" mutants saying every run tests
                  them. Its prevention adds a recipe, `just windows-only-census`, that lists
                  both tools' mutants over each row's files and fails on a row's function no
                  mutant names. The rulings file, "Round 4", holds each ruling;
                - [x] **P5d4b** 2026-11-29, the Carbon loop's fifth round, over `f04ba559`
                  (Carbon High, from `4cc-studio-temp/review_p5d4b` at `e730b579`), ruled in
                  the rulings file's "Round 5 (P5d4b)": 9 of 10 accepted,
                  none of reach (a), so the Carbon loop ends. The census's tests pass on
                  wrong versions of its matching; the twin test tries some line forms on one
                  list only; the uncovered-hit messages are checked by fragments; an EXEMPT
                  entry can waive a row function's `replaced`; `folder_command` and
                  `remove_temp` hold no Windows-only mutant; the texts misstate how the
                  census's failures are answered and what `replaced` holds; the census
                  re-lists the extra kinds through a subprocess. The worktree
                  `review_p5d4b` can go;
                  - [x] **fixp5d4b** 2026-11-29, merged `5d785c1c` (SWE-2; worktree
                    `4cc-studio-temp/sk_fixp5d4b`, brief and notes in its `.tmp/fixp5d4b/`), the
                    loop's own fixes: the census's and the lists' tests fail on the round's wrong
                    versions, the exempt table's check refuses an entry its row holds,
                    `folder_command` goes to the exempt table and `remove_temp` leaves the
                    lists, and the census calls `extra_mutants.listed` in process. The lead's
                    review (rulings file, "The lead's review of `fixp5d4b`"): the three suites
                    pass on Windows and the VPS's Linux, every wrong version red, `--cover`
                    passing, the census's diff only the two functions' lines; CONTRIBUTING's
                    census sentences reworded;
                  - [x] **censusrun** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after fixp5d4b] `just windows-only-census` counts any
                    listed mutant naming a row's function, killed on Linux or not, compiling
                    or not (`P5d4b-5`, `P5d4b-6`'s prevention): it runs the rows' matched
                    mutants on Linux (the VPS) and fails on each one caught or unviable
                    there; weigh first the run's cost against how often a row changes;
                - [x] **A1d4b** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after P5d4b/fixp5d4b] Tier 1's third loop, Astra's, over the d4b
                  mutation machinery (the Carbon loop ended with `P5d4b`), with a SWE-2 loop
                  after each round; its `## Settled` from the rulings file's five rounds;
                - [x] **readonlytest** 2026-11-29, merged in `fixp4d4b` (`f04ba559`): `tests/cli/deploy.rs`'s
                  `a_download_folder_that_denies_writes_is_reported_before_any_export_is_read`
                  is `#[cfg(windows)]` because "the remote mutation runs build as root", but
                  the VPS's service runs as an ordinary user, and `deploy.rs`'s unit test
                  `a_read_only_old_cpk_fails_the_probe_naming_the_cpk` already assumes so
                  (`fixp3d4b`'s review). Check CI's Linux runner and the VPS run it, drop
                  the `cfg` and its comment, and take `preflight` off both Windows-only lists
                  and `WINDOWS_ONLY_CATCHERS`, with the census showing no `preflight` arm
                  left that only a Windows test reaches. Checked by the lead: the probe opens
                  the old CPK for writing, and `elevation::is_access_denied` is
                  `ErrorKind::PermissionDenied` on every platform, so the test's premise holds
                  on Linux for a user that is not root. A SWE-2 slice (it changes
                  `scripts/mutation/`, so Tier 1's three loops follow), briefed once a Devin
                  session is free;
                - [x] **partscover** 2026-11-29, merged `554764ae` (SWE-2, two reworks), with
                  RUNBOOK's `--cover` sentence rewritten by the lead and the rules' line on it.
                  The lead reran its 31 tests on Windows and the VPS's Linux, its 106 wrong
                  versions (all red) and `--cover` (passing). The scratch worktrees
                  `.tmp/partscover/at_843cc7fa` and `at_165626a9` inside it go with it;
                  - [x] **S1partscover** 2026-11-29, its first SWE-2 round (SWE-2.1 High, from
                    `4cc-studio-temp/review_s1pc` at `554764ae`), ruled in
                    `.tmp/lead/rulings_partscover.md`: 15 of 29 accepted, 6 of reach (a), so
                    the loop goes on;
                    - [x] **fixs1partscover** 2026-11-29, merged `55b5cbf7` (SWE-2, one
                      rework; worktree `4cc-studio-temp/sk_fixs1partscover`, briefs and
                      notes in its `.tmp/fixs1partscover/`): `BRANCH` reads the masked line,
                      with Python's `continue`/`break` after `;`, its `match`/`case` lines and
                      shell's forms after `;` or `{`, a line's own `&&`/`||` counted as a
                      chain's parts; `string_parts` skips an escape and a `[...]` class; a raw
                      string's lone top-level alternative is owed; chains are counted per
                      piece between `,` and `;`; RUNBOOK's sentence on what a line is owed
                      follows. The lead's review accepted the sidekick's three
                      contradictions (the separators `;` and `{`, a synthetic bracket line,
                      RUNBOOK's narrowing) and sent back `BRANCH`'s dead `&&|\|\|`
                      alternatives; 41 tests passing on Windows and the VPS's Linux, 50 wrong
                      versions red, `--cover` passing;
                    - [x] **S2partscover** 2026-11-29, the loop's second round (SWE-2.1 High,
                      from `4cc-studio-temp/review_s2pc` at `55b5cbf7`), ruled in
                      `.tmp/lead/rulings_partscover.md`: 17 of 23 accepted, 9 of reach (a),
                      so the loop goes on. Most were Python shapes the one-line reader
                      misread, so the fixes change the frame (the rulings' "The frame");
                      `review_s2pc` can go;
                    - [x] **fixs2partscover** 2026-11-29, merged `91cf3821` (SWE-2, session
                      `verbose-sardine`, one rework; worktree
                      `4cc-studio-temp/sk_fixs2partscover`, briefs, notes and census in its
                      `.tmp/fixs2partscover/`): a Python file's owed lines come from its
                      syntax tree and one `tokenize` pass. Each `and`/`or` leaf is owed on
                      its row; a `raise`, `sys.exit`, an early `return`, a conditional
                      expression and a comprehension's `if` are among the branches and ways
                      out; joined fragments are read as one string, a raw one as a pattern
                      and any other for its chains alone. Shell gains `else`, `break`,
                      `continue` and a chain's carry across a line break, and an operand
                      needs a non-space character. The lead's review (rulings file, "The
                      lead's review of `fixs2partscover`") sent back four fixes; 52 tests
                      pass on Windows and the VPS's Linux, 114 wrong versions red, `--cover
                      8db6d502` passing; the census lists 1412 lines whose count changed,
                      each by a rule of the briefs. Memory `RULES.md`'s perturb rule, read
                      against it, still holds;
                    - [x] **S3partscover** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): the loop's third round, next
                      (SWE-2.1 High), its `## Settled` saying that a shape no script line
                      holds is rejected, however ordinary its syntax (such shapes asked for as
                      one closing list), and stating a shape of the scripts or a behaviour of
                      the check only beside the census output or the line of code that shows
                      it;
                  - [x] **patternparts** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after S1partscover/S3partscover] `--cover` counts a raw string's
                    top-level alternatives alone, so the pointer gate's tests passed with an
                    optional comma inside a group dropped and an `if` made always true, neither
                    in a list (`S2barepointers-5`, `S2barepointers-7`'s prevention): it owes
                    each optional group and each alternative inside a group one wrong version,
                    and a condition one each way (always taken, never taken), or an
                    `UNCOVERED` reason; weigh first what it adds to the lists of
                    `comment_refs.py` and `doc_pointers.py`. It also meets a group left open
                    across implicitly joined literals (`commit.py:121`, `S1partscover-6`).
                    It owes an f-string's parts as well: each literal piece and each `or`
                    default of a new f-string one wrong version (`P5d4b-1`, `P5d4b-3`: the
                    census's `replace {function} ` passed with its trailing space dropped,
                    and a failure message with its `<file>` default dropped); and a
                    comprehension's `for` clauses, each owing a wrong version that drops
                    its first item and one that drops the rest (`S1textsgrep-2`,
                    `S1textsgrep-3`: the search's words passed with the first list's dropped);
                    and each operand of a set expression (`names | {"core"}`) one wrong
                    version that drops it (`S2partimports-1`, `S2partimports-10`,
                    `S2partimports-11`, `S2partimports-12`: the share's installer passed
                    with `core`'s union and the `all` filter's halves wrong);
                    and a pattern's anchors (`\b`, `^`, `$`), each owing one (`S2partscover-15`:
                    the shell forms' tests passed with their closing `\b` dropped);
                  The history: the first rework did what
                  it was asked, but the check reads a multi-line docstring's middle and closing
                  lines as code, so its prose "and" and "or" became owed parts (four lines of
                  `commit.py` on the lead's `mergepages` list, which the current check passes);
                  the sidekick exempted 20 such lines in its own list instead of reporting the
                  defect. The second rework skips lines inside a multi-line string, found with
                  `tokenize`. Before that: its list gave every
                  wrong version the whole module as its old text, so each "spanned" every
                  line and `--cover` passed with most new lines untried. The rework makes a
                  span the lines a wrong version changes, counts a raw string's top-level
                  alternatives (the shape of `comment_refs.py`'s patterns), and redoes the
                  list; at its merge the lead rewrites RUNBOOK's `--cover` sentence ("that no
                  perturbation's old text spans") and the rules' line on it. The scratch
                  worktrees `.tmp/partscover/at_843cc7fa` and `at_165626a9` inside it go with
                  it. The item as briefed: `perturb_check.py` refuses while a changed line holds
                  more parts (a pattern's alternatives, a shell `case`'s patterns, an
                  `and`/`or` chain, a `$(...)`'s commands) than wrong versions span
                  (`P2d4b-2` and `P2d4b-3`'s prevention), and reads shell scripts too. SWE-2,
                  brief `.tmp/lead/brief_partscover.md`, written, launched like
                  `stalementions`; owing one SWE-2 round;
                - [x] **stalementions** 2026-11-29, merged `6d853c1a` (SWE-2, brief
                  `.tmp/lead/brief_stalementions.md`): `scripts/review/stale_mentions.py
                  <base> [<tree>]` lists each name, path and phrase a diff's removed lines held
                  that another tracked line still states (`P2d4b-7`, `P2d4b-8`, `P2d4b-10`'s
                  prevention). The lead fixed its docstring's example and a doubled
                  assignment, added a wrong version (41 red, `--cover` passing), the
                  justfile's two lists and RUNBOOK's line;
                - [x] **copiedblocks** 2026-11-29, merged `5fdbb150` (SWE-2, brief
                  `.tmp/lead/brief_copiedblocks.md`): `clones.py --diff <base>` lists the
                  copies a diff makes, Python files included (`P2d4b-16`'s prevention). The
                  lead dropped two clauses no input reaches, made the count line singular for
                  one copy with a test, and wrote RUNBOOK's two lines (18 red, `--cover`
                  passing);
                - [x] **S1difftools** 2026-11-29, one SWE-2 round (SWE-2.1 High) over
                  `stalementions`, `copiedblocks` and the lead's `scripts/review/repo_case.py`,
                  from the worktree `4cc-studio-temp/review_s1dt` at `3ba30d51`, ruled in
                  `.tmp/lead/rulings_difftools.md`: 14 of 15 accepted, 11 of reach (a). The
                  stale-mention lister misses a fact restated in sentence case or rewrapped,
                  drops numbers, reads few file kinds and no class or constant, and buries
                  its real hit under 51 others in over two minutes; the copy lister misses a
                  copy differing inside a single-quoted string and calls a copy commented in
                  place "made". So the loop goes on;
                  - [x] **fixs1difftools** 2026-11-29, merged `01465e2f` (SWE-2, worktree
                    `4cc-studio-temp/sk_fixs1difftools`, report
                    `.tmp/fixs1difftools/brief_r1.notes.md` there), with the lead's review in
                    `.tmp/lead/rulings_difftools.md`: names come from code lines alone, a
                    frozen file's added line restates nothing, the real-lines test no longer
                    reads the docs it quotes, and the triple-quote forms got their wrong
                    versions. Both test files pass on Windows and the VPS's Linux; 68 wrong
                    versions red, `--cover` passing; the scratch worktrees removed. The
                    round's fixes, in both scripts: words keep
                    digits and apostrophes; a restatement is matched without case and across
                    a line break; the path pattern's extensions are read from the tracked
                    files; class, struct, enum, type and constant names are mentions; spans,
                    paths and names are bounded as identifiers; hashes give no mention; the
                    frozen and generated files are not searched; one `git grep` for all
                    patterns; a phrase hit needs five shared words; equal hits share one
                    header; spans, paths and names list their first twenty hits; Python
                    strings shape to one token; a copy is made only when all its lines are
                    added; `--diff` is refused beside the other modes. SWE-2, brief
                    `.tmp/lead/brief_fixs1difftools.md`, written: at its launch fill
                    `<HEAD>`, make the worktree `sk_fixs1difftools`, and copy into its
                    `.tmp/fixs1difftools/` the rulings file and `review_s1dt`'s findings. Its
                    Verify runs the lister on the two real cases from the worktrees
                    `4cc-studio-temp/s1dt_at_165626a9` and `s1dt_at_843cc7fa`, kept for it and
                    removed after its merge;
                  - [x] **S2difftools** 2026-11-29, the loop's second round (SWE-2.1 High,
                    from `4cc-studio-temp/review_s2dt` at `01465e2f`), ruled in
                    `.tmp/lead/rulings_difftools.md`: 15 of 16 accepted, 12 of reach (a). The
                    stale-mention lister reads `self.lock()` as a path, misses a fact removed
                    by deleting or moving a file, editing an HTML page or renaming a short
                    function, and lists every "timeout" for `TIMEOUT`; the copy lister
                    misses a copy pasted from another file, one differing inside a
                    multi-line string or by a Python trailing comment, and one whose next
                    test shares its opening lines. So the loop goes on;
                    - [x] **fixs2stalementions** 2026-11-29, merged `cfa620be` (the lead's
                      review in the rulings file: 41 tests on Windows and the VPS's Linux, 36
                      wrong versions red, `--cover` passing; the worktree
                      `sk_fixs2stalementions` and its `at_*` worktrees can go), the round's fixes to
                      `stale_mentions.py`, its test and RUNBOOK's parenthesis (SWE-2,
                      worktree `4cc-studio-temp/sk_fixs2stalementions` at `55b5cbf7`, brief
                      `.tmp/lead/brief_fixs2stalementions.md`, log and inputs in its
                      `.tmp/fixs2stalementions/`): path tokens bounded and, on a code line,
                      taken only with a `/` or in a string or span; a deleted or moved file's
                      old path; a table of each tracked text kind, prose or code, `.html`
                      prose; names in exact case; a function's name; RUNBOOK's parenthesis a
                      pointer to the docstring. Its first run stopped five minutes in on a
                      refused `git checkout` in a scratch repository, the tree untouched. The
                      lead's first continuation, `brief_r1.md`, named refused commands as
                      allowed and was stopped; the session resumed on `brief_r2.md` (log
                      `run_r2.log`, notes `brief_r2.md.notes.md`, both in its
                      `.tmp/fixs2stalementions/`; `denylist`);
                    - [x] **fixs2clones** 2026-11-29, merged `83226df8` (SWE-2, one rework,
                      for a cluster listed twice, once as part of itself, the cluster tail
                      written twice, a third copy in the tests, an untested two-file claim,
                      docstrings and dead lines; worktree `4cc-studio-temp/sk_fixs2clones`,
                      briefs and notes in its `.tmp/fixs2clones/`). The lead dropped the
                      subset test's second assertion, which could not fail once the first
                      passed, and scoped `clusters`' subset sentence to `branch`. 40 tests
                      pass on Windows and the VPS's Linux, every wrong version red, `--cover`
                      passing, the crate mode's output unchanged. The fixes: the pool of a changed file's crate or of every
                      tracked `.py` file; Python shaped from the tokenizer; Rust's text read
                      whole; a cluster rule only `--diff` takes, from the lead's prototype
                      (today's tests and the overlap probe passing; on `libs/pes_savefile`
                      it listed 831 clusters against 253, pieces of the layout tables, so
                      the crate modes keep today's rule);
                    - [x] **S3difftools** 2026-11-29, the loop's third round (SWE-2.1 High,
                      from `4cc-studio-temp/review_s3dt` at `8db6d502`), ruled in
                      `.tmp/lead/rulings_difftools.md`: 16 of 17 accepted, 11 of reach (a),
                      most of them string, char and HTML forms tracked files hold that the
                      line readers miss, so the fixes change the frame (the rulings' "The
                      frame": one whole-text Rust lexer in `clones.py`, Python's spans from
                      `tokenize`). The loop goes on; `review_s3dt` can go;
                      - [x] **fixs3clones** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): the round's `clones.py` fixes (S3difftools-1,
                        S3difftools-2, S3difftools-5, S3difftools-15, S3difftools-17 and the
                        lexer), a sidekick slice briefed from the rulings, with the census
                        the prevention asks for;
                      - [x] **fixs3stalementions** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after fixs3clones] the round's
                        `stale_mentions.py` fixes (the rest), reading code lines' string
                        spans from the merged lexer, with its census;
                      - [x] **S4difftools** dropped 2026-11-29 (DECISIONS "machinery serves the suite"): [after fixs3stalementions] the loop's fourth round
                        (SWE-2.1 High), its `## Settled` adding that a code kind's comments
                        are read as `#` and `//` alone;
              SWE-2.1 High in five parts,
              a, b, c, d1, d2, from the worktree `4cc-studio-temp/review_d4b` at `e2dc13a4`,
              its briefs made by `.tmp/lead/driver/make_s1d4b.py`, findings in that
              worktree's `.tmp/`, rulings to `.tmp/lead/driver/rulings_s1d4b.md`), which also reviews the commit
              leaving `save_editor` out of the runs (`mutants.EXCLUDED_CRATES`, the lead's,
              2026-11-27), since it changes the same files, and the lead's two follow-ups to
              d4b1 (`3695484a`, the fake VPS's timeout; `e762f2ea`, the comment gate's
              review IDs);
            - [ ] **d4c** [after d4b] each run's timings a file of its own, merged when the
              estimate reads them, in place of the cost table's lock;
          - [x] **pcmap** 2026-11-28, merged with this line (`sk/pcmap` `0cce6b6a`, Opus):
            the PC lane fetches the VPS's map in `sync` (`fetch_map`), its shards run cargo
            through `select_tests.cmd` once it is here, the stand-in kills cargo's tree when
            its parent dies, and the finish reruns this PC's survivors on the full suite.
            Measured: the stand-in's parse of team_compiler's 117 MB map, median 0.19 s a
            test phase; a manual pes_version run selected one test for a covered mutant.
            The lead narrowed the run's dropped variables to the stand-in's own and added the
            failed-map case to CONTRIBUTING, ran ten wrong versions through
            `perturb_check.py` (`.tmp/lead/driver/perturb_pcmap.py`, all red) and the four
            script tests on Windows and Linux. The driver restarted on it at 17:02 and fetched
            the running team_compiler job's map, but that job's cargo-mutants shards had all
            ended and its extra shards are the VPS's alone, so no PC shard of it selects. Owed:
            the first selecting PC shard read, which comes with the next job (its log's
            `select_tests:` lines and test seconds), then Tier 1's three loops (`S1pcmap` first). The
            original item:
            (the maintainer, 2026-11-28: at once, ahead of the other driver
            steps; DECISIONS 2026-11-28 "this PC's shards select each mutant's tests" and
            "this PC fetches the VPS's coverage map") this PC's shards select each mutant's
            tests by the job's coverage map, as the VPS's do (`select_tests.py`, RUNBOOK "A
            job sent to the VPS also selects"), instead of the whole suite: `save_editor`'s
            "before" spent a median of 28 s of tests a mutant on this PC against 4.1 s on
            the VPS (`LEAN/save_editor/costs`). Briefed (`.tmp/lead/driver/brief_pcmap.md`)
            to Opus `claude -p` in `4cc-studio-temp/sk_pcmap` (branch `sk/pcmap`), log
            `.tmp/sk_pcmap.log`, report `sk_pcmap/.tmp/pcmap/report.md`. When it ends:
            review its whole diff (helium section 5), run the four `scripts/mutation/` tests
            on Windows and Linux, merge, restart the driver (it runs from main's
            `scripts/mutation/`), read its first PC shard of a sent job for the stand-in's
            `select_tests:` lines, then Tier 1's three loops (RUNBOOK "Review rounds":
            `scripts/mutation/` is mutation machinery);
            - [x] **S1pcmap** 2026-11-28, ruled (`.tmp/lead/driver/rulings_s1pcmap.md`):
              the SWE-2.1 loop's first round over `0cce6b6a`, in two parts from
              `4cc-studio-temp/review_pcmap` at `f899506f` (findings in its `.tmp/`). 34
              concerns, 22 accepted, two of reach (a): a filter naming only
              Linux-only tests runs none on Windows and nextest exits 4 (elevation's Unix
              `relaunch_elevated` arm, filed untested at every run), and one `--re` of every
              PC survivor can pass Windows' command-line limit (studio_core's 131 survivors
              make 19,367 characters of 32,767). So the loop goes on;
            - [x] **fixpcmap** 2026-11-28 merged `2bf2fd35` (`b5a7e1db`), the lead's
              review rerunning the four tests on Windows and Linux and its 20 wrong
              versions (`select_tests`' list three times), all red; this PC's driver
              restarted and the VPS lane deployed on it with `92789bde` (**DEPLOYSET**).
              Briefed 2026-11-28
              (`.tmp/lead/driver/brief_fixpcmap.md`) to Opus `claude -p` in
              `4cc-studio-temp/sk_fixpcmap` (branch `sk/fixpcmap`, from `9800d8a6`), log
              `.tmp/sk_fixpcmap.log`, report `sk_fixpcmap/.tmp/fixpcmap/report.md`; when it
              ends, the whole diff, its perturbation lists rerun, the four script tests on
              Windows and Linux, merge, restart this PC's driver. The accepted fixes (the rulings file's list):
              `--no-tests=pass` with the map's filter; a recheck that cannot start files its
              lines untested; the texts on which survivors are rerun and why (`recheck`,
              `recheck_windows`, `recheck_survivors`, the shard's log line; the decision
              entry was fixed by the lead already); the tests that pass on wrong code
              (the watchdog through the real chain with a child, alive before the kill, from
              a temporary folder; the transfer timeout and the gzip; the failed `cat`; the
              atomic write; the stand-in path; inherited and cargo variables), each finding's
              wrong version through `perturb_check.py`. Then `S2pcmap`.
              Its first run ended 2026-11-28 18:45: the lead's review read the whole diff
              (its contradiction accepted: the VPS's extra pass gains `--no-tests=pass`
              too, a filter there always naming tests that exist; the lead fixed a test
              docstring and the two texts it reported, `extra_mutants.run_tests` and
              `.cargo/mutants.toml`), and reran the four tests on Windows and Linux (all
              pass) and its three perturbation lists: `watchdog-kills-at-once` stayed
              green, a race between the kill and the stand-in writing its pids. Rework 1
              (`sk_fixpcmap/.tmp/fixpcmap/rework_1.md`, the same session resumed, log
              `.tmp/sk_fixpcmapr1.log`): a unit test of `watch_parent`'s order with a fake
              wait. When it ends: its diff, the select_tests list run three times, the four
              tests on both platforms, then commit (`.tmp/lead/driver/msg_fixpcmap.txt`),
              merge (`msg_fixpcmap_merge.txt`), restart this PC's driver
              (`.tmp/lead/driver/stop_driver.py`, `wait_held.sh`);
            - [x] **S2pcmap** 2026-11-28, ruled (`.tmp/lead/driver/rulings_s1pcmap.md`,
              round 2): the loop's second round, over `9800d8a6..92789bde` (`fixpcmap` and
              the deploy fix), in `4cc-studio-temp/review_pcmap2`. Two concerns, both
              accepted, none of reach (a), so the SWE-2.1 loop ends: `--no-tests=pass` goes
              to this PC's stand-in runs alone (on the VPS a filter matching nothing is a
              fault, now filed as a survivor), and a test of `map-exit` written last;
            - [x] **fixs2pcmap** 2026-11-28, merged `0a484f26`, this PC's driver restarted
              and the VPS lane deployed on it: `--no-tests=pass` on this PC's filtered runs
              alone (a variable its runs give the stand-in), and a test that `map-exit` is
              written after the selection. SWE-2 High; the lead read the whole diff, reran the
              five script tests on Windows and in WSL and the perturbation lists (ten wrong
              versions, two of them the lead's, all red). S2pcmap-1's prevention is a
              `RUNBOOK.md` line in "This project's part of the skill's maxims";
            - [x] **P1pcmap** 2026-11-28, ruled (`.tmp/lead/driver/rulings_s1pcmap.md`,
              round 3): the Carbon loop's first round, over the whole `pcmap` surface with its
              fixes (`0cce6b6a`, `032f8820`, `b5a7e1db`, `92789bde`, `599f73d6`), from
              `4cc-studio-temp/review_p1pcmap` (report `.tmp/carbon_p1pcmap.report.md`
              there). Ten concerns, six accepted, two of reach (a), so the Carbon loop goes
              on: a test starved in the full-suite recheck files its catch unflagged, and a
              shard that selected its tests shrinks the cost cache that sizes the next job's
              shards;
            - [x] **fixp1pcmap** 2026-11-28, merged `662377fb`: the recheck's starved catches
              listed after the shards', only a full-suite shard folded into the cost table,
              and the coverage-map tests made to hold what they claimed; the driver restarted
              and the VPS lane deployed. Its two contradictions were accepted (the
              perturbation lists' changed wrong versions). The tree it left is in
              `4cc-studio-temp/sk_fixp1pcmap`, with its notes in `.tmp/fixp1pcmap/`;
            - [x] **S1p1pcmap** 2026-11-29, the SWE-2.1 subloop over the fixes (`abc8b832`):
              4 of 8 accepted, none of reach (a), so the subloop ends and its fixes owe no
              round. Rulings in the "Round 4" section of `.tmp/lead/driver/rulings_s1pcmap.md`;
            - [x] **fixs1p1pcmap** 2026-11-29, committed with this line: the RUNBOOK's
              cost-table sentence and its list of a finished job's folders (gaining
              `recheck/`), `run_shard`'s and the cost test's docstrings, and a starved-recheck
              subcase with no starved shard catch. The driver's tests pass on Windows (in the
              copy `4cc-studio-temp/fixs1p1pcmap`, since the driver runs from main's scripts)
              and in WSL; three wrong versions (`.tmp/lead/driver/perturb_fixs1p1pcmap.py`)
              all red, `--cover` passing;
            - [x] **P2pcmap** 2026-11-29, ruled (`.tmp/lead/driver/rulings_s1pcmap.md`,
              Round 5): 5 concerns, 3 accepted, one of reach (a) (a Windows-only extra
              survivor whose rerun here is starved is filed caught, never `starved`), so
              the Carbon loop ends, its fixes `fixp2pcmap` owing no round; the lead fixed the
              texts (the extra recheck's folder line, the cost cache's two descriptions, two
              nits). It ran from the worktree
              `4cc-studio-temp/review_p2pcmap` (prepared by `.tmp/lead/driver/prep_p2pcmap.py`:
              the brief `.tmp/carbon_p2pcmap.md`, the two commits' diff `.tmp/p2pcmap.diff`,
              `rulings_s1pcmap.md` and `shakespeare.md`), log `.tmp/lead/driver/p2pcmap.log`,
              its report `.tmp/carbon_p2pcmap.report.md` there;
            - [x] **fixp2pcmap** 2026-11-29, merged inside `fixs3d4b`: the extra pass tells a
              catch by a test stopped at the time limit and keeps its log under its `out`,
              and the finish lists `recheck-extra/`'s starved catches after `recheck/`'s;
            - [x] **A1pcmap** 2026-11-29, ruled (`rulings_s1pcmap.md`, Round 6): 2 concerns,
              1 accepted, of reach (c), so the Astra loop ends, its fix `fixa1pcmap` owing no
              round, and the `pcmap` work has had Tier 1's three loops; no review is owed on
              it now. Its rejected concern (a retried finish reusing the extra recheck's
              folder) was overturned by `P1d4b`'s part a, which found that the cargo
              recheck clears its folder first, and is fixed with `P1d4b`'s fixes. The
              round, over the whole `pcmap` surface with its fixes: `0cce6b6a`, `032f8820`, `b5a7e1db`, `92789bde`, `599f73d6`,
              `abc8b832`, `6b783e36` and `dc09e1a7`'s extra-pass part, from the worktree
              `4cc-studio-temp/review_a1pcmap` at `7c0496c5` (readied by
              `.tmp/lead/driver/prep_a1pcmap.py`: the brief `.tmp/astra_a1pcmap.md`, the
              commits' diff `.tmp/a1pcmap.diff`, the briefs it was built from and the
              rulings), log `.tmp/lead/driver/a1pcmap.log`, report
              `.tmp/astra_a1pcmap.report.md` there; its `## Settled` adds Round 4's two
              gaps and that a timed-out mutant is not rechecked;
            - [x] **fixa1pcmap** 2026-11-29, merged `113f891f` in `fixp1d4ba`, `P1d4b`'s first fix slice, which owns `driver_test.py` too:
              `test_the_extra_recheck_s_starved_catches_are_listed_last` gains a case with two
              Windows-only extra survivors in `elevation`, both caught by a test stopped at
              the time limit, each with its own output. It asserts both logs
              (`elevation_0.log`, `elevation_1.log`) with their own texts, and both lines in
              `starved_elevation.txt` and `starved`. Its perturbation list holds the versions
              keeping only the first catch's log and dropping the log's index, each red;
          - [ ] **d5** [after d4] the logon task, each shard's tree copies in its own folder
            (deleted at start for shards not running), and `deep`'s open fixes triaged.
            To weigh with the logon task: the driver noticing that `scripts/mutation/`
            changed since it started, which today the lead handles by restarting it
            after such a merge (RUNBOOK, the driver's passage). Once d4 and d5 are done,
            `save_editor` goes back in the runs (`mutants.EXCLUDED_CRATES`), and its first
            whole run is read against the "before" of `LEAN/save_editor` (filed in
            `mutants.rolling/save_editor/`);
          - [x] **S1driver** 2026-11-27, ruled: the review round that d1, d2a, d2b, d2c and d3b1 never had,
            which the reworked mutation code owes from the start (DECISIONS 2026-11-26):
            SWE-2.1 High over `driver.py` as it stands at `0923d311`, in two parts split at
            its line 661, from `4cc-studio-temp/review_driver`
            (`.tmp/swe_review_s1driver_{a,b}.md`). Its rulings go to
            `.tmp/lead/driver/rulings_s1driver.md`, and its accepted fixes join d4b.
            Part a is ruled: 10 of 14 accepted, among them no timeout on any of the
            driver's ssh calls, a failed queue's folder left here and on the VPS, and a
            map's recovery keeping the build that fills the VPS's disk. Part b: 13 of 15
            accepted, among them a killed shard's never-run mutants and a recheck's untested
            ones missing from a job's `untested`, a VPS lane stopped for good by its own
            scratch leftovers, and the extra pass's recheck writing into the tree's
            `extra_mutants.out`. Scripts get one round, so the loop ends; the next review
            owed is d4b's `S1d4b`;
          - [x] **timeouts** 2026-11-27 `c4bed274` (DECISIONS 2026-11-27 "a test past 180
            seconds fails in every run"): a hang cost a mutant up to `max(150 s, 5 × the
            crate's whole-suite baseline)`, 2.0 h of the 10.0 h of test time in
            `mutants.rolling/`'s filed runs, though on the VPS each mutant runs only its
            selected tests. Now a test past 180 s fails in the mutation runs (nextest, by
            `.config/nextest.toml`) and in the gates (`run_tests.py`, from libtest's
            60-second notice). The watch for a starved test filed as caught is d3's;
            - [x] **S1timeouts** 2026-11-27 `415e0c69`, SWE-2's round: 2 accepted (on
              Windows the stop now kills the wrapper's whole tree, where the test binary
              had run on; the coverage map keeps its own cap, which the texts had denied),
              so the loop ended; no review is owed;
        - [ ] **deep** [after shards/lock, shards/rename, orphans, oom, died, memcap] 2026-11-25 (the maintainer): the mutation
          machinery is reviewed at Tier 1's depth (RUNBOOK "Review rounds" (e)). Carbon's loop
          over `scripts/mutation/` whole, in parts, then Astra's, each paid round between SWE-2
          subloops. After the open fixes to the same files, so no paid round reads code about
          to change. Carbon round 1 at `cfb20c06`, four parts (the VPS side; outcomes and
          shares; diff runs and test selection; the extra kinds' runner): 73 accepted, among
          them wrong outcomes (a Windows recheck's unviable mutant voiding its crate's
          catches, a coverage map missing a child's profile, failed rolling runs dated), lost
          runs (a crate taking another's shards, a killed shard marked done, a torn
          `outcomes.json` ending the rolling job) and a diff split that silently drops later
          files' extra mutants; fixed in slices, each with its SWE-2 round, then round 2.
          S6c (the remote gates) merged `84815133`; S1, S3, S4 and S5 wait, unmerged, in their
          worktrees; S2, S6a, S6b, S7 unlaunched. **No review rounds on `scripts/mutation/`
          until it is reworked** (DECISIONS 2026-11-26 "no reviews of the mutation scripts
          before the rework"): S6c's owed SWE-2 round and Carbon round 2 are off, and the
          reworked code gets its reviews from the start;
      - [x] **review** 2026-11-24 `13e68e44`: one paid cross-family round (Carbon) over
        `backend` and `parity`, beyond the SWE-2 loop a script gets, because this code decides
        every mutant's outcome. 10 of 13 concerns accepted (a lost console still caught on a
        Windows recheck, a build failing outside compilation unviable in one runner and
        untested in the other, a fork hazard in the thread pool, excluded files and the
        build-job budget the extra kinds ignored), fixed in `ab57f2c6`. The SWE-2 round over
        those fixes accepted 2 (the VPS's Python floor named, a test for the cargo children's
        own session), and the loop ends;
      - [x] **select** 2026-11-24 `4d8e935e`: both runners select by the same coverage map
        and lookup (`select_tests.filter_for`); the map lists the extra kinds' mutants too and
        is built before the extra pass, extras-only runs included. Its SWE-2 round accepted 3
        (an extras-only finish now says whether selection was on), and the loop ends. Its
        speed is measured on the backfill's first crate.

---

## How to resume

| Thing | Where |
|---|---|
| Plan index | `docs/plans/README.md` → `docs/plans/core/README.md` |
| Development phases | `docs/plans/core/development_plan.md` "Development Plan" |
| Legacy tools (format evidence) | `docs/spec/core/README.md` "Project context" (paths are per-machine) |
| Skeleton data | `resources/skeletons/` (see its README) |
| FPC source text (for the `fpc` crate) | `resources/FPC.wikitext` |
| `.model` format as measured (for the plugin author; the crate's notes are in `libs/README.md`) | `resources/prefox_model_format.md` |
| Coding rules and verification gates | `docs/CONTRIBUTING.md` |
| Domain terms | `docs/GLOSSARY.md` |

### Current-state gotchas

Things that are true *right now* and would cost the next session time to rediscover (a broken
fixture, a flaky test, a crate that doesn't build on one platform). Remove an entry when it stops
being true. Permanent toolchain facts go in `docs/CONTRIBUTING.md` "Toolchain notes" instead.

- `just` needs PowerShell as its Windows shell (`set windows-shell` in the justfile): Git for
  Windows' `sh` is not on PATH from a plain PowerShell. Recipes still stop at the first failure.
- `cargo install just cargo-deny` is required once per machine (both take a few minutes to build);
  the pinned toolchain and the wasm32 target install themselves on the first `cargo` call.
- `dds_convert`'s CPU BC1 core (`block_compression`, PCA plus one refinement) trails DirectXTex
  by about 2.5 mean error on an 8x4 grey-ramp mip while matching it within 1.0 at the top mip;
  the encode tests compare the chain-wide mean for that reason. Revisit with representative kit
  and face textures when the Compiler can produce them (plan: "tune against representative
  textures").
- `just mutants-diff` reuses `mutants.out/`: it wipes a whole-crate run's results. Keep the
  whole-crate run's summary aside (to `.tmp/mutants_<step>_whole/`, only `*.txt` and
  `outcomes.json`: `RUNBOOK.md` "The scratch folder") before the first diff run.
- `block_compression` 0.10's BC3/BC4/BC5 decoder truncates the alpha-ramp interpolation where
  DirectX rounds; `dds_convert::dds::fix_interpolated_channels` re-derives those channels. Drop
  it if a later release rounds (the exact-match test will say).
- `studio_core`'s `pes_process.rs` is split by `cfg` per OS, so a mutation run reports the other
  OS's mutants as missed: a Windows-only function's mutant tested on the VPS's Linux half (and a
  Linux one on this machine) compiles out. Triage those by OS, not as test gaps. Windows gates
  never compile a `target_os = "linux"` branch either (5.4a6's did not build): `cfg`-split code
  gets `just gates-remote` before it lands.
- A compile killed between moving a CPK aside and renaming its `.partial` in leaves that CPK
  missing, and one killed between the install and the savefile write leaves the new CPKs with
  the old save; the next compile repairs both (0.0.1c, `.tmp/release_0_0_1/0_0_1/interrupt/`).
- The VGL27 Friendlies set (39 teams, the organizer's save) is no longer on this machine: its
  sorted copy in `.tmp/vgl27f/sorted/` was deleted 2026-11-14 to free disk, and the maintainer
  holds the exports elsewhere; ask for them before a step needs the set.

---

## Phases

Status: `todo` · `in progress` · `done` · `blocked`. A phase is done only after its last two
steps, which every phase has: **converge** (the lead's own audit first, then the cross-family
reviewer's, both against the phase's plan sections and acceptance IDs; each gap becomes a new
step above it, and the phase waits for them) and **rewrite**
(what the phase delivered moved from `docs/plans/` to `docs/spec/`, corrected where it was built
differently; `RUNBOOK.md` "Phases and releases"). Then collapse its step list
below to this one row, keeping its `manual: checked` lines (the step-level detail stays in git
history), and bring the root `README.md` to the closed phase. Tool phases (3–6, 8–15, 17, 19, 20) also
open with an **acceptance** step: the tool plan's "Acceptance" section for that phase, written
before any code (GUI scenarios that no automated test can prove are marked `manual` and proven by
a recorded check at converge — `CONTRIBUTING.md` "Testing"). Procedure: `RUNBOOK.md` "Phases and
releases".

The rows stand in the order the phases run (`plans/core/development_plan.md` "Development
Plan": 1–6, 8, Release 0.1.0, 7, 9–16), and the roadmap draws the ones not done in that order.

| Phase | Scope | Crates | Status |
|---|---|---|---|
| 1 | Workspace bootstrap + core skeleton | workspace, CI, non-GUI `studio_core`, `vtree`, `pes_version` | done |
| 2 | Library crates (standalone-verifiable) | `wezlib` `cpk` `fpk` `ftex` `dds_convert` `fmdl` `pes_model` `uniparam` `fox2` `archives` `fpc` `teams_list` `kit_config` `color_tools` `elevation` `model_convert` (native) `pes_savefile` `python_bindings` | done |
| 3 | Compiler skeleton | `team_compiler`, `aesthetics_export`, `pipeline` | done |
| 4 | Processing logic | `team_compiler` (`plan/` `processing/` `bins/` `output/`), `aesthetics_export` deep validation | done |
| 5 | Savefile integration | `save_editor` logic, `aatf`, `team_compiler` `output/savefile.rs` | done |
| 6 | Export upgrader | `export_upgrader` | done |
| 0.0.1 | Preview build: the Save editor for DBC alone, with DBC7's rules file and PES 2017 picked (`core/development_plan.md` "Divegrass Before Christmas") | `just release` | done |
| 0.0.2 | Preview build: 0.0.1 plus the Compiler and Export upgrader through their CLI for VGL 27, with the launchers (`core/development_plan.md` "The /vg/ League 27 (VGL)") | `just release`, the launchers (the console's progress line done in 0.0.1a) | done |
| 8 | GUI | `studio_core` shell, `studio`, tool views, `color_tools` widget | in progress |
| 0.1.0 | Release 0.1.0, after Phase 8, a test release (`core/development_plan.md` "Release 0.1.0") | `just release`, `CHANGELOG.md` | todo |
| 7 | glTF support (runs after Release 0.1.0) | `model_convert` (glTF half) | todo |
| 0.2.0 | Release 0.2.0 or a later `0.x` (`core/development_plan.md` "Release 0.2.0") | help chapters, update check + notice, teams-list merge | todo |
| 9 | Stadium compiler | `stadium_compiler` | todo |
| 10 | Music tools | `music_player`, `music_export_editor`, `music_export`, `audio_engine` | todo |
| 11 | Match tracker | `match_tracker`, `match_feed` | todo |
| 12 | Kit config editor | `kit_config_editor` | todo |
| 13 | Refs arranger | `refs_arranger` | todo |
| 14 | Balls compiler | `balls_compiler` | todo |
| 15 | Player aesthetics editor | `player_aesthetics_editor` | todo |
| 16 | Polish and distribution | — | todo |
| 17 | Team creator (post-release) | `team_creator` | todo |
| 18 | Studio Web (post-release) | — | todo |
| 19 | DB generator (scheduled by need, after 2 and 8) | `db_generator`, `pesdb`, `pes_savefile` `ops/populate.rs` | todo |
| 20 | Ruleset editor (post-release) | `ruleset_editor`, `aatf` writer | todo |

---

## Steps

`[ ]` todo · `[~]` in progress · `[x]` done · `[!]` blocked / needs a decision

A step is done when its own `→ verify:` check has actually been run and passed, on top of the
gates. Every step carries one when itemized; if a step is listed without one, the agent writes it
before starting the step (a specific check, not "test it") and puts it in the step text. Mark a
done step with a one-line summary and the files or crates touched. One `[~]` per agent at a time.

### Phase 1 — Workspace bootstrap + core skeleton

Done 2026-09-13 (spec now describes what exists: `docs/spec/core/development_plan.md` "Phase 1"). Step detail
in git history up to commit `2f158a9`. CI proof: green run on `5e6ffc6`, deliberately red run on
`eccf0f3` (both `gates` jobs failed at `just gates`, `deps-check` unaffected), reverted in
`2f158a9`.

### Phase 2 — Library crates

Done 2026-09-30 (spec now describes what exists: `docs/spec/core/development_plan.md`
"Phase 2", `libs/README.md`, `model_conversion/README.md`, `pes_savefile/README.md`). Step
detail (2.1-2.21: each crate's build, review rounds A-C, the 2.20a-k converge with its
mutation runs, censuses and reviewer rulings) in git history up to commit `7de61f7`. Carried
forward: 2.5b GPU BC7 is step 16.x, the `dds_convert` cache bound is step 4.y, and the
phase's open questions are under "Issues".

### Phase 3 — Compiler skeleton

Done 2026-10-02, its cross-family reviews still queued (the maintainer's directive; "Handover"
lists them, 3.7's and 3.8's among them; what they find becomes steps under this heading). Spec
now describes what exists: `docs/spec/core/development_plan.md` "Phase 3",
`team_compiler/README.md` ("Acceptance": 77 scenarios, 75 cited by tests, 2 manual),
`spec/team_compiler/pipeline.md` "Run driver shapes", `aesthetics_export/object_model.md`,
`libs/pipeline.md`. Step detail (3.1-3.9f, the 3.w `.cargo/mutants.toml` audit, the 3.y
converge with its whole-crate mutation runs, the 3.z shell slice, 3.x this rewrite) in git
history up to commit `32261dd`. Carried forward: the phase's open issues under "Issues".

TC-GUI-01 manual: checked 2026-10-02 by the maintainer on Windows, the window, the sidebar's
Team compiler entry, its Settings, Compile button and log.
TC-GUI-02 was checked by hand the same day (the /egg/ tracer export compiled from the window,
the log showing `egg Tracer: Info export_identified (team=/egg/, id=792)` then `Run finished:
exit code 0`); since 8.0 it and TC-GUI-03 are automated, cited by the headless view and shell
tests, and TC-GUI-01 is narrowed to the window opening. Linux: not yet checked, no machine
with a display.

### Phase 4 — Processing logic

Done 2026-10-12. Spec now describes what exists: `docs/spec/core/development_plan.md` "Phase 4",
`spec/team_compiler/README.md` ("Phase 4 scope"; "Acceptance": 363 scenarios, 2 manual, 5
withdrawn, all proven, every CLI test citing one), `team_compiler/pipeline.md` (the walkthrough
and "Run driver shapes"), `messages.md`, `settings.md`, `aesthetics_export/object_model.md`.
Step detail (4.0-4.34; the 4.c Clef passes; the 4.y converge: the lead's audit and the export
census, 4.y-fix1 to 4.y-fix23, 4.y-sub, 4.y-7z, 4.y-kitwarn, 4.y-mattable, 4.y-simp,
4.y-scen, the S7-S20 review rounds, the in-game harness and checks; 4.z this rewrite) in git
history up to commit `c93f025`. The converge's closing whole-crate mutation runs, all on bonfire
over `6e13fae`: `aesthetics_export` 519 caught, 0 missed; `pipeline` 54 caught, 6 missed
(`available_memory`'s arms for other platforms, accepted in `.cargo/mutants.toml`), 8
timeouts (`MemoryBudget::acquire` waits a mutant makes endless, caught); `team_compiler`
2205 caught, 10 missed, 3 timeouts, 384 unviable: the five sites filing a texture as the folder's own or a combined folder's got tests (`c93f025`), `own_package`'s
`ingame_face` guard is excluded as read by no consumer, the three `deploy.rs` error-kind
guards (tests Windows-only; the run was Linux) and the timeouts (two endless loops, one
64-fold texture) were caught when rerun on Windows, `settings_view` is the placeholder
label. Carried forward: the Fox cube map check (4.y-ingame2 (d), waiting on a hand-made FMDL; its
`maintainer/questions.html` entry), the phase's open issues under "Issues" (the pre-Fox
ones deferred until the cup next plays a pre-Fox version), the in-game questions in
`docs/maintainer/questions.html`.

The phase's in-game checks (TC-REF-04's at 4.19d; 4.y-ingame; 4.y-ingame2):

4.19d:
manual: checked 2026-10-09 by the lead on PES 17 through the harness (`.tmp/phase_04/4_19/ingame/`, results in `.tmp/phase_04/4_0/apptest/results.txt`): the referee present with the pair installed, nothing drawn; a `.mtl` beside a nocloth `.model` is read and stops the model drawing (runs E and F against 2026-10-08's run I), so the pre-Fox marker goes by Red's route instead: step 4.19f, DECISIONS 2026-10-09; the scene where the pre-Fox marker shows is a maintainer question

4.y-ingame:
manual: checked 2026-10-10 (a): PES 21's stock `collar_107.fmdl` as `Collars/collar_039.fmdl`
of an `/a/` Midcup export, converted for PES 17 (`uni_collar` then `uni_shirts`, two
meshes), drawn on the keeper WIDEFACE in Edit mode as the laced polo it is, in the GK
kit's black (`q03_neck.png`); the baseline, PES 17's own `collar_039.model` packed as
it is, draws a plain stand collar (`r02_neck.png`).
manual: checked 2026-10-10 (b): the tracer's `fcl_hair.fmdl` converted for slot 01 and
02, its body material naming `common/702/dummy_kit.dds`, draws kit 2's texture on
both (the keeper wears the GK kit, slot 02 kit 1), and a green checker shipped at that
path is not read (`p20_appearance.png`, `q04_slot02.png`): the plan's "active kit"
corrected, DECISIONS 2026-10-10; no compiler change.

4.y-ingame2:
manual: checked 2026-10-10, the portrait header variants on PES 21: the four files
of `C:/Data/4cc/Tools_Mine/temp/variants/` as the portraits of `/out/` bench players
(`.tmp/phase_04/4_y/ingame/build_portraits_cpk.py`), each hovered alone in Kick Off's team
sheet after its neighbour (the maintainer's method): A (DX10 header, BC3, sRGB id,
one level) and B (the same with the UNORM id) crash the game on hover; C (the
legacy `DXT5` header) and D (BC7 under DX10, full chain) draw
(`v21_portraits_sheet.png`). So the DX10 header itself, not the colour-space id,
crashes the Fox games' BC3 portrait reader, and the compiler's re-headering (4.y-fix6)
is the right fix; BC7 stays under DX10, which draws. The cup's eight BC7 portraits (ESG
XXX07-11, FGOG XXX13/21/23) are 128x128 with eight levels under DXGI 98, D's shape, so
nothing of the question is left (its QUESTIONS entry removed).
manual: checked 2026-10-10, collars beyond the stock set on PES 21: Test 3's CPK
(`.tmp/phase_04/4_0/apptest/out_test3/pes21/`, team `/out/`: kit 1's collar 200, a copy of the
game's `collar_107.fmdl` under that ID; the GK kit's collar 201, no model anywhere)
in the test slot, Edit mode's Appearance view: the outfielder draws a folded collar
(`p21_19_collar_front.png`), the keeper a plain neckline, no crash
(`p21_22_gk_front.png`): an ID beyond the stock set loads when its model exists.
manual: checked 2026-10-10, the sock table on PES 21, in part: sock design A
(`socks_design_prefox.png`, converted) on `/out/`'s kit 1: the thick white stripe at
the front, the thin red one and the yellow disc on the outer side, both socks alike,
the stripes straight, no seam at the visible part (`p21_legs_sheet.png`); the
diagonal and the hoop sit under the team's gaiter boots, and the PES 17 reference
view is still to take (open item (a)).
manual: checked 2026-10-10, the sock table's PES 17 reference and the lower sock:
Test 3's kit (design A, laid out for PES 15-17, so no conversion) compiled for
`/out/` on PES 17 with the cup's own heads, whose PES 17 players wear the game's
boots: the thick white stripe at the front, the thin red one at the back, the
yellow disc on the outer side, the green diagonal band on the lower calf and the
orange hoop at the ankle, as drawn (`s17_34_out_legs.png`, `s17_35_out_legs_side.png`,
`s17_36_out_legs_back.png`); PES 21's converted upper part matches it feature for
feature. The lower part on PES 21 still waits for a player without the gaiters: a
`settings.toml` with `boots_id = 0` writes no table before Phase 5, and a blank
`face.fpk` in the test slot did not replace `/out/`'s cup heads in PES 21's Edit
mode (`w21_24_roster.png`), an observation for Phase 5's own checks. Method:
`/a/`'s save hides its players' standard bodies (billboard models), so any face put
on an `/a/` slot draws with no body on PES 17; the Face view draws the face package
alone, and the whole body shows in the Appearance view zoomed out or in Strip Style
(`scripts/ingame/README.md`).
manual: checked 2026-10-10, the stock collar set: the template config's collar and
the version's last stock ID (116 on PES 17, 131 on PES 21) each draw a collar on
`/out/`'s standard bodies, a crew neck with the kit's own V at the back, 116 a
V-neck under the long-sleeve toggle (`s17_38_collar_front.png`,
`s17_42_c116_collar.png`, `s17_47_sleeves_long.png`, `w21_17_row5.png`); the
QUESTIONS entry closed.
manual: checked 2026-10-10, `kit_config::validate`'s two Infos: shirt model 150
(outside the documented 144, 160 and 176) draws a sleeveless shirt on PES 17 and
PES 21, no crash (`s17_40_model150.png`, `w21_17_row5.png`), a model the game has,
so `kit_shirt_model_unknown` names a documentation gap, not a bad value;
`long_sleeves = 3`, an undocumented raw value, leaves the short-sleeve view as it
is and draws the long-sleeve variant without sleeves on PES 17
(`s17_47_sleeves_long.png`), no crash. Both stay unreported by the compiler
(DECISIONS 2026-10-10); open item (e) closed, (a) closed but for PES 21's lower
sock.
manual: checked 2026-10-10, the 192x512 mipped texture (c, first half): galosengen's
`Common/scroll.dds` (192x512, DXT5, ten levels) compiles for PES 17 with no finding
(the pre-Fox rule has been `texture_not_div4` alone since 2026-10-07; the question's
"both engines" was stale) and, as the `face.dds` of the Fumos head on eight `/out/`
players, draws its content (black with brick-red squares, `scroll_source.png`) on
their heads in Edit mode's roster preview (`t17_rows_sheet2.png`, rows 16-23, against
the fixture's red texture on rows 1-15): PES 17 reads a mipped texture whose sides are
not powers of two, so `texture_not_pow2` stays Fox's. Export built by
`.tmp/phase_04/4_y/ingame/build_tagtex_export.py`.
manual: checked 2026-10-10, the `.model` mesh tag (c, second half): the stock
`konami_modD_cap.model` is PES 17's captain armband (its one mesh tagged
`DCaptainmark`, material `modD_cap_phone` with no texture), put as `cap.model` on
`/out/` players with a blank face: the tagged one and a copy with the tag renamed
`DZaptainmark` both draw the white band on the left arm in Edit mode's Appearance view
(`t17c_face_01.png`, `t17c_face_08.png`; none on the control, `t17c_face_16.png`), and
in an exhibition match (/acccc/ against /wsg/, the tagged band on /wsg/'s slots 01-11
with blank faces, the untagged one on 12-23 under the Fumos head) a headless
non-captain wears the band in the replay's ground camera (`t17m_free_left.png`; the
captain is Ricardo Milos, red-headed in `t17m_rt_22.png`). The game draws a tagged mesh
as an untagged one, so the IR keeps dropping tags (`ir.md`, DECISIONS 2026-10-10); the
QUESTIONS entry removed. (c) closed.
manual: checked 2026-10-10, a `.model` collar converted for PES 21 (4.y-fix12's open
question): PES 17's stock `collar_001.model` and `collar_050.model` (the probe copies in
`.tmp/phase_04/4_y/uniform_mtl/`) each as `Collars/collar_012.model` of an `/out/` export with
Test 3's kit 1 (`.tmp/phase_04/4_y/ingame/build_collar21_export.py [050]`, the release build of
`104d8c8`; 200 is `collar_id_invalid`), the CPK's `collar_012.fmdl` in the test slot: row
19's standard body draws the same plain neckline for both (`c21_14_row19_neck.png`,
`c21_24_row19_neck.png`), the one a collar ID with no model draws (`p21_22_gk_front.png`),
where the stock `collar_107.fmdl` copy drew its folded collar (`p21_19_collar_front.png`).
The converted FMDL (the converter's `fox3ddf_blin`, every sampler dropped) is not drawn:
step 4.y-fix18 gives it the stock collars' Fox material set. The PES 21 Edit path drifts
when the title needs one `a` instead of two (Kick Off's submenu opens: `b` backs out).
manual: checked 2026-10-10, the same `collar_050.model` under ID 12 with 4.y-fix18's
release build (the stock collars' Fox material set): row 19's standard body draws a
folded collar in the kit's colour at the neck (`f18_05_row19_neck.png`, against
`c21_24_row19_neck.png`'s plain neckline), so the material set was the whole cause;
the missing vertex colour stream and the four unweighted bones the converted FMDL lacks
(4.y-fix18's comparison) change nothing visible. Compiled with the CLI from the test
folder (`team-compiler compile --no-deploy --export`; the version is the settings').
(d) answered by the maintainer 2026-10-10, no run needed: a Fox referee export's `env.dds`
is a pre-Fox leftover, and no Fox material samples a cube map
(`resources/Materials.wikitext`), so the 0xD form is drawn by nothing and stays Red's
harmless output (`pipeline.md` step 3); the QUESTIONS entry removed. The earlier note:
manual: not run 2026-10-10, the Fox cube map of type 0xD (d): no material of the refs
export (robocopclassic's `apc.mtl`, `face.mtl`) and no bundled `.mtl` names `env.dds`,
and the 4cc Fox CPKs hold no cube map (4.y-fix3's recon), so a Fox material pointed at a
converted `env.ftex` exists in no export: the check needs a hand-made FMDL, which no
reachability rule puts ahead of the queue. The QUESTIONS entry stands as written.
manual: checked 2026-10-10, the pre-Fox referee marker (b), no answer yet: run D (the
checker as `parts/referee/incom_bsm.dds`) and run G (the template tree's
`referee_prop.model` and `.mtl` with it, what the compiler writes) in PES 17's test
slot, an exhibition match of `/4cccc/` against `/wsg/` driven by the pad: no magenta
and yellow square anywhere in the walkout, the kickoff's wide camera or the replay's
top-down and free cameras at 0:00 (`r17_walk_*`, `r17g_kick_*`, `r17g_top_03.png`),
and no referee figure at all in any of them (a player leads the walkout; the only
figures on the pitch wear the two kits). The cup's own `4cc_35_referees.cpk` holds the
same prop pair and its clover `incom_bsm.dds` (5.6 MB), 35 referee face CPKs and the
referee kit textures, and Sider's LiveCPK root (`C:/Data/4cc/0Livecpk`) holds no referee
file, so the install's referee is drawn by nothing the lead can see: whether the
referee is hidden on purpose on this install, and which scene draws the prop, stays
the maintainer's (QUESTIONS, narrowed). The replay's free camera (mode 3 of the A
button) is tethered to the target player and the pad holds one input at a time, so
no close view of an official was reachable; the pad's `hold:left` rewinds there.
manual: checked 2026-10-10, a Fox subfolder texture before `sourceimages` (f): /@/'s
`hair_high.fmdl` (a whole head naming `face_bsm`) on /out/'s slots 01-03 in PES 21's
test slot (`.tmp/phase_04/4_y/ingame_f/build_subtex_export.py`, compiled by the release build of
`565c802`): slot 01, the head and its own texture in the root, draws as /@/'s player;
slot 02, the head and a magenta `face_bsm.png` in `jessie/`, (b1)'s layout as compiled
(`.../02 - Old/sourceimages/jessie/#windx11/`), draws magenta; slot 03, the same in
green with the CPK patched to the chosen layout (`.../03 - New/jessie/sourceimages/
#windx11/`, the FMDL directory moved alike, `patch_new_layout.py`), draws green
(`s21_rows.png`, Edit Player's roster preview). The game reads a texture wherever the
FMDL's directory says, `#windx11/` inserted before the name, so slice (b3)'s layout move
is safe; (f) closed, its QUESTIONS entry removed.
manual: checked 2026-10-10 by the maintainer, the pre-Fox referee marker (b): PES 17 with
the cup's current `4cc_35_referees.cpk` (the template's prop pair and clover, what the
compiler writes, step 4.19f) draws the clover on the ground under each of the three
officials in every scene (a walkout in the black Void stadium, the maintainer's
screenshot). That CPK's clover is a plain 5.6 MB DDS, the form the compiler writes there
(`team_compiler/referees.md`), so the plain-DDS half is answered too. Why the lead's runs D
and G (a plain checker through the test slot) showed no marker is not known: the marker does not
scale with a small referee (the maintainer), so a missed official does not explain it.
(b) closed, its QUESTIONS entry removed.
manual: checked 2026-10-12, the first PES 20 `.ted` (g): team /3/ exported from
`F:/Games/PES2020` (the cup's base DLC; `game.py`'s new `20` entry, no Sider; the file
name typed by posting `WM_CHAR` to the window, so no focus taken; frames
`.tmp/phase_04/4_y/ingame/frames/p20/`) is 14760 bytes (`0x39A8`, the derived size) with key
index `0x14`, the only one that decodes the coach block's `MANAGER` and the team id.
The writer's PES 20 header template was PES 21's, whose u32 at `0x08` (the body length)
is 21's: replaced by the file's header, and the file is the PES 20 fixture of
`pes_savefile`'s Texport tests (`pes20_texport.ted`). Its 660-byte block holds five
125-byte runs where the other fixtures' is zero (`operations.md` Texport). (g) closed.
manual: checked 2026-10-12, the lower sock on PES 21 (a's rest): Test 3's kit (design A,
`pre-fox`, converted) compiled for `/3/` (701, `build_socks_export.py socks team=3
runner=21 noplayers`, the release build of `5a28e37`), whose second row is a standard
body in the game's boots: the green diagonal band on the lower calf crossing the white
stripe, each leg's in the PES 17 reference's direction, and the orange hoop at the
ankle, above the boot (`.tmp/phase_04/4_y/ingame/frames/p21sock/s06_front.png`,
`s07_side.png`, `s08_back.png`, against `s17_34_out_legs.png`); with the upper part
checked 2026-10-10, the converted sock matches PES 17 feature for feature. (a) closed.
manual: checked 2026-10-12, QUESTIONS "Non-power-of-two mipped textures and kits over 2048
on Fox": Red (`e12aa01`, a scratch copy under `.tmp/phase_05/5_0e/red_np2/`, `setup.py` and
`retarget.py`) compiled EGG VGL26's `Faces/XXX14` and AKG VGL26's kits as `/3/` (the
save's /vg/ teams are placeholders that draw no custom kit, `s06_vgl5.png`); its FTEX keep
the chains (`screen` 512x461 and `text` 797x64 ten levels, `u0701p1` 4096 thirteen). In
Edit mode row 14 (70114) draws the Steam page and the caption as the sources show
(`.tmp/phase_04/4_y/ingame/frames/p21np2/s09_row14_face.png` against `screen_source.png`), and row
2 wears AKG's kit (`s07_kit4096.png`). Red's rules adopted (DECISIONS, step 5.0f), the
entry removed. The gloves-subfolder entry (PES 17) cannot run yet: a shared gloves folder
compiles to the team's first shared ID, drawn only on a player the save points at it, which
is the deferred pre-Fox patch's write; the entry says so.

### Phase 5 — Savefile integration

Done 2026-10-17. Spec now describes what exists: `docs/spec/core/development_plan.md` "Phase 5",
`pes_savefile/README.md` (and `operations.md`, `model.md`), `aatf_rules.md`, `save_editor.md`
(its CLI and 25-code message catalog), `team_compiler/README.md` ("Acceptance": the SE and TC
scenarios, 442 proven under `just acceptance strict`), `aesthetics_export/settings_toml.md`.
Step detail (5.0-5.0m4: the 4ccEditor fork survey, the Red inventory and its Fox gaps, the
plans/spec split; 5.1a-d the schema widening to PES 18-19; 5.2a-i `aatf`: schema, interpreter,
host, the eight rulesets, their review loops; 5.3a-b the Compiler's rows, patch and
savefile transaction; 5.4a-c the Save editor's CLI; 5.5 the in-game check; 5.y-gloves; the
5.6a-f converge: the lead's audit, the design-health pass, the `pes_savefile` census, the
cross-family reviews, the citation audit, 5.6e this rewrite) in git history up to commit
`27a94bb`. The converge's closing whole-crate mutation runs (extra kinds included, split with
bonfire, triage in `.tmp/phase_05/5_6/close/mutants_<crate>/triage.md`): `pes_savefile` 1830 caught, 2
missed (both tested, `27a94bb`), 2 timeouts (endless loops, caught); `aatf` 242 caught, 0 missed, 1 timeout (an engine with no operation limit hangs the endless-loop
test, caught);
`save_editor` 128 caught, 3 missed (the placeholder `view` and `settings_view`, and a
`NotADirectory` arm covered on Linux); `studio_core` 76 caught, 5 missed (`pes_process.rs` arms
the half's OS compiles out); `aesthetics_export` 603 caught, 0 missed; `team_compiler` 2474
caught, 1 missed (the placeholder `settings_view`), 3 timeouts (caught). Carried forward: the
gloves half of the in-game check (issue "FoxDen's PES 2021 gloves trampoline"), the pre-Fox
patch and the Red inventory's pre-Fox gaps (deferred until the cup next plays a pre-Fox
version), the placeholder views (issue of 2026-10-16), the phase's other open issues under
"Issues", the in-game questions in `docs/maintainer/questions.html`.

The phase's manual checks:

TC-SAV-10 (withdrawn at 8.9l5b for TC-SAV-17, which tests prove), checked by hand 2026-10-15, against a stripped copy of the maintainer's save
and a sandbox PES folder (`.tmp/phase_05/5_5/studio_sl/`): with PES 21 running, sideload compile
exit 0, the patch's `cpks = []`, `savefile_skipped_pes_running`, the copy byte-identical;
with only PES 17 running, `savefile_written` and the copy's `.bak` kept

SE-CLI-02 (withdrawn at 8.9l5 for SE-CLI-03, which tests prove), checked by hand 2026-10-15, with PES 21 running: `import-toml`, `apply-patch`,
`transplant`, `strip-and-seed` and `check-stripped --strip-again` each refused with exit 2
naming PES 2021, no `--out` written; with only PES 17 running each wrote its `--out`
(`.tmp/phase_05/5_5/cli02/`)

5.4c2 (`strip_base_copied_face`):
manual: checked 2026-10-15, PES 21 Edit mode (`.tmp/ingame/face_check/`): a stripped
base-copied player shows Placeholder; the copied face shows with the face flag clear too

5.5 (the in-game check; runs, shots and saves in `.tmp/phase_05/5_5/`, by a305229's release exe; the
maintainer's save swapped with their approval and restored, SHA-256 checked):
manual: checked 2026-10-15, PES 21 Edit mode, the maintainer's cup save strip-and-seeded
(`4cc_08_bins.cpk` seeded into the test slot; /d/ 0 of 23 players stripped before, 23 after):
/d/ rows 1-3 and VGL 22 (team 792) rows 5-6 look the same as on the unstripped save
(`pair_d_0N.png`, `pair_vgl_0N.png`), a sample, not every player
manual: checked 2026-10-15, PES 21 Edit mode, stripped save, the /egg/ tracer export compiled
into the test slot: 792's slot 05 shows the compiled full-body model with its boots
(`s3_05_body.png`); the CPK holds `4cc_studio/shared_ids/792.toml` and loads as any other
manual: checked 2026-10-15, same session: slot 06, an `ingame_face` folder whose
`settings.toml` sets only a motion, shows the default face (short dark-brown hair, Face and
Hairstyle editable; `pair4_vgl_06.png`). Without the marker the folder gets the blank face
and no head, as designed (DECISIONS 2026-10-04; `s3_06_body.png`)

5.y-gloves (every `.mtl` of a pre-Fox shared gloves output packed at its root):
manual: checked 2026-10-15, PES 17 Edit mode, /out/ slots 01-03 on shared gloves 1684-1686
(`.tmp/ingame/gloves_check/`, `r3_slot0N.png`, `r4_slot03.png`): `glove.xml`'s
`./grip/glove_r.model` loads; a `.mtl` texture path `./x.dds` and `./sub/x.dds` loads,
`../x.dds` and the game-rooted `model/character/glove/g1684/x.dds` do not (white glove);
a `grip/` model whose `.mtl` sits at the root naming `./x.dds` loads (`r5_slot01.png`)
manual: checked 2026-10-15, PES 17 Edit mode, end to end: run 2's export compiled by
this step's exe (`.tmp/ingame/gloves_check/studio6/`), unpatched: slots 01 and 02 draw their
right gloves magenta (`r6_slot01.png`, `r6_slot02.png`)

### Phase 6 — Export upgrader

Done 2026-10-20. Spec now describes what exists: `docs/spec/export_upgrader.md` (steps 1 to 12,
model-folder mode, the CLI, the message catalog, the Phase 6 acceptance),
`docs/spec/core/development_plan.md` "Phase 6", `team_compiler/testing.md` (the tracers' upgraded cases and the
library parity), `aesthetics_export/object_model.md` (Portraits named `NN`); the plan keeps
step 13 (Phase 7) and the view (Phase 8). Step detail (6.0a-c the open items, the acceptance
section and the Red inventory on `main`; 6.1-6.8 the build, step by step of the plan; 6.9-6.11
the tracers' goldens and parity cases, Red's references recompiled with released Red; 6.12 the
library parity, its census, Red runs and attribution, kept as `scripts/library_parity/`;
6.13-6.16 the defects and the maintainer's rulings it raised: an upgrade writes a clean export
or nothing, leftovers dropped with a Warning, one-wearer item folders' exclusive IDs, Midcup
kits keeping what they do not resend, a pre-Fox Common segment of any name; the converge: the
lead's audit, the design-health passes, Astra and SWE-2 rounds, the citation audits) in git
history up to commit `cf78a8e1`. The close (2026-10-20): the census of every old export on the
maintainer's machine (639 inputs, 279 clean, every unclean run writing nothing, none lost
against 6.16's run), the library parity over the 279 against released Red (every line
attributed but two `red_parity` pairing ties, `.tmp/phase_06/6_close2/`), the design sweep over the code
since the first close run (`upgrade.rs` past a thousand lines and the staging claim written
twice: `staging.rs`), the citation audit (one flag, EU-REF-12), and the closing whole-crate
mutation runs (extra kinds included, split with bonfire, `.tmp/mutants_6_close2_<crate>/`):
`export_upgrader` 981 caught, 6 missed (the two placeholder views; three equivalents whose
`exclude_re` pins had drifted, re-pinned; a game path's letter case, a test added in
`players.rs`), `team_compiler` 2532 caught, 3 missed (the placeholder settings view;
`match_stem`'s empty-inner guard, a test added; the shared folders' packing sort, an equivalent
pinned in `.cargo/extra_mutants.toml`, since the CPK sorts its entries and the tables their
rows). Carried forward: the placeholder views (8.3), the face transformation for a face made for
the other engine (issue "a face diff is engine-specific", after the DBC editors), the gloves
half of the in-game checks (issue "FoxDen's PES 2021 gloves trampoline"), the `save_editor`
tests a running PES game fails (issue), the in-game questions in `docs/maintainer/questions.html`.

The phase's manual checks:

6.16c (a one-sided hand split, HDG VGL26 slot 22 `EAT`):
    manual: checked 2026-10-19, PES 21 Edit mode (`.tmp/phase_06/6_16/ingame/`, the export upgraded
    `--loose` and compiled by dc30c45; /hdg/ is the maintainer's save's VGL 33, team 803; save
    backed up and restored): the compile's `GloveList.bin` rows never reach an outfield player
    on the cup's exe (issue "FoxDen's PES 2021 gloves trampoline"; a stripped save, then the
    stock exe, showed stock hands, slot 06's two-sided crossbow gloves included). With the ids
    in the save records (80306 gloves 4186, 80322 gloves 4202, the route the cup uses today):
    slot 06 wears its crossbow gloves (`w01.png`); EAT shows no stock hands, and the split's
    patch floats as a speck beside the model (`w02.png`, `w02_speck.png`)

### Phase 8 — GUI

The phase's steps are itemized when it opens. Before that, its plans get the fixes a survey
found (2026-10-15; the prototype rule and the launcher were fixed that day, DECISIONS):

- [x] 8.0 plan fixes before itemizing (side-lead C, branch `side/8.0`). Done 2026-10-19: the
  sketches matched to the spec, Phase 8's acceptance sections written (`ST`, TC-GUI, SE-GUI,
  EU-GUI), `eframe` and `egui` pinned `=0.36.2` (DECISIONS 2026-10-19)
- [ ] 8.1 egui's bundled fonts, once the theme settles its icon font (the shell's own, 8.14;
  egui 0.37 also drops `default_fonts` from egui's default features, 8.11): the
  four default fonts are 1.37 MiB of the release exe's `.rdata` (2026-10-16,
  `.tmp/phase_16/16w/rdata_parts.py`), the two emoji fonts (`NotoEmoji-Regular` 409 KiB,
  `emoji-icon-font` 317 KiB) about 0.7 MiB of it. If the GUI shows no emoji, egui's
  `default_fonts` feature goes off and `Ubuntu-Light` and `Hack` are embedded through
  `FontDefinitions` → verify: every view drawn with the emoji fonts removed shows no missing
  glyph (egui's own widgets draw a few symbols from them), and the exe shrinks by about 0.7 MiB
  (`spec/core/distribution.md` "Size budget"). That font setup is the shell's first context
  setup: `surrender_focus_on = Presses`, set today by the Save editor's view every frame
  (`save_editor` `view::set_surrender_on_press`, 8.9e rework 5: a press elsewhere ends a
  field's keyboard gesture, which the one-entry-per-gesture undo needs), moves there, set once
  for every view, the Save editor's test harness setting it the same way
- [ ] 8.3 carried into the itemizing (2026-10-19): the placeholder `view` and `settings_view`
  of `export_upgrader` and `save_editor` (`lib.rs`, one label each) are the mutants their
  whole-crate runs left missed, deferred because no headless test exists for a label; each
  tool's view brings its own tests (EU-GUI, SE-GUI) and the placeholders go, so the next
  whole-crate run of each crate measures them
- [x] 8.4 the usability pass before the tools' drafts. Done 2026-10-20: `maintainer/proposals.html` P1-P22
- [x] 8.5 the Save editor's draft, `docs/prototypes/save_editor.html`, in five slices (8.5a-e).
  Done 2026-10-20 (SWE-2): every SE-GUI scenario but the manual ones walked in a headless-Edge
  harness on real save data
- Phase 8 opens (itemized 2026-10-20). The shell is Phase 3's slice (a label list and the
  active view, `studio_core/src/shell/mod.rs`); no `ST` or `SE-GUI` scenario is proven, and
  neither `libs/team_widgets` nor `color_tools`' widgets exist. The steps run in DBC's order
  (`plans/core/development_plan.md` "Divegrass Before Christmas"): what the 0.0.1 preview needs
  first, the Compiler's and the Export upgrader's views after it. Each step builds against
  its draft (the host page `docs/prototypes/index.html` and its `tools/*.js`) and its plan, and cites its scenarios in tests
  through the shell's headless harness (`shell/mod.rs`'s tests). The drafts wait for the
  maintainer's remarks, so the steps that draw least of what a remark would change come first
  - [ ] 8.6 the shell (`plans/core/gui.md`, `spec/core/gui.md`; draft `index.html`), sliced
    - [x] 8.6a the sidebar: the planned-tool registry, the About block, the PES selector, the
      icon rail, `last_tool`. Done 2026-10-20 (SWE-2)
    - [x] 8.6b the status bar, the window title and the tools' wake callback (ST-BAR-01 to 03,
      ST-TTL-01 to 03, ST-SET-03, ST-CLI-01, ST-SIDE-05). Done 2026-10-20 (SWE-2):
      `Settings::save` edits the file in place (`toml_edit`)
    - [x] 8.6c the settings menu (8.6c1), the first-run dialog and the close hook (8.6c2).
      Done 2026-10-20 (SWE-2)
    - [ ] 8.6d the help window (and the About popup's help link, completing ST-SIDE-06), its
      generated Messages topics and search, `4cc-studio help`
      (ST-HELP-01 to 04), and the log panel widget (ST-LOG-01 to 04); a notice's `OpenHelp`
      action opens the window at its target (8.6b leaves it a dismiss)
      - [x] 8.6d1 the catalogs' member texts, the core chapters, `help` and `--export`
        (ST-HELP-04). Done 2026-10-20 (SWE-2)
      - [x] 8.6d2 the help window (`egui_commonmark` `=0.25.0`; ST-HELP-01, 02, ST-SIDE-06).
        Done 2026-10-21 (SWE-2)
      - [x] 8.6d3 the log panel widget (ST-LOG-01 to 04) and its code links (ST-HELP-03).
        Done (SWE-2): `widgets/dock.rs` `BottomDock`, `widgets/log_panel.rs`; the grid
        cross-link waits for the grid (8.10)
      - [ ] when the first topic gains an in-doc link `[text](<id>#<slug>)`, `--export`
        rewrites it to `<id>.md#<slug>` and writes an anchor per topic slug (review A3-7: no
        shipped topic holds one yet, so the exported files have nothing to break)
      - [x] 8.6d4 a member wording pass over the three catalogs' texts (8.6d4a the compiler's
        234 rows, 8.6d4b the upgrader's 69 and the Save editor's 23). Done 2026-10-21 (SWE-2):
        `studio`'s `every_catalog_row_is_written_for_a_member` guards them
    - [x] 8.6e the window opens at 1440 × 900 points, centered, fitted to a smaller monitor;
      the help window at 90% of it (ST-WIN-01, ST-HELP-05). Done 2026-10-23 (SWE-2)
  - [ ] 8.7 `color_tools`' colour-picker popup (`plans/libs/color_tools.md` Phase 8), the
    Save editor's team colours; the kit menu icons wait for the Compiler's grid
    - [x] 8.7a the picker popup drawn in the Save editor's draft. Done 2026-10-21 (SWE-2)
    - [x] 8.7b `color_tools`' picker widget against the draft, tested headless. Done
      2026-10-21 (SWE-2, seven reworks over the S1-S3 and A1-A3 rounds): `picker::color_field`
    - [x] 8.7c a click on a suggestion or recent swatch commits and closes the popup (P23).
      Code done 2026-10-26 (SWE-2)
  - [ ] 8.8 `libs/team_widgets` (`plans/save_editor.md` "`libs/team_widgets`"): the card
    pickers and the violations list first, the tactics editor and its pitch with the view's
    slice 3
    - [x] 8.8a the Save editor's draft follows DBC7 as 20.0e left it. Done 2026-10-21 (SWE-2)
    - [x] 8.8b the crate and its `cards` module, and `paid` in `aatf`'s `card_limits`. Done
      2026-10-21 (SWE-2)
    - [x] 8.8c `team_widgets::violations`: the AATF rows grouped per player. Done 2026-10-21
      (SWE-2)
    - [x] 8.8 review: Astra over 8.8b-c and the SWE-2 loops, ended. Done 2026-10-21
  - [ ] 8.9 the Save editor's view in the five slices of `plans/save_editor.md` "Build order
    and verification", with the `session/` wiring each needs (undo, selection, recent files,
    the FPC toggle, AATF quick actions) and the placeholders of 8.3 gone; each slice's SE-GUI
    scenarios cited
    - [x] 8.9a slice 1's skeleton: Open, the team selector and list, the info strip, undo
      (SE-GUI-01, 02, 04). Done 2026-10-21 (SWE-2); reviewed (S1, A1)
    - [x] 8.9b1 the Abilities & Skills tab, with the 8.9a review's fixes. Done 2026-10-21
      (SWE-2); review closed 2026-10-22
    - [x] 8.9b2 the Appearance tab, slice 1's last part (SE-GUI-07, 20, 22's Appearance part).
      Done 2026-10-22 (SWE-2)
    - [x] the portable name limits (`plans/pes_savefile/operations.md` "Team TOML", Portable
      text limits; DECISIONS 2026-10-21): `portable_text_max` and `crop_player_text`
    - [x] the roster-order rule (`plans/aatf_rules.md` "The host"; DECISIONS 2026-10-21) and
      drag reorder (SE-GUI-08), in two slices (8.9c1, 8.9c2). Done 2026-10-22 (SWE-2)
    - [x] 8.9d slice 2 (Team tab, batch operations, FPC; 8.9d1-d4). Done 2026-10-22 (SWE-2):
      parity with 4ccEditor ruled (DECISIONS 2026-10-22 "Slice 2's parity")
    - [x] the FPC hide IDs (55, 11) as a suite-common setting the editor and the Team compiler
      both read (SE-GUI-31, TC-BIN-43). Done 2026-10-22 (SWE-2): `fpc::HideIds`
    - [x] 8.9e slice 3, the Tactics tab (8.9e1 settings, 8.9e2 lists, 8.9e3 pitch; SE-GUI-12,
      25). Done 2026-10-23 (SWE-2), reviewed
    - [ ] 8.9f the draft's second arrangement (the maintainer's request of 2026-10-23: several
      usability issues, mostly badly arranged elements; their own remarks to follow). A new
      page, `docs/prototypes/save_editor_v2.html`, beside the first until the maintainer picks,
      arranged on the lead's judgment, weighing a collaborator's remarks on the first draft
      (not yet ruled by the maintainer): the team's name and abbreviation always in view, not
      on a tab (invitational members edit them often); fonts too thin (seen on the draft only:
      check the built view too); the card count derivable from stats, registered position and
      height rather than listed; star rating and playing attitude toward Appearance (they act
      only in cutscenes); the stats and the playable positions aligned, the positions in the
      grid CF SS LWF RWF / AMF LMF RMF CMF DMF / CB LB RB GK. Each remark adopted or not, with
      why, written in the page beside its draft controls. Slice 4 waits for the maintainer's
      ruling; what the ruling changes in slices 1-3's built tabs becomes a step of its own →
      verify: the harness walks the v2 page as it walks the first, every SE-GUI scenario
      the first draft shows drawn in v2 too
      - [x] slice 1, the frame: body text at weight 400, the team bar above every tab
      - [x] slice 2, Abilities: Profile, the positions grid, one cards badge
      - [x] slice 3: star and playing attitude to Appearance, Tactics in three columns; the v2
        harness 53 of 53
      - [ ] slice 4: v2 is the base (the maintainer, 2026-10-24; DECISIONS "The second draft
        arrangement is the base"): the built tabs of slices 1-3 ported to `save_editor_v2.html`'s
        arrangement, after 8.9j4 (the comparator, panels the same in both drafts) and before
        8.9j5; the maintainer's fine tweaks follow on v2
        - [x] 4a the frame: the team bar, the tab strip in groups, the player header
          (SE-GUI-01, 10, 32). Done 2026-10-24 (SWE-2), reviewed
        - [x] 4b Abilities: Profile, the positions grid, stats in four columns (SE-GUI-06, 07).
          Done 2026-10-24 (SWE-2), reviewed
        - [x] 4c Appearance's groups in aligned cells, Tactics in three columns. Done
          2026-10-25 (SWE-2), reviewed (`.tmp/phase_08/8_9f/duck_rulings_4c.md`); reworks r3
          and r4 landed 2026-10-25 (r4: the view harness draws inside a `CentralPanel`, the
          default-pane tests at `DEFAULT_PANE` 1224 x 776; post-Astra round S2 over r2-r4 ended
          the 4c loop)
          - [ ] rework r2 with 8.15 (2026-10-25, SWE-2; the lead finished it): the window at
            1280 x 800 (ST-WIN-01, ST-HELP-05), the lists at 200, the instruction combos
            capped, the survivors' tests (DECISIONS "The Tactics settings column scrolls with
            the tab at 1280 × 800"). Open: the post-Astra SWE-2 round over r2-r4
        - [x] 4d the one cards badge, the player's own tier, through `Rules::player_tier`. Done
          2026-10-25 (SWE-2), reviewed
        - [x] 4d's post-Astra SWE-2 round S2: a failed tier check shows its error in the
          badge's place (DECISIONS)
        - [x] 4e the regular-weight body font, `resources/fonts/Ubuntu-Regular.ttf` (DECISIONS
          "The body font is Ubuntu Regular, bundled; every view test draws with the app's
          fonts"). Done 2026-10-25 (SWE-2), reviewed
    - [ ] 8.9j slice 4 (`plans/save_editor.md` "Configurable AATF rules", "Comparator",
      "Aesthetics transplant"), the AATF parts first (the maintainer's direction of 2026-10-24),
      each part its own commit and review:
      - [x] 8.9j1 the rules file's settings row and the quick actions row (SE-GUI-09, 32).
        Done 2026-10-24 (SWE-2), reviewed; Browse checked by hand in the built window
      - [x] 8.9j2 the AATF panel (SE-GUI-15). Done 2026-10-24 (SWE-2), reviewed
      - [x] 8.9j3 Live AATF (SE-GUI-30). Done 2026-10-24 (SWE-2), reviewed
      - [x] 8.9j4 the comparator (SE-GUI-13; 8.9j4a the tabs' terms, 8.9j4b the panel). Done
        2026-10-24 (SWE-2), reviewed
      - [ ] 8.9j5 the transplant (SE-GUI-14), redirected 2026-10-25 (the maintainer; DECISIONS
        "The aesthetics transplant writes the team's export, after 0.1.0; the save-to-save
        transplant goes"): the export-writing panel is built after 0.1.0 (its plan section);
        8.9j5c removed the save-writing transplant (8.9j5a's panel, the CLI command,
        `pes_savefile`'s operation, their codes, help, spec), keeping the comparator's r2 fixes
        (the one-line pick row, the focus given up); 8.9j5b is dropped:
        - [x] 8.9j5a the save-to-save transplant panel. Done 2026-10-25 (SWE-2); removed by
          8.9j5c
        - [-] 8.9j5b the two-pane browser: dropped with the save-to-save transplant
        - [x] 8.9j5c remove the save-writing transplant; SE-TRN-01 to 03 withdrawn. Done
          2026-10-25 (SWE-2)
    - [x] 8.9h the editor's tabs fit a narrow window: ruled a 960 × 600 window minimum
      (DECISIONS "The window has a 960 × 600 minimum"). Done 2026-10-25 (SWE-2)
    - [x] 8.9i a starter whose portrait the pitch cannot show draws the game's placeholder
      portrait (`resources/portraits/`). Done 2026-10-23 (SWE-2)
    - [x] 8.9g the Tactics pitch as PES 2021's own: the reference and the draft, slice 1 the
      look, slice 2 the portraits from `download/` CPKs. Done 2026-10-23, seen in the built
      window on PES 2021
    - [x] before slice 4, the draft draws Live AATF (SE-GUI-30). Done 2026-10-22 (lead)
    - [x] before slice 4, one team's AATF check measured: `rhai` built with `sync`,
      `check-aatf` in parallel (DECISIONS 2026-10-22). Done 2026-10-22 (lead)
    - [x] 8.9m the script's own work: `logic.rhai`'s `read_player` rewritten to copy less,
      logic 1's hash `ea75b5fb…` (DECISIONS 2026-10-25). Done 2026-10-25 (SWE-2)
    - [ ] 8.9k slice 5, the interchange dialogs (`plans/save_editor.md` "Build order and
      verification" item 5): Team TOML export and import with its sections (SE-GUI-16), the
      import dialog for `.4ccs`, `.4cct` and Texport (SE-GUI-17, with SE-GUI-22's and 35's
      aesthetics section under both settings), Apply aesthetics patch with its preview
      (SE-GUI-18), the Texport export checked in game per version (SE-GUI-29, manual). The
      libs hold every operation (`pes_savefile::interchange`); the draft has every panel
      (`docs/prototypes/tools/save_editor.js`). Slices, each one review (draft check against
      the app's theme first, brief, sidekick, review, merge, release-build check):
      - [x] k5a 2026-10-29 Apply aesthetics patch, the Savefile menu's floating panel
        (SE-GUI-18): `view/patch.rs`; release build checked on the real PES 21 save
      - [ ] k5b the interchange panel's import half (SE-GUI-16's import, SE-GUI-17's import,
        SE-GUI-22's and SE-GUI-35's import-dialog parts): the file picked decides the format,
        the sections the file holds offered, the legacy formats read-only, the version
        mismatch's warning list, the aesthetics section under the ownership setting. The
        lib applies a Team TOML whole (no section choice), so two sub-slices:
        - [x] k5b1 2026-10-29 the section filter: `session/import_sections.rs`
        - [ ] k5b2 the panel's import half on it (`legacy::read_squad`/`read_tactics`,
          `Texport::from_bytes` + `to_team_toml`, the notes list, the `.4ccs` pairing), the
          file pick row as the Comparator's, the floating panels' open flags folded into one.
          Built and merged 2026-10-29 (`ffd74ec9`): `view/interchange.rs`; release build
          checked on the real PES 21 save. The notes' scroll area (rulings L1) landed with
          k5b2r
      - [x] k5c its export half (SE-GUI-16's export, SE-GUI-17's export). Merged 2026-10-29
        (`ae9fd2a2`); release build checked 2026-10-30
      - [x] k5b2r the rework of SWE-2 round 1 on k5b2 and round 2 on k5a, and of k5c's round 1.
        Merged 2026-10-29 (`e194f974`, tests `17cfd6d8`)
      - [~] **k5d** after 0.0.2, PES 2019's case in 0.0.2-pes19 (the maintainer, 2026-10-30: 0.0.1
        targets PES 2017 only):
        SE-GUI-29 manual, each Texport the panel exports imported by the game's own team import
        in PES 18, 19, 20 and 21 (the installs on G:; saves backed up first). Look: Pending looks.
        PES 2018 under way 2026-12-06 (`.tmp/k5d/18/`): a copy of the live save with team 701's first player
        renamed by `import-toml`, opened in the built window to export 701's Texport, which the game then imports
        onto the live save's 701 (the game takes a Texport onto its own team only, as PES 2019 showed). The file is
        made (`t701_renamed.ted`) and the in-game run briefed (`brief_k5d18.md` there, SWE-2.1 High). This PC's lane is
        The run launched 2026-12-06 (SWE-2.1, log `.tmp/k5d/18/k5d18.run.log`, findings
        `.tmp/k5d/18/run/findings.md`) and was stopped the same day on the maintainer's word, who needed OBS; they
        allowed in-game runs again that evening. It had backed up the save (its hashes in the findings),
        copied the Texport into the game's `WEPES` folder and reached the title screen's Extras tab (shots 001 to
        004); nothing was imported. This PC's lane was released. Its save backup was retired on 2026-12-07 (the
        live save matched it), and the brief now sends the fresh run to `run2/`, keeping `run/`. The fresh run
        launched 2026-12-07 (log `.tmp/k5d/18/k5d18b.run.log`, findings `run2/findings.md` there) and passed: PES
        2018 imported the Texport onto `/3/` ("Finished Importing Data.", shot `034_target_confirm_a.png`), and its
        squad list then begins `QUADS ONLZ` (`040_team_list_post.png`), both read by the lead. PES 2018 reaches
        Import Team through Edit > Data Management > Import/Export. The save was kept as `k5d18_after` and the live
        one restored; this PC's lane is released. PES 2020 and 2021 are next. PES 2020 under way 2026-12-07
        (`.tmp/k5d/20/`): the live save copied to `live/`, and `renamed/` made from it by `import-toml`
        (`rename701.toml`): team 701 `/3/`'s first player `PLACEHOLDER` becomes `PLACEHOLDZ`, the save's only other
        change his edited-player flag (`save-editor diff`). The renamed copy was opened in the built window (the
        release build of 2026-12-07) and 701's Texport exported to `t701_renamed.ted` (the status line "written (team
        701 as a PES 2020 Texport)", `.tmp/k5d/shots20/05_exported.png`); the live save still matches `live/`. The
        in-game run is briefed (`20/brief_k5d20.md`, SWE-2.1 High, findings to `20/run/`) and ran 2026-12-07 with this
        PC's lane held and no cargo running (log `20/k5d20.run.log`): no answer. PES 2020's Import Team opens on a
        first-use tutorial whose list holds only the game's `import_tutorial.ted`; three completions, one followed by
        a save, never brought the WEPES files into the list (shot `082_after_tutorial3_file_list.png`, read by the
        lead). The save was restored (`saves.py restore 20`), the copied file deleted. Waits on the maintainer: the
        questions card "PES 2020's Import Team stuck on its tutorial". PES 2021
        prepared the same day (`.tmp/k5d/21/`): its live save holds no cup team (a vanilla one), so the run first puts
        `base/`, a copy of the save folder's newest cup save (`EDIT00000000.bak`), in its place by `saves.py put`;
        `renamed/` is that copy with 701's first player `QUADS ONLY` renamed `QUADS ONLZ` (the diff's only line), and
        its Texport `t701_renamed.ted` is exported ("team 701 as a PES 2021 Texport", `.tmp/k5d/shots21/`). Its run is
        briefed (`21/brief_k5d21.md`, with PES 2020's tutorial: complete it once, then stop if still stuck) and
        ran 2026-12-07 on the same hold (log `21/k5d21.run.log`, findings `21/run/findings.md`): no answer. On
        entering Edit the game refused the put cup save, "Unable to load because data is from different version"
        (shot `006_edit_entry.png`, read by the lead); nothing was created or imported, the live save restored.
        Waits on the maintainer: the questions card "A PES 2021 cup save this PC's game loads". This PC's lane
        was released after the run
      - [x] k5e PES 2015-2017 Texports in the panel (no extension; on PES 2015-2017 the dialog
        opens on All files). Landed `81daabdb` (Opus sidekick); checked in PES 2017 2026-10-30
      - [x] k5f Texport export on PES 2017, from the open save (DECISIONS "PES 2017 Texports
        written from templates and the open save"). Landed `740388f4` (Opus sidekick);
        SE-GUI-29's PES 17 case checked in game 2026-10-30; with the zero emblem the
        team keeps its own in Select Team (`.tmp/lead/clover17/run/`, seen 2026-11-20)
      - [ ] k5g after 0.0.2, PES 2019's case measured 2026-12-05 in 0.0.2-pes19's **ted5**, as on PES 2017 (the maintainer, 2026-10-30: "the behavior applies to all
        versions, but we'll have to confirm it"): on PES 2015, 2016 and 2018-2021, import a
        team file in game and check whether the import writes the team name the DLC's team
        bin gives the target's id into the save, as on PES 2017 (`plans/save_editor.md` "Interchange
        formats in the UI", the Texport bullet); the bin's editing is future work, no plan yet.
        Look: Pending looks
      - [x] k5rev the cross-family review loop over k5a-k5c, ended 2026-10-30 (rulings
        `.tmp/phase_08/8_9k5/rulings_k5.md`; fixes merged `83fea5f2`)
      - [x] k5mut the loop's `mutants-diff` over k5a-k5c, ran 2026-10-30: 9 missed, all test
        gaps, tested in cv3 and the brief after it
    - [x] 8.9m the maintainer's pass over the 0.0.1 candidate (`30b14680`), 2026-10-29 (m1-m5:
      the medals off the UI thread, rounded corners, the light theme's greys, the running-game
      texts; m2 `draft_compare.py` compares fills and text colours). Done 2026-10-30; m4's
      pitch warning cross unseen (look: Pending looks)
    - [x] 8.9l 2026-10-29 the open/save scenarios no slice built: the unsaved-changes prompt
      (SE-GUI-05), the Open menu's discovered saves and Save as (SE-GUI-26), the version
      warning as a standing notice (SE-GUI-28), SE-GUI-21 in the built window, and
      `--edit-mode-closed` for the CLI and the compiler (SE-CLI-03, TC-SAV-17); with it the
      drafts take egui's spacing (l3d, DECISIONS 2026-10-29 "The drafts take egui's spacing")
      SE-GUI-21 manual: checked 2026-10-29 (lead, release build of `7be7ecb5`, PES 2021 from
        `E:/PES2021` driven by the pad, the maintainer's live save backed up first and restored
        by hash after, `.tmp/release_0_0_1/se21b/`): with the game running, Save on a renamed player (/3/'s
        QUADS ONLY to QUADS ONLYX) opened the dialog naming PES 2021 and asking to close Edit
        mode; Cancel left the live EDIT00000000's hash unchanged; with Edit mode closed in game,
        the dialog's Save wrote it (hash changed); back in Edit mode, Load ("Rigging Edit Data
        will erase current data") then Edit Player showed QUADS ONLYX, no restart
        (`.tmp/release_0_0_1/se21b/shots/12_dialog.png`, `11_after_load_squad.png`)
  - [ ] 8.10 after 0.0.2: the progress grid (with the log panel's cross-link: a warning or
    error line's click highlights its grid cell, `plans/core/gui.md` "Log panel", which 8.6d3 leaves for
    the grid), the run strip, the exports folder watcher and check cache, cancellation, the launcher (`quick_compile.bat` to its `--gui` form, `quick_upgrade.bat` dropped once the upgrader's view lands), the
    Compiler's and the Export upgrader's views (their drafts first), each with the larger
    window's rule and its `view/tests/stretch.rs` as 0.0.2-nostretch's slices; the notice action
    `OpenFolder` opens the system file browser for the compile's "Open output" (8.6b leaves it
    a dismiss; eframe's `open_url` opens a browser even for a local path, so not through it),
    and the Compiler's view stops requesting repaints itself (`ToolContext::emit` wakes
    the GUI since 8.6b); the first tool that publishes a notice during a CLI command gets a
    binary test of ST-CLI-01's notice half (8.6b proves it through the printer's loop only);
    the grid's row actions (`plans/team_compiler/gui.md` "Row actions": Open folder, one-click
    fixes, Upgrade on an old export, the empty grid's drop, Compile only this export and the
    hidden compile column, disabled exports greyed with Enable and Disable on a clash, the save
    findings opening the Save editor; accepted 2026-10-25 as P3-P5, P7-P9, P15's Part A)
    - [ ] the Team compiler's draft, approved 2026-11-14 (the maintainer) but not final
      (2026-11-20): one more look with the maintainer, for what could make it more useful,
      before the view is briefed. Its text already names it the Compiler; `docs/prototypes/tools/team_compiler.js`: a first
      version 2026-11-13 (the lead; renders `.tmp/0_0_2/tc_draft/` by `shot_tc.py`): the
      grid on sample rows in every cell state, the row actions, the ID cell's entry, the
      detail panel, the split Compile button with its modes, the run strip, a fake run and
      its cancel, the log's cross-link, the draft controls and the scenario walk. To
      refine with the maintainer before `view/grid.rs` is briefed. Ruled 2026-11-13 (the
      maintainer): the referee row's 24-35 on a second line is fine (FoxDen's referee
      script needs one slot per referee, so a row will rarely pass 23); the legend stays,
      above the grid with a toolbar's line under it; every position is drawn, a faint
      square where the export has nothing (it counts as the plan's empty column), so a
      row's button is easy to match to its row; a vertical line after the ID column and
      after the last kit column, each the panel's whole height, clear of the cells on
      both sides and not dimmed with a disabled row; a portraits cell between the
      players and the kits (how many of the row's players have a portrait, in the colour
      of the worst). A portrait's finding colours the portraits cell, and the player's
      own cell too only when the portrait is in the player's folder, not in
      `Portraits/`: the compiler needs no change for it, a portrait finding's scope is
      the file's own path (`deep/portrait.rs`, `IssueScope::File`), which names the
      folder; `portrait_conflict` is the export's (it skips the export) and stays on the
      row's label. `plans/team_compiler/gui.md` "Task-to-cell mapping" changes with it. Also ruled: checked
      is `#800080` and done `#008000`; every margin of the grid is 8; a title row (Team,
      ID, Players, Portraits, Kits) that stays in view, solid, with no tick-all checkbox
      in the compile column; the detail panel squeezes no column (the grid scrolls
      sideways); an untagged row reads "Full or Midcup?" in the warning colour and an
      old one "Old export format" in the error colour; a clashing archive is moved to
      the exports folder's `unused/`, not `old exports/`, which is for exports in the
      old format (`plans/team_compiler/gui.md` "Row actions" says `old exports/` today). Later the same
      day: a check's warning or error is a thick yellow or red outline on the cell's own
      colour (checked, or shallow-checked, so the two archive states become one), solid
      yellow or red once the compile has gone through the cell (`plans/team_compiler/gui.md` "Cell states"
      and its colour table change); a skipped export's cells are blocked from the check
      on, not from Compile; a row's message and its answer buttons stand over the
      Players columns (the reassign question hides the row's cells while asked), its one
      small button right of the last line; the legend is two rows of related pairs under
      a "Legend" title and folds, staying folded across launches; the run strip sums the
      grid up at rest (exports, skipped, with errors, with warnings); a kit's two colours
      fill the cell's foot edge to edge; the portraits column is 50 wide; a disabled or
      unticked row is flat grey; the detail panel is a window the member places and
      finds again where it was left, with room for a player's 3D preview; cells change
      down the grid, a few at once, in the order the run starts their tasks, each as its
      task ends (DECISIONS 2026-11-26); a team's label takes the export's
      outcome once every cell of its row is through the run (done, done with warnings or
      done with errors, the worst of its cells and its own findings, a skipped cell
      counting as an error); the legend's archive entry reads "Shallow check done
      (archive)" on two lines. All go into
      `gui.md` when the draft is accepted. Ruled 2026-11-13 night (the maintainer): a blocked
      cell's dotted red outline and the kit swatch as two flat halves stand; the detail
      panel is the placed window above, not a panel at the grid's right. Drawn the same night
      (the lead; shots by `.tmp/0_0_2/tc_draft/shot_tc4.py`), for the maintainer's look: the
      file drop on the grid (outlined while dragged; a name already there refused, naming it),
      the Edit mode question at the save's step, the autorun (close only on a run with no
      error), a check arriving live. Looked at the same night (the maintainer): the rest
      stands; fixed (`shot_tc5.py`): a live check starts every cell Unchecked, a few at a
      time turn Checking and each its result a few ticks later, and the drop's refusal is a
      Warning notice (orange). 2026-11-14: a compiling cell's bold label gave way to a 2-point
      bar sweeping its bottom edge over any ring (the maintainer's pick over a segment
      going around the edge; DECISIONS "a compiling cell sweeps"). The host page's compiler stub (`startCompile`, its three-row table) is now
      unreachable and goes when the draft is accepted
  - [ ] 8.23 after 0.0.2: edits made in PES come back to the export
    (`plans/aesthetics_export/settings_toml.md` "Edits made in PES come back to the export";
    DECISIONS of 2026-10-25; the maintainer's "even if Studio was not running" first):
    - [ ] 8.23a the in-game check first (PES 21, a save with a compiled team's patch applied,
      a backup before; after 8.36c): a motion and a face edit in Edit mode, which keys the
      record then holds → verify: `manual:` lines with captures; the plan's key list corrected
      to what it found. Look: Pending looks
    - [ ] 8.23b the compile record beside the patch (its format, written by every compile with
      a save step, run or skipped) → verify: a compile test reading it back
    - [ ] 8.23c the comparison and the notice (at start, on the views opening, before a
      compile, on the save's change), Bring into the exports, the conflict choice, the
      compile's Warning over an unbrought edit → verify: tests over a fixture save edited as
      PES would (a motion on one player, a face on another), with Studio "not running"
      between the compile and the edit (a fresh shell over the record)
    - [ ] 8.23d Apply to the save once PES is closed (a pending patch) → verify:
      the running-PES probe faked; nothing written while it reports PES running
  - [ ] 8.24 after 8.23, research: previewers outside PES for the in-game face and the motions
    (the maintainer wants it looked into, 2026-10-25), in Blender or in Studio's planned
    `libs/model_viewport` (`plans/core/README.md`'s "Player aesthetics viewing" row): first
    what the game's files and Marco's RE notes give (the base head and the sliders' shape
    rules; the motion archives and what selects a clip), then a plan section, not code
  - [x] 8.25 the sidebar as a rail that opens on hover over the view (DECISIONS "The sidebar
    is a rail that opens over the view on hover"; ST-SIDE-02): the drafts' half merged
    `7b5ed0ef`, the code half 2026-10-25 (SWE-2); seen in the built window at 1280 × 800
  - [ ] 8.22 after 0.0.2: the accepted usability items outside the grid (2026-10-25, P1, P2,
    P6, P10-P14; DECISIONS "Usability proposals P1-P14 accepted"; 2026-10-26, P18-P20, P22,
    P32-P36, h to j), each its own commit:
    - [ ] 8.22a the finding line's disposition phrase (`plans/core/architecture.md` "Every
      finding line says what was lost") → verify: a CLI test per phrase, the pinned lines
      updated
      - [x] **phrase** 2026-12-04 a finding's line ends with what was left out. SWE-2 Flash, simplified by the lead: `6cb658b9e`, merged into
        `sk/findings` (`45bb15ed8`). Both drafts' logs show it (`e8ddc03d8`). When the branch merges into main, the plan's paragraph
        "Every finding line says what was lost" goes, since the spec has it
        - [x] **S1phrase** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: two accepted, fixed in `cdadd78f0`. A failed face, boots or gloves package
          now says `part left out`. Then the batched Astra round
    - [~] 8.22b the `closest` context field on five codes (`plans/team_compiler/messages.md`
      "A failed name lookup names the nearest existing name") → verify: a test per code with a
      real misspelling (`fpc-on`, a shared folder one letter off), and one with nothing near.
      - [~] **closest** the field, built on the branch `sk/closest` (now in `sk/findings`, worktree `4cc-studio-temp/sk_squad_s3b`)
        (`384a287dc`), which merges after release 0.0.3 is cut
        - [x] **S1closest** its first SWE-2.1 round: five accepted, fixed in `6767eedac`
        - [x] **S2closest** the second, which ends the SWE loop: four accepted, fixed in `343d71861` and merged
          into `sk/findings`. Then one Astra round, batched with the branches' others
    - [~] 8.22c the deep check runs every check whose inputs exist before a compile
      (`plans/team_compiler/gui.md` "Deep check": a gap, not a proposal). Every slice is built on
      `sk/findings`, which merges after 0.0.3's cut; the batched Astra round is owed. The course was: first an audit of
      every code the catalog marks "reported by `compile`", each kept with its reason or
      moved; then `fmdl_texture_not_found`'s lookup shared by both callers → verify: the
      audit's list; a deep check reporting a missing texture with no compile, a test pair
      keeping the two callers in agreement
      - [x] **audit** 2026-12-04 the list of findings only `compile` reports, each with its reason
        (`.tmp/deepcheck_audit.findings.md`, by `444d283c`'s line numbers, not checked line by line).
        The Errors and Warnings whose inputs exist before a compile move to the check, in the slices
        below; the Infos stay (DECISIONS 2026-12-04 "an Info that says what the compile did")
      - [x] **fmdl** 2026-12-04 a model's missing textures are reported by `check`, before any compile:
        `fmdl_texture_not_found` and `fmdl_texture_kit_path`. SWE-2 Flash, landed first time; the lead made the new module
        smaller. `1f594ccca`, merged into `sk/findings` (`c5ab1a9f8`)
        - [x] **S1fmdl** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: one accepted, fixed in `44564e8d5` and merged
          (`98d997207`). Then the batched Astra round
      - [x] **collars** 2026-12-04 two teams replacing one stock collar (`collar_id_conflict`), and a kit wearing the referees' one
        (`kit_collar_reserved`), are reported by `check`. SWE-2 Flash, landed first time; the lead trimmed its tests and
        docstrings. `0ccfaa880`, merged into `sk/findings` (`ad127f340`)
        - [x] **S1collars** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: six accepted, fixed on `sk/findings`
          (`0325c52b9`, `9e1ecf8c0`). A `Full` export whose only player kit is refused for the referees' collar gets its empty
          `p1` again. Then the batched Astra round
      - [x] **variants** 2026-12-04 a texture set with no file for one of the export's kits (`kit_variant_missing`) is
        reported by `check`. SWE-2 Flash, landed first time; the lead made its path lookup shorter and undid a change that would have
        given an export whose folder is spelled `common/` two tasks for it. `d1ecc2b87`, merged into `sk/findings` (`705d44acb`)
        - [x] **S1variants** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: one accepted, fixed in `e8ddc03d8`.
          Then the batched Astra round
      - [x] **conflict** 2026-12-04 two shared folders a player links, holding one texture path with different pictures
        (`shared_texture_conflict`, an Error that leaves the player out), are reported by `check`. SWE-2 Flash, whose rule also refused two
        files inside one shared folder; the lead rebuilt it on the textures' own walk. `ad2db5171`, merged into `sk/findings` (`ac907635e`)
        - [x] **S1conflict** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: five accepted, fixed in `8026cc9a1`, two rejected.
          Then the batched Astra round
      - [x] **kits** 2026-12-04 a kit with neither two listed colors nor a main texture (`kit_colors_missing`), and a logo too small
        for the sizes made from it (`logo_upscaled`), are reported by `check`. The compile keeps the first for a main texture
        whose shirt has no opaque pixel, which takes a decode to see. The lead's, `962aa1cb3`, merged into `sk/findings`
        (`9241d2870`)
        - [x] **S1kits** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: six accepted, fixed in `e8ddc03d8`.
          Then the batched Astra round
      - [x] **kitconfigs** 2026-12-04 an installed kit that the compile cannot give the FPC values or the team's collar
        (`kit_config_fpc_unpatched`, `kit_config_collar_unpatched`), or whose name position it lowers
        (`kit_config_version_clamped`), is reported by `check`. The lead's, `d97da18cd` on `sk/findings`
        - [x] **S1kitconfigs** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: four accepted, fixed in `4edfaf406`, one rejected.
          Then the batched Astra round
    - [ ] 8.22d `model_name_type_misplaced` and `kits_folder_missing`
      (`plans/team_compiler/messages.md`) → verify: a test each, and the full-body team not
      warned
      - [x] **misplaced** a warning on a boots, glove or hand model that its name makes part of the
        hair (`boots2.fmdl`), built on the branch `sk/findings` (`5803d0aab`, worktree
        `4cc-studio-temp/sk_squad_s3b`, started from `sk/closest`)
      - [x] **nokits** a warning on a `Full` team export with no kits, on the same branch (`a83aabe31`)
      - [x] **S1findings** one SWE-2.1 round over both and over `parts`, which ends the SWE loop: three accepted, fixed in
        `c3022727c`. Then one Astra round, batched
    - [x] 8.22e an invalid `settings.toml` keeps the player's look: built with the aesthetics patch, whose
      entry for him then holds no look (TC-SAV-21)
    - [~] 8.22f the savefile in the preflight (`plans/team_compiler/pipeline.md` "6.
      Post-processing") → verify: another version's save reported before any export is read
      - [~] **saveearly** a compile refuses a bad savefile before it reads any export, built on the
        branch `sk/saveearly`, which merges after release 0.0.3 is
        cut. The live check in the window is the plan's, for later
        - [x] **S1saveearly** its first SWE-2.1 round: eight accepted, fixed in `2fc649b32`
        - [x] **S2saveearly** 2026-12-04 the second, which ends the SWE loop: four accepted, fixed in
          `e2fabb881`. Then one Astra round, batched with the branches' others
    - [~] **8.22g** the first run picks the PES version last played (`plans/core/distribution.md`
      "Data location") → verify: ST-RUN-14, over a fake Documents tree. Drafted (`docs/prototypes/index.html`,
      the settings file set to none). Built on the branch `sk/firstrun` (`f9a8efd9a`,
      now in `sk/findings`, worktree `4cc-studio-temp/sk_squad_s3b`), compared with its draft in the built window
      - [x] **S1firstrun** 2026-12-04 one SWE-2.1 round over it, which ends the SWE loop: two accepted, fixed in `4ace121a0`.
        Then one Astra round, batched with the other branches' after 0.0.3's
    - [ ] 8.22h the context the findings' texts need (P22, accepted 2026-10-26;
      `plans/team_compiler/messages.md` "A finding carries the context its text needs"),
      before the texts that read it → verify: a test per code reading the new field
      - [~] **context** the five findings an export's files give: which cause, which other folder, which
        format, which names. Built (`634b4c787`) and merged into `sk/findings`, in `4cc-studio-temp/sk_squad_s3b`
        - [x] **S1context** 2026-12-04 one SWE-2.1 round over it, which ends the SWE loop: two accepted, fixed in
          `5b313fee1` and merged. Then the batched Astra round
      - [~] **aatfplayer** a `check-aatf` line names its player, built on the branch `sk/aatfplayer` (`43f10b52c`,
        now in `sk/findings`, worktree `4cc-studio-temp/sk_squad_s3b`), which merges after 0.0.3's cut
        - [x] **S1aatfplayer** 2026-12-04 one SWE-2.1 round over it, which ends the SWE loop: four accepted, fixed in
          `63e1cf92a`. Then the batched Astra round
      - [x] **parts** the three merge conflicts name the two models that disagree, and
        `model_conversion_failed` its stage (`2a7e9427d`, merged into `sk/findings`). `S1findings` reviews it with
        the others
    - [x] 8.22i 2026-11-12 (`88c91de1`): `upgrade <export>...` (P20), built as 0.0.2-upgall
    - [ ] 8.22j the upgrader's view items (P18's pair, P19's dialog, P32-P36;
      `plans/export_upgrader.md` "GUI"), with the view (8.10), drafted first (8.17b) → verify:
      EU-GUI scenarios for each, written with the view's Acceptance before it is built
  - [x] 8.11 egui 0.36.2 to 0.37 (`spec/core/gui.md` "egui version discipline"). Done
    2026-10-23 (SWE-2, with 8.13): `egui-phosphor` dropped for
    `resources/fonts/phosphor-subset.ttf` (since replaced by 8.14's `icons.ttf`)
  - [ ] 8.12 after DBC: the Texport coverage audit, the measurement that decides whether a
    Team TOML can stand for a tactical export (`plans/aesthetics_export/player_folders.md`
    "Complete export"; agreed 2026-10-21). Every byte of the real texports of each version
    (`spec/pes_savefile/operations.md` "Texport") classified: carried by Team TOML, worth
    adding to the half that owns it (the candidates, set in game: the team record's emblem, stadium settings, rivals,
    callname, banners, goal-net colours, manager name, PES 18's kit slots; the tactics'
    lineup slots 32 to 39 on PES 19-21, Switch Preset Tactics, Auto Lineup Select; a
    player's commentary name and PES 20/21's print name), or not a tactic (the 660-byte block,
    the tail); the meanings checked in game, and for PES 2021 against Marco's reverse
    engineering of the game's executable (`C:/Data/4cc/Tools_Marco/GodotFootball/docs/re/`;
    the repository is in active evolution, so before the audit starts its new commits are
    pulled, `git pull --ff-only` in that clone, a pull that cannot fast-forward reported to
    the maintainer rather than forced;
    index `README.md`, every claim tagged observed or inferred: `pes-re-matchlogic.md` for the
    player and team records, `pes-kit-assembly.md` §8.1 for the EDIT save's layout); each
    "worth adding" a Team TOML key; then a test
    per version taking a real texport to Team TOML and back, byte for byte apart from the
    bytes classified as not a tactic
  - [x] 8.13 the release stage after the version: `v0.0.1 pre-alpha` from
    `shell::version_label`. Done 2026-10-23 (with 8.11)
  - [x] 8.14 the shell's own icon font: `scripts/fonts/make_icons.py` builds
    `resources/fonts/icons.ttf` from the 13 tool SVGs and the Phosphor glyphs (DECISIONS "The
    final icons approved; the upgrader's folder turned"). Done (`581aef24`, merged `a87ae977`; Opus sidekick); the rail
    seen in the built window 2026-10-30
  - [x] 8.15 (code done 2026-10-25 with 8.9f4c's rework r2; the built window seen 2026-12-04) the window's default to 1280 × 800 (the maintainer, 2026-10-25; `spec/core/gui.md`
    "The window's size", ST-WIN-01, ST-HELP-05; DECISIONS "Studio opens at 1280 × 800
    points"): `studio_core`'s `DEFAULT_SIZE` and its tests, the help window's; the Save
    editor's Tactics lists at 200 points, and its tests named for 1440 × 900 → verify: the
    scenarios' tests; the built window at 1280 × 800 on the FHD monitor, the Tactics tab in
    three columns
  - [x] 8.16 the drafts as one host and a script per tool (DECISIONS "The drafts are one host
    page and a script per tool"): `docs/prototypes/index.html`, `tools/*.js`,
    `scripts/drafts/bundle_drafts.py`. Done 2026-10-25 (side-lead A, SWE-2)
  - [ ] 8.17 the Export upgrader's draft, `tools/export_upgrader.js` (`plans/export_upgrader.md`;
    `core/gui.md` "Prototypes before implementation"; side-lead track A, after 8.16): every
    screen the plan describes, with sample data; the lead's usability review first, ideas to
    `maintainer/proposals.html`; then the maintainer's remarks
    Drawn 2026-10-25 (side-lead A, SWE-2): every screen on real CLI runs' samples
    (`.tmp/8_17/runs.py`); DECISIONS "The view's arguments and report, where the plan was
    silent"; the usability review's ideas `maintainer/proposals.html` P32-P36. Waits for the maintainer's
    remarks
    - [x] 8.17c a second draft, replacing the first (the maintainer, 2026-11-13: two looks by
      the number of old exports, a grid as the Team compiler's from five on with three
      lines an export for the face, boots and gloves folders, and under five the source
      and destination files in two columns, turning as the run goes, "feel free to
      improvise"; then a toggle to pick either look whatever the count). Drawn 2026-11-13
      (the lead; renders `.tmp/0_0_2/eu_draft/` by `shot_eu.py`; the first draft's file
      kept beside them as `export_upgrader_single.js`). Improvised, for the maintainer to
      rule on: the view reads `old_exports` beside the app and writes into `exports`
      (no drop targets, no Output into field); one save for all the exports, the field
      red while any team is missing from it; boots and gloves cells stand under the
      player the save has wear them, by their four-digit ID, a shared folder under each
      wearer; the team's files as cells (Note, Logo, Common, Collar, IDs) and one cell
      counting what is left out, in place of the left-behind list; an export with an
      Error is not written and its cells turn to "Not written"; an export that cannot be
      read (team not in the save, already upgraded, output exists) is one line with its
      action; Full or Midcup is a combo at each row's right; the detail window is fixed
      at the right; after a run, Open the Team compiler in place of Move to exports and
      compile. Ruled the same day: the grid is good; the button that opens the Team
      compiler is always there and turns blue once an upgrade has finished; an action
      that follows a row's message stands beside the message, never in the rightmost
      column; the files look is the explanatory page's map (`docs/web/
      upgrade_explained.html`), a box per old folder left, a box per new one right and a
      line from each to where it goes, in the colour of what it carries, a hovered box
      keeping its lines and dimming the rest (the dimming ends 120 ms after the pointer
      leaves, as on that page, so going from box to box does not flicker; the files look
      accepted by the maintainer 2026-11-13; the labels `Old export` and `Upgraded export` are one row that stays above the exports as they scroll), a destination lighting as it is written
      (renders `flow_*.png` by `shot_flow.py`). Accepted as drawn 2026-11-13 night (the
      maintainer); `plans/export_upgrader.md` "GUI" and its EU-GUI scenarios rewritten
      from it the same night, Copy report drawn in the Upgrade button's menu, model-folder
      mode removed (0.0.2-nomodels). Not drawn: a referee export's row (8.17b). Approved
      2026-11-14 (the maintainer, after the Export type title, Files' Full export and
      Midcup export, and the missing team's Browse…, `726ea87f`)
    - [ ] 8.17b a referee export's row in the second draft (no save, no Full or Midcup
      combo; `plans/export_upgrader.md` "GUI"); the first draft's items (P18's pair, P19's
      dialog, P32-P36) are in 8.17c's draft or ruled out with it → verify: the bundled
      drafts build; the row reached in the draft
  - [x] 8.18 the host's layout edit toggle (DECISIONS "The drafts' host gets a layout edit
    toggle"). Done 2026-10-25 (side-lead A, merged `139355d9`)
  - [ ] 8.19 the host's remarks, links and longest values (`core/gui.md` "The host's other
    review aids"; DECISIONS "The drafts' host gets remarks"; after 8.18, with it on
    track A or the top lead's): the URL fragment helper and every tool script's state keys,
    the Remark toggle and "Copy remarks", the extraction script and `assets/longest.js`
    (real values only) → verify: Playwright opens a link to a dialog's state and the capture
    shows it; a remark's copied line names its panel and control and carries a link that
    reopens the state; with Longest values on, each tool's longest text is drawn (a capture per
    tool, looked at)
    - [x] 8.19a links (side-lead A, merged `144fedf1`): `#<tool>/<screen>?keys`
    - [x] 8.19b remarks (Opus, 2026-10-27): the Layout group's "Remark" toggle, "Copy remarks"
    - [ ] 8.19c longest values, briefed: `.tmp/phase_08/8_19/brief_8_19c.md`
  - [ ] 8.20 the host's overlay and draft shots (`core/gui.md` "The host's other review aids";
    after 8.19, whose links it walks; the overlay moved into 0.0.1 as 0.0.1ov): the Overlay control and the capture naming, the
    Save editor's first captures from the built window; `scripts/drafts/draft_shots.py` → verify: the
    overlay of the built Tactics tab on its draft at 1280 × 800, looked at; a one-line host
    stylesheet edit lists every tool's changed screens, reverted by hand, then lists none.
    Briefed: `.tmp/phase_08/8_20/brief_8_20.md` (the overlay needs built-window captures, which take
    the UI automation until `--gui` opens a save)
  - [ ] 8.26 the drafts' text drift side-lead A found (2026-10-25): the drafts show `v0.1.0`
    where the build shows `v0.0.1 pre-alpha`; the host's help chapters still say `4cc-studio`
    where the help files say `UnlimitedToolWorks`; with the preview pane on at 1280, the
    Ruleset editor's form clips its stat grid (the Ruleset editor waits for 0.1.0: fix with
    20.6) → verify: a capture of each, looked at
  - [x] 8.27 the notice in the bar's middle, in its kind's colour (DECISIONS "A notice sits in
    the bar's middle, in its kind's bright colour"; ST-BAR-02 to 04). Done 2026-10-25 (SWE-2)
  - [x] 8.28 the aesthetics lock behind the "Aesthetics from exports" setting, off by default
    (DECISIONS "The aesthetics lock is a setting"; SE-GUI-35). Done 2026-10-25 (SWE-2)
  - [x] 8.30 WITHDRAWN (the maintainer, 2026-10-28: "keep the Nation input as it is, with no
    label"); its draft stays on `side/drafts2`, unmerged
  - [x] 8.31 a click on the toolbar's `• unsaved changes` opens the list of the changes in a
    popup (DECISIONS "The changes list is a popup under the unsaved-changes label"; SE-GUI-43).
    Done (`832caa83`, merged `0bf68fc4`); seen in the built window 2026-10-30
  - [x] 8.32 the pitch draws the formation's name in its corner: built as 0.0.1x, approved
    2026-10-28
  - [ ] 8.33 in 0.0.2-flatpitch (the maintainer, 2026-10-27): a menu entry that saves a picture of
    the team's formations to a folder: a grid, one row per preset, one column per formation.
    Drafted and approved 2026-10-28 (DECISIONS 2026-10-27 "Formation pictures, the
    formation's name and the nation names: the maintainer's answers", "The drafts' looks of
    2026-10-28"; revised 2026-10-29, DECISIONS "Formation pictures draw hidden formations,
    label Fluid formation, and put a target on its own line"); the plan written
    (`plans/save_editor.md` "Tactics editor", "Formation pictures"); left: the code, with
    8.34, its scenarios written with it
  - [ ] 8.34 with 8.33 in 0.0.2-flatpitch (the maintainer, 2026-10-27): the same for a range of teams, one
    picture per team, in one go. Drafted and approved with 8.33 (above); left: the code
  - [x] 8.35 a ruleset carries its event's logo and page (P45; DECISIONS "A ruleset carries its
    event's logo and page"; RE-FILE-09, SE-GUI-44, RE-GUI-19): a `aatf`'s keys, b the Save
    editor's logo and the Ruleset editor's fields, c every ruleset file's logo and page. Done
    2026-10-30 (Opus sidekick, merged `d4cdcdf4`, `a61ee964`, `eb699752`)
  - [ ] 8.36 every engine's looks through the savefile patch, no stripped saves (the
    maintainer, 2026-10-30; DECISIONS "Every engine carries a player's looks in the savefile
    patch; no stripped saves")
    - [x] a the plans: stripped saves out, the full-look patch designed
      (`plans/pes_savefile/operations.md` "Aesthetics patch (new)"; DECISIONS "The full-look
      patch writes the player's own appearance id")
    - [x] b before 0.0.1, the Save editor: `strip-and-seed`, `check-stripped` and every
      stripped mark removed, `diff` gains the appearance id (SE-DIF-05), SE-GUI-20 withdrawn.
      Done 2026-10-30 (Opus sidekick, branch `s36b`)
    - [ ] c after 0.0.1 and before 0.0.2 (VGL 27 plays on PES 2019, a Fox version, with no
      stripped save; `plans/core/development_plan.md` "The /vg/ League 27"), the full-look
      patch and the Compiler: the aesthetics patch on
      every engine (it is Fox-only today) gains the appearance block, the boots and gloves IDs
      over the whole allocation, filled after their tasks commit, and clears a compiled
      player's base copy, or writes the one his `<id>.copy` link names (the link's validation
      in the compiler, its generation in the Export upgrader's step 8:
      `plans/aesthetics_export/player_folders.md`, `plans/export_upgrader.md` "What it does");
      `apply-patch` writes them; the Fox player-table writer and its
      messages go; the spec with it (the inventory's S22-S54, S56-S57's table parts, S61,
      S64-S66, S68, and GLOSSARY's D1 and D2), its Acceptance written first → verify: the
      gates; TC-SAV-12 (a PES 17 compile writes no patch) rewritten; the library parity's
      difference classes re-diagnosed
      - [x] c0 the Acceptance (2026-11-01): `plans/team_compiler/README.md` "8.36c scope",
        SE-PAT-07 to 11, EU-SET-12, 13; four DECISIONS entries; reviewed
        (`.tmp/0_0_2/s36c/rulings_c0.md`)
      - [x] c1 the patch's look: `pes_savefile` and `apply-patch` (`[appearance]`, the two IDs
        over 14 bits, `base_copy_id`). Done 2026-11-01 (SWE-2, merged `81301b9e`)
      - [x] c2a the compiler's IDs filled once the tasks' outcomes are known, the patch on
        pre-Fox (TC-SAV-19, TC-BIN-50 to 59, TC-MOD-95 to 99). Done 2026-11-05 (SWE-2)
      - [x] c2b the player tables go (about 2,400 lines; TC-BIN-37 and TC-SAV-07 removed).
        Done 2026-11-05 (SWE-2)
      - [ ] c3 the `<id>.copy` link: the compiler's three checks and the patch's
        `base_copy_id`; the upgrader's step 8 → verify: TC-STR-21, TC-SAV-20, EU-SET-12, 13.
        Settle first (review S-36c r1, A1): an entry holding `base_copy_id` alone (an
        invalid-settings player whose folder keeps its link) leaves a record at appearance id
        -1 reading its look from the game's table, since `apply` writes the own id only with
        an `[appearance]`; the spec is silent on whether a link alone makes the record his
      - [ ] c4 the spec moved (the inventory's S22-S54 …), help and catalog texts (among them
        `messages/catalog.rs`'s "motions and names on PES 2018 to 2021, aesthetics on PES 2015
        to 2017", wrong since c1), the drafts' message rows, the library parity re-run and its
        classes re-diagnosed; then 8.36c's review: Astra over its code (checkpoint (b)) and
        one `mutants-diff` over c1-c4
        - the texts done 2026-11-05 (two SWE-2 sidekicks): the built scenarios moved to the
          spec, TC-SAV-20 and TC-STR-21 staying for c3; the 8.36d checks stay in the plan
        - the library parity done 2026-11-05 at `46105675` (tag `c4` against `close6`): one
          new intentional class, I35
        - the review done 2026-11-06 (the duck rulings' "S-36c r1" to "r3", "A-36c part 1"
          and "part 2")
        - `mutants-diff 8bcbf720` over 8.36c and 0.0.2-poc1 to poc11, run 2026-11-08 and
          2026-11-09: 1 missed, equivalent, no missing test
          (`.tmp/0_0_2/poc11/mutants_diff_8bcbf720/triage.md`)
        - the library parity p11 (release build of `ee80b0ac`): every change traced, five new
          intentional classes I36 to I40 (`.tmp/library_parity/library/diagnosis_p11.md`)
    - [x] d in game, before 0.0.2 (PES 2019 first, VGL 27's game and the likeliest for the
      4cc's spring cup, then PES 2021 and PES 2017; the maintainer, 2026-11-04): a
      patch applied to an
      unstripped save shows the compiled look in Edit mode, boots and gloves included, on a
      player whose base copy named another and on one whose edit flags were clear
      (`scripts/ingame/`, saves backed up); with it, the FoxDen gloves issue rechecked, and
      SE-GUI-34 proved again in its patch form (a `SE-GUI-34 manual: checked` line). All three done.
      - [x] **SEGUI34p19** SE-GUI-34 manual: checked (2026-12-05, PES 2019, `.tmp/segui34_19/run/findings.md`, its back and
        eye shots looked at). The scenario now names PES 19, the version the cups target first; it named PES 21 only
        because its first check, in 0.0.1h, ran there.
        - The same cases as on PES 2021, built from `.tmp/pes19patch/`'s base save (`.tmp/segui34_19/make_cases.py`).
          /out/'s players there are real ones, so look A gives player 5 green irises, since his own are blue. The cup's
          faces CPK holds no model for players 5 to 7, so the game draws their in-game face. The compile wrote the patch
          only, with no CPK installed.
        - Edit mode shows player 5 with the generated look, long red hair and green irises, over a record changed to
          short blond hair and blue irises. Player 6, given that second look outside the patch, shows it, and player 7,
          untouched, keeps his own.
        - The cup's CPKs went back into `E:/PES2019/download` for the run (`.tmp/lead/restore_pes19_download.py`), and
          were moved aside again after it (`.tmp/lead/empty_pes19_download.py`).
      - SE-GUI-34 manual: checked (2026-12-05, PES 2021, `.tmp/segui34/run2/findings.md`, its hair and eye crops looked
        at). /out/'s player 5 had long red hair, blue irises and a moved jaw slider in his record, and the Save editor's
        window generated his two files from it. His record was then changed to short blond hair and green irises, and the
        folder was compiled and patched. Edit mode shows him with long red hair and blue irises. Player 6, given the second
        look outside the patch, shows short blond hair and green irises; player 7, untouched, keeps his brown.
      - [x] **look** the compiled look on three players of /out/: one with clear edit flags, one whose base copy named
        another, one with the flags set; a fourth, untouched, for comparison.
        - PES 2017 (2026-12-04, `.tmp/lead/ingame_patch/findings.md`): the skin, the face and the boots show on all three. The
          gloves do not, which is the game's doing (`GLOVES17`).
        - PES 2019 (2026-12-05, `.tmp/pes19patch/run/findings.md`): the skin, the boots and the gloves show on all three.
        - [x] **patch21** PES 2021 (2026-12-05, `.tmp/pes21patch/run/findings.md`, three shots looked at): the same. The live PES 2021 save holds
          no cup team, so the cases started from its unstripped copy of 2026-06-11.
        - Long sleeves show on no version: Strip Style says Long, and the shirt is drawn sleeveless, with no arms on PES 2019 and
          2021. That is /out/'s kit, not the patch: /out/'s player 2 draws no arms under Long either with /out/'s own files
          (`.tmp/pes19patch/run_b/findings.md`), while a player under Short draws his arms
  - [x] 8.37 a dialog's title centred over the dialog (DECISIONS "A dialog's title is centred,
    as the windows' titles are"), with 8.37b Set all and Bump all stats' number on the
    sentence's row. Built (Opus sidekick, merged `72df1947`); seen in the built window
    2026-11-01
  - [x] 8.38 (closed by 0.0.1's cut: the maintainer, 2026-11-05) the built-window check of
    2026-10-30 (`.tmp/phase_08/8_30c/findings.md`): a the number dialogs' 52-point box (merged
    `bd940680`), b a disabled widget's look, `studio_core::widgets::add_enabled` (merged
    `6cb1a234`). The Fox ownership line's Apply link opens the patch panel in the built window, seen 2026-12-06 on
    a PES 2019 save (`.tmp/ingame/fox_link/after_link.png`); the pre-Fox link's click has a test
    (`the_pre_fox_ownership_link_opens_the_panel`). That one click stands for PES 2018 to 2021: the line and its link
    (`view/appearance/mod.rs`, `ownership_line`) take no version, and the Appearance screen draws them whenever the
    setting is on
  - [ ] 8.39 after 0.0.2 (the maintainer, 2026-10-30): rename `dds_convert` to `image_convert`.
    The crate decodes every picture the suite reads (PNG, DDS, FTEX), resizes, writes PNGs and
    encodes the games' textures; the Save editor, the Ruleset editor and `team_widgets` use it
    for logos and portraits that are never a DDS, so the name tells a reader the wrong scope.
    `image_convert`, not a split into a raster crate and a texture crate: the decode is shared
    by both halves (CONTRIBUTING guardrail 3, no over-splitting), and the name pairs with
    `model_convert`. Mechanical: the package and folder, every `dds_convert::` path and manifest
    (76 files), `plans/libs/dds_convert.md` and `spec/libs/dds_convert.md` renamed with their
    pointers, GLOSSARY, AGENTS.md's read-order row, `just crate-map`; DECISIONS and LOG keep
    the old name. Only with no branch open and no mutation run queued (it touches every tool)
    → verify: `git grep dds_convert` lists only DECISIONS and LOG; `just gates`; `just
    doc-pointers`
  - [x] 8.40 a keyboard edit settles without leaving the control: a focus held by a widget
    with no text cursor counts as settled. Done 2026-11-02 as `4f37cab7` (with 8.42), on `f1e`
  - [x] 8.41 the shirt name and the team's short name take upper case only. Done 2026-11-02
    as `091c725b`, on `f1e`
  - [x] 8.42 the undo history merges a run of steps to one value within a second. Done
    2026-11-02 as `4f37cab7`, on `f1e`
  - [x] 8.43 PgUp/PgDn step a page of the rows the list shows in full. Done 2026-11-02 as
    `091c725b`, on `f1e`
  - [x] 8.44 the wheel steps the Tactics preset and formation selectors, wrapping round
    (DECISIONS "The wheel steps the preset and formation selectors, wrapping round"). Done
    2026-11-02 as `cbbb727e`, on `f1e`
  - [x] 8.45 Ctrl+C and Ctrl+V on the player list copy a player's stats (DECISIONS "Ctrl+C and
    Ctrl+V on the player list do what Copy stats does"). Done 2026-11-02 as `a4545968`, on
    `f1e`
  - [x] 8.46 one Up or Down press in an edited number field steps it one (egui 0.37's
    `DragValue` steps by its drag speed, 0.25). Done 2026-11-02 as `091c725b`, on `f1e`
  - [ ] 8.29 the text pass: every line a member reads reread against CONTRIBUTING's "That text
    flows naturally" (the maintainer, 2026-10-25; DECISIONS "Text a member reads flows
    naturally, and every existing line is swept once"), rewritten where it reads dry, its meaning
    kept; the tests that pin a string follow it. One slice per surface, the 0.0.1 tools first;
    each slice's diff read line by line by the lead before it lands (a rewrite that changes what
    a line says is a finding) → verify: the gates; every rewritten line read in its place (the
    draft or a headless frame)
    - [x] a the Save editor, in three slices:
      - [x] a1 the window's strings, tooltips and notices under `view/`: 34 lines rewritten
      - [x] a2 the message catalog and the CLI's output and `--help`: 76 lines rewritten; the
        spec's Messages table keeps its developers' wording
      - [x] a3 the help chapters and the draft `docs/prototypes/tools/save_editor.js`: 93 lines
    - [x] b the shell (`studio_core`) and the drafts host `docs/prototypes/index.html`: 35 lines
      rewritten (Opus, worktree `wt-829b`)
    - [x] c the Compiler and the Export upgrader: their message catalogs, help chapters,
      CLI output and the comments injected into `settings.toml`/`config.toml`/`materials.toml`
      (side-lead U, branch `side/text`), in six slices, the last outside its locks. Left by
      c4-c5 for whoever holds the files: `libs/fpc`'s hide-ID refusals keep a "key = value:
      must be" shape; the Save editor's `view/portraits.rs` keeps "not a CPK the reader
      accepts"; `spec/aesthetics_export/player_folders.md` (about line 720) says a shared
      folder with no model of its kind takes no ID without the `.common` link case; the drafts
      host's mock catalog (`docs/prototypes/index.html`) and `tools/export_upgrader.js` quote
      the upgrader's old texts:
      - [x] c1 the Team compiler's catalog, rows 1-80: 89 texts rewritten (SWE-2 S1-S3)
      - [x] c2 the catalog's rows 81-161: 115 texts in all (SWE-2 S1-S5)
      - [x] c3 the catalog's format-check and structure-pass rows (162-237): 58 texts, the
        upgrader's 13 copies following
      - [x] c4 the Team compiler's CLI output, `--help`, window strings and help chapter
        (c4a-c4d), and c4e the fact audit of both tools' help chapters against the catalog and
        the spec (c4e1-c4e3: 60 facts made true)
      - [x] c5 the Export upgrader: c5a its catalog (45 texts), c5b its `cli.rs` and help
      - [x] c6 (read in `REL003/text`, no edit needed) the injected comments: they live in `pes_savefile` (`settings_toml/`, the
        `settings.toml` and `ingame_face.toml` headers and key comments) and `kit_config`
        (`toml_form.rs`, `config.toml`), outside side-lead U's locks: for whoever holds those
        crates (no code writes comments into `materials.toml` today)
    - [ ] d `libs/aatf`'s violation texts and the other tools' catalogs and help
      - [x] d1 before 0.0.1: no GUI or CLI text prints an internal identifier (inventory
        `.tmp/phase_08/8_29d/inventory.md`): d1a the AATF rows in words (DECISIONS "Each
        violation kind's name in words"), d1b below. Done 2026-10-30
        - [x] d1b the rest of the inventory: d1b1 the fields no view draws (merged `5aaf3b12`),
          d1b2 below
          - [x] d1b2 2026-10-30 the team file notes, the badge's and quick actions' refusals,
            the card and playing-style labels, the man-marking row (DECISIONS "card names, the
            team file notes, man marking and the tier refusals in words"). Merged `5da2edf0`
      - [ ] d3 the stats named as each version names them (P43, accepted 2026-10-29; DECISIONS
        "Stats are named as the save's PES version names them", "Before 0.0.1, only PES
        2017's stat names are checked"):
        - [x] d3a PES 2017's stat names (`pes_savefile` `labels::stat_name`). Done 2026-10-30
          (Opus sidekick, merged `34639d07`)
        - [ ] d3b after 0.0.2: every other version's names, PES 2019's done 2026-12-05, PES 2015's and 2016's
          2026-12-06 (read off each game's Ability screen by a SWE-2.1 run, `.tmp/lead/ingame_statnames.md`; the
          lead's change, its test seen red on each version's names dropped); PES 2018's, 2020's and 2021's next,
          gathered from each game (the
          player.rs doc comments name no versions; Marco's RE reports for PES 2021, the
          games on G: for the rest) → verify: a test per version against the gathered names.
          Look: Pending looks
          - [x] **S1statnames** the SWE-2.1 round over PES 2015's and 2016's names (`70e8bf0be`), ruled 2026-12-06
            (`.tmp/lead/rulings_statnames.md`): 2 accepted, none of reach (a), so the SWE loop ends: the schema
            generator's Body Control comment and the CHANGELOG line's Header; its Neon round is `NEON`'s
          - [x] **fox** PES 2018's, 2020's and 2021's names (merged 2026-12-06, `0d0428e4d`): 2018's and 2020's read 2026-12-06 (a SWE-2.1 run,
            `.tmp/lead/ingame_statnames_fox.md`; crops `.tmp/ingame/statnames_fox/run/pes{18,20}_stats_*_crop.png`)
            and put in the code by the lead, its test seen red on them dropped. PES 2021's read 2026-12-06 by a
            SWE-2.1 run that created Edit Data first (`PES21REFUSE`; `.tmp/lead/ingame_statnames21.md`, crops
            `.tmp/ingame/statnames21/run/pes21_stats{1,3}_crop.png`): PES 2020's ten names, and Conditioning for
            Form, which is `CONDNAME`; the ten put in the draft by the lead
            - [x] **names21** (merged 2026-12-06, `0d0428e4d`) the ten in the code: `stat_name` gives PES 2021 PES 2020's names, its test checks PES
              2021 too (Form left out, for `CONDNAME`), and the CHANGELOG line covers PES 2021: the lead's
              `cd19e16d8` on `sk/names21` (worktree `4cc-studio-temp/sk_names21`), its test seen red with PES 2021
              back on the title case. It breaks 17 Save editor tests, which open the PES 2021 fixture and look
              stats up by their old names or pin the Ability column at the draft's PES 2017 width (the draft's PES
              2021 column measures 205.14, the build's 205.125): a SWE-2 Flash sidekick updated them, landed first
              time, its diff reviewed and its gates rerun by the lead (`d0be728ae`, with the CHANGELOG line saying
              Form keeps its name on PES 2021). Two layout tests had measured on the first frame, before the
              columns' widths settle; they now settle first, as the others do
              - [x] **S1names21** its SWE-2.1 round over `cd19e16d8` and `d0be728ae`, ruled 2026-12-06
                (`.tmp/lead/rulings_statnames.md`): 6 of 9 accepted, none of reach (a), so the SWE loop ends. Texts
                still stating the old state (comments on "the game's order", stale doc sentences, a Squad comment,
                SE-GUI-98 and SE-GUI-108 on main's plan) and the Stronger hand test's rows, fixed by the lead on the
                branch. Prevention: a RUNBOOK brief line, a change to a shown name pastes the old name's search hits.
                Merged; next `NEON`'s round over all the stat names
              - [x] **firstframe** whether the built window's Stats screen on a PES 2021 save draws its first frame
                about 4 points off before the columns' widths settle, as the two layout tests measured before they
                were made to settle first. Checked 2026-12-06 on the release build of `4c600d66d`
                (`.tmp/firstframe/`): it does not. The frame left on screen after opening a PES 2021 save with cup
                teams, after picking another player, and after coming back from Appearance is pixel-identical to
                the one after a further input (`compare.py`: 0 pixels differ each time). Why the two layout tests saw
                an unsettled frame while the window never shows one is not looked into: the tests now settle
                first, and no member can see the difference
            - [ ] **CONDNAME** PES 2021 calls Form "Conditioning": every place the Save editor names Form (the Main
              stats' label, the Squad screen's column, the AATF rows' rule column and sentences, the changes lists)
              says so on a PES 2021 save (the plan's "Ability stats" paragraph). Before 0.0.3's cut, since the
              CHANGELOG line claims every stat is named as the game names it. A UI change: the draft first (the
              Main stats' pair row Injury Resistance | Form gets a much wider label), DECISIONS searched for
              Form's label before the draft edit; then the code, with `stat_name` giving it and the fixed labels
              (`abilities::SMALL_STATS`, `team_widgets`' rule column) reading it. Waits on the maintainer:
              DECISIONS 2026-10-29 keeps Form's name on every version, and 2026-11-17 sizes Main stats'
              second label column on Accuracy, so the question is on `docs/maintainer/questions.html` ("Form on PES 2021")
            - [x] **S1statnamesfox** its SWE-2.1 round over `7618a558d`, ruled 2026-12-06
              (`.tmp/lead/rulings_statnames.md`): 2 accepted, none of reach (a), so the SWE loop ends: the stats' doc
              comments no longer copy the games' names in brackets (they point at `stat_name`), and the plan's
              bullets name each name's id. One Neon round over all the stat names' commits is `NEON`'s
      - [ ] d2 after 0.1.0, with Phase 20 (the maintainer, 2026-10-29): the Ruleset editor
        shows the game's names (Attacking Prowess) and writes the rules-file ids
        (`attacking_prowess`)
    - [x] e the help chapters' shape (the maintainer, 2026-10-29: "each paragraph is a single
      extremely long line, which explains multiple facts one after the other"; DECISIONS "Help
      topics in short paragraphs under subheadings, lists for parallel items", CONTRIBUTING's
      bullet): every topic restructured, its facts kept, each change read by the lead line by
      line (a fact lost or changed is a finding)
      - [x] e1 before 0.0.1: the Save editor's eight chapters and the two core ones. Done
        2026-10-30 (Opus sidekick, merged `db1b149d`); e1r the search's labels as plain text
        (merged `1c1fb403`). The read in the built window was left open (look: Pending looks)
      - [x] e2 (read in `REL003/text`) the Compiler's, the Export upgrader's and the other tools'
        chapters
    - [x] f (done by `REL003/text`, 2026-12-03) a second read of every string a member reads, for how a person would say it
      (the maintainer, 2026-11-12, after two lines of the Save editor's import panel that
      a1 had passed or that came after it: "and the file decides the format", unnecessary,
      and "one undoable edit; the changes stay unsaved until Save.", shorthand; both
      reworded that day). A sidekick per surface, as a to c ran, each diff read line by
      line by the lead; the Save editor's `view/` last, after 0.0.2-clip, -line and -undo,
      which edit the same files. To settle in it: the `Applied. The changes stay unsaved
      until Save.` notices beside the reworded line, which now says "until you click Save"
      - [x] f1 the shell (`studio_core`) and the drafts host
      - [x] f2 the Compiler and the Export upgrader (window, CLI, catalogs, help)
      - [x] f3 the Save editor (window, CLI, catalog, help, draft)
  - [ ] 8.21 the app's font in the drafts (`core/gui.md` "The host's other review aids"; after
    8.9f4e picks the bundled font): `@font-face` rules at egui's sizes → verify: one width
    constant's row (`TOP_ROW_ONE_LINE`) measured in the draft and in the built window agree
    within a few points
- [x] 8.2 the shell's draft, `docs/prototypes/shell.html` (2026-10-19, side-lead E, SWE-2 in
  seven slices): every `core/gui.md` shell screen, walked by a 29-check headless harness
- [ ] 8.47 for 0.1.0 (the maintainer, 2026-11-13): the Compiler takes hand-made mip
  levels beside a raster texture, so a model can show or hide with the camera's distance:
  `body_mip2.png` gives `body`'s mip 2, `body_mip4-6.png` mips 4 to 6, `body_mip8+.png` mip 8
  and below, and `_mips_alpha255-255-127-0` on the texture's name fades it. Plan written
  (`plans/team_compiler/pipeline.md` "3. Per-model-folder parallel steps", DECISIONS
  "hand-made mip levels"), with its scenarios (TC-TEX-26 to 28).
  - [~] **mips** the code, on `sk/mips` (from `sk/findings`, merged after it):
    - [x] a: `dds_convert::with_levels` builds a texture's levels from other images or an alpha
      list (`5a5c9639f`); its SWE-2.1 round comes with b's, then Astra's
    - [~] b: the Compiler reads the override files and the alpha list (TC-TEX-26 to 28); main
      merged in for the scenarios (`ae8227ae8`); a code map is in `sk_mips/.tmp/map_mips2.findings.md`
      - [~] **b1** the `_mip` files as a texture's levels, with their three findings (TC-TEX-26, TC-TEX-27): built on
        SWE-2 Flash (brief `sk_mips/.tmp/brief_mips_b1.md`, its cargo on the VPS while PES runs). The lead's review found an
        invalid level file lost under `pass_through` and two duplicated functions (rulings `sk_mips/.tmp/rulings_mips.md`),
        fixed in its rework `b1r1`; checks rerun on the VPS, committed `9a4fc7a57`
        - [x] **S1mips** the SWE-2.1 round over a and b1 (`sk_mips/.tmp/s1mips.md`), ruled 2026-12-05: two of six accepted,
          so the loop ends (a texture link into a `Common/` subfolder left its `_mip` files unread; the cache test kept one range)
        - [x] **b1r2** their fixes, on SWE-2 Flash (`sk_mips/.tmp/brief_mips_b1r2.md`); the loop's own, owing no round;
          checks rerun on the VPS, committed `373eccf76`
      - [x] **b2** the `_mips_alpha` name (TC-TEX-28), `texture_claim`'s stem in aesthetics_export, the help paragraph: on
        SWE-2 Flash, the b1 session resumed (brief `sk_mips/.tmp/brief_mips_b2.md`, from the code map `map_mips3`); ended
        08:4x, reviewed (no concern; two wordings fixed by the lead), checks rerun, committed `1fbd3b9b6`. It found COMMONSTEM
        (Issues)
        - [x] **S2mips** b2's SWE-2.1 round (`sk_mips/.tmp/s2mips.md`), ruled 2026-12-05: five of six accepted, so the loop
          goes on (on PES 15-17 a shared folder's alpha-named texture claimed no stem; a link to an alpha-named `Common/`
          texture left its `_mip` files unread; three texts named only the `_mip` files; a test counted with `.any`)
        - [x] **b2r1** their fixes, on SWE-2 Flash, the b2 session resumed (`sk_mips/.tmp/brief_mips_b2r1.md`); reviewed (no
          concern; two comments reworded by the lead), checks rerun, committed `802cc0824`
        - [x] **S3mips** SWE-2.1 over b2 and b2r1 (`sk_mips/.tmp/s3mips.md`), ruled 2026-12-05: four of seven accepted, all
          texts (a doc comment, the help, a catalog row, the spec's crate tree), so the loop ends; fixed by the lead with
          TC-TEX-29 and the six uncited tests' citations, committed `0c6f56881`
      - [x] **A1mips** (2026-12-05, closed by `a2r`, `e016411a9`, its wrong versions all red) Astra's rounds, one per slice since together they pass the batching rule's 500 lines (`b1`
        and `b2` ruled 2026-12-05, five and four accepted, in `.tmp/lead/rulings_a1mips.md`, their fixes the slice `a1r`
        on `sk/mips`, committed `3cc5ae16e` (SWE-2 Flash; the lead replaced its tuple error by
        `ConvertError::LevelFile` and reworded the help), `a` ruled 2026-12-05, two accepted, which ends Astra's loop: a BC3 normal map's X lost
        once it has a level file, and a test gap on the fade's order; their fixes the slice `a2r` (SWE-2 Flash, brief
        `sk_mips/.tmp/brief_mips_a2r.md`), committed `e016411a9`): `b1`
        (`9a4fc7a57`, `373eccf76`) first, then `b2` (`1fbd3b9b6`, `802cc0824`, `0c6f56881`), then `a`
        (`5a5c9639f`, `dds_convert`'s `with_levels`). Their briefs come from the first draft over all three
        (`sk_mips/.tmp/a1mips.{md,diff}`). From the worktree, `launchcheck.py astra && run_detached.py --in <wt>
        <wt>/.tmp/<round>.run.log python duck.py --reviewer astra <wt>/.tmp/<round>.md`, its end watched by a probe `grep -c
        ^exit` on the run log; then a SWE-2.1 loop after them, then the merge after `sk/findings`
- [ ] 8.48 for 0.1.0 (the maintainer, 2026-11-13): the compiler writes star 0 on a player with
  FPC on and no kit-dependent textures, so the pre-match screen shows a teammate whose kit
  shows; `star = -7` keeps the value, "only for special occasions"
  (`plans/aesthetics_export/settings_toml.md` "From 0.1.0, a pre-match screen that shows the
  kit"), with its scenario (TC-SAV-23). Left: the code, after `sk/findings` merges, whose `check` already reads the textures
  each Fox model uses (only PES 19 and later have a star rating)
- [ ] 8.49 the Save editor's Squad screen (the maintainer, 2026-11-14): one player per row,
  one stat or card per column, edited in place; it takes a larger window's extra width and
  height (`plans/save_editor.md` "The Squad screen"). Drafted with the maintainer
  2026-11-14 (`docs/prototypes/tools/save_editor.js` `squadView`); scenarios SE-GUI-94 to
  101. Left: the code, in four slices (the read-only table and the selector; sorting, the
  Show row and Live AATF's marks; keys and block edits; the pick lists), on the roadmap as
  `SQUAD` since 2026-12-01. The grid is our own, with no trial of `egui_extras`'
  `TableBuilder`, which can freeze neither the left columns nor a group heading row
  (DECISIONS 2026-12-01 "the Squad table is a grid of our own")
- [~] **portraits** (8.50, the maintainer, 2026-11-23) the Save editor's portraits are read again when UTW's window comes back
  into focus, or the editor is shown after another tool, so one compiled meanwhile shows without a restart (SE-GUI-111). Built by
  the lead on the branch `sk/portraits` (`92399fec2`), which merges after 0.0.3's cut. Seen in the built window on 2026-12-04:
  a compile installed its CPK while the pitch showed the old portraits, and the new ones were there on coming back from another tool
  - [x] **S1portraits** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: four accepted, fixed in `a36e59f4d`. Then the batched
    Astra round
- [x] **RULINGS** 2026-12-04 whether other rulings of the maintainer were lost the way the referees' marker's was. Of 507 worklog items cut since the start, with their text in no other
  document, the suite went against one, the Ruleset editor's Blank button (`bd955a6ae`), and the documents needed three more corrections. `music_export`'s audit, stopped halfway, is 10.0j
- [~] **collarids** (8.51, the maintainer, 2026-12-04) the suite's own collars, the referees' marker (77) and FPC's empty one (105),
  move to IDs no stock collar has, such as 255, if the games load them. The teams then get 77 and 105 back.
  - Known: PES 2021 drew a model under ID 200, and a plain neckline for 201, which had no model (2026-10-10). On PES 2015, whose stock
    collars end at 101, the cup's FPC kits already wear 105
  - [x] **collarids/game** 2026-12-04 PES 2017, whose stock collars end at 116, draws a collar model under 255 and one under 200
    (`.tmp/ingame/collar_ids/findings2.md`, its two front shots looked at). The brief that drove it is `.tmp/lead/ingame_collarids.md`.
    PES 2021 drew one under 200 in October, so 200 is seen on both engines, and 255 on pre-Fox alone
  - [~] **collarids/move** the referees' marker on collar 255 instead of 77 (`plans/team_compiler/referees.md`), on a branch from
    `sk/findings`, where `kit_collar_reserved` is in the deep pass. Most of it is deletion: the 77 claim, that finding and their tests
    - Built by SWE-2 Flash, landed first time (`15f3bde20`), and merged into `sk/findings`
    - [x] **S1marker** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: six accepted, all texts but one test, fixed in `a6d5d7185` on `sk/findings`.
      Then the batched Astra round
    - When it merges into main, its paragraph in `plans/team_compiler/referees.md` goes, since the spec has it
  - [x] **collarids/fox** 2026-12-04 PES 2019 draws a collar model under 255 on a player and one under 200 on a keeper, so the referees'
    marker takes 255 (`.tmp/ingame/collar_ids19/findings.md`, both front shots looked at)
  - [x] **collarids/refs** 2026-12-04 whether PES 2019's referees show the marker in a match. Under collar 255 they do not (`.tmp/ingame/collar_refs19/findings.md`, its shots looked at):
    - Their kits name 255, and the model and its texture are installed, but under `collar_255.fmdl`, which the referees do not load (`collarids/marker/ingame`). It cannot have
      shown under 77 either, and no test of ours had ever seen it there
    - The officials did stand on a picture: the last one that Red wrote into this install's `dt00_x64.cpk`, which the game draws by itself. Clean PES 2018 and 2020 installs
      have none
    - [x] **collarids/refs/face** 2026-12-04 as a part of each referee's face model, which draws its own textures, the marker shows on PES 2019, flat on the ground
      (`.tmp/ingame/collar_refs19b/findings.md`, its close shot looked at). The build is `4cc-studio-temp/collar_refs19b`, made by hand from the cup's export
    - `E:\PES2019\download` held the cup's DLC from 2026-12-04, copied from the external drive for these checks, with the test's referees in place of `4cc_35_referees.cpk`.
      Emptied 2026-12-05 once PES 2019's checks were done: the set is `E:\PES2019\download_cup_refs_test`, renamed back for another PES 2019 check
  - [~] **collarids/marker** the marker as `referee_collar_255.fmdl`, with its picture as the referee kits' texture, on `sk/findings`
    (`plans/team_compiler/referees.md`):
    - [x] **collarids/marker/ingame** 2026-12-04 PES 2019's referees load `referee_collar_<ID>.fmdl`, and the marker's own material draws a round logo with
      transparent corners (`.tmp/ingame/collar_refs19d/line11.png`, looked at). The game's collar materials gave filled or black squares. The kits' texture was the logo too in that
      test, so it did not show whose picture was drawn (`match` did). An October test on PES 2021 had a referee
      draw `collar_077` (worklog at `714f7088d`): its files are gone, so PES 2021 is owed a match (`pes21` below)
    - [x] **collarids/marker/build** 2026-12-04 the change itself, `616d358f3` on `sk/findings`. Its review is the batched Astra round over the findings' branches
    - [x] **collarids/marker/match** 2026-12-04 the compiler's own output in a PES 2019 match (`.tmp/ingame/collar_refs19e/findings.md`, its shots looked at). The officials are there
      with no `collar_255` installed, which a PES 2017 referee needs. Under each lies a square with the referee kit's texture, not the marker's own
    - [x] **collarids/marker/kits** 2026-12-05 the marker's picture as the five referee kits' texture, in place of the template's rainbow kit. Built 2026-12-04, `6a6e40823` on `sk/findings`; its
      review is the batched Astra round over the findings' branches. In a PES 2019 match the round logo lies under each official who can be made out, with the grass
      at its corners (`.tmp/ingame/collar_refs19f/findings.md`, two of its shots looked at)
    - [x] **collarids/marker/pes21** 2026-12-05 the same match on PES 2021, with another model under `collar_255.fmdl`: the round logo lies under the
      centre referee and an assistant, at kick-off and in play, so PES 2021 loads `referee_collar_255.fmdl`, as PES 2019 does
      (`.tmp/ingame/collar_refs21f/findings.md`, its crop of the referee in play looked at). It ran from a copy in `4cc-studio-temp/PES2021`, linked as
      `E:/PES2021` (`.tmp/lead/pes21_copy.py`); both removed after RD-65 (2026-12-05)
  - [x] **collarids/fpc** 2026-12-04 FPC's empty collar stays at 105 (the maintainer)

### Releases 0.0.1 and 0.0.2 — the preview builds

- [x] 0.0.1 the preview build for DBC: the Save editor, the Ruleset editor as WIP
  (`plans/core/development_plan.md` "Divegrass Before Christmas"). Shipped 2026-11-03: tag
  `v0.0.1` on `c97ce914`, built by CI (run 41564671137), published as "Unlimited Tool Works
  v0.0.1 pre-alpha". Its steps (0.0.1a to 0.0.1z, la, cv, ov, rn, the cut f) were collapsed
  2026-11-16; their record is this file at `647da0fb`. Their open items moved: the
  launchers' check to 0.0.2's bundle (Pending looks), the rest under "after 0.0.2" below
- [ ] 0.0.2 the VGL preview (`plans/core/development_plan.md` "The /vg/ League 27 (VGL)").
  Prerequisites: 8.36c and 8.36d (the full-look aesthetics patch, checked in game on PES
  2019), before the PES 2019 rehearsal; the readme's VGL section gains the patch's place in
  the organizer's order and the AATF check of the official save (the plan's paragraph)
  - [ ] 0.0.2-pes19 the Save editor's writes on PES 2019 checked in game before the readme
    calls PES 2019 supported (the maintainer, 2026-11-16: VGL 27's managers use it there).
    Already seen on PES 2019: an unchanged import leaves the save byte for byte, and the
    edited-player flag gates a name (0.0.2-se19; `spec/pes_savefile/model.md` "What the
    player's edit flags gate in game"); the formation looks (2026-11-13); the compiled looks
    of the proof of concept's rehearsal. Left:
    - [x] a census first, done 2026-11-16 (SWE-2, `.tmp/0_0_2/pes19/census.md`): 107 rows,
      about 160 stored fields, nearly none seen in game on PES 2019. PES 2019's player
      record (188 bytes) is laid out apart from PES 2021's (312), so almost every player
      field's offset differs; the tactics record is PES 2021's, its instruction values
      PES 2018's table. Nothing writes man marking but Copy preset and the Team TOML, and
      PES 2019's kit slots, measured in the team record, have no schema rows
    - each field not yet seen, read off PES 2019's Edit mode (pad and OBS, no focus; no
      cargo while PES runs), every other team intact (Invitational 1 above all, the case of
      the dropped tester's report). The save is a copy of the maintainer's own PES 2019
      save (`.tmp/ingame_saves/backup_19`), not the VGL 27 one, which this install refuses
      ("Create Edit Data?", 2026-11-13). The Team TOML reaches nearly every field the
      editor writes, and the GUI's controls write through the same codec, so one Team TOML
      with every value stepped apart, imported by the CLI into team 701, shows each
      field's offset:
      - [x] part 1, 2026-11-16 (SWE-2, `.tmp/0_0_2/pes19/rb/`): the stepped Team TOML
        imported with no note, exported back unchanged, and only team 701 differs among
        the save's 210 cup teams; `expected.md` says what each Edit-mode screen should show
      - [x] **readback** 2026-12-05 part 2, the read-back in game: four players, the team and its three presets (`.tmp/0_0_2/pes19/rb4/readback.md`). Every value Edit mode has a row for
        shows as stored, except two that `ted`'s run looks at: an eyebrow thickness of 3 shows 0, and Counter Target given to the goalkeeper shows OFF. `pes_savefile/model.md` gets its paragraph then
    - [x] **ted** a save with a `.ted` import (the organizer's first step) loaded in game, then a `.ted` the panel exported, imported by the game (8.9k's k5d), and whether that
      import writes the DLC bin's team name (k5g). Files made in the built window on 2026-12-04 (`.tmp/pes19ted`).
      - [x] 2026-12-05 the save with the editor's import loads, and shows every field captured as written (`.tmp/0_0_2/pes19/ted/findings.md`)
      - [x] 2026-12-05 the game refused the editor's `.ted` ("Rigging failed."): its key must be the body's SHA-256, which the editor
        did not write. Fixed, merged `d5ea2a7b6` (S1ted, A1ted); `eyebrow_thickness` takes 0 to 2 there too. Re-keyed, the same file reached the target picker
      - [x] 2026-12-05 the target picker did nothing on another team (701), and the game's own `.ted` does the same: PES 2019, like PES 2017,
        imports a Texport onto its own team only; onto it, our file imports (`.tmp/0_0_2/pes19/ted3/findings.md`)
      - [x] 2026-12-05 the import writes the file's player data (its goalkeeper renamed) but not its team name (`/z/` left the team `/a/`);
        the save and the download folder's team data both named 702 `/a/`, and its "name edited" flag was off (`.tmp/0_0_2/pes19/ted4/`)
      - [x] **ted5** 2026-12-05 which name the import leaves (k5g): onto a save whose 702 is `/q/` with the flag set, the import left the
        DLC bin's `/a/` and cleared the flag, as on PES 2017; read back from the save the game wrote (Edit menu, Save), which also showed
        the face, physique and strip flags set on all 23 players (`.tmp/0_0_2/pes19/ted5/`, `.tmp/pes19ted/q/import.diff`). Plan and spec
        updated
      - [x] **ted6** 2026-12-05 whether compiled looks still show on players whose look flags the game's import set (the aesthetics patch
        leaves the flags, where the old converters cleared them): three of 702's players look the same in Edit mode with the flags clear
        and set, face, body and kit (`.tmp/0_0_2/pes19/ted6/shots/compare_*.png`), so the Compiler need not clear them
    - [~] **cttarget** the Save editor offers the goalkeeper as Counter Target's target, which PES 2019's picker never offers and shows as
      OFF (`spec/pes_savefile/model.md` "What PES 2019's Edit mode shows of a written team"). UI change: draft first, plan
      `save_editor.md` "Tactics editor" (its target-player pick), then the build; Defensive and Anchoring unmeasured.
      The draft, the plan's paragraph, SE-GUI-112 and the decision are on `sk/cttarget` (`232abe6d4`; the scenario was
      SE-GUI-110 until `149c45a0a`, since `sk/pitch` holds that number). The build (SWE-2 Flash,
      brief `sk_cttarget/.tmp/brief_cttarget_build.md`) is reviewed and committed, `45d47d8a4`: an armed Counter Target pick
      leaves the keeper unmarked and his click writes nothing; a stored keeper target reads "Unassigned"
      - [x] **S1cttarget** 2026-12-05 its SWE-2.1 round, which ends the SWE loop: three accepted (the corners while the armed
        instruction takes no player, two test citations and premises), rulings `sk_cttarget/.tmp/rulings_cttarget.md`
      - [x] **r1** 2026-12-05 the round's fixes, on SWE-2 Flash, `91c5a1ff3`: a pick whose instruction no longer takes a
        player marks no starter; the scenario cited by the tests that prove it
      - [x] **A1cttarget** [after r1] Astra's round over the branch, ruled 2026-12-05 (`sk_cttarget/.tmp/rulings_cttarget.md`):
        four of five accepted, none of reach (a), so the loop ends. Its draft fix (an armed pick whose instruction no longer
        takes a player marks and writes nothing) is the lead's, uncommitted in `sk_cttarget/docs/prototypes/`, staged
      - [x] **a1r** 2026-12-05 `5bca54a67` the three test fixes (identity elevens, the summary's new side, the chip tested
        in `team_widgets`), on SWE-2 Flash, and the lead's draft fix; fmt, clippy and both crates' tests passed
      - [x] **look** 2026-12-05 the built window (`5bca54a67`) beside the draft, no difference (captures `.tmp/ctlook/`):
        armed under Counter Target the ten outfielders carry corners and the keeper none, a click on him writes nothing and
        keeps the pick armed; an outfielder picked reads his name, then made the keeper reads "Unassigned"; under Defensive
        (PES 2019's save, since PES 2017's list has no Defensive) the keeper carries corners too; both tooltips read as the
        draft's. The armed chip's outline in the draft's earlier capture was its hover; off it, the fill matches
      - [ ] **merge** [after REL003] `sk/cttarget` merges after 0.0.3's cut, with its CHANGELOG line
    - [x] 2026-12-05 PES 2019's stat names (8.29d's d3b), read off the read-back's shots
    -> verify: a `manual: checked` line per field group; a wrong field becomes a test, red
    first, and its fix
  - [x] 0.0.2-left01 2026-11-16 (merge `9cfdf0ad`) `run_tests.py`'s timings in cargo's target
    folder, `make_candidate.py`'s folder beside the main tree, each tested; the tier handle
    was no defect (Issues)
  - [x] 0.0.2-arrows 2026-11-13 Up and Down step every whole-number box by one (found in
    0.0.2-range's rework; tried in the built window 2026-11-13: the Save editor's Height
    steps, through its own `number_arrows`; the Tactics popover's X stays put after four
    presses. DECISIONS 2026-11-13; `plans/core/gui.md` "The wheel over a value", the arrow
    keys' paragraph, ST-WHEEL-07): the helper moves to `studio_core`'s widgets and the
    popover, the settings menu, the Ruleset editor and the colour picker draw their
    whole-number boxes through it -> verify: headless, one Up adds one at each site; the
    built window, the popover's X. Brief `.tmp/arrows/brief.md` (SWE-2)
    - [x] the slice 2026-11-13 (`ab7c70de`, SWE-2 and the lead's rerun: `studio_core` 476,
      `team_widgets` 261, `color_tools` 74, `ruleset_editor` 149 + 13, `save_editor`
      852 + 57, clippy, fmt): one test a site, each red first. In the built window the
      popover's X went 27 to 28 on one Up and to 26 on two Downs
    - [x] its SWE-2 review 2026-11-13 (S-arrows r1, 1 of 2 accepted, the loop ends): the
      popover's end-of-range test asserts its focus premise. Rejected: a box disabled
      while focused stepping on, since egui drops a disabled widget's focus (shown by a
      red run)
  - [x] 0.0.2-cgu 2026-11-13 (the lead): `codegen-units = 1` timed on the AATF check of a
    220-team PES 2017 save and not taken, 2.230 s against 2.280 s, inside either build's
    spread (DECISIONS 2026-11-13; `.tmp/0_0_2/cgu/`)
  - [ ] 0.0.2-text the member-facing text reread, merged 2026-11-13 (`9ed7606d`; open: the
    slices below still unticked) (the maintainer, 2026-11-13: Opus agents
    apply `~/.claude/rules/shakespeare.md`'s three readings to the readmes, the help, the UI
    text, the web pages and the comments of the TOML files a member edits; plans and specs
    later). Branch `text/shakespeare` (worktree `4cc-studio-temp/shakespeare`), merged only
    on the maintainer's word; briefs and reports in its `.tmp/shakespeare/` -> verify: each
    crate's tests and `just changelog` on the branch, then `just pipeline` after the merge
    - [x] wave 1 2026-11-13 (`08cc737e` and the two commits after it, on the branch): the
      readmes, the Save editor and core help, three web pages; the changelog cleaned of
      entries for tools no release had presented, 0.0.2 presenting the Team compiler and
      the Export upgrader in one bullet each, and the gate `just changelog`
    - [x] wave 2 2026-11-13 (`642b046d`, on the branch): the command-line help pages (the
      Team compiler's gains 45 subheadings), the two generated developer pages through
      their scripts, the bundled `settings.toml`'s comments
    - [x] wave 3 2026-11-13 (`f0b68506`, on the branch; `team_compiler` 912 + 669, `export_upgrader` 308 + 159, `pes_savefile` 419, clippy, fmt): the ruled proposals for the Team compiler's and the Export upgrader's
      message catalogs and an export's `settings.toml` comments, applied by three SWE-2
      sidekicks (briefs `brief_ap_tc.md`, `brief_ap_eu.md`, `brief_ap_toml.md`: the
      rulings are in them). The Team compiler's catalog then names its settings by key;
      the step that builds its settings form (Phase 8) gives the catalog the form's labels
      back (DECISIONS 2026-11-13, on the branch)
    - [x] done with wave 4 (`f32b3ab5`) and the merge `9ed7606d`: the maintainer's three answers of 2026-11-13, applied on the branch once wave 3's
      sidekicks have left the files (one SWE-2 brief; a DECISIONS entry with them):
      (1) where a member posts a log or a migration they cannot fix: "on the /aesco/ server
      or the divegrass thread", Red's crash handler's words (`Engines/compiler_run.bat`); the
      bundle readme says so already (uncommitted on the branch); still to do: the crash and
      unclean-close dialogs' "where you report problems" (`crates/studio/src/gui_log.rs`,
      ST-RUN-09/10 and their tests) and the Export upgrader's `migration_not_clean` row;
      (2) the gloves colours, looked at in PES 2019's Edit mode: white, black, red, blue,
      yellow, green, pink, turquoise, the spectacles' eight in the same order, so
      `gloves_color`'s comment names them (`sh_toml_a.proposals.md` P4; the wrist tape's
      stay `0 to 7`, not looked at) and the Save editor's code comment calling them
      approximations says they were looked at;
      (3) Player gloves in PES 2019's Edit mode is greyed out on a goalkeeper; an outfield
      player has "OFF" and "Worn in Winter", the colour below it: the `gloves` key's
      "outfield player gloves" is right and stays
    - [x] 2026-11-14 the wrist tape's colours are the game's four (0 strip color, 1 white, 2
      black, 3 beige; PES 2019's Edit mode): the keys' comments and range, the Save editor's
      two dropdowns, the changes list; an export's 4 to 7 is refused, a Team TOML's kept as
      stored, an old export's upgraded to a warning. The other games' lists: maintainer/questions.html
    - [x] wave 4's rulings, applied in `f32b3ab5` on the branch with their DECISIONS entry
      (the maintainer, 2026-11-13, on the twelve choices of
      `.tmp/shakespeare_choices.html`; every other proposal of the four lists is the lead's
      to rule, as wave 3's were), to apply on the branch with a DECISIONS entry:
      (1) the bar holding the tools' icons is "sidebar" in every member text (the readme,
      `settings.toml`'s comments and the install help say "left bar" today);
      (2) British spelling in member-facing prose (as the labels the game itself shows,
      such as "Numbers in defence"), with one exception: "color" is always spelt "color",
      because the files and keys members know carry it (`colors.txt`, `skin_color`). So the
      Save editor's and the Ruleset editor's "colour" becomes "color" (the `Colours` group,
      "colour code", the tooltips, the help lines that write it), and nothing else changes
      spelling;
      (3) a roster position is a "slot", counted from 1 (not "place", "Player 04" or the
      copied AATF line's 0-based "Slot 6");
      (4) the FPC action is "Hide default body (FPC)" / "Show default body (FPC)" in the
      Team menu and the Appearance section, and the settings tooltips' stale "Hide body"
      follows; the Player menu's toggle is 0.0.2-fpcmenu below;
      (5) the Comparator's columns are "Picked save" / "Open save";
      (6) the boots and gloves dialog's option reads "Set values starting from:";
      (7) "Update logic" stays; (8) "Save as…", the dialog's "Cancel", the tick's "No issues";
      (9) Fix database's "every player's" stays: the cups' database files hold cup teams
      only, so every player is a cup player (the help's "cup player" wording may follow);
      (10) Update ready says the program you are running will be moved to a folder named old;
      (11) `fpc_custom_skin_on_non_fpc` leaves the Save editor (the `Code` variant, its
      arm, the catalog row, `help_cli.rs`'s last-row pin): the editor reads an export only
      to preview portraits, so it never knows a marker;
      (12) the status bar's "Data folder is read-only" says the settings could not be
      saved and names the cause when the error gives one
    - [x] wave 4's proposals 2026-11-13: four Opus agents, proposals only
      (`sh_ui_msg`, `sh_ui_view`, `sh_ui_shell`, `sh_toml_b` `.proposals.md`)
    - [x] wave 4 applied 2026-11-13 (`f32b3ab5` on the branch; four SWE-2 sidekicks, each
      diff read whole, the six crates' tests, clippy, fmt, changelog and doc-pointers rerun
      by the lead). The lead's own in it: the terminal's start-up line reads "The settings
      file cannot be written: <error>" (it comes from a probe, so the window's "Settings
      could not be saved" would name a save that never ran); a roster slot no player holds
      reads "Slot NN" from 1 in `team_widgets`' violations list and the Multi-team AATF
      copy. A side effect to see in the built window: the Gloves color dropdown lists the
      eight color names, since `gloves_color`'s comment now names them
    - [x] 2026-11-13 the drafts brought in step with wave 4 (`docs/prototypes/`, the lead's): the four
      reports' "Drafts to follow" lists (`4cc-studio-temp/shakespeare/.tmp/shakespeare/ap_*.report.md`),
      on main, where the drafts moved meanwhile (the Team menu's FPC entries already read
      "(Enable FPC)" and "(Disable FPC)" there: keep those)
    - [x] 2026-11-13 (`7baef557` on the branch) the Export upgrader's help page on what each `unmigrated_content` cause means, and
      the stale `upgrade-models` sentence about `u0731p2.dds` beside `u0XXXp2.dds`
      (`brief_eu_reasons.md`, SWE-2, running on the branch since 2026-11-13)
    - [x] labels that grew, looked at in the built window 2026-11-16 at `1df4a139` (each read
      whole, none cut; `.tmp/lead/looks0002/`) (`ap_view.report.md` section 5:
      the Comparator's Export tooltip, the import Pick tooltip, the Team TOML tooltip, the
      boots and gloves dialog's option column)
    - [x] 2026-11-15 (SWE-2, merged `63bb0696`) the member texts left spell "color" (violations, the
      ruleset summary, the rules load error, the hair color comment, the FPC error); Red's
      `Team Colours:` note heading stays
    - [x] 2026-11-15 (lead) the two texts the maintainer picked (DECISIONS 2026-11-15 "the
      taping advice and the skills comment"): `fpc_taping_shows_pieces`'s advice in the
      Save editor and the Compiler, and the Team TOML's `skills` comment; the third, the
      Ruleset editor's findings, waits until after 0.0.2
    - [x] 2026-11-14 (`f90a92a0`) the Team TOML, patch and kit config spec blocks show what
      their writers write, each guarded by a test that reads the block; the Team TOML gains
      its first line, the instructions' note and the stats table's stored-values note; the
      kit config's comments start at one column
  - [x] 0.0.2-copywin (2026-11-13, `30b1109c`) `Copy/swap stats…` opens a non-modal window (Source and Destination by team and player; the list's selection sets the Destination; Copy and Swap leave it open); help page 06. Left: a look at the built window
  - [x] 0.0.2-fpcmenu (2026-11-13, `bba7eee1`) the Player menu's FPC entry reads `Hide default body (Enable FPC)` or `Show default body (Disable FPC)`, whichever Ctrl+I will do; the Team menu's two carry the same brackets; help pages 05 and 06
  - [x] 0.0.2-clipmsg (2026-11-13, `bba7eee1`) Ctrl+C and Ctrl+V publish a notice naming the copy and the target, a cross-version paste's with the count of values left out or changed; the clipboard text's first line holds the notice's words
  - [x] 0.0.2-notice (2026-11-13, `bba7eee1`) every result notice of the Save editor names the thing first (`f.toml written`), and the status bar draws a notice in the label family's semibold
  - [x] 0.0.2-saved (2026-11-13, `bba7eee1`) Save, Save as, Output rosters to TSV and the Comparator's Export publish their notice
  - [x] 0.0.2-tomlname (2026-11-13, `bba7eee1`) a Team TOML export suggests the team's name less its slashes, then the short name, then the ID
  - [x] 0.0.2-pitchbar (2026-11-13, `bba7eee1`) the formation bar's `Scroll` and `Portraits` checkboxes with their hovers, the `portraits` setting, the captain's mark and Live AATF's cross on the badge with portraits off; help page 08. Left: a look at the built window
  - [x] 0.0.2-pagetoggle (2026-11-13, `923607d9`) the title's row carries a `Stats | Appearance | Gameplan` toggle at its left, on the player's screens and the team view; Appearance is a screen of its own; a player segment pressed on a team row selects the team's last shown player, else its first; `[click for gameplan]` gone; help pages 02 and 04. Left: a look at the built window
  - [x] 0.0.2-applayout (code done 2026-11-14, Opus sidekick after SWE-2 hit its output limit twice; the built window seen 2026-12-04, as drafted but for the locked screen, `APPLOCK`) the Appearance screen's layout: framed groups, Strip style's grid and lines, the colour dropdowns, `Outfielder gloves`, the Presentation group last. The built screen has 17 points to spare with the lock's lines showing, where the plan's 38 is the draft's -> verify: SE-GUI-07 and 84, the built window
  - [x] 0.0.2-welcome (the maintainer, 2026-11-14: in 0.0.2 if simple) the Save editor shows a
    welcome panel when no save is open, in place of "No save is open.": the File menu's opens,
    framed in the middle of the view (`plans/save_editor.md` "Editing UI", the toolbar's
    bullet; SE-GUI-90; the draft's `welcomePanel`). Code done 2026-11-14 (`6fb65133`, SWE-2):
    the File menu and the panel draw one list of opens; the panel discovers once per stay.
    The built window, checked 2026-11-14 (`.tmp/welcome/look/notes.md`): the panel is about
    150 points wide where the draft's is 360, since `dialog_page` takes no minimum width, and
    its rows are as wide as the widest entry where the draft's fill the frame. Left: after
    0.0.2-chpop (it owns save_editor `src/view/`), `dialog_page` takes `modal`'s 360-point
    minimum and the entries fill the frame, in this panel and in the Ruleset start page
    (whose template buttons are as wide as their text). Done 2026-11-14 (`852b5f91`, the
    lead, tests red first); the built window matches both drafts. The maintainer's look
    2026-11-17: fine
  - [x] 0.0.2-chpop (the maintainer, 2026-11-14) the toolbar's unsaved changes list: a row's
    item switches to its player or team, the list staying open; the X's are the error red,
    centred under an `Undo` head; a thin line parts each row of the changes table, prompt and
    patch panel too
    (`plans/save_editor.md` "Editing UI", SE-GUI-43, SE-GUI-74; the draft's `changesTable`).
    Code done 2026-11-14 (`c8ba1be7`, SWE-2): the rows' click targets computed with the rows,
    a player no roster holds offering none. The built window matches the draft (the lead,
    2026-11-14). The maintainer's look 2026-11-17: fine, the X's to be highlighted on hover
    (0.0.2-xhover)
  - [x] 0.0.2-startdlg (the maintainer, 2026-11-14, in the built window; DECISIONS, its
    entry of that day on the first start page) the Ruleset editor draws its start page as a plain full page where the
    draft shows a dialog; it becomes a page under the toolbar with its entries in the middle,
    framed and titled like the dialog, with no backdrop, so the sidebar still switches tools
    (RE-GUI-01); the draft follows. The page landed 2026-11-14 (SWE-2): `studio_core`'s
    `dialog_page` draws the modal's frame and title centred, with no modal layer; the
    toolbar stands over it, its document items disabled (`6fb65133`). The built window,
    checked 2026-11-14: the toolbar and File menu match; the draft now draws Random's buttons
    beside its label and "Recent files" under Open file…, as the editor and the plan do. The
    maintainer's look 2026-11-17: fine
  - [x] 0.0.2-rebar (2026-11-14, SWE-2) with a document open the Ruleset editor runs to the window's edges as its draft does, toolbar, rail, bottom bar and preview; the rail is the draft's 150 wide, each entry highlighted across its row with a problem's mark at the right end; its headless tests draw inside the shell's panel. Left: the built window, with the start dialog's look
  - [x] 0.0.2-sidebaredge (2026-11-22, SWE-2, merge `5e326745`) the active sidebar tool takes the selection's 1-point edge at rest, `#1e7a9e` on the dark theme, in place of the bar at its left, and every icon centres in its whole cell; the built window checked beside the draft the same day: the same edge and fill, the icon at the cell's centre on the rail and opened
  - [x] 0.0.2-sideopen (2026-11-14, `5f82ef3f`) a sidebar opened in a tall window stays inside the window when it shrinks, its entries scrolling between the logo and the Help and Settings rows; it used to keep the height it measured in the tall window
  - [x] 0.0.2-poslayout (2026-11-14, `2ef1bfe4`) a `Pitch | Left | List` toggle under Playable positions, kept as the `positions_layout` setting; the grid where the draft puts it under the toggle (63.7 under the title, List 45.9); the unchosen rating letters in the normal text colour; SE-GUI-85 headless, the maintainer's look at the built window 2026-11-17: fine
  - [x] 0.0.2-teamdrop (2026-11-13, `923607d9`) `ALL` reads `All teams` in every team dropdown; the list's dropdown ends with All, 4cc, VGL and Invitational radio buttons, which narrow it and the list, remembered as the `team_category` setting; help page 02
  - [x] 0.0.2-presentation (2026-11-14, `7b2e9ea2` merging `3667be9b`, and `b222d710`) star and playing attitude are `settings.toml` keys under `appearance.presentation`, which the patch and the upgrader carry; the Comparator counts them and every motion as Aesthetics, Copy/swap stats leaves them to the target, a 0.0.1 Team TOML still imports; the Save editor's Presentation group under the lock
  - [ ] 0.0.2-compilername (the maintainer, 2026-11-13; DECISIONS "the Team compiler is named Compiler from 0.0.2")
    the Team compiler becomes the Compiler: the sidebar, title, help, messages and
    `quick_compile.bat`, the command-line id `compiler` and the settings table `[compiler]`,
    no alias; the crate keeps its name (`plans/core/README.md`, the Compiler bullet); then
    the docs respelled by the lead (spec, plans, drafts; DECISIONS and LOG stay; the drafts'
    text is done, 2026-11-14, their tool id and page links still `team-compiler`). After
    0.0.2-applayout and -presentation a land, since it touches their files -> verify:
    `UTW compiler compile` on the tracer exports, `git grep team-compiler` empty outside
    history, the built window's sidebar and title
    Code half merged 2026-11-14 (`31f44cda`, SWE-2, one comment fixed by the lead; workspace
    gates green but for the two overlap tests below, green alone). Docs half 2026-11-14 (SWE-2,
    84 files; the lead rejoined five links the swap had split). The sidebar and title in
    the built window checked 2026-11-16 at `1df4a139`: "The Compiler" grayed on the sidebar
    and as the help's chapter, as the draft names it
  - [x] 0.0.2-noticeerr (2026-11-14, `7ac5df69`) `NoticeKind::Error` in the theme's error red; both themes' error, warning and link colours and the success green are GitHub's pairs; the pitch's crosses take the dark red and amber in both themes; ST-BAR-04 with four kinds
  - [x] 0.0.2-nomodels (2026-11-14, `8ac5658c`) the Export upgrader's model-folder mode removed: `upgrade-models` is refused as an unknown command (EU-CLI-16), EU-MF archived in `spec/withdrawn_ids.md`, the compiler's remedies point at a Midcup export
  - [ ] 0.0.2-determ (the maintainer, 2026-11-14: "we really can't keep having tests that fail
    just because of some load on the computer") no test depends on a worker thread's timing or
    on geometry read from an earlier frame (`CONTRIBUTING.md` "Testing and verification"):
    a SWE-2 census of the tests that do, then one slice making them deterministic (a test
    controls when a background reply lands) -> verify: the census's tests pass under
    `just pipeline`'s load, two clean pipelines retire the watch entries
    Census done 2026-11-14 (SWE-2, `.tmp/determ/census.findings.md`): 1 certain race (the copy
    test), 3 clicks on a dialog a reply can move, 4 suspects, and 5-10 s hang bounds; the
    slice merged 2026-11-14 (`c4eee271`): a held-run seam (`Pending::held`), the copy test's
    check held, range picks after the dialog's check, every hang bound 120 s; mutation runs'
    test timeout at least 150 s to match (`.cargo/mutants.toml`). Open: two clean pipelines;
    the first ran 2026-11-17 on `eb72467a` (the checkpoint and the Linux gates), beside a
    sidekick's and an in-game run. But GitHub's CI on the pushed `32649d79` failed one test,
    `shell::tests::an_idle_window_wakes_for_the_moment_a_check_falls_due` ("the repaint is
    asked for the check's due moment, got 0 s", `shell/mod.rs:1977`; run 43983909058),
    which passed in both local runs. Fixed 2026-11-17: the check's worker wakes the window
    right after sending its reply, and on a loaded runner that wake landed during the
    test's idle frames, merging their delay to 0 s (reproduced by sending it from the
    test). The test now reads each request through egui's repaint observer and sends
    such a wake itself every run.
    The watch list's two, both seen failing under load on 2026-11-16, fixed: the staging
    test's lock is released by the retried step itself, and the crash monitor's connect
    bound is 10 s (the crashed run's log showed the monitor missing 2 s)
    Seen 2026-11-14 under the pipeline, a sidekick's run and two workspace test runs at once:
    `save_editor` `overlap::no_two_widgets_overlap_on_the_{player_and_team_views,menus_dialogs}`
    reached their 120 s bound ("a view worker never replied", `view/tests.rs:1511`) twice,
    in the sidekick's run and the lead's; both pass alone in 29 s. Fixed 2026-11-14
    (`6fb65133`): `open_team_view` waits for the Stats screen's card count before its click
    (red with a 3 s sleep in `spawn_badge`, green with the fix)
  - [ ] 0.0.2-similar (asked and answered by the maintainer 2026-11-13; after everything else of
    0.0.2, and only if time is left) Select all similar players: planned and drafted
    2026-11-14 (`plans/save_editor.md` "Editing UI", the bullets "Select all similar players"
    and "Several players selected"; SE-GUI-91 to 93; DECISIONS 2026-11-14; the draft's
    `dlgSimilar`, `toggleInGroup`, `lockGroupView`; captures `.tmp/similar/draft_*.png`).
    The maintainer's look 2026-11-17: agreed but for one call, so a card only some of the
    selected players hold shows the mixed mark and stays live, a click taking it from all
    of them and the next giving it to all (the draft's `lockGroupView`; DECISIONS
    2026-11-17). Next: two slices, slice 2's scenarios gaining that click (/gd/'s 10 and 13
    differ in Interception in the draft's PES 2021 sample) -> verify: headless tests, the
    built window
    - [ ] slice 1: several rows selected (the window, Ctrl+click, the filled rows, the view
      titled `N players` with its locks), split in three, since nothing of it exists (code map
      `.tmp/similar/code_map.md`: no group, no Ctrl+click, no blank locked field, no mixed
      checkbox). All three merged; 1a's and 1b's review (`P1ab`, below 1b) closed with
      `fixp1ab`
      - [x] 1a (2026-11-21, merge `ac0d6dbb`, SWE-2) the group: Ctrl+click, the filled rows,
        every other selecting ending it, the `N players` heading, Appearance disabled
        (SE-GUI-93 but its tooltip clause)
      - [x] 1b (2026-11-22, merge `ffa45247`, SWE-2, one rework) the button over the quick
        actions and its window (SE-GUI-91, SE-GUI-93's tooltip); Select leaves the list's
        scroll alone, as the draft does (proposals P59 asks otherwise). Its look beside the
        draft done (1c-iii's `look`)
        - [x] **P1ab** the one paid round over 1a and 1b (Tier 2; on Astra, as every paid
          round until further notice, DECISIONS 2026-12-03). Ran 2026-12-03 at `006a20f1`
          (`4cc-studio-temp/review_similar_p1ab`), ruled under "Round P1ab" in the scratch
          rulings file: all 4 accepted, none of reach (a), so Astra's loop ends and the
          review of 1a and 1b closes once its fixes merge:
          - [x] **fixp1ab** (merged `1ac213da`) one SWE-2 Flash Medium slice that owes no round of its own: first
            `view/tests/similar.rs` (4,449 lines) split by concern as a pure move, the
            helpers left in it (`P1ab-4`); then the cards test's differences moved off index
            0, as S1abb-3 had them (`P1ab-1`), the team selector's keep read with a member on
            another team (`P1ab-2`), and the two control-keeping tests made one over both
            starting choices (`P1ab-3`). The split is the lead's, by
            `.tmp/lead/split_similar_tests.py` (each test moved by its `fn` line into
            `similar/{group,locks,choices,window,matching}.rs`, helpers left, the lines checked
            the same; 63 tests listed before and after), committed `b15f7a07` on `sk/fixp1ab`
            in `4cc-studio-temp/sk_fixp1ab`. The three fixes, plus `C1ha-1`'s doc line, ran
            on SWE-2 Flash Medium there, each red run seen failing
          Owed since
          2026-11-22 and never run: the rulings file holds no round over `ac0d6dbb` or
          `ffa45247`. Its surface is their code as it stands now, which the later slices
          and their rounds have reworked, so its brief names what those rounds settled.
          No SWE-2 round ran over them either, so Tier 2's SWE-2 loop comes first:
          - [x] **S1ab** 2026-12-01 the SWE-2.1 round over 1a and 1b as they stand at
            `53902f18`, two halves (a: 1a, b: 1b), ruled 2026-12-01 under "Round S1ab"
            (`.tmp/duck_rulings.md`): 22 of 28 accepted, one of reach (a) (a group's other
            rows left on their slots by an undo of a roster move; the plan and DECISIONS now
            keep them on their players), so the SWE-2 loop goes on after the fixes.
            `P1ab` is held while Carbon is paused (the maintainer, 2026-12-01), until the
            maintainer says
          - [x] **fixs1ab** the round's fixes, two SWE-2 slices in turn (both edit
            `view/tests/similar.rs`):
            - [x] **fixs1aba** (2026-12-01, merge `7e0a650b`, SWE-2, landed first time)
              half a's: the group follows its players through an undo of a move, the jump
              helpers end the group (through `ListPick`, the sidekick's accepted
              contradiction), five tests, two citations
            - [x] **fixs1abb** (2026-12-01, merge `1912327a`, SWE-2, landed first time)
              half b's: the window's tests made to fail on the wrong matches, five new
              tests, three doc lines, two citations; its census corrected the ruling's
              clone premise (every 4cc team and most invitational teams are clones)
          - [x] **S2ab** the loop's next SWE-2.1 round, two halves (a: 1a, b: 1b, each as it
            stands with the fixes) at `1912327a`, ran 2026-12-01 from
            `4cc-studio-temp/review_similar2ab`; ruled under "Round S2ab" in
            `.tmp/duck_rulings.md`: all nine concerns accepted, one of reach (a) (an undo
            with a large group scans the save's player table per roster slot per member), so
            the loop goes on
          - [x] **fixs2ab** the round's fixes, tests and one plainer change-tracking form in
            `view/similar.rs` and its tests (every group row following an undo, the first and
            another team's; the hints' colour; the controls' order; a Select with a box
            unticked; a reopening on another player; one helper for a premise loop copied
            nine times). 2026-12-01, merge `0cadb66e`, SWE-2, landed first time; the lead
            moved the ninth copy, in `view/tests/similar/members.rs`, outside the brief's
            owned files, onto the helper
          - [x] **perfs2ab** an undo finding each group row's player without a scan of the
            player table per roster slot (S2aba-3's fix, the lead's, in `view/mod.rs`):
            2026-12-01, `slot_of_record` reads the roster's ids through `record_of`; four
            following tests red on a version comparing ids, not records; fmt, clippy and
            the crate's tests green
          - [x] **S3ab** the loop's next SWE-2.1 round over 1a and 1b with the fixes, two
            halves at `5fb42e7e`, ruled 2026-12-01 under "Round S3ab" in
            `.tmp/duck_rulings.md`: 13 of 15 accepted, one of reach (a) (an undo with a large
            group still looked each member up through a scan of the player table, one layer
            over `perfs2ab`'s fix), so the loop goes on. Two plan edits came of it: SE-GUI-08
            now states the group's following through an undo, and the group bullet says a
            pick of All teams or the first player's own team keeps the group
          - [x] **perfs3ab** an undo reading each group member's record without a scan of the
            player table (S3aba-2's fix, the lead's, `view/mod.rs`'s `record_at`):
            2026-12-01, three following tests red on a version reading the raw id, not its
            record; fmt, clippy and the crate's 1,255 tests green
          - [x] **fixs3ab** the round's other fixes, one SWE-2 slice (brief
            `.tmp/lead/brief_fixs3ab.md`), 2026-12-01, merge `28a76240` (SWE-2, landed first
            time; every red run pasted; the lead's review sent nothing back; rerun fmt,
            clippy, 1,256 tests): tests of the `Look in` label's and the Select
            button's places, a team-scoped Select leaving the list's controls alone, every
            field the plan excludes from the match, the Every-team Select's writes on one
            team, the group rows' fill; the `Match` line 4 points over the boxes, as drafted;
            SE-GUI-08 cited; three quick-actions comments
          - [x] **S4ab** the loop's next SWE-2.1 round over 1a and 1b with these fixes, two
            halves at `28a76240` (`4cc-studio-temp/review_similar4ab`), ruled 2026-12-03 in
            the scratch rulings file, "Round S4ab": 15 of 16 accepted, all test gaps, one wrong
            comment and one copied block, none of reach (a), so the SWE-2 loop ends here.
            The next review owed is the paid round `P1ab`, on Astra (DECISIONS 2026-12-03);
            its brief's Settled list says a test-gap concern
            names a wrong version a maintainer could plausibly write (S4abb-6's gap)
          - [x] **fixs4ab** the round's fixes, one SWE-2 Flash Medium slice that owes no round
            of its own: the group's keep and end rules on selector and category picks, Down
            and a removal from a group led off its top row, a team-scoped Select's scroll,
            filter, selector and match, the box pitch, the excluded star and attitude, cards
            and stats compared by identity, the plain runs' colour, the team radio's label
            away from /gd/, a test premise, a doc comment and an `anchor_first` helper.
            Brief `.tmp/lead/brief_fixs4ab.md`, running since 2026-12-03 in
            `4cc-studio-temp/sk_fixs4ab` (log `.tmp/brief_fixs4ab.run.log` there). The first
            session wrote every deliverable, then was cut at the model's per-reply output
            limit during the red runs, twice more on resuming; a fresh session finishes the
            red runs, Verify and the report (`.tmp/brief_fixs4ab_r2.md` there), in 30
            minutes. The lead's review found nothing to change; merged 2026-12-03
            (`0b01775a`)
      - [x] 1c the locks: what the players do not share empty and locked, the cards' mixed
        mark, no Live AATF marks or Cards used badge, the Player menu's one-player entries
        disabled (SE-GUI-92 but its edits), in three SWE-2 slices (2026-11-29: new slices go
        to SWE-2, split small):
        - [x] **1c-i** (2026-11-30, merge `63368b56`, SWE-2, landed first time) the number
          fields of the edit set locked when unshared, the one-player fields (Name, Shirt
          name, Shirt number, Age, Captain) always, no Live AATF marks or Cards used badge.
          The lead's review accepted its three contradictions, the brief's fixture values
          among them, and made the badge test's "no badge run started" able to fail (red with
          the gate removed by hand)
          - [x] **scroll** 2026-11-30 (SWE-2, `50af40cf`, applied on main) after Select, the
            list scrolls to the player the window was opened on (P59, `SE-GUI-91`'s scroll
            clause), `Reveal::Nearest`; its row found by label, since a group's rows all
            read selected
          - [x] **S1similar1c1** 2026-11-30 its review's round S1 (SWE-2.1, two halves, at
            `63368b56`): 9 accepted, none a wrong outcome for a real input, so the SWE-2 loop
            ends with it (rulings "Round S1similar1c1" in the scratch folder's rulings file)
          - [x] **F1c1** 2026-11-30 (SWE-2, merge `1dffe3f8`) the round's fixes: a direct
            `GroupLocks::of` table test over two teams, the group tests' premises, a locked
            box's width, two docs
          - [x] **P1c1** 2026-11-30 the step's one paid round (Carbon, over 1c-i and F1c1 at
            `055a4a3c`): 7 accepted, none a wrong outcome for a real input (rulings "Round
            P1c1"); its fixes in `FP1c1`, owing no round
          - [x] **FP1c1** 2026-11-30 (SWE-2, `3654c9f4`, applied on main) P1c1's fixes, one
            SWE-2 slice, all in `view/tests/similar.rs`: a second drawn group where Weight,
            Injury Resistance and Weak Foot Usage differ and Height, Form and Accuracy are
            shared (the weak foot pair at distinct shared values); a shared ability stat
            asserted editable beside the locked Speed; the table test's rows on the pattern
            A, A, B, B, A, A on every field it tests (so `=` and `^=` for `|=` fail); every
            locked box measured against its enabled one (Name, Age, Height, Form, Speed, not
            Shirt number alone: the brief lists each `locked_number` site from a search); the
            field-mark test on a group sharing the marked Height (73401 with 73404); no Label
            starting "Cards used" under a group; `// SE-GUI-92` alone, and above the mark and
            badge tests. Brief `4cc-studio-temp/sk_fp1c1/.tmp/brief_fp1c1.md`, worktree
            `4cc-studio-temp/sk_fp1c1` (branch `sk/fp1c1` at `50af40cf`). Every wrong
            version red
        - [x] **1c-ii** 2026-11-30 (SWE-2, one rework for the maintainer's two rulings made
          while it ran, merge `1fd1cc2c`) Nation, the two combos, the side toggles and the
          positions' ratings drawn blank and live where the selected players differ, the
          registered outline dropped when their registered positions do, the labels live
          (DECISIONS 2026-11-30 "a group of selected players edits the nation too" and
          "with several players selected, a choice they differ on stays live (P60)"); the
          playing-style picker gains `blank`. Thirteen wrong versions red; the lead's rerun:
          1,484 tests over `save_editor` and `team_widgets`, fmt and clippy clean. Owed: its
          look beside the draft's `lockGroupView`, with 1b's and 1c-iii's
          - [x] **S1similar1c2** 2026-11-30 its SWE-2 loop's round S1 (SWE-2.1, two halves,
            at `1fd1cc2c`): 13 accepted, none of reach (a) (rulings "Round S1similar1c2"),
            so the SWE-2 loop ends; missing tests per call site and arm, and four comments
            left at "locked"
          - [x] **FS1similar1c2** 2026-11-30 (`2922450c`, 26 minutes; the lead's rerun 1,486
            tests, fmt, clippy; its 14 wrong versions red in its report; its one
            contradiction accepted, the typed Nation run placed before the Nation pick so a
            wrong Escape reverts visibly; the lead rewrapped three doc comments) the
            round's fixes, owing no round: the same SWE-2 session
            (`congruous-cupcake`) resumed in `4cc-studio-temp/sk_similar1c2` (branch
            `sk/similar1c2` at `9199d0c6`, brief `.tmp/fix_s1similar1c2.md` there, log
            `.tmp/fix_s1similar1c2.run.log`, report `.tmp/fix_s1similar1c2.md.notes.md`);
            on its end: the lead's review of the whole diff, each wrong version's red read,
            the tests rerun (`save_editor`, `team_widgets`), the merge, then `just pipeline`
            from main (held since 1c-ii's merge `1fd1cc2c` so one run covers it, these fixes
            and FS7named); then the step's one paid round `P1c2` (Carbon), as `P1c1` was for
            1c-i
          - [x] **P1c2** 2026-11-30 the step's one paid round (Carbon, over 1c-ii and
            FS1similar1c2 at `26874b31`): 7 accepted, none a wrong outcome for a real input,
            all in tests (rulings "Round P1c2"); its fixes in `FP1c2`, owing no round. The
            checkpoint `just pipeline` at `26874b31` passed, the Linux gates with it
            (`.tmp/pipeline_2687.log`)
          - [x] **FP1c2** 2026-11-30 (SWE-2, `fde7e033`, merge `95d442e2`; its seven wrong
            versions red in its report, the lead's rerun 1,488 tests, fmt, clippy; its two
            contradictions accepted: the off-screen third nation picked through its AccessKit
            action, and `ruleset_picker/import.rs`'s calls renamed with the helper) P1c2's
            fixes, one SWE-2 slice, tests only: a blank Nation pick of a
            nation none holds; the style picker's unblank wheel and a blank pick of the held
            style tested in `team_widgets`; the hand-blank test's click moved last; a blank
            list over an unlisted first nation; the Nation list's earlier opening seeded; the
            flag-case test on one save; one shared open-list row finder. Brief
            `.tmp/brief_fp1c2.md` in `4cc-studio-temp/sk_fp1c2` (branch `sk/fp1c2` at
            `c70182d8`), log `.tmp/brief_fp1c2.run.log` there; launched 2026-11-30 once the
            pipeline freed a cargo slot. On its end: the lead's review of the whole diff,
            each wrong version's red read, the tests rerun (`save_editor`, `team_widgets`),
            the merge; then 1c-iii-a's brief read against it and launched
        - [x] **1c-iii** (2026-11-30, merges `da3010b1` and `f75c806a`) the cards' mixed mark and the one-player entries, in two SWE-2 slices
          (2026-11-30: they own disjoint files, so the second need not wait for `P1c2`):
          - [x] **1c-iii-a** 2026-11-30 (SWE-2, landed first time, `16639e67`, merge
            `f75c806a`; its eight wrong versions red in its report, no contradictions; the
            lead reworded `checkbox_mixed`'s doc off the save editor's terms, then reran
            2,115 tests over `studio_core`, `team_widgets`, `save_editor`, fmt, clippy) the cards' mixed
            mark: a `studio_core` checkbox with egui's mixed state painted blue with a 2-point
            bar (the draft's `:indeterminate`), `team_widgets::card_columns` taking which
            cards are mixed, `GroupLocks` gaining them, at the three call sites (Skills, the
            ruleset's aside panel, COM playing styles); a mixed card's click unticks it (the
            draft's "checked under the mark"), on the first player alone until slice 2. Its
            brief `.tmp/brief_similar1c3a.md` in `4cc-studio-temp/sk_similar1c3a` (branch
            `sk/similar1c3a` at `95d442e2`)
          - [x] **S1similar1c3** 2026-12-01 1c-iii's SWE-2 loop, one round (SWE-2.1, two
            halves over `16639e67` and `5559810e` at `f75c806a`, in
            `4cc-studio-temp/review_similar1c3`; both sessions stalled from 20:30, cause not
            found, and were resumed at 01:41 on their findings): 12 accepted, none of reach
            (a), so the loop ends; 1 rejected (rulings "Round S1similar1c3" in
            `.tmp/duck_rulings.md`). SE-GUI-92 widened with the mixed mark by the lead
            (S1similar1c3a-4).
          - [x] **FS1similar1c3** 2026-12-01 (SWE-2, landed first time, `6960383b`, merge
            `da64bf78`; its wrong versions red, its one contradiction accepted: a plain frame
            after the Bump dialog closes, since egui reads the modal layer from the frame
            before; the lead added a checkbox-id helper in the group test and reflowed two
            comments) the round's fixes in one slice, owing no round: the tests
            the rulings order (an idle frame leaves the cards alone; a shared press-and-release
            helper in `team_widgets`' card tests; `select_gd_group` in the save editor's
            mixed-card test, which cites SE-GUI-92; a live click on Trickster and on Scissors
            Feint; Ctrl+V and Ctrl+B under a group), and the texts (`checkbox_mixed`'s doc,
            `abilities::show`'s `locks` comment, `clipboard`'s four Ctrl+C sentences, the
            toolbar test's comment)
          - [x] **P1c3** 2026-12-01 1c-iii's one paid round (Carbon, Tier 2), over 1c-iii,
            FS1similar1c3 and `lookgap`'s `3bd5fb43`, at `1f6ce71b`: five findings, all
            accepted, none of reach (a), so the round closes 1c-iii's reviews (the rulings
            file's "Round P1c3"): a wrong undo comment, `checkbox_mixed` untested in its own
            crate, the Copy/swap group test blind to the team, `click_columns` not built on
            `click_draw` as S1similar1c3a-3 ordered, a copy of `menu_item`
          - [x] **FP1c3** 2026-12-01 (SWE-2, landed first time, `e28506a7`, merge `421f36eb`;
            its two red runs pasted, the lead's rerun 4,793 tests, fmt, clippy) P1c3's fixes,
            tests only, owing no round: `checkbox_mixed`'s mixed state and click tested in
            `studio_core`, the Copy/swap group test's Team dropdowns, `click_columns` on
            `click_draw`, `menu_item` in the toolbar test, the undo comment
          - [x] **look** 2026-12-01 1b's, 1c-ii's and 1c-iii's built window beside the
            draft's `lockGroupView` (release build at `db99d8d6`; captures in
            `.tmp/lead/look_1c3/draft/` and `built/`). Draft: PES 2017 /f/ player 4, then PES
            2021 /gd/ player 10 for the mixed mark, which /f/'s sample cannot show. Built: a copy
            of the PES 2017 save, /f/ player 4, then /gd/ player 10 (the PES 2020 save's /gd/
            is placeholders and the PES 2021 save has no /gd/). Both sides: Select all similar
            players with Position and Cards unticked. Matching: the window's offer (3 players,
            then 6), the six /f/ rows filled, `6 players`, Appearance greyed, the locked boxes,
            the blank foot and registered position with no cell outlined, the cards, no Cards
            used badge, the Player menu's greyed FPC and Generate entries. Differences:
            - the mixed mark's box, blue in the build and grey in the draft, where Chromium
              does not apply `:checked` to an indeterminate box: the maintainer's question card
              `mixed-mark-colour` (`questions.html`), answered 2026-12-01: the warning
              colour, in the draft and in the build (`warnmenu`);
            - [x] **lookgap** 2026-12-01 (SWE-2, landed first time, `3bd5fb43`, merge
              `5bdeacfc`): the Select all similar players window's `Look in` row stands 10
              under the Stats row, as the draft's DOM measures (the `.col` gap 4 plus the row's
              `margin-top` 6), where the build left egui's 3; a test reads both gaps, its wrong
              versions red at 3 and 13. Its one contradiction (the lead's predicted number for
              one wrong version) accepted, no change. Captured beside the draft
              (`.tmp/lead/look_1c3/built/g05c.png` and `draft/d2_window_unticked.png`): the
              text rows now within 1 point of the draft's from "Match" to "Look in". One
              difference left, past the 2-point bound by the boxes: the buttons stand 2 points
              higher than the draft's by the text (3 by the boxes), since the draft's `.row`
              keeps its 3-point bottom margin above the buttons' 10, which `modal_buttons`
              does not add; asked in the maintainer's card `similar-buttons-gap`
              (`questions.html`, 2026-12-01, after the overseer's firing 93), answered the
              same day: kept as built, the draft's last row given no bottom margin
              (captured: 10 points above the buttons, `.tmp/similar/draft_btngap.png`). Its paid round is 1c-iii's `P1c3`, which covers `3bd5fb43`.
              - [x] **S1lookgap** 2026-12-01 its SWE-2 round (SWE-2.1, Tier 2's loop, owed
                before the paid round and launched beside it when the overseer's firing 93
                found it skipped; worktree `4cc-studio-temp/review_lookgap` at `1f6ce71b`):
                no findings, so the loop ends (rulings "Round S1lookgap")
            Not checked: the disabled entries' hover text, which needs the real pointer and
            the foreground (a headless test covers its words). The draft's "Squad" toggle entry is
            8.49's, not built yet
          - [x] **1c-iii-b** 2026-11-30 (SWE-2, landed first time, `5559810e`, merge
            `da3010b1`; its wrong versions red in its report, no contradictions; the lead
            folded its four copies of the group's setup into `tests.rs`'s
            `select_gd_group`, a planted Ctrl+I wrong version red through it, then reran
            1,202 tests, fmt, clippy) the one-player entries under a group: the Player menu's FPC
            entry and two Generate items disabled, their hover "Acts on one player: select
            one row" (ahead of the lock's line); Ctrl+I nothing; Ctrl+C and the Edit menu's
            Copy nothing for a player row; Copy/swap stats on the first selected player (a
            test). Brief `.tmp/brief_similar1c3b.md` in `4cc-studio-temp/sk_similar1c3b`
            (branch `sk/similar1c3b` at `c70182d8`), log `.tmp/brief_similar1c3b.run.log`
            there
    - [x] slice 2 2026-12-01: the edits written to every selected player as one undo step (the fields,
      the quick actions, Set and Bump all stats, Ctrl+V; a mixed card's click taking it from
      all, the next giving it to all). Then **help**: the save editor's help pages say nothing
      yet of Select all similar players, Ctrl+click or a group's view (`crates/tools/save_editor/help/`
      has no such text, 2026-11-30); one SWE-2.1 XHigh text slice after slice 2, since
      the help describes what a group's edits do and slice 2 changes that, before the
      step closes; the step's `CHANGELOG.md` line goes with it (none of its slices wrote
      one: a line before slice 2 would announce a group whose edits reach one player). The fields' "nothing changed"
      guards compare with the first player alone today (the combos' `picked != held`,
      `rating_squares`' `playable[at] != rating`, `register_on_click`'s registered index,
      `segment_row`'s held side): under a group a pick of the first player's own value
      must still reach the others (P60, DECISIONS 2026-11-30)
      - [x] **map2** 2026-12-01 its code map (SWE-2, a lookup), `.tmp/similar/code_map2.md`:
        every edit a group's view makes, the call and undo key each passes, the guards,
        undo's merging (one key's pushes for several players in one frame are one entry
        already); pointers spot-checked
      - [x] **2a** 2026-12-01 the Stats screen's edits reach every selected player, one undo step each,
        in two SWE-2 slices (the Opus draft of the whole is `.tmp/similar/brief_similar2a.md`)
        - [x] **2a-i** 2026-12-01 (SWE-2, landed first time, `09f7db18`, merge `c0daa350`;
          four red runs and four wrong versions in its report, the lead's rerun 1,335 tests,
          fmt, clippy; its two contradictions accepted: `edit_players` takes `FnMut`, and
          `players` replaces `player_id` in four functions for clippy's argument limit) the
          fields: `edit_players`, the members threaded to each field write, the C B A square
          writing its one rating, the rating and register guards open where the players
          differ. Its SWE-2 round is owed with 2a-ii's
        - [x] **2a-ii** 2026-12-01 (SWE-2, landed first time, `d86c47a4`, merge `8bedc3a2`;
          its red runs and the whole-set wrong version in its report, the library tests'
          red run a perturbation since the old signature cannot compile them; the lead's
          rerun 1,825 tests, fmt, clippy) the cards: `card_columns` returns the clicked
          card, and the three card panels write that one flag to every member, a mixed
          card's click over a first player who lacks it included
        - [x] **S1similar2a** 2026-12-01 the SWE-2 loop's first round over 2a-i and 2a-ii
          (SWE-2.1, two halves), ruled in the rulings file's "Round S1similar2a": 9
          accepted, one of reach (a) (the members resolved per frame in several passes),
          so the loop goes on
        - [x] **FS1similar2a** 2026-12-01 (SWE-2, one rework, `00d078e4`, merge
          `f103ab7e`; the lead's rerun 1,344 tests, fmt, clippy) the round's fixes: the
          selected players looked up at the frame's start and again after the player list,
          each only when the selection or the group changed, read by every reader; the
          rework because the first run looked them up at the frame's start alone, so a
          Ctrl+click adding a member drew the old group's locks (its red test); two
          rework tests that egui's redraw of a frame with new widget ids kept green were
          removed by the lead; the hand, Height, Form and Speed-row tests, `type_number`
          shared, three `// SE-GUI-92` citations, three comments
        - [x] **S2similar2a** 2026-12-01 the loop's second round (SWE-2.1, two halves at
          `f103ab7e`: a over 2b, b over the fixes), ruled in the rulings file's "Round
          S2similar2a": 12 accepted, three of reach (a) (the quick actions drawing the
          frame's old selection, the group's field locks scanning the save every frame, the
          Make hover naming one player under a group), so the loop goes on; the Make hover's
          wording and the widened SE-GUI-92 are the lead's (DECISIONS 2026-12-01), the
          failed Make naming its player a proposal (P61)
        - [x] **FS2similar2a** 2026-12-01 (SWE-2, landed first time, `02ac4959`, merge
          `a75aa440`; the lead's rerun 1,347 tests, fmt, clippy; its contradiction accepted:
          under the official rules Gold's values do not depend on the player, so the Make
          test catches a whole entry copied, not a tier computed once) the members looked up
          again before the quick actions; the group's locks kept until the members or the
          session's revision change; the Make hover under a group; the citations on
          SE-GUI-92; the fixtures' own names, the Ctrl+B recipients, 72217 registered GK in
          the Make test; `member_ids`; five texts
        - [x] **S3similar2a** 2026-12-01 the loop's third round, over the fixes (SWE-2.1, one
          half at `a75aa440`), ruled in the rulings file's "Round S3similar2a": 13 accepted,
          none of reach (a), so the SWE-2 loop over slice 2 ends: citations the S2 fix
          missed (SE-GUI-92 widened by the lead with Set stats and Set all stats, Paste's
          hover and the failed Make), four comments counting the members' resolves or
          naming undo, the fourth copy of the member ids, and three copied test setups
        - [x] **FS3similar2a** 2026-12-01 (SWE-2, landed first time, `fea4f433`, merge
          `9afc7317`; its three helpers' red runs pasted, the lead's rerun 1,347 tests, fmt,
          clippy) the round's fixes, the loop's own and owing no round: `pick_team` and
          `action_click` return their frame's nodes, `answer_stat_dialog` and
          `edited_gd_group` replace copies, two SE-GUI-92 citations, four comments. The
          citation audit's five SE-GUI-92 flags after it ruled (`citation_rulings.md`: 4
          accepted, SE-GUI-92 widened with an unshared Height locked, its lock lifted by an
          undo and drawn in a Ctrl+click's frame, and the stronger hand blank; 1 rejected),
          none left. The checkpoint pipeline at `9afc7317` passed, the Linux gates included
        - [x] **P1similar2a** 2026-12-01 the one paid round over slice 2 (Tier 2, Carbon), at
          `985fad5b` over `c0daa350^1..9afc7317`: nine concerns, six accepted, none of reach
          (a), so slice 2's reviews close (the rulings file's "Round P1similar2a"): a comment
          naming an undo after the list, a test comment's false merge reason, no test
          clicking a COM style past index 0, three test helpers copied (`assert_abilities`,
          `ctrl_z`, `ctrl_click`'s frames); rejected: a player on two cup teams (the plan's
          "the cup's teams share no player") and a true comment; one nit fixed in passing
        - [x] **FP1similar2a** 2026-12-01 (SWE-2, landed first time, `87211d23`, merge
          `710475b5`; its two red runs pasted, the lead's rerun 1,159 lib tests, clippy, fmt)
          P1similar2a's fixes, owing no round (as `FP1c3`): Long Ranger ticked on for the
          group, the two comments, `assert_abilities`, `ctrl_z` and `ctrl_click` shared, a
          card click an `Option`; its checkpoint pipeline passed, the Linux gates included.
          The next review brief over the Save editor's list or group code carries "the cup's
          teams share no player" under Settled (P1similar2a-1's rejection gap). Then the
          step closes once its looks and questions are answered
      - [x] **2b** 2026-12-01 (merge `43a27cc1`) the Make buttons, Set and Bump all stats (Ctrl+B too) and Ctrl+V
        on every selected player, each one sealed entry; the dialogs' lines and the paste's
        notice name "the N players" as the draft's `whoseStats` and `clipOnto` do; in two
        SWE-2 slices; code map
        `.tmp/similar/code_map2.md` sections 2 and 4 (the batch ops go through
        `edit_players`/`edit_entries` under `SEALED_KEY`: one call for all members, or the
        undo step splits); the draft's `eachSelected` is the look
        - [x] **2b-i** 2026-12-01 (SWE-2, landed first time, `0b443875`, merge `59877270`;
          four red runs and four wrong versions in its report, the lead's rerun 1,340
          tests, fmt, clippy; its contradiction accepted: the fixture's teams are clones,
          so a Make read through the first member's team cannot go red) the Make buttons,
          the Set stats cell, Set and Bump all stats (Ctrl+B): `view::selected_members`,
          the session's three operations taking every member in one write, a failed Make
          writing nobody
        - [x] **2b-ii** 2026-12-01 (SWE-2, landed first time, `347f1592`, merge `43a27cc1`;
          three red runs and the per-team-entry wrong version in its report; the lead's
          fixes: the group's setup one helper, `select_group`, its wrong version seen red,
          the tests' scenario lines, and the older first-player-only paste test removed as
          covered; the lead's rerun 1,342 tests, fmt, clippy) Ctrl+V's stats paste onto
          every member, one sealed
          `edit_entries` call over every member's team (a group under `Every team` spans
          teams), the notice and the Edit menu's Paste hover naming "N players" as the
          draft's `clipOnto` does; a paste from another version's notice counts every
          member's left-out values (the draft's `clipPaste` comment)
      - [x] **look2** 2026-12-01 slice 2's built window beside the draft's `eachSelected`,
        `whoseStats` and `clipOnto` (release build at `e891df19`; captures in
        `.tmp/lead/look_2/draft/` and `.tmp/lead/look_2/`, the draft's by
        `.tmp/lead/look_2/draft_capture.py`). Draft: PES 2021 /gd/ (722), 13's stats copied,
        10 with 12, 17 and 19 Ctrl+clicked. Built: the PES 2017 save's copy, /gd/ 13's stats
        copied, then 10's Select all similar players with Cards unticked (3 players, since
        `gui.py` posts no Ctrl+click). Matching, each naming the group's count: Make Gold's
        hover `Give the N players the Gold tier's values from the AATF rules in use`, Set all
        stats' `Set all of the N players' ability stats to`, Bump all stats' `Add to all of
        the N players' ability stats, each kept within 40 to 99`, the Edit menu's Copy greyed
        and Paste's hover `Pastes the copied stats onto N players`, the notice `VAPORWAVE's
        stats pasted onto N players.` with every member's row marked unsaved. One difference,
        not slice 2's: the built Edit menu is about 90 points wide, the draft's 160 (the
        drafts' `.menu` `min-width`, which the build gives the right-click menu alone,
        `plans/core/gui.md`'s menu rows); slice 2 changed only Paste's tooltip text there.
        The maintainer's card `toolbar-menu-width` (`questions.html`), answered 2026-12-01:
        160, as the draft shows (DECISIONS 2026-12-01 "every toolbar menu is at least 160
        points wide"), built in `warnmenu` below
      - [~] **warnmenu** the maintainer's two look answers of 2026-12-01: a mixed card
        (some selected players hold it, others not) drawn as a box in the theme's warning
        colour with a bar in its extreme field colour (`choice.rs`, `paint_checked_box`;
        DECISIONS 2026-12-01 "the mixed mark's box is drawn in the warning colour"), and
        every toolbar menu at least 160 points wide with its frame (`menu_button.rs`;
        ST-COMBO-03 widened). State: merged `7f50243a` (SWE-2, landed first time; the lead
        merged its two copied test helpers into `open_on_click`), past its checkpoint (the
        pipeline at `28888ffe` passed); its SWE-2.1 round `S1warnmenu` ruled (four accepted,
        none of reach (a), so the SWE-2 loop ended), its fixes `fixs1warnmenu` below; seen
        in the release build at `093dcf17` beside the draft 2026-12-01, both matching: a
        PES 2017 /tsab/ group of 18 shows its mixed cards as the draft's amber box and bar
        (`.tmp/lead/look_wm_5.png` beside `.tmp/similar/draft_warnmark.png`), and the Edit
        menu is the draft's 160 points wide with its frame (`.tmp/lead/look_wm_6c.png`
        beside `.tmp/similar/draft_editmenu.png`, compared after the overseer's note: the
        panel's inside measures 158 pixels in both, a 1-point border each side; the
        "about 175" first written here was an eyeball reading that took in the menu's
        shadow). Left: the paid round, on Astra (DECISIONS 2026-12-03)
        - [x] **fixs1warnmenu** The mixed checkbox's tests drawn in both themes and read in
          paint order, and its comments' "darkest field colour" made the theme's extreme
          field colour (`S1warnmenu-1`, `-3`, `-4`, in `choice.rs`'s tests and comments;
          the plan's ST-COMBO-03 and the draft's comment done by the lead). Merged
          2026-12-01: `f873494f`, merge `0e9efa16` (SWE-2, landed first time). Red runs
          pasted for three wrong versions; the lead reworded one constant's doc and reran
          the choice tests (9), clippy and fmt; owes no round
      - [~] **p61** (merged `20b678f3`, SWE-2, landed first time; the lead's rerun 1,159
        tests, clippy, fmt; its contradiction accepted: the fixture names every player
        `PLACEHOLDER`, so the batch test gives each member his own name. Its SWE-2.1 round
        `S1p61` ruled 2026-12-01: five accepted, none of reach (a), which ends the SWE-2
        loop; the paid round, Neon's (`NEON`), carries under Settled that the head
        covers every refusal met while making that player, the team's reads included, and
        that a nameless player is no real input) 2026-12-01 P61, accepted: with several players selected, a Make the
        rules refuse for one of them names that player and his team at the head of the
        dialog's message (`session/player_ops.rs`' `apply_tier`; `plans/save_editor.md`
        "Several players selected"). One SWE-2 slice, then its SWE-2 round; its paid round,
        owed, runs on Neon (DECISIONS 2026-12-05; `NEON`)
        - [x] **fixs1p61** 2026-12-01 (SWE-2, landed first time, `001ef9a3`, merge
          `ad919ca5`) the round's fixes in the two failed-Make tests (`S1p61-3` to `-6`:
          a group across two teams, colour-coded names, the whole message compared,
          Silver's premise asserted; the failing member moved last, on /3/); SE-GUI-92's
          clause done by the lead. The lead's rerun: fmt, clippy, 1,171 tests; owes no round
      - [x] **help** 2026-12-01 (SWE-2.1 XHigh, `4df4a062`, merge `53e235cb`) the help pages
        for several selected players and the step's CHANGELOG line (`### Useful`): the
        `Selecting several players` and `Editing several players` subsections in
        `crates/tools/save_editor/help/02_window.md`, and the sentences there, in
        `03_abilities.md` and in `06_player.md`
        that said "the selected player" for an action that reaches every one. The session
        reached SWE-2.1's 262K window (it read the eight view files the brief named whole),
        and its SWE-2 High resume had every reply cut at the output limit, so no report: the
        lead read the whole diff, checked its facts in the code (Captain a greyed empty radio,
        the Set dialog's first member's Attacking Prowess, Stats shown whichever screen stood)
        and made the three readings' edits. `help.js` regenerated with `just draft-help`.
        Its one SWE-2 round, `S1similarhelp`, is ruled and its fixes committed (below)
        - [x] **S1similarhelp** 2026-12-01 its one SWE-2.1 round over `4df4a062`, ruled in
          the rulings file's "Round S1similarhelp": 6 accepted, all wrong facts (the Generate
          entries read as undoable, the locked fields' reason, the CHANGELOG's button
          "selecting", the dropdown always reading All teams, Copy/swap following any click,
          the Stats topic read alone), fixed by the lead with five nits in one commit owing
          no round, which closes the help's review
  - [x] 0.0.2-flatpitch the two formation picture dialogs (8.33, 8.34; `plans/save_editor.md`
    "Formation pictures", with the maintainer's additions of 2026-11-13; SE-GUI-86 to 89;
    DECISIONS 2026-11-14 "formation pictures are painted off screen by the view's own
    painters"; code map `.tmp/flatpitch/code_map.md` and `part2.md`) -> verify: the
    scenarios headless, the pictures looked at
    - [x] slice 1: the one-team dialog and the picture without the settings (SE-GUI-86,
      87); card `look-picture-dialog`; the maintainer's look 2026-11-17: fine
      - [x] 1a (2026-11-14, `349ca307`) the picture's painter: the pitch's painting split
        from the widget, the off-screen frame and its rasterizer, the shape rule, the file
        name; nothing calls it outside its tests yet
      - [x] 1b (2026-11-14, `b0c2f105`, Opus) the Team menu's dialog, the folder (default
        `formations`, read from the program's folder) and grain settings, the confirmation
        shared with the ruleset picker, Open folder opening the folder; help page 05. Save
        takes 273 ms on /gbpen/ (release, warm, median of five)
    - [x] slice 2 (2026-11-14, `0b71f879`, Opus) the settings box, the 240-point column and
      the Automatic settings line (SE-GUI-88); the words come from the Tactics editor's
      tables through `team_widgets::tactics::summary`, the instruction and Substitution
      wording each one shared function; help page 05. Picture looked at beside the draft
      (`.tmp/flatpitch/look2/`)
    - [x] slice 3 (2026-11-14, `3c9b7baf`, Opus) the Savefile menu's range dialog: one picture
      per team of a range, the progress line naming the picture being written, Stop keeping
      what was written, the dialog's width held through the run (SE-GUI-89); help page 07.
      Looked at beside the draft by the lead; the maintainer's look 2026-11-17: fine
    - [x] slice 3c (2026-11-14, `513b72bf`, Opus) after the maintainer's look: the range
      dialog's count ends the Teams row where Browse ends, and both results put the folder on
      a line of their own; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-dlgroom (2026-11-14, merged `887e2ae2`) every dialog's spacing as ruled
    (`plans/core/gui.md` the Modals and Form grids rows): the title 12 above the body, a
    dialog's own form's rows 27 apart and 6 above what follows (`widgets::dialog_form`),
    stacked checkboxes 21, in the drafts and the build. The built window beside fresh
    draft renders (`.tmp/dlgroom/look/compare_*.log`, `pair_*.png`): the two picture
    dialogs, Set all stats and Kit slot assignments line up row for row, every row within
    1 point but the forms' row labels at 1.3 (a label centred beside its input). The
    settings window stays off its draft (the issue of 2026-11-14 below)
  - [x] 0.0.2-gaps (last part done 2026-11-17, closed 2026-12-01) stacked controls spaced by their gaps on the Stats screen and in every
    dialog: fields 6 apart, checkboxes' squares 8 (`plans/core/gui.md` the Form grids and
    Modals rows; DECISIONS 2026-11-14 "stacked controls are spaced by their gaps") -> verify:
    `draft_compare.py player`, `picture_save` and `pictures_range` in the built window, every
    row within 1 point; the tests that pin dialog rows at 27 and 21 pinning 24 and 22
    - [x] the drafts (lead, 2026-11-14): General info, Other stats and the Ability stats'
      boxes 6 apart, the Skills, Tricks and COM styles squares 8; the dialogs' `formGrid`
      fields 6 apart and their stacked checkboxes 8. Before and after in
      `.tmp/statsroom/pair8.png` and `pair_dlg.png` (before on the left)
    - [x] the build (Opus sidekick, 2026-11-14, merged `81e6166a`): `FIELD_SPACING` (6) and
      `CHECKBOX_SPACING` (4) in `studio_core::widgets`; the Stats screen, the Skills lists
      (`team_widgets::cards`) and the picture dialogs; General info's block gap gone
    - [x] the grids' drafts (lead, 2026-11-14; DECISIONS 2026-11-14 "every form takes the
      gaps"): every `table.grid` row holding a field 6 from the next, a row of checkboxes
      alone 8 between squares, text rows 19. Pairs in `.tmp/gridgaps/` (before on the left)
    - [x] the grids' build (Opus sidekick, 2026-11-15, merged `08d2ec6e`): every form grid
      but the Stats screen's and the dialogs' matched to its draft; a checkbox row among
      fields 16 tall (`checkbox_row`), its square 7 under a field and 8 under another;
      `TEXT_ROW_SPACING` (19) for the two text grids. The draft's bare grid checkboxes
      centred in their rows (`display: block`), as egui draws them
    - [x] the built window beside the drafts (lead, 2026-11-15, release at `e0a54793`,
      dark; captures in `.tmp/lead/bw/`): the two picture dialogs, Settings, Appearance,
      Copy/swap stats, Kit slots and the Ruleset editor's General and Tiers grids stand as
      their drafts (fields 24, checkbox rows 22, Physique 34; tier rows 48 against 49, as
      ruled at the review)
    - [x] fix what that check found past 2 points:
      - [x] the Player screen: the view's content 1 higher than the draft, each section's first
        row 0.5 nearer its heading and the Pitch/Left/List selector 1.5 nearer "Playable
        positions", adding up to 2.5 at the columns' foot (`draft_compare.py player`): fixed
        by the Stats screen's spacing item (SWE-2, merge `f8e4d661`, 2026-11-17), now within
        1 point everywhere
      - [x] the Ruleset editor's General: each checklist 4 lower under its help line (21
        against the draft's 17): fixed (SWE-2, 2026-11-16, merge `30cca13d`), the heading,
        help and grid stacked flush as the draft's
      - the Ruleset editor's Tiers help line over its table, and Medal systems' heading, help
        and grid, stand 3 to 4 lower than their drafts for the same cause (`item_spacing`
        between the stacked lines, which the draft has none of): moved to Phase 20 (the
        Ruleset editor waits for 0.1.0), whose built window is off its draft page-wide
        (lead, 2026-11-17, `.tmp/lead/ans2/cmp_rs_*.txt`): General's page title in the weak
        colour and 4 higher, its form 4 left of the draft's indent and 12.5 higher, the
        checklists 12 and 17 higher; Tiers' table columns 2 to 106 right of the draft's,
        its headers wrapped otherwise, its rows 19 to 32 higher
    - [x] the built window (lead, 2026-11-17, the release build of `a9ec4919`): the two
      picture dialogs within 1.3 (the forms' row labels, accepted); the range dialog's team
      pickers read `701 /3/` where the draft's read `/3/`, kept as built (the maintainer,
      DECISIONS 2026-11-17; the draft follows): the build took
      Multi-team AATF's pickers (`b213ee6a`), as the plan's "as Multi-team AATF picks its
      range" says, while the draft's are older; `draft_compare.py` pairs by text, so it
      listed the two labels as unmatched and flagged nothing. The Player screen: see the
      answers slice's recheck (the Stats screen's sections)
    - [x] 2026-11-15 (lead) each difference the check met outside these slices traced to its
      cause, and the looks asked in QUESTIONS ("The 0.0.2 Save editor report"): the Ruleset
      editor's page list, the Appearance screen's Physique and Colors boxes, Randomize, and
      the texts wave 4 reworded that the drafts never took. Three of them were never
      measured because `draft_compare.py` lists no screen of theirs
    - [x] the Tiers' Label and Id fields are drawn about 40 points wide, where `tier_row` asks
      100 and 80 as the draft does, so "Bronze" and "silver" are cut (SWE-2, 2026-11-16,
      merge `30cca13d`): a `TextEdit` in a grid cell is capped at the column's drawn width,
      so the fields, and the hex box with them, are `add_sized`
    - [x] 2026-11-15 (lead) `draft_compare.py` lists the Appearance screen (the draft's link
      takes `page=appearance`) and the Ruleset editor's General and Tiers pages (`rs_general`,
      `rs_tiers`), so a slice there is measured, not looked at
    - [x] 2026-11-15 (lead) `draft_compare.py kit_slots` opens the PES 17 sample's team 718,
      whose ten kit slots the draft shows (the build side: `EDIT17`)
  - [ ] 0.0.2-mdocs (the maintainer, 2026-11-15: "Markdown is a fairly limited format") the
    maintainer's documents as HTML pages in `docs/maintainer/`: `questions.html` and
    `proposals.html` replace the two Markdown files, `tasks.html` holds what waits on the
    maintainer's hands; shared `maintainer.css` and `maintainer.js` (picks kept in the browser,
    "Copy my answers" for the chat); captures in `img/`, ignored by git (the maintainer,
    2026-11-15); `just doc-pointers` reads the pages
    - [x] 2026-11-15 the three pages: every entry of the two files, and the maintainer's lines
      of "Pending looks" as cards; every pointer moved, the two files removed
    - [ ] the lead checks each look of `maintainer/tasks.html`'s "Coming once the lead has checked them"
      beside its draft (`scripts/built_window/`), each then a card with its capture pair
    - [x] a Linux bundle built from main for the Reset window card 2026-11-17: 0.0.2-rc.3 of
      `333ec0cb` (branch `linux-rc3` at `7febf590`, never merged), built on the VPS, in
      `4cc-studio-temp/tasks_build/`, named on the card (SHA-256 `519d93f0…`)
  - [x] 0.0.2-tplclean 2026-11-15 (merge `c20e6b29`): a template or Blank opens in the Ruleset
    editor with no unsaved changes (RE-GUI-02, 15)
  - [x] 0.0.2-teamscroll 2026-11-15 (merge `c20e6b29`): every dropdown's list 300 points tall
    (`theme.rs` `combo_height`); the teams dropdown keeps the whole 300 with the radios under
    it, in a popup the selector opens itself (an egui ComboBox's popup stops at 400)
    - [x] the built window beside the draft: checked 2026-11-15 at `c20e6b29`, card
      `look-team-dropdown`; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-picsettings 2026-11-15 (merge `b13767aa`): the picture dialogs' settings box is
    the `formation_pictures_settings` setting, shared by both; a picture with the settings
    keeps its plain name
  - [ ] 0.0.2-report (the maintainer, 2026-11-15, who expected it in 0.0.2) the "Report a
    problem" button and dialog: the repro bundles issue's slice (4) (`plans/core/architecture.md`
    "Repro bundles"; the draft's `drawReport`), writing the Save editor's bundle from the journal
    slice (2) built; replay's comparison of the tool's state waits with slices (3b) and (3c),
    bundles read with `save-editor diff` until then (DECISIONS 2026-11-08); the dialog's
    rulings and `jiff` (DECISIONS 2026-11-15 "Report a problem: the dialog's rulings")
    -> verify: ST-REP-01 to 04 (`plans/core/gui.md`), the built window beside the draft
    - [x] built (2026-11-15, SWE-2 and the lead; merge `ced67b83`): ST-REP-01 to 04 pass, a
      help chapter of its own ("Reporting a problem") and the changelog line
    - [ ] (after 0.0.2: no headless shell other crates can drive exists yet; for 0.0.2 the
      chain is run by hand in the built window below) the whole chain once, as a member runs
      it: the tests cover it in pieces (the
      dialog writing a stub tool's bundle, ST-REP-02; the Save editor's state, ST-REP-04; a
      recorded `Session`'s bundle replaying to a matching write, `replay.rs`), never through
      the shell with the real Save editor -> verify: a test with the Save editor registered in
      the shell opens a fixture save, edits a player, saves, clicks Report a problem and
      Save…, then reads the zip back (`repro::read_bundle`): replay's one `Matches` on the
      write, `state/` the edited save, the input and output kept; red with the tool's
      journal not handed to the dialog (SWE-2, after barrw3)
    - [x] a blind drill (the maintainer, 2026-11-15): on a throwaway branch the lead plants a
      behaviour bug that shows no error, the kind found in game (an edit that skips the
      edited-player flag PES 2019 needs for a name to show, as the aesthetics patch once
      did), records a bundle through the dialog, and hands a fresh agent, not told the
      bug, only the bundle and a member's words ("I renamed him, the game shows the old
      name"): SWE-2 first, and an Opus agent only if SWE-2 does not find it (the
      maintainer, 2026-11-15). Measured: whether the journal (what the member did) and `save-editor diff`
      of the kept input against the written save lead it to the cause, and what replay
      adds: on the planted build it reproduces the write (`Matches`), and on the fixed
      build it reports `Differs` naming the field, so it confirms a fix on the member's own
      data but cannot flag a bug the replaying build shares. What the agent missed becomes
      the bundle's next addition (after the chain test)
      - [x] run 2026-11-17: the Name field's edit stripped of its flag line, a bundle
        recorded in the built window on a copy of `EDIT00000000_VGL27_Friendlies` (PES 2019,
        player 70101 renamed), SWE-2 given only the bundle, the member's words and a copy of
        the source without history (`.tmp/lead/drill/`; its findings in
        `4cc-studio-temp/drill_case/work/findings.md`). Found in 12 minutes: the file and line,
        the one-line fix, and the existing test that fails on it. The journal and `diff`
        showed a name written and nothing else; the flag's state it read by porting the
        container's decryption to Python, since nothing in the bundle shows a stored field
        that did not change (`export-toml` would have, and it did not think of it). Replay
        was not measured: no command runs it. The bundle's next additions (DECISIONS
        2026-11-17 "a Report a problem bundle carries a readme"): its `README.txt` now,
        the edited teams' Team TOMLs before and after with the chain test
    - [x] the bundle's `README.txt` (`plans/core/architecture.md` "Repro bundles"): what
      each part holds, then each tool's `repro_readme`, the Save editor's naming `diff` and
      `export-toml` (SWE-2) -> verify: a written bundle's readme holds the core part and
      the Save editor's, red without the method's override; a SWE-2 review round
    - [x] the built window beside the draft (`.tmp/lead/looks/report/draft_open.png`), run
      through as above on a copy of a save, the zip then read with `save-editor diff`; then
      card ST-REP-05 in `maintainer/tasks.html`; review rounds (tier 2)
      - [x] run through (lead, 2026-11-17, the release build of `97cc9757`, PES 2021's
        sandbox save): a skill ticked, the save written, Report a problem, Save…. The zip
        holds the journal's four steps, both inputs, the output, `state/` and the log;
        `save-editor diff` of the kept input against the output names the one edit
        (player 70101, Heading 0 → 1), and `state/` reads the same as the output
      - [x] two differences from the draft, over 2 points each: the intro's lines and the
        list's rows 18 apart (the draft's 15), and the text box 61 tall (the draft's 84,
        right under its label). Fixed (SWE-2, merge `32649d79`), looked at in the release
        build of `32649d79`: rows 15 apart, the box 84 right under its label
      - [x] the lower half 8 higher than the draft's from the title (the draft's 10-point
        sentence gaps against the dialogs' 8, the room a browser keeps under an inline box):
        the draft follows the build (the maintainer, DECISIONS 2026-11-17); every row now
        stands where the build's does
      - [x] card ST-REP-05 (2026-11-17): the maintainer's run from a save to the zip works
  - [x] 0.0.2-namelight 2026-11-15 (SWE-2, merge `40ce82da`): in the light theme a name's
    colour code reading under 4.5 on the panel is darkened until it does, hue kept
    (`theme::darkened_to_read`, which reproduces the lineup lists' hand-made colours); the
    pitch's turf and the dark theme draw codes as they are. The changes table's heads are
    strong and the paste notice's tails end with a full stop. Look checked in the built
    window; the maintainer keeps the game's colours instead (2026-11-17): 0.0.2-namegame
  - [ ] 0.0.2-namegame the light theme draws a name's colour codes as they are, the
    darkening above taken out (the maintainer, 2026-11-17; `plans/save_editor.md` "The
    player list"; DECISIONS 2026-11-17); `theme::darkened_to_read` stays for the palette's
    colours. SWE-2, after 0.0.2-frames B1 and A2a merge (it touches `team_widgets` and
    `save_editor`'s name callers) -> verify: the light theme's /f/ list and lineup lists
    - [x] landed 2026-11-17 (SWE-2, merge `29991c8b`, with 0.0.2-xhover; the lead's rerun:
      save_editor 1047, studio_core 538, team_widgets 282): `append_name` draws every code as
      it is, `name_background` gone; the darkening's changelog line removed (never released)
    - [x] the built window (lead, 2026-11-17, the release build of `17bda172`): on the light theme every code drawn
      as stored, so a white or pale part nearly vanishes on the white list; card
      `look-light-names`; the maintainer's look 2026-11-17: fine as stored
  - [x] 0.0.2-present 2026-11-17 (SWE-2, merge `0cbe7637`; the lead's rerun of `studio_core`, 535)
    the window presents through a
    DirectComposition swap chain, so a resize no longer stretches the last frame and the UI
    stops jumping (`plans/core/gui.md` "The graphics backend"; DECISIONS 2026-11-17). SWE-2,
    `studio_core` `shell/window_size/mod.rs` `wgpu_options` -> verify: a unit test of the
    pick and its variable, `.tmp/lead/flicker/variants2.py` on the built copy
    - [x] `variants2.py` on the release build of `17bda172` (lead, 2026-11-17): 121 grabs per variant, no
      feature off its trend in either (the default, now DirectComposition, and the
      variable's)
  - [ ] 0.0.2-xhover the X ending each row of the unsaved changes list and of the close
    prompt highlighted on hover, as the draft's frameless buttons are (the maintainer,
    2026-11-17; `plans/save_editor.md` "An X on each row"). SWE-2, beside
    0.0.2-namegame -> verify: a headless hover test, the built window
    - [x] landed 2026-11-17 (merge `29991c8b`): `frame_when_inactive(false)`;
      `a_rows_x_lights_on_hover`; the changelog's × line says it lights up
    - [x] the built window (lead, 2026-11-17, the release build of `17bda172`): framed under the pointer as the
      draft's; card `look-x-hover`; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-allcat under 4cc, VGL or Invitational the team selector's All teams entry reads
    `4cc teams`, `VGL teams`, `Invitational teams`, open and closed (the maintainer, 2026-11-17;
    `plans/save_editor.md` the team selector's category paragraph, SE-GUI-83; DECISIONS
    2026-11-17; draft `teamSelector`). SWE-2 on `.tmp/brief_allcat.md`, after 0.0.2-frames B2
    and 0.0.2-namegame merge (all three touch `view/player_list.rs`) -> verify: the category
    test turned around, the built window under VGL
    - [x] landed 2026-11-17 (SWE-2, merge `df9833a8`, with 0.0.2-ixtext; the lead's rerun:
      save_editor 1048): `format!("{} teams", shown.label())`; help page 02 says so
    - [x] the built window under VGL (lead, 2026-11-17, the release build of `17bda172`): `VGL teams` open and
      closed, as the draft's; card `look-category-teams`; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-ixtext the Team file interchange window's sentences and labels in the normal
    text colour, the Skills labels', not the weak grey (the maintainer, 2026-11-17;
    `plans/save_editor.md` "Interchange formats in the UI"; DECISIONS 2026-11-17; draft
    `interchangePanel`). In the same SWE-2 run as 0.0.2-allcat (`interchange.rs` is one of
    0.0.2-namegame's name callers) -> verify: a painted-colour test, the built window beside
    the draft
    - [x] landed 2026-11-17 (merge `df9833a8`): `the_panels_sentences_paint_the_normal_text_colour`;
      changelog under the new Other stuff heading
    - [x] the built window beside the draft (lead, 2026-11-17, the release build of `17bda172`): the text colours
      match; the import row is the draft's fake file list against the build's file
      dialog, by design; card `look-interchange-text`; the maintainer's look 2026-11-17: fine
  - [ ] 0.0.2-gatelbl (P53, accepted for 0.0.2 by the maintainer, 2026-11-17) every
    version-gated control's label dimmed with it and carrying its `PES NN+` tooltip, as the
    Ability stats' are (`plans/save_editor.md` the Stats screen's paragraph on field labels;
    DECISIONS 2026-11-17). First a SWE-2 map of every such control and its label, build and
    draft; then the draft; then SWE-2 on a brief, after 0.0.2-frames B2 merges (General
    info and the team view) -> verify: a test per place reads the label's painted colour,
    red first; the built window beside the draft on a PES 2016 and a PES 2019 save
    - [x] landed 2026-11-17 (SWE-2, `a0d7afa7`, merge `1e317853`): `abilities::gated_label`
      for Stronger hand, Star rating, Playing attitude, Dribbling motion and a PES 2015 or
      2016 team's Color 1, Color 2 and Manager ID; the changelog's ability-stat line names
      them all; help page 03's Greyed controls. The lead's rerun: save_editor 1055 + 57,
      clippy, fmt
    - [x] SWE-2 round 1 2026-11-17 (`.tmp/0_0_2/frames_rev/swe_gatelbl.findings.md`): 0
      accepted (two unreachable arms, a nit), the loop ended; the paid round's Stats
      part follows
    - [x] the built window beside the draft (lead, 2026-11-17, the release build of `17bda172`): PES 2017's
      Stats and Appearance and PES 2016's team row dimmed as the draft's (the drafts
      hold no PES 2016 save); the build's gated boxes read `-`, the draft's `0`, a
      difference older than this step, asked on the card `look-gated-labels`; the
      maintainer's look 2026-11-17: fine, the build's `-` kept
  - [x] 0.0.2-undosel 2026-11-15 (SWE-2, merge `e0ebd784`): Undo, Redo and a `Player order`
    row's X keep the moved player selected (`view/mod.rs` `following_selection`,
    `Session::record_of`). Look checked, card `look-undo-selection`; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-leeway 2026-11-15 (SWE-2, merge `addf0000`): `SHAPE_TOLERANCE` 3; /kfg/'s
    preset 1 draws Kick-off alone. Look checked, card `look-kfg-leeway`; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-idfilter 2026-11-15 (SWE-2, merge `addf0000`): IDs match from their start, a
    team's ID listing its squad (SE-GUI-102)
  - [x] 0.0.2-pgtop 2026-11-15 (SWE-2, merge `addf0000`): a team row the page keys select
    scrolls to the list's top (SE-GUI-103). Look checked, card `look-pgdn-team-top`; the maintainer's look 2026-11-17: fine
  - [x] 0.0.2-ownteam 2026-11-15 (SWE-2, merge `addf0000`): the import window's
    `Select <name> (<id>)` (SE-GUI-104). Look checked beside the draft, card
    `look-own-team-button`; the maintainer's look 2026-11-17: fine (the button on its own row under the line, as built)
  - [x] 0.0.2-changesperf 2026-11-15 (SWE-2, merge `a6bba169`): the changes table lays out
    only the rows in view, each cell measured once beside its rows (`prompt::TableLayout`);
    a release frame of the list with four teams' 2,494 rows 17.45 ms -> 1.01 ms, the close
    prompt 8.73 -> 0.97. Scrolled in the built window with two imports; card
    `test-changes-scroll`: the maintainer's try 2026-11-17 scrolls well
    - [x] no row pops in during a fast scroll (2026-11-16, SWE-2, merge `8db25bd4`):
      `a_fast_scroll_keeps_the_box_covered`, red with the drawn range one row short at
      either edge and with the wheel off the list
  - [ ] 0.0.2-frames (a member's request; DECISIONS 2026-11-17 "the Stats screen's panels are
    framed" and "every live box, dropdown, toggle and button draws a 1-point edge") -> verify:
    the built window beside the draft on the Stats, Appearance and Gameplan screens; a tasks
    card; review rounds (a SWE-2 loop and one paid round)
    - [ ] the review rounds: SWE-2 round 1 on A1, A2a, B1 and B2 (2026-11-17, from a worktree
      at `74d85558`, `.tmp/0_0_2/frames_rev/`; the rulings file's "frames r1"):
      2, 2, 2 and 4 accepted, every loop ended; the fixes landed 2026-11-17 (SWE-2 rw1, merge
      `de984144`; the lead's rerun of the five crates, clippy, fmt)
      - [x] C's SWE-2 round 2026-11-17: 2 accepted (one already fixed), the loop ended; the
        slider's value box drawn as a number box on the light theme is rw2 (SWE-2)
      - [x] rw2 2026-11-17 (SWE-2, `9d3195c1`, merge `17bda172`): a slider's value box drawn
        as a number box on the light theme, its rail and handle unchanged; the widgets'
        tests share `test_support`. The lead's rerun: studio_core 545, team_widgets 282,
        save_editor 1055 + 57, clippy, fmt, the colour gate
      - [ ] one paid round (Carbon) at `17bda172`, two parts by concern: the edges and the
        light theme (A1, A2a, C, rw1, rw2), then the Stats screen (B1, B2, rw1, gatelbl)
        after gatelbl's SWE-2 round
        - [x] the Stats part, 2026-11-17: 8 of 11 accepted ("frames C1 — Stats"), 3 of reach
          (a): a panel title's Live AATF mark fell on its frame line, or past the pane's edge
          in column 1 (the draft's too: the lead moved it right of the title, DECISIONS
          2026-11-17, `ce0ae2b2`, with the plan's stale lines, help 03 and the changelog
          line); a PES 2015/2016 team colour's hex left undimmed; a third pass on every new
          player. Tier 2: a second paid round on the Stats part after the rework
        - [x] rw3 2026-11-17 (SWE-2, `fd1d7eca`, merge `d1594018`; the lead's rerun 1057 +
          57, clippy, fmt, changelog): a panel title's mark right of the title (on Skills after
          the badge), the gated hex dimmed, two passes for a new player (the widths stored
          clamped), `total_margin`, the grid 1.5 higher; the layout tests' figures set to the
          draft's as the build measures it (Pitch 88, List 46: the lead, by the draft)
        - [x] its SWE-2 round 2026-11-17: 4 accepted, none of reach (a), the loop ends after
          their fixes: the Tier badge untested, two comments, the Skills mark a row's gap (8)
          after the badge as the draft's (plan edited, `e3fc5b93`)
        - [x] rw3 r1 2026-11-17 (SWE-2, `e109b2aa`, merge `9091411a`; the lead's rerun 1060 +
          57, team_widgets 283, clippy, fmt): the Skills mark the row's gap after the badge,
          the Tier badge tested by the chip's painted edge, three comments
        - [x] Carbon's round 2 (Stats) 2026-11-17 at `9091411a`: 4 accepted, none of reach (a),
          the loop ends after their fixes (help 02, the plan's marks paragraph and the
          changelog line by the lead, `01f8b455`; the rest in rw5)
        - [x] the edges part, 2026-11-17: 7 of 10 accepted ("frames C1 — edges"), 1 of reach
          (a): on the light theme a version-gated number's `-` stand-in draws the button grey
          beside white number boxes; the rest a readout grey whose contrast drifted with the
          240 panel, two docstrings, duplicated light-look code and four untested looks. The
          changelog's edges line reworded (the lead). Tier 2: a second paid round on the edges
        - [x] rw4 2026-11-17 (SWE-2, `bd552eb2`, merge `6de96354`; the lead's rerun of
          studio_core 548, team_widgets 283, color_tools 78, boglo, clippy, fmt, the colour
          gate): `widgets::number_box_look` shared by the number box and the slider, the
          readout `0x5b`, the docstrings, the tests
        - [x] its SWE-2 round 2026-11-17: three nits fixed (`e3fc5b93`), the loop ended
        - [x] the gated stand-in 2026-11-17 (SWE-2, `b4efbe98`, merge `1b40ddc8`; the lead's
          rerun 1060 + 57, clippy, fmt; the two tests' setup shared): on the light theme a
          version-gated number's `-` draws as a disabled number box
        - [x] Carbon's round 2 (edges) 2026-11-17 at `e3fc5b93`: 4 accepted, none of reach (a),
          the loop ends after their fixes (the plan's readout grey and two docstrings by the
          lead, `4526244e`; the rest in rw5)
        - [x] rw5 2026-11-17 (SWE-2, `f2e0c127`, merge `11be9f8f`; the lead's rerun 1059 +
          57, studio_core 548, clippy, fmt): both parts' round-2 code fixes (the disabled and
          hovered boxes' tests, one `gated_number`, one pass-count test, three comments); the
          frames' review loops end here
        - [x] the pipeline on `11be9f8f` 2026-11-17: the checkpoint and the Linux gates passed
        - [x] the pipeline on `6de96354` 2026-11-17: the checkpoint and the Linux gates passed
    - [ ] the control edges (`plans/core/gui.md` "Other UI components", "Control edges")
      - [x] A1 2026-11-17 `studio_core` (`b98986f7`, merge `53bc3805`): the resting stroke,
        `theme::edge_color`, the checked box's and radio's edge, none on disabled widgets or
        rows (the combo's, the log chips', the help tree's, the sidebar's)
      - [x] A2a 2026-11-17 (SWE-2, one rework; merge on `e09fe74d`; the lead's rerun of the
        five crates) `widgets::row` and `widgets::resting_edge`, `theme::unheld_edge`: no edge on
        the rows outside `studio_core` (the comparator's chips, the player list, the ruleset
        rail, Show preview) and the picker's swatches; the toggle edges of `team_widgets`'
        selectors and Tactics toggles; the armed role chip (SWE-2, `sk/edges2`)
      - [x] C 2026-11-17 (SWE-2; merge `9abed142`; the lead's rerun of the five crates): the
        light panel 240, text boxes 253, `widgets::number_box` at every `DragValue` (no clippy
        rule: it would flag the call inside the wrap at every site); the derived fills, amber,
        green and lineup colours as DECISIONS lists them, and the quiet greys (count, C
        rating) at 153, keeping the dark 2.5 as the plan's rule says (the lead's, at review)
        - [ ] the built window on the light theme: captured (lead, 2026-11-17, the release build of `17bda172`;
          the drafts have no light theme), the card after the Stats rework
    - [ ] the Stats screen's frames (`plans/save_editor.md` "Editing UI", the player view)
      - [x] B1 2026-11-17 (SWE-2, one rework; merge `a663b4e9`; the lead's rerun 1044 + 57,
        clippy, fmt): the panels framed, spanning the pane as Appearance's frames, 8 apart,
        tops on Appearance's, columns ending on one line, the positions grid at List's height;
        the shared frame helpers in `view/group_frame.rs`. Column 1 is the tallest in every
        bundled ruleset on PES 2015, 2017 and 2021 (measured), so the grid never stretches
      - [x] B2 2026-11-17 (SWE-2; merge `74d85558`; the lead's rerun on the merge): General
        info's fields end 12 inside the frame at any width, every label 20 before its field,
        the halves at least 18 apart; the labels `Shirt name`, `Short name`, `Color 1`/`Color 2`
        (DECISIONS 2026-11-17, a changelog line under Other stuff; Playing attitude's note
        needs none, its screen is new in 0.0.2); the Save editor's toggle and rating edges
        through `resting_edge`, the lit Live AATF button's in the selection blue's
        - [ ] the built window beside the draft, with the batch release build
  - [ ] 0.0.2-paneshift (the maintainer's request, 2026-11-17): every screen right of the
    player list 8 points left, 4 after the list's bar (as the bar stands 4 after the list's
    frame; 14 after the frame with no bar) and 16 from the window's right edge, where 12/22
    against 8 made the left look much wider -> verify: the built window beside the draft on
    every screen
    - [x] the draft 2026-11-17 (lead): `.master` gap 8, the pane's right padding 12, the
      Squad header's gap 8 so its tabs stay put; measured: every screen's frames 4 left,
      their widths kept. Then (the maintainer: Firefox's bar made the gap 29) the pane draws
      the list's 6-point bar (`vScrollBar`, shared) in its right margin, and the harness
      drops the window's scroll-bar strip for a view drawing its own bars (`own-bars`,
      `#win.nostrip`); the Squad screen keeps the strip. Measured in Chromium and Firefox:
      window 1280, gap 12, the bar 4 after the frames. Then (the maintainer: 4 more, so the
      list's bar has 4 on each side) `.master` gap 4, the pane's padding 16, Squad's gap 4,
      the pane's bar 4 after the frames; measured: frames 323 to 1264, tabs at 323 on every
      screen. Then (the maintainer) the frames' tops on the list's frame: the screens and the
      line above them 1.5 lower, the tabs row 0.75 (viewTitle's margins, Squad's alike);
      measured: frames and list at 71, the line at 58, the tabs at 34.75 on every screen
    - [x] the frames' tops on the list's (71), the line at 59, the tabs at 34.75 (the
      maintainer's, 2026-11-17; drafts to `a083b48c`); the draft approved by the maintainer
      2026-11-17
    - [x] the plan (`save_editor.md` "Editing UI" and "The player view") and DECISIONS
    - [x] the build 2026-11-17, with 0.0.2-keepsel's and 0.0.2-posheight's (SWE-2, one
      rework; `aeed1e34`, merge `541f88a6`; the lead's rerun 1063 + 57, clippy, fmt): its
      contradiction found the draft's Gameplan 1 past the pane (the lead: 8 under the
      fields, `58cb2b94`); r1 set the 8 and measured every Tactics block on the draft's
      within 0.5 (the first run's "2 taller" was its own arithmetic). For the look: under
      DBC7 the build's Pitch ends at 700 and List at 725, the draft's 703 and 726 (Ability
      stats' and the positions' own heights, before this step)
    - [x] the pipeline on `541f88a6` 2026-11-17: passed, with the Linux gates
    - [x] the changelog 2026-11-17: keepsel's line under Other stuff; the margins and the
      positions height refine lines already there (the maintainer's own pass runs on branch
      `docs/changelog`, worktree `4cc-studio-temp/changelog`)
  - [ ] 0.0.2-keepsel (the maintainer's ruling, 2026-11-17): picking in the team dropdown
    the team the selection is already on keeps the selection (a player stays selected)
    -> verify: a test per case (his team keeps him, another team selects its row)
    - [x] the draft (`teamSelector`, `a083b48c`), approved by the maintainer
    - [x] the plan (`save_editor.md`, "Editing UI", picking a team) and DECISIONS
    - [x] the build 2026-11-17, with 0.0.2-paneshift's (`541f88a6`)
  - [ ] 0.0.2-geninfo (the maintainer's request, 2026-11-17): General info (Name, Shirt
    name, Shirt number | Age, Nation as an `ID - NAME` dropdown) and Main stats in place of
    Other stats (Captain in its title's row, Height | Weight, Injury Resistance | Form, Weak
    Foot: Usage | Accuracy, the sides, Registered position, Playing style), the panels'
    widths unchanged -> verify: the built window beside the draft; the nation lists' test
    - [x] the draft, evaluated on `eval/geninfo` and approved for 0.0.2 by the maintainer;
      merged; the nations then taken from the games' own `Country.bin` per version (lead,
      `.tmp/lead/nations/`: `unwesys.py`, `table.py`, the seven `pes<NN>.tsv`)
    - [x] the plan ("The player view") and DECISIONS
    - [x] the nation lists (lead): `scripts/derive/derive_nations.py G:/Games` writes
      `crates/tools/save_editor/data/nations.tsv` (220 IDs; 189, 191, 220, then 214 a
      version)
    - [x] the build (SWE-2 on `sk/geninfo`, worktree `4cc-studio-temp/geninfo2`, from
      `73641390`; brief `.tmp/brief_geninfo.md`): the two panels as the draft's
      `generalPanel`, the nation combo from `nations.tsv` (loaded once, not a frame's work;
      the open list scrolled to the held nation; `ID - ?` for an ID the version lacks), a
      test holding the fixture saves' nation IDs to their lists, help 03; then the
      changelog line (under Useful). Built 2026-11-17 (SWE-2, 73 min; `388e5fdf`, merge
      `5023e59a`; the lead's rerun 1070 + 57, pes_savefile 433, clippy, fmt; its pipeline
      passed, with the Linux gates): the fixture saves carry one ID
      their version lacks (player 75114, nation 23, on PES 2015 and 2016), so the test
      pins those two, the case `ID - ?` exists for
    - [x] slice 2 2026-11-17 (SWE-2, one rework: the entries' texts cached at load, the
      maintainer's; `1804f30e`; the lead's rerun 1073 + 57, clippy, fmt): `view/terms.rs` words a nation change as the
      combo does (`135 - USA`; today numbers, against its own rule "its old and new values
      as that view shows them": the changes list, the close prompt, the Comparator), and
      typed digits pick a nation while the list is open (plan and DECISIONS 2026-11-17);
      its pipeline passed, with the Linux gates
    - [ ] the review: a SWE-2 loop over both slices, then one paid round (Astra's). Round 1
      2026-11-17 at `1804f30e`, five parts (`.tmp/0_0_2/geninfo_rev/`): 15 accepted, among
      them a typed `2` unreachable while an unlisted nation is held, two rows selected on a
      typed pick's frame, test gaps; the lead's share done (the draft's Squad table grouped
      under Main stats, SE-GUI-95, `gui.md`); the rest by SWE-2 (19 min, landed first time;
      `527cfcf2`, merge `d2eadc87`; the lead's rerun 1077 + 57, wheel 19, clippy, fmt).
      Round 2 over the fixes (`.tmp/0_0_2/geninfo_rev2/`): none accepted, which ends the
      loop; the pipeline on `d2eadc87` passed, with the Linux gates. Astra's round
      2026-11-20 over `73641390..be99921c` (rulings "geninfo A1"): 4 accepted, which ends
      its loop. The plan's two (SE-GUI-106, the nationality's 16 bits) are done; the code's
      three go to the Nation list step (status list): Enter after Down and typed digits
      picks the focused row, not the typed one; no test clicks a non-captain's Captain
      radio; one nation lookup a draw, not two. Their SWE-2 loop runs with that step's
      review
    - [x] the 4cc patch's own nation table (different on PES 2015 to 2017) is not used: the
      base game's lists stand (the maintainer, 2026-11-17; plan and DECISIONS)
  - [x] 0.0.2-lightfill 2026-11-17 (the maintainer's change; the lead): the light theme's
    control fills 8 lighter, 208, 194 and 215 (plan `core/gui.md`, DECISIONS 2026-11-17);
    gates studio_core 552, save_editor 1077 + 57, ruleset_editor 174 + 13, clippy, fmt; the
    release build reads 208 on a button, a dropdown and a checkbox; the pipeline on
    `daa6c926` passed, with the Linux gates
  - [ ] 0.0.2-posheight (the maintainer's change, 2026-11-17): the playable positions grid
    takes its own layout's height, so Pitch and Left leave the panel shorter than List
    (under DBC7 the screen ends on Ability stats' frame, 703 against List's 726 in the
    draft) -> verify: SE-GUI-85's DBC7 clause; the built window beside the draft
    - [x] the draft (`#pos-grid` loses its `min-height`), the plan and DECISIONS
    - [x] the build 2026-11-17, with 0.0.2-paneshift's (`541f88a6`; `GRID_HEIGHT` gone)
  - [x] 0.0.2-taskbuild 2026-11-17: the tasks page names the build its cards run on -> verify: the next
    release build (the Report a problem look's) copied to `4cc-studio-temp/tasks_build/`,
    the page's intro naming that path and the commit it was built from; refreshed whenever
    a card is added from a later commit (RUNBOOK "Looks owed have one home each")
  - [ ] 0.0.2-lookfix (the lead's look on the release build of `1804f30e`, 2026-11-17): the
    player screen beside its draft, dark: every frame edge equal under the default ruleset,
    General info and Main stats within 1, Gameplan's frames equal, DBC7's Pitch ending on
    Ability stats' frame above List's; light looked at (no draft). Two mismatches, both the
    build's -> verify: the built window beside the draft again
    - the status bar's left and middle slots stand at the bar's top, where the draft centres
      every slot (`v0.0.1 pre-alpha` 2.9 high on every screen)
    - Ability stats drops the draft's 3 of cell padding under its last row, so under DBC7 the
      columns end at 700, the draft's 703
    - [x] the fix 2026-11-17 (SWE-2, 22 min, landed first time; `254262b2`, merge `333ec0cb`;
      the lead's rerun: status bar 20, save_editor 1074 + 57, clippy, fmt): the left and
      middle slots `horizontal_centered`; Ability stats' frame pads 3 under its last row
    - [x] the built window beside the draft again 2026-11-17 (release build of `be99921c`): the
      version label centred in its bar, DBC7's Pitch ending at the draft's 703; the card
      `look-stats-screen` on the tasks page, the build in `tasks_build/`
    - Not a mismatch: the quick actions stand 23 lower than the draft's, which also draws
      0.0.2-similar's button, built after 0.0.2. Not checked in the window: typed digits in
      the Nation list (the capture tool's posted keys type no text; the headless tests hold
      them)
  - [x] 0.0.2-shirtno the Team TOML player key `number` is `shirt_number` (`fb42b800`, merge
    `5e4cb83a`): an error naming `players.03.number` read as the player's ID; a 0.0.1 file
    holding `number` is refused as any unknown key, and the changelog's Important line says so
  - [x] 0.0.2-pgframe a held PgDn flickered the selected row, the list's scroll landing a frame
    after the selection (`35902abc`, merge `f4c1d2db`): the list gives its scroll area the
    reveal's offset before layout (egui lays the area out from its stored offset first);
    SE-GUI-103's same-frame clauses tested on the key's own frame. Built list checked at
    `9d536eb4` (the draft has no page keys), card `test-held-pgdn`: the maintainer's try 2026-11-17 steady
  - [x] 0.0.2-promptx the close prompt's table gets the toolbar list's X column, its last
    row's X letting the close or open go on (`55f398a9`, merge `29299fe3`)
  - [x] 0.0.2-popwidth the toolbar's changes list is as wide as its widest row up to the
    window less 8 points a side, growing left of the label (`55f398a9`, merge `29299fe3`,
    SE-GUI-43's width clauses tested): tried by the maintainer in the built window,
    2026-11-15, a long renamed player's row growing the list left past its label
  - [ ] 0.0.2-revdebt the reviews owed by behavior changes no reviewer read (DECISIONS
    2026-11-15 "A change to behavior is reviewed at its tier, however small"; audit of the
    closed 0.0.2 items against `.tmp/duck_rulings.md`). One review per surface, each SWE-2's
    loop then one Carbon round (tier 2), or the three loops (tier 1), in this order:
    - [x] list and keys (tier 2): `d700b3e5`, `35902abc`, `e0ebd784`, `96aef711`, `457f30c8`.
      SWE-2's loop (2 of 4 accepted) and Carbon's seven rounds (9, 13, 6, 7, 5, 5 and 4
      accepted, "C-list r1" to "r7"), each reworked: a selection moved, kept or picked
      under a filter keeps its row on screen; the loop ended with round 7's rework (merge
      `4fff9ae9`)
    - [x] notices and files (tier 2): `bba7eee1`, `7ac5df69`, `30b1109c`. SWE-2's loop (12 then 1
      accepted) and Carbon's three rounds (15, 7 and 6 accepted, "C-notices r1" to "r3"), each
      reworked; the loop ended with round 3's rework (merge `93f945ee`)
    - [ ] screens and layout (tier 2): `923607d9` (pagetoggle, teamdrop), `2ef1bfe4`
      (poslayout), `5f82ef3f` (sideopen), `887e2ae2` (dlgroom), `40ce82da` (namelight),
      `b13767aa` (picsettings), `be3913bf` (picwidth), `c20e6b29` (tplclean, teamscroll)
      - [x] SWE-2's loop over parts A to C ("S-scr", "S-scrc"); part C's last fixes (a team
        row's name codes, the range run's settings box) merged (`08b518ba`)
      - [ ] one Carbon round, after 0.0.2
    - [ ] the changes list and the close prompt (tier 2): `a6bba169` (changesperf),
      `55f398a9` (promptx)
    - [ ] interchange and export settings (tier 1): `fb42b800` (shirtno), `7b2e9ea2`,
      `3667be9b`, `b222d710` (presentation)
    - [ ] the Export upgrader (tier 1): `8ac5658c` (nomodels), `6fed2e3e` (cli)
    - [ ] the Export upgrader's poc fixes (tier 1): `2b028e34`'s `.dds` beside a `.ftex`
      (poc4; its pairing by name was read in S-poc6c r1), `975e68a7` (poc9), `6268280c`
      (poc10, the teams list), `14241e1d` (poc11: its SWE-2 and Carbon loops; Astra's round is
      `.tmp/0_0_2/poc11/rulings_poc11.md`). poc1, poc2, poc5 and poc7 were reviewed (S-poc12,
      A-poc12, S-poc57u, A-poc57u, S-poc7, A-poc7mc)
  - [ ] 0.0.2-wheelside sliders, toggles and row selectors move right on wheel down and a
    closed combo to the item below, whatever the setting, now Invert number scrolling
    (`invert_number_scrolling`), which turns number boxes only (the maintainer, 2026-11-15;
    DECISIONS 2026-11-15). Landed (SWE-2, `bdb78173`, merge `4bc6bd55`): ST-WHEEL-05 and 06
    red first; a preset's wheel step writes no undo entry, which ST-WHEEL-05 now says
    - [ ] its review (tier 2): SWE-2's loop ended (S-wheel r1, 2 accepted); one Carbon round
      is due
  - [x] 0.0.2-recents the Save editor keeps its last 10 saves opened or saved between runs
    (`recent_files`, each with its version) and lists them under Recent on the welcome panel
    and in the File menu, each `[PES 2021] backups\EDIT00000000 - VGL26` (P58, the
    maintainer, 2026-11-15; plan and DECISIONS edited) -> verify: SE-GUI-26 and SE-GUI-90 red
    first; a start with the setting lists the earlier run's saves; a deleted one is dropped.
    With it, the File menu's new layout (the maintainer, 2026-11-15; DECISIONS 2026-11-15
    "the File menu: the picker and the writes first"): Open…, Save, Save as… with
    Ctrl+Shift+S, the headings Open from Documents and Recent files, Close save with Ctrl+W,
    Exit with Ctrl+Q (the shell's key); the welcome panel in the menu's order. Draft and
    plan edited (SE-GUI-26, 90, 105; ST-RUN-05). Landed (SWE-2, `10a66ec0`, merge
    `9f2b8bb0`), with two lead fixes: whether each recent save exists is asked once per look
    of the menu or panel, not every frame (`80acbb1e`), and the bundled settings file names
    `recent_files` (`b9686f0b`)
    - [x] the built window beside the draft, 2026-11-16: it matches, but for the welcome
      panel's gap above each heading, about 4 to 5 points tighter than the draft's
    - [ ] its review (tier 2): SWE-2's round 1 accepted 6 ("S-recents r1"); the rework
      landed (SWE-2, merge `6680c856`); SWE-2's round 2 accepted 4 ("S-recents r2"), which
      ends the SWE-2 loop: its rework landed (SWE-2, merge `2923f863`, with Choose file's
      tooltip from 0.0.2-answers)
      - [x] Carbon's round 1, 2026-11-16 (at `d43550fe`): 12 accepted, one in part
        ("C-recents r1"): opening a save rewrote `settings.toml` without its comments, Ctrl+Q
        left an open menu over the prompt, a long recent entry wrapped once the panel
        scrolled; five test gaps, two citations, the changelog, help 02 and stale docs
      - [x] the rework's part A (SWE-2, merge `9ee8e180`): `studio_core`'s settings edit
        keeps the comment above a key whose item changes kind; a held close closes popups
        (ST-RUN-05 widened)
      - [x] part B, the rest (SWE-2, merge `1db0dbe5`): the welcome panel's entries never
        wrap, the prompt closes the changes list and the Tactics popover
      - [x] Carbon's round 2, 2026-11-16 (at `1db0dbe5`): 9 accepted, two in part
        ("C-recents r2"): the File menu cut off in a short window (now scrolls: plan, draft,
        DECISIONS), a key the settings save inserts lands after the last section, five tests
        that pass on wrong code, a stale plan line and mutants exclusion (lead, `0ac94593`)
      - [x] the rework: A2, the settings save (SWE-2, merge `dbcc5358`); B2, the Save editor
        (SWE-2, merge `3ae96fe5`)
      - [x] Carbon's round 3, 2026-11-16 (at `3ae96fe5`): 8 accepted, one in part
        ("C-recents r3"): the scrolled File menu wraps its widest entry, an inserted
        `[save-editor]` writes its recent files above its header, four tests that pass on
        wrong code, SE-GUI-26 at a size that never overflows (lead, `b2f3ecc9`)
      - [x] the rework: A3, the settings save (SWE-2, merge `e5889d60`); B3, the Save editor
        (SWE-2, merge `9a607575`)
      - [x] Carbon's round 4, 2026-11-16 (at `9a607575`): 6 accepted, none of reach (a)
        ("C-recents r4"), which ends the loop: four tests that pass on wrong code, two width
        caps that cap nothing, two docstrings, the plan's 1366 × 768 window height (lead,
        `5dadddeb`)
      - [x] the rework C (SWE-2, merge `82a86c32`)
      - [x] the built window at 1280 × 691 with thirteen saves found and ten recent,
        2026-11-16: the File menu stands at its full height 1.5 s after the click with no
        pointer move (headless, the popup grows over four frames; the real window runs them
        unasked), its middle scrolls, and no entry wraps under the bar
  - [ ] 0.0.2-answers the maintainer's answers of 2026-11-16 that change the build (plans and
    DECISIONS edited that day):
    - [x] code, in two slices -> verify: each a test red first. SWE-2 (merge `498ef8e4`):
      the lit area, the manager id, the rail, Substitution, the Gameplan's gaps. Opus (merge
      `9c07f067`): the Physique box, the indent, `Star rating` and its key, the Kit slots'
      widths (51 points, the draft's too):
      - a held starter rated A or B nowhere darkens the whole pitch; an empty slot or no
        ratings still darkens nothing (`team_widgets` `pitch/lit_area.rs`)
      - a Team TOML import writes a `manager_id` equal to the file's team id as the target's
        id, any other as it is (`pes_savefile` "Team TOML")
      - the Kit slots dialog's boxes one width, six digits wide (`view/team.rs` `kit_slots`)
      - the Ruleset editor's rail rows 24 apart (3 points of padding)
      - the Appearance page's Physique box as wide as the draft's (Motion 24 points right),
        its labels 6 points in from its title, and the Colors squares 2 points apart
      - every box's content on the Stats and Appearance screens 6 points in from its title,
        as the draft draws it (`tools/save_editor.js`; the maintainer agreed 2026-11-16)
      - the Presentation group's Star labelled `Star rating` (`appearance/fields.rs`, help
        04, the tests that name it), and its key in `[appearance.presentation]` renamed
        `star_rating` in `settings.toml` and the Team TOML alike (`settings_toml/keys.rs`,
        the tests and the `aatf` sample that spell it, the `[Unreleased]` line naming the
        table); the Team TOML's old place (`stats.star`, `stats.playing_attitude`) no
        longer read (`MOVED_TO_PRESENTATION` and its tests go), with an `### Important`
        changelog line saying how a tester recovers. The layout slice was briefed to keep the
        old place: its review sends this as a rework
      - the Gameplan screen's panels 8 points apart, Automatic settings ending level with
        the lineup lists' bottom (2 points shorter)
      - Substitution offers Very early on PES 15 and 16 too (`tactics/mod.rs`
        `substitution_choices`, help 08, the two comments)
      - [x] Choose file's tooltip reads "starting in the folder of the last opened save":
        landed with the recents round 2 rework (merge `2923f863`)
    - [x] the built window beside the drafts: the Stats indent, Appearance with Motion's 24
      points less room, the Gameplan's 8-point gaps, Kit slots at 51. Looked at (lead,
      2026-11-16, the release build of `5e086fbe`): the indent, Motion's place, the 8-point
      gaps, Automatic settings level with the lists and the boxes' one width match the draft.
      - [x] five differences fixed (SWE-2, merge `a34bfa97`): Kit slots' label columns no
        longer 51 wide, the Gameplan unscrolled at the default window, Colors 230 wide, the
        Motion, Presentation and Copy from ID boxes 52, the title row's line at 56.5 (the
        draft's 57). Rechecked (lead, 2026-11-17, the release build of `a9ec4919`, captures
        in `.tmp/lead/ans2/`): each within 1 point of the draft
      - [x] two more differences the recheck met, each to a fix:
        - Kit slots: each label and its box in two grid columns, 8 apart, where the draft
          has them in one cell a space apart (3): every box 5 right of the draft's. Fixed
          (SWE-2, `4017c877`): one cell each, `SPACE_GAP` apart. Looked at (lead,
          2026-11-17, the release build of `97cc9757`): each box 3 after its label, the
          columns within 1 point of the draft's. Left over: the whole grid stands about 4
          points left of and above the draft's, since the draft's `table.grid` pads its
          cells 4 left and 3 above where egui's Grid has no outer margin: left as is, the
          dialog redesigned after 0.1.0 (16.k)
        - the Stats screen: its sections 9 under the title row's line, the draft's 12, so
          the screen stands 4 to 5.5 higher than the draft once the line moved up. Fixed
          (SWE-2, merge `f8e4d661`; it takes in 0.0.2-gaps' Player screen item), looked at
          in the release build of `f8e4d661`: headings 1 higher than the draft's (the line
          at 56.5 against 57, and the text's pixel snapping), each first row within 0.5 of
          the draft's under its heading. The positions grid stood 2.5 higher (1.5 nearer
          its heading): the draft follows the build (the maintainer, DECISIONS 2026-11-17),
          the screen now within 1 point everywhere (Gameplan rechecked too). The layout
          tests still cite the old draft's numbers in their comments (the toggle's 22.5,
          the grid's 63.7 under its title, `view/tests/abilities/layout.rs`); their values
          pin the build, which did not move, though headless they measure the grid 1.3
          lower than the real window does: respell when next touched
    - [x] the drafts (the lead), each captured and critiqued: Kit slots shows `Bound team
      ID` as the id in boxes of one width (72 points, six digits); Randomize greyed whole;
      the three texts of DECISIONS 2026-11-16 "the drafts take three texts"; `Star rating`;
      the Gameplan screen's 8-point gaps
    - [x] in-game, PES 2017, 2026-11-17 (SWE-2, `.tmp/0_0_2/ingame/coach17/findings.md`):
      two teams naming one coach record show no fault, but the first lines up with the
      second's starting eleven; in the savefile plan's "manager id" paragraph
    - [ ] PES 2019's playing attitude (the maintainer: not in Edit mode on 2019 or 2021, a
      hidden stat; star ratings neither): look for it in
      the PES 2019 save folder's `EDIT00000000 - defaultdb` (Documents, `KONAMI\PRO
      EVOLUTION SOCCER 2019\<account folder>\save`), a default-database save, against the same players' PES 2020 values -> verify: a field
      whose values match theirs, then the editor shows it on 2019; none found, the matter
      is dropped
  - [x] 0.0.2-tacgap the Tactics grid's two column gaps were 10 and 8 (the draft's
    `column-gap: 10px`, its pitch's border overflowing a 320 track): 6 each, as between every
    pair of panels, the pitch's track 322 (the maintainer, 2026-11-15; draft and plan edited)
    -> verify: a test measures both gaps from the drawn frames, red first (10 and 8 before);
    landed (SWE-2, merge `cb074624`); the pitch's turf corners rounded with it (0.0.2-pitchround,
    merge `b700d3fa`). Built window measured at `b700d3fa` (both gaps 6), card
    `look-tactics-gaps`: the gaps fine (the maintainer, 2026-11-17); the grey ring inside
    the rounded corners is to take the turf's green, after 0.0.2 (0.1-pitchring)
  - [x] 0.0.2-picwidth (`be3913bf`, merge `5dfad4e2`) the pictures dialog kept its width only
    for some folder paths: egui rounds a wrap's width to a whole point, so a line landing in
    the fraction reported wider than the pinned width; the run's labels now wrap at its floor,
    a unit test sweeping line lengths at three fractional widths
  - [x] 0.0.2-teamfill (2026-11-15, merge `457f30c8`) the player list's team rows take the
    draft's `#202020`: the palette's `team_row_fill`, mid grey at 48 of 255, one value for both
    themes (grey 231 on the light list); the built list beside the draft, both themes, sampled
    at `#202020` and grey 231 (`.tmp/0_0_2/teamfill/pair.png`)
  - [x] 0.0.2-nostretch a larger window grows or moves no panel but the named lists
    (`plans/core/gui.md` "Shell layout", the paragraph "A window larger than the default";
    DECISIONS 2026-11-14 "no panel stretches unless it is allowed to") -> verify: per view, a
    test drawing it at 1280 and at 1920 wide, every panel that cannot scroll at the default size the same size,
    moved right by half the extra width;
    the drafts and the built window at the whole monitor
    - [x] the census (2026-11-14, SWE-2): `.tmp/stretch/census_findings.md`
    - [x] the drafts (2026-11-14, lead): `--calib-w` (1208, the view's width at the default
      window) caps each view, centred; the Squad table, the Files look, the Compiler's grid
      (height), the Ruleset editor's rail and shown preview and the player list take the room;
      measured at default (unchanged) and at 1920 x 1080 with
      `.tmp/stretch/drafts/measure.py`, captures `.tmp/stretch/drafts/*_monitor.png`
    - [x] a slice per tool (after 0.0.2: DECISIONS 2026-11-16)
      - [x] the Save editor: merged `b0703afa` (2026-11-21, SWE-2, one rework), tests
        `view/tests/stretch.rs`; seen in the release build at 1280 and maximized beside the
        drafts (Stats, Gameplan, Live AATF's dock spanning the pane); SWE-2 round S1w's
        fixes `cbb13f6a`. The Squad screen takes its rule when it is built
      - [x] the Ruleset editor: merged `172e302a` (2026-11-21, SWE-2, two reworks), tests
        `view/tests/stretch.rs`, the default pane's width one `studio_core` constant
        (DECISIONS 2026-11-21); seen in the release build at 1280 and maximized beside the
        draft, preview hidden and shown (the draft's preview fixed to fit its 100 columns);
        SWE-2 round S1re's fixes in the merge
      - [x] the Compiler and the Export upgrader: nothing to slice (2026-11-21): both windows
        are placeholders (a settings list and a Compile button; one line of text), so step 8.10 gives each
        the rule as it builds them
  - [x] 0.0.2-lib the library rerun against checkpoint `p11`, 2026-11-13: checkpoint `002`
    (422 clean inputs; `.tmp/library_parity/checkpoints/diff_p11_002.txt`), every change
    traced to a commit since `3c512628`: VGL27's team IDs (`6268280c`), the short Common
    forms in an `.fmdl` (`a2b948c6`), `texture_not_div4` gone (`33e5d5a1`), and two
    upgrader rules (`e6c672e4`). The respelled `.fmdl` keeps the long Common path as a
    string no texture names (checked 2026-11-14; the `p11` file holds one such string too)
  - [ ] 0.0.2-upd Update now (`plans/core/distribution.md` "Self-update" steps 3, 4 and 6;
    DECISIONS "Update now waits for 0.0.2", "Update now's dialog: what the plan left open"),
    postponed from 0.0.1's f1g9 → verify: ST-UPD-03, 05 and 06 headless, ST-UPD-04 by hand
    - [x] slice 1, 2026-11-11 (`b6954512`, Opus): the updater's core, `updater::install`
      (download, SHA-256, unpack, the swap with its undo)
    - [x] slice 2a, 2026-11-11 (`7e37bb5c`, Opus): the dialog's stages, Update now, the
      download's progress and Cancel, `Update failed`, `Update ready` (ST-UPD-03)
    - [x] slice 2b, 2026-11-12 (`62b92662`, Opus): `Update ready` on the status bar, Restart
      now, `UTW_RELEASES_URL` (ST-UPD-05); the tests for slice 1's five mutation gaps
    - [x] the dialogs and a real restart looked at in the built exe, 2026-11-12, against a
      releases list served from this PC over plain http (`UTW_RELEASES_URL`): every stage
      drawn (the offer with a release's real notes, the download, `Update failed` on a
      checksum that does not match and on a program another window replaced, Cancel,
      `Update ready`, Later and the next start, What's new and the help's Updates chapter).
      The restarted program takes log slot 2 (`utw.2.log`) while the old one is still
      closing, and slot 1 again at the next start alone; the swap leaves no temp folder
      and keeps `old/UTW.exe`. Found and fixed (`a19cc7b5`): the offer back after a Cancel
      or a failure was wrapped to the download's narrower dialog. Captures:
      `4cc-studio-temp/st-upd-04{,b,c}/shot_*.png`; the scripts: `.tmp/0_0_2/upd/rc/`
    - [x] slice 3, 2026-11-12 (`d617bf3a`, Opus): the `Updated to` notice
      (`last_run_version`), the help's Updates and What's new chapters (ST-UPD-06), the
      offer's tooltip naming the app and the version
    - [x] review round 1 (tier 1, SWE-2), 2026-11-12 (`caf88b0f`, Opus): 23 of 43 concerns
      accepted: Update now refused when another window replaced the program, Cancel read
      once more before the swap and disabled once clicked, a check interval of 0 read as a
      minute, the name lookup's timeout, and the endings and dialog moves no test reached
    - [x] review round 2 (SWE-2), 2026-11-12 (`314e2551`, Opus): 7 of 12 concerns accepted:
      the program's stamp compared again before the swap (a second window clicking Update
      now during the first one's download), each field of the stamp and the "old files not
      put back" ending tested, a member's file inside a folder the bundle ships
    - [x] review round 3 (SWE-2), 2026-11-12: one concern, rejected, which ends SWE-2's loop
    - [x] Astra's round, 2026-11-12 (`deafb774`, the lead), ahead of Carbon's loop: 3 of 4
      concerns accepted, which ends Astra's loop: a Cancel over a stalled connection brings
      the offer back when the wait times out, the help's Restart now says the restart is
      dropped whenever a tool asks about unsaved work, and a test reads the command line's
      notice after the command's own lines (ST-CLI-05)
    - [x] SWE-2's round over Astra's fixes, 2026-11-12: 2 of 4 concerns accepted, both in
      the new tests (the notice test read the machine's own settings; no test kept a
      failure a failure after Cancel), which ends the subloop
    - [x] Carbon's round 1, 2026-11-12 (`a1b233ea`, Opus; merge
      `067f5222`): 7 of 11 concerns accepted: Restart now started the new program before
      the closing one released its lock, so it opened as a second instance (seen in the
      three manual runs' `utw.2.lock`); a succeeded update whose temp folder could not be
      deleted refused every later one; Cancel read before each request; the offer tests
      survive the version bump of the release cut; ST-CLI-05's stderr half asserted
      (DECISIONS 2026-11-12 "An update that succeeded marks its leftovers")
    - [x] the SWE-2 subloop over `a1b233ea`, 2026-11-12 (`96757ebb`, SWE-2): 4 of 12
      concerns accepted, all tests that passed on wrong code (a kept file below the
      backup's top level, no mark after a failed update, a version that is not the
      build's, a cancel set before the call), which ends SWE-2's loop
    - [x] Carbon's round 2, 2026-11-15 (at `2f9b9c44`): 8 of 8 concerns accepted: the bar
      kept `Update available` on an idle window after a hidden install ended; a failed
      Restart now was only logged, past the log's closing line, so the next start reported
      a crash; `skipped_version` untested through the window's check and a tool command;
      Escape on `Update failed` untested; two stale doc comments; the lead's text: the
      settings file's comment, the help's Restart now sentence, the changelog's launchers
      (`4705095d`)
    - [x] the rework (SWE-2, 2026-11-15; merge `6d5a9ab6`)
    - [x] Carbon's round 3, 2026-11-15 (at `766ccf6c`): 7 of 7 accepted: an idle window
      never wakes for its next check or retry (the drain frame schedules nothing); four
      tests that pass on wrong code; the help offered deleting the only copies of the old
      files after a failed restore (`ef105c80`, the lead)
    - [x] the rework (SWE-2, merge `eeb4fa6f`), then Carbon's round 4 (6 of 6 accepted: a
      click on the bar's update entry dismissed an unrelated notice; four tests that passed
      on wrong code) and its rework (merge `8b40f887`)
    - [x] Carbon's round 5, 2026-11-15 (at `8b40f887`): 5 of 5 accepted: no test sees the
      workers stop waking an idle window; four items wider than their users; two stale
      docs; the help names the offer's window "Details" and puts Cancel on the bar
    - [x] the rework (SWE-2 and the lead's help text, merge `88b24e95`)
    - [x] Carbon's round 6, 2026-11-15 (at `88b24e95`): no concerns, which ends Carbon's
      loop. Astra rerunning round 5's brief (the maintainer's comparison) found two
      Carbon had not: the command line's notice pointing at an offer a reopened window
      lacks, and a test racing its worker on a 300 ms sleep ("A-upd r5x")
    - [x] every start checks and the open window rechecks every 5 minutes, the two keys
      gone (merge `ff033e52`; the spec's tables and the changelog's Important line after
      it). No test or script that starts the real program reaches GitHub (`1ae7e171`)
    - the settings menu's rollback button is not a step: nobody asked for it, and it waits
      for a ruling as `maintainer/proposals.html` P51
    - [x] ST-UPD-04 by hand, on Windows and on Linux. Windows 2026-11-12: the bundle of
      `0.0.2-rc.1` updated itself to `0.0.2-rc.2` and reopened on `Updated to v0.0.2-rc.2
      pre-alpha`, the settings, a file inside `exports/` and a root log file as they were
      (both bundles built by `just release` on the throwaway branch `test/upd-rc`, worktree
      `4cc-studio-temp/rc`, never merged or pushed).
      manual: checked 2026-11-12 by the maintainer on Linux, in a virtual machine: the
      update passed. It surfaced two things: the Reset window button did nothing on the
      machine's 1280 x 800 monitor, where the fit asks for more than the desktop gives
      a window (fixed the same day: the button goes after a click the window did not
      follow, and is not drawn at the minimum a smaller monitor holds the window at;
      not seen again on that machine yet),
      and the update notice's tooltip, reworded. Its kit,
      `4cc-studio-temp/st-upd-04-linux/` (README, the two bundles built on the VPS by
      `just remote just release <version>` from the same branch with main's fixed release
      recipe copied in, a releases list served from the machine's own 127.0.0.1): the
      layout and server scripts were tried on this PC; its README also says how to
      serve the folder to the machine from the host
  - [x] 0.0.2-tls 2026-11-12: the update check's TLS keeps `ring`, as the first listed
    exception to "the shipped build is pure Rust by default" (DECISIONS 2026-11-12, the
    lead's ruling for the maintainer to reverse; measurements by an Opus sidekick on a
    bench worktree, `.tmp/0_0_2/tls/out/report.md`): `rustls-rustcrypto` is a pre-release
    its readme bars from production, `rustls-graviola` panics on a processor without AVX2
    and ADX, the system's TLS means OpenSSL on Linux. `CONTRIBUTING.md` "Dependencies"
    states the rule, and `just deps-check` runs its gate (`scripts/gates/c_crates.py`,
    seen red with `ring` unlisted). Not chosen and open to the maintainer: SChannel on
    Windows alone, `ring` kept on Linux
  - [x] 0.0.2-cmp 2026-11-12 (`5412b447`): the comparator's field rows in three columns,
    Item, Old value and New value, under one head row (SE-GUI-13)
  - [x] 0.0.2-drag 2026-11-12 (`5412b447`): the player list's dragged row floats under the
    pointer, its grab point kept, its place left blank (SE-GUI-69)
    - [x] review rounds over both (tier 2). SWE-2 S-se1 r1, 2026-11-12 (two parts): 4 of
      10 concerns accepted (`a6174e84`, Opus; merge `78212109`): the New value cut with an
      ellipsis as the other two columns are, and three tests that passed on wrong code
      (the cut's width bounded from below, the whole dragged row watched, the float gone
      after the release); its loop ended. One paid round is owed (Carbon)
      - [x] Carbon's round 1, 2026-11-15 (at `2f9b9c44`): 9 of 10 concerns accepted: a
        Comparator panel dragged narrow cut its values with no ellipsis; a held row slid
        away from the pointer and vanished while the wheel scrolled the list; Esc's cancel
        of a drop untested (a test first); two tests that could not fail; the lead's text:
        the plan's drag and Comparator paragraphs (`10a7b2d3`)
      - [x] the rework merged (`9e757880`); due: a SWE-2 loop over it, then Carbon's round 2
        (round 1 had two of reach (a)). SWE-2 round "S-cmp c1", 2026-11-23: 6 accepted, one
        a group member's float drawn unselected; its fixes, with S-sel c1's, merged
        `044955c1` (SWE-2). Round c2 over them found nothing, which ends the SWE-2 loop
      - [x] Carbon's round 2, 2026-11-23 (at `bb2ccfb4`, rulings "C-cmp r2"): 9 accepted. Its
        fixes, slice C1 (SWE-2), merged `1774139b`: the float gone on the release frame, its
        name cut where the row's is, the Comparator's narrowest width tested against where its
        last heading ends.
        Its one concern of reach (a), a held row's id passed to another row while the wheel
        scrolled, does not happen (egui's `show_rows` keeps the ids; rulings "C1 review"), so
        the round holds none and the loop over the drag and the Comparator ends
  - [ ] 0.0.2-bar the toolbar as a menu bar (the maintainer, 2026-11-07 and 2026-11-12): the
    Ruleset editor draft's look, unframed menus on a band edge to edge, on the Save editor
    and the Ruleset editor; in the Save editor `File` (the opens, then Save and Save as) and
    `Edit` (Undo, Redo) take the buttons' place, and with an event logo drawn the band ends
    as far left of it as the logo stands from the window's edge (`plans/save_editor.md`
    "The toolbar", "The event logo")
    - [x] 2026-11-12: the Save editor's draft and plan, copied by hand from the branch
      `ui/save-editor-polish` (cut afterwards), the band's stop corrected for a window
      drawn scaled down; the Ruleset editor's draft already has the look
    - [x] the two apps, 2026-11-12 (`35224d61`, Opus; tier 2): `studio_core`'s `toolbar`
      draws the menu bar's style and `toolbar_framed` keeps a control framed; SE-GUI-03, 04,
      26, 43 and 44 restated and their tests re-aimed at the menus. The row is one line
      that never wraps and the logo is always drawn (DECISIONS 2026-11-12); a view's title
      is measured from the band's line, and everything under the bar stands 1 point higher
    - [x] the look in the built window, both tools, both themes: checked 2026-11-15 at
      `4b9f2258`; the maintainer's look 2026-11-17: fine, the three menus greyed with no save
      open as built (the draft follows since)
    - [x] the Ruleset editor's start page draws no separator after Randomize (merge
      `c20e6b29`)
    - [x] its SWE-2 loop, 2026-11-12 (`b1f3c85e`; two rounds, 6 of 11 then 1 of 2): the
      logo's place is read once a frame and handed to the band and the logo both, and
      tests pin the framed dropdown and Live AATF, the Ruleset editor's row 3 points
      inside its panel, the team view's last row at 739 and no logo on the frame a save
      opens
    - [x] Carbon's round 1, 2026-11-15 (at `2f9b9c44`): 14 of 15 concerns accepted: a Ctrl
      shortcut ran with Shift or Alt held too, so Ctrl+Shift+S, Save as elsewhere, saved
      over the open file; an undo step reached back past a save; the Player menu differed
      with a team row selected; recent-file labels used backslashes on Linux; the welcome
      list kept a stale entry; tests and citations; the lead's text: the help's Undo
      paragraph and a changelog clause (`10a7b2d3`)
    - [x] its rework (merge `2e23f811`), then Carbon's round 2: 8 of 9 accepted; the
      rework (merge `27afa199`): the Ruleset editor's Undo keys work on a focused
      checkbox, no Player menu without a selected team, the welcome panel over the panes
    - [x] Carbon's round 3, 2026-11-15 (at `069eb2ea`): 11 of 14 accepted
    - [x] the rework (SWE-2 and the lead's help text, merge `b44c8e1e`)
    - [x] Carbon's round 4, 2026-11-15 (at `b44c8e1e`): 5 of 6 accepted
    - [x] the rework (SWE-2, merge `fa472c3b`)
    - [x] Carbon's round 5, 2026-11-15 (at `fa472c3b`): 6 of 7 accepted: three tests that
      pass on wrong code, a dead width branch, stale comments, SE-GUI-79's Save as notice
      (the lead's plan edit)
    - [x] the rework (SWE-2, merge `9d536eb4`)
    - [x] Carbon's round 6, 2026-11-15 (at `81c539d7`): 9 of 10 accepted: the welcome panel's
      Recent never seen (dropped, then restored by 0.0.2-recents), untested clauses, a
      surviving mutant, stale citations and comments
    - [x] the rework (SWE-2, merge `5b5546d8`)
    - [x] round 7: Astra in Carbon's place (the maintainer, 2026-11-15: a cross-check on a
      loop that has not converged; Astra's round over round 3's surface, "A-bar r3", found one
      gap Carbon never did); it carries A-bar r3-4 (the cancelled Save as test). Done
      2026-11-16 at `2923f863`: 4 of 4 accepted ("A-bar r7"), under five, so the loop ends
      with its rework: the welcome panel scrolls once ten kept recents outgrow a 600-point
      window, a changelog line's "shortcuts are unchanged", Ctrl+Shift+S and Ctrl+W in the
      close-the-menu test, and the plan's File row (fixed by the lead)
    - [x] round 7's rework (SWE-2, merge `d43550fe`): the bars' review loop ends
  - [x] 0.0.2-dragmark (2026-11-15, merge `96aef711`) a Starting eleven or Bench row held over a
    Tactics pitch player marks the player its drop swaps out, as a pitch drag marks its target;
    one hit test (`marker_at`) for the drop and the mark, the keeper and an illegal formation
    included; SE-GUI-59. The built window beside the draft (`.tmp/lead/bw/pair_dragmark.png`)
  - [ ] 0.0.2-num Numbers in attack and Numbers in defence disabled on a PES 17 to 21 save
    unless the active ruleset allows illegal formations (the maintainer, 2026-11-12;
    `plans/save_editor.md` "Tactics editor", SE-GUI-71; DECISIONS 2026-11-12)
    - [x] 2026-11-12 (`33423b13`, SWE-2; tier 3): the draft, `formation_settings` taking
      the version and the flag, the tooltip, the CHANGELOG line; the choice a disabled
      toggle holds stands on `locked_choice_fill` (`#2c2c2c`, the maintainer's pick; grey
      225 in the light theme by the contrast rule), and the formation selector locked on
      Kick-off marks it the same way
    - [x] its SWE-2 round, 2026-11-12 ("S-num r1", 1 of 2): the help chapter on the
      tactics says when the two numbers are disabled
    - [x] the auto levels (Opus sidekick, 2026-11-15, merged `62e2d0b5`; DECISIONS
      2026-11-14 "on PES 17 to 21 the two numbers are the auto attack and defence levels";
      SE-GUI-71): labelled Auto attack level and Auto defence level on PES 17 to 21, and
      also disabled while Attack/defence levels is off, with its own tooltip
    - [x] the lead's check in the built window (2026-11-15, dark, the PES 17 save): the two
      labels; under 4cc Autumn 26 locked with "Used only while Attack/defence levels is on,
      in Automatic settings" until the flag is ticked, then editable; under /vg/ League 27
      locked with "Not editable in the game from PES 2017 on" with the flag ticked
    - [x] the look in the built window, both themes: checked 2026-11-15 at `4b9f2258`; the
      maintainer's look 2026-11-17: fine
  - [x] 0.0.2-num17 2026-11-14 (`b518585a`; lead, Opus sidekick): who reads the two numbers
    in PES 2017, inconclusive. A live memory watch (`.tmp/num17/`) and a static search of the
    dump in Ghidra (`4cc-studio-temp/pes17_re`, report `out/report_re.md`) found only copiers,
    the game plan menu and a serialiser reading them, and no match-side reader of any slider;
    the spec's paragraph says so. The live caller trace moves after 0.0.2 (below), and 0.0.2
    follows the managers' reading (0.0.2-num's auto levels item)
  - [ ] 0.0.2-sel (tier 2) the PES selector drawn only for a tool that targets the version, its place
    kept; the Save editor follows the open save (the maintainer, 2026-11-12; DECISIONS
    2026-11-12; `plans/core/gui.md` "Sidebar" item 2, ST-SIDE-09; `plans/save_editor.md`
    "Set PES path", SE-GUI-26, 28 and 50). Tier 2
    - [x] a (2026-11-12, `58892900`, merge `9ffffa8c`; SWE-2 and the lead): the Save
      editor's portraits, Set PES path and its pick by the save's version, through
      per-version reads on the common settings and the tool context; the version warning
      gone (SE-GUI-28 withdrawn); the picker's start folder (`last_folder`); draft and help
    - [x] b (2026-11-12, `de01a410`, merge `af786a5e`; SWE-2): the shell:
      `StudioTool::targets_pes_version` (the Team compiler and the Export upgrader), the
      selector disabled and empty under a tool that does not use it (ST-SIDE-09), the
      standing notice and `SwitchVersion` removed (ST-BAR-07, 08 withdrawn)
    - [x] its SWE-2 loop (2026-11-12; rulings "S-sel r1" and "S-sel r2", five then two
      accepted; fixes `1c765193` and the commit after it). Carbon owed
    - [x] Carbon's round 1, 2026-11-15 (at `2f9b9c44`): 11 of 13 concerns accepted:
      portraits stayed blank after the PES folder was repaired and picked again; an unused
      context API (`pes_exe_check`) beside the sidebar's own check; six tests that could not
      fail; the lead's text: the help's PES version paragraph and Set PES path trigger, the
      architecture section, a changelog line (`cef04d9c`)
    - [ ] the rework merged (`97d073e4`); due: a SWE-2 loop over it, then Carbon's round 2
      (round 1 had one of reach (a)). SWE-2 round "S-sel c1", 2026-11-23: 2 accepted (a test
      copying a helper's loop, a doc), which ends the loop; one concern, portraits after a
      compile in the same session, the maintainer queued for 0.1.0 (8.50). Its fixes
      merged with S-cmp c1's (`044955c1`)
    - [x] Carbon's round 2, 2026-11-23 (at `bb2ccfb4`, rulings "C-sel r2"): 7 accepted, none of
      reach (a), which ends Carbon's loop: texts still saying every tool uses the version,
      and three guards meant to act once per change, each tested on one frame. The lead's
      text: SE-GUI-50 and the drafts' tooltips (`72bfe950`). Its fixes, slice C2 (SWE-2),
      merged `b96b64b7`; SWE-2's round over them ("S-c2 r1"): 1 accepted, the label
      tooltip's test (`34b0253f`). The review loops are done
    - [x] the look in the built window, both themes: checked 2026-11-15 at `4b9f2258`; the
      maintainer's look 2026-11-17: fine
  - [x] 0.0.2-undo an X on each row of the unsaved changes list undoing that change alone,
    if a design for changes spanning many fields holds (the maintainer, 2026-11-03). It
    holds once a move is one row (the maintainer, 2026-11-12; DECISIONS 2026-11-12;
    `plans/save_editor.md` "Editing UI", the two bullets after the changes table's;
    SE-GUI-73, 74): a move trades whole records between ids and filled the list with every
    field of the players it shifted. Tier 2. After 0.0.2-clip merges (the same crate)
    - [x] a 2026-11-13 (`4090e2b4`, Opus with one rework and the lead; merge `969e6f3f`;
      the lead's rerun of `save_editor`, clippy, fmt; SE-GUI-73, reworded: undo is
      linear): the session remembers whose record each id holds (`Origins`), a move's
      undo entry keeps the trade itself so an undo past a save still reads right, the
      list compares a player with the record he came from, and each group of places
      that traded players is one `Player order` row. Two overlapping drags give groups
      that match neither drag (the cycles). Look: checked 2026-11-15 at `4b9f2258`; the
      maintainer's look 2026-11-17: fine
    - [x] a's SWE-2 review 2026-11-13 (S-undo-a r1, 1 of 5 accepted, the loop ends; its
      fix, a moved player renamed after the move, landed with b)
    - [x] the draft 2026-11-12 (the lead): `changesTable` draws the `Player order` row,
      one place per line (approved), and the X ending each row in the link blue, its
      column fixed at the list's right edge while a wide row scrolls under it (the
      maintainer, 2026-11-12: first in the row it read as an error mark); renders
      `.tmp/0_0_2/undo/x_list.png`, `x_wide.png`, `x_wide_scrolled.png` by `shot_x.py`
      and `shot_x_wide.py` beside them. The maintainer's look 2026-11-17: fine
    - [x] b 2026-11-13 (Opus, the same session, and the lead; merge `f682295e`; the
      lead's rerun of `pes_savefile`, `aatf`, `team_widgets` and `save_editor` on the
      merged tree, clippy, fmt; SE-GUI-74): an X ends each row of the toolbar's list and
      puts that change back as one sealed undo step, the list open a row shorter; a row
      is put back by reversing its diff and applying it (`PlayerDiff::reversed`,
      `TeamDiff::reversed`, `apply_team`), a `Player order` row through the drag's own
      trade; the close prompt has no X. Look: checked 2026-11-15 at `4b9f2258`; the
      maintainer's look 2026-11-17: fine, the X to be highlighted on hover (0.0.2-xhover). Open: the table's heads (Item, Old value, New value, Undo) are drawn
      weak, grey 95 measured, where the draft's `table.grid th` draws them in the strong
      colour, 220; the close prompt's share them (`view/prompt.rs` `changes_table`); fixed
      by 0.0.2-namelight (`40ce82da`)
    - [x] b's SWE-2 review 2026-11-13 (S-undo-b r1, 3 of 5 accepted, the loop ends): a
      doc comment and a help sentence fixed
  - [x] 0.0.2-line the player list's drop place as a line between two rows, not an outline
    round one (the maintainer, 2026-11-12: a drop inserts and shifts, it swaps nothing;
    `plans/save_editor.md` "Editing UI", the drag-and-drop paragraphs). Drafted 2026-11-12
    (`.dropabove`, `.dropbelow`; renders of a drag each way, `.tmp/0_0_2/undo/dropline_down.png`
    and `dropline_up.png`, by `shot_dropline.py` beside them); the maintainer looked at
    the draft and its light approximation and approved both, serifs included (2026-11-12).
    SE-GUI-75. A light theme in the drafts was weighed and left out: 175 colours of
    `index.html` and `save_editor.js` are written as literals beside the variables, so it is
    no cheap addition (`shot_dropline_light.py` overrides the variables for a one-off look)
    - [x] the slice 2026-11-13 (`da849d2a`, SWE-2 and the lead's rerun: 823 and 54 tests,
      clippy, fmt): three painter calls in `player_row`, the SE-GUI-75 test reading the
      line's and serifs' segments. Measured by the sidekick: the list's clip cuts the half
      of the line outside a row flush with the view's edge. Look: checked 2026-11-15 at
      `4b9f2258`; the maintainer's look 2026-11-17: fine
    - [x] its SWE-2 review: "S-line r1" 2026-11-13, 5 of 7 accepted (`.tmp/duck_rulings.md`):
      the next row's fill covered the line's lower half (a team row under ALL, a selected
      row), and a pointer on the edge two rows share drew two lines; the mark is painted
      once after the rows; SE-GUI-75 loses its empty slot's row (there is none) and gains
      both clauses. Rework landed 2026-11-13 (`b7b67cc5`, SWE-2 and the lead's rerun: 825
      and 54 tests, clippy, fmt). "S-line r2": 4 of 5 accepted, the loop ends; its rework
      landed 2026-11-13 (`57954310`; 826 and 54 tests, clippy, fmt): only a row that
      accepts a drop takes it (on the edge under the dragged row the line showed a drop
      that did nothing), and the line's ends stop inside the list's border, which was
      stroked over each serif's outer point
  - [x] 0.0.2-cup only the cup's teams are shown (the maintainer, 2026-11-13, on a review
    concern about players shared between rosters: "there's no need to show the game's own
    clubs and national teams. We should filter them out, even"; asked, they chose the
    filter everywhere with no switch, and their players hidden too; DECISIONS 2026-11-13;
    `plans/save_editor.md` "Editing UI", the bullet "Only the cup's teams are shown")
    - [x] its Acceptance scenarios 2026-11-13 (the lead): SE-GUI-77 (the selector, ALL,
      the filter, Multi-team AATF, Fix database, and a write keeping the hidden
      records' bytes), SE-AATF-10 (`check-aatf` with and without `--teams`)
    - [x] the slice 2026-11-13 (Opus, two runs, and the lead; merge `b60cec7e`; the lead's
      rerun of `save_editor`, 852 + 57, clippy, fmt on the branch; SE-GUI-77, SE-AATF-10,
      SE-DIF-07, SE-TOML-10): one rule, `session/cup.rs` on `teams_list`'s range, feeds
      the selector, ALL, the filter, Multi-team AATF, Fix database, the roster sheet, the
      copy and swap dialog, the comparator and `diff` (a player a cup roster holds in
      either save), `check-aatf` without `--teams`, `export-toml --all-teams` and
      `export-teams-list`; the baselines, the unsaved changes, undo and the write stay
      whole. The tests' save is the fixture with /aco/ renumbered 300 and one player off
      every roster (`src/test_support/cup_save.rs`, shared with the CLI suite by `#[path]`).
      PES 2019's fixture already holds teams outside the cup (346 teams, ids 100 to 420)
    - [x] its SWE-2 review 2026-11-13 (S-cup r1, 3 of 6 accepted, the loop ends; its
      sweep of the unchanged walks placed none differently): two help sentences and the
      test save's doc (`4d3cda84`)
  - [x] 0.0.2-side a window too short for the sidebar's entries (the maintainer,
    2026-11-13: the tail's separator and Help drawn over the last tool entries)
    - [x] the slice 2026-11-13 (SWE-2 and the lead's rerun of `studio_core`, clippy,
      fmt; ST-SIDE-10): the tool entries scroll by the wheel in the room between the
      head and the tail, which keep their places; no scroll bar; one offset for the
      rail and the opened sidebar; an entry focused by Tab is scrolled into view (egui
      does not do it by itself). egui's fade at a scroll area's cut edge is left on.
      Its test starts `sidebar/tests/`; moving `tests.rs`'s other tests there is not
      done. Look: Pending looks
    - [x] its SWE-2 review 2026-11-13 (S-side r1: 2 of 8 accepted, the loop ends)
  - [x] 0.0.2-rad 2026-11-13 (`4bdfc5cf`, merge `b1274e74`, review fixes `842f41e3`): one
    corner radius, 2 points, everywhere: one constant in `theme.rs` sets all seven of
    egui's radii in both themes and the suite's own painting reads the style
    (ST-CORNER-01); the captain's mark keeps the game's radii, radio buttons stay circles.
    The update download's bar is painted in no test. Look: the corners checked 2026-11-15 at
    `4b9f2258`, the maintainer's look 2026-11-17: fine; the bar waits for the first real update (no hook fakes one)
  - [x] 0.0.2-gap no gap between the choices of a menu or a list (the maintainer,
    2026-11-12: a click in the thin gap between two entries of a toolbar menu picks
    nothing, as the team dropdown did before `699a77ab`; "We should try to solve this at
    the root, there is no real reason why there should be gaps between the choices in a
    menu"). Read 2026-11-12: egui lays a menu's and a combo list's rows 18 points high and
    3 apart (`item_spacing.y`); the earlier fix left the gap and gave each combo row a
    click strip half the gap high above and below it (`studio_core`'s `widgets/combo.rs`,
    ST-COMBO-01), which the toolbar menus, drawn through `widgets/menu_button.rs`, never
    got. The root: the rows meet, each 21 high with no spacing, its text where it stood,
    so no click can land between two; in the menus through `menu_button`'s one place, in
    the combo lists through `combo_label` itself, whose strips then go; a separator keeps
    its room. The highlight grows from 18 to 21 points, in the drafts' `.combo-pop` and
    menus too (`docs/prototypes/index.html`, the comment "A menu as egui 0.37 draws one")
    - [x] the draft and the plan 2026-11-12 (the lead): `.menu` and `.combo-pop` rows 21
      high with no gap, separators keeping their room; `plans/core/gui.md` "Other UI
      components" (the row on a menu's and a combo's rows), ST-COMBO-01 reworded,
      ST-COMBO-02 for a toolbar menu. Measured in the draft before and after
      (`.tmp/0_0_2/gap/shot_gap.py`: rows 18 and 3 apart, then 21 and 0; a menu's
      separator 12 both times). The maintainer approved the draft on 2026-11-12
    - [x] the slice 2026-11-13 (`c6aaa19c`, Opus; merge `0d225c19`; the lead's rerun of
      `studio_core`, `save_editor`, `team_widgets` and `ruleset_editor`, clippy, fmt): one
      `rows_meet` (a control's height plus the gap, the gap gone) for a menu's style and
      a list's rows; `menu_separator` (12) and `combo_separator` (7); the ruleset picker's
      list is 5 points shorter with an import, so its second separator shows and its test
      expects both. Look: Pending looks
    - [x] its SWE-2 review 2026-11-13: "S-gap r1", 3 of 5 accepted, the loop ends
      (`.tmp/duck_rulings.md`): the menu sweep asserts which entry acted, the dropdown
      test sees the list close, the changelog's "always" is gone (the lead)
  - [ ] 0.0.2-inst a Shift+click on the app's taskbar button opens a new instance, as Windows
    does for most apps (the maintainer, 2026-11-03). Found 2026-11-12 with the maintainer
    at the taskbar: Explorer starts a new instance on those clicks only through a shortcut,
    and a portable bundle has none (pinning the button made them work). The fix
    (`91f32ded`, SWE-2 and the lead; merge `6242c2ec`): the window sets its own relaunch
    command, name, icon and an application ID per copy, at every start
    (`plans/core/gui.md` "A new instance from the taskbar button", ST-WIN-05; DECISIONS
    2026-11-12 "the window tells the Windows taskbar how to start it again" and "the taskbar's
    relaunch properties are set at every start, pinned or not"). The first build ended at every start with a corrupted
    heap (the `windows` crate's `PROPVARIANT` has a destructor, so the borrowed string was
    freed twice); fixed in `33a6275c`, with a Windows test that sets the values on a real
    hidden window and reads them back
    - [x] 2026-11-12: the four properties read back off the built window, and ST-WIN-06's
      clicks by the maintainer: a Shift+click and a middle click each open another window.
      Not looked at, by the maintainer's choice: two copies as two groups, and a pin made
      by an earlier version beside the new window (the changelog says nothing of old pins)
    - [ ] review rounds (tier 2). SWE-2 "S-inst r1", 2026-11-12: 3 of 4 concerns accepted,
      none of them the crash, which the look found. "S-inst r2" over the fix: 1 of 3,
      its loop ended; the checkpoint's survivor (`set_relaunch` replaced by nothing) got
      its test (`9d12e100`). Owed: one paid round (Carbon)
      - [x] Carbon's round 1, 2026-11-15 (at `2f9b9c44`): 5 of 7 concerns accepted:
        `taskbar.rs` missing from the mutation run's Windows-only list, so its mutants
        counted as missed on the VPS; a test helper that accepted a value of the wrong
        type; two hidden-window tests where one covers both; the lead's text: the GUI
        plan's taskbar section, the dependency row and the `Cargo.toml` note (`10a7b2d3`)
      - [x] the rework merged (`43a7bbdc`); round 1 had none of reach (a), so Carbon's loop
        ended
  - [x] 0.0.2-drift 2026-11-12 (`c069deab`, SWE-2 and the lead; merge `69368443`; DECISIONS
    2026-11-12 "A settings save writes only what its session changed"): today a save wrote
    the window's whole copy, so the last of two windows to save undid every value the other
    had changed; a save now writes only what its own session changed, a default not being
    a change (ST-SET-05). Not looked at in two built windows
    - [x] review rounds (tier 2). SWE-2 "S-drift r1", 2026-11-12: 1 of 3 concerns
      accepted (two windows each filling a per-version PES folder row lost one, the
      table being absent from the file while empty: a table a side lacks is merged as an
      empty one); its loop ended. The checkpoint's three survivors got two tests (the
      settings' equality; the read-back check, now one helper). Carbon "C-drift r1",
      2026-11-12: 3 of 7 concerns accepted (`5f1f8488`, SWE-2; merge
      `1e3fdf67`): a folder row written by hand under the four-digit year kept its old key
      beside a changed row and won the next start, and two tests for what none pinned;
      the paid round is done. SWE-2 "S-drift c1" over the fixes: one concern, a branch
      no test reached removed (`9d12e100`). The review rounds are done
  - [x] 0.0.2-clip Ctrl+C/Ctrl+V across instances, if possible: players, formations,
    presets, gameplans copied in one instance and pasted in another (the maintainer,
    2026-11-03). Possible, as text: Ctrl+C puts a Team TOML document of the copy on the
    system clipboard, which Ctrl+V parses (DECISIONS 2026-11-12; `plans/save_editor.md`
    "Editing UI", SE-GUI-72; SE-GUI-56 lost its "another save empties the clipboard" case)
    - [x] the slice 2026-11-12 (Opus, `ec8fe910`, merge `ef487589`): the copy as text, the
      paste through the import panel's path, the in-memory clipboard and its three session
      helpers gone; six tests for SE-GUI-72, one from PES 2019 to PES 2021. Both of the
      brief's doubts held: a stats document writes what Copy stats writes, a preset and a
      formation survive the document. Tried in two real windows 2026-11-15 at `4b9f2258`, card
      `look-clipboard`; the maintainer's look 2026-11-17: fine. Open: a paste notice with a tail ends without a full stop, unlike
      every other notice (DECISIONS 2026-11-15 "Every copy and paste notice ends with a full
      stop"); fixed by 0.0.2-namelight (`40ce82da`)
    - [x] its review rounds (tier 2): SWE-2, then Carbon. SWE-2 "S-clip
      r1" 2026-11-12 (three parts): 14 of 18 accepted (`.tmp/duck_rulings.md`): a copy
      of a Gameplan, preset or formation no longer builds the players' tables, whose odd
      byte could stop it; eight on the tests (a wrong-kind test green without the kind
      check, the source preset's index unproven, the Gameplan's expected value built by
      the code under test, lost premises, helpers copied); SE-GUI-56 and 72 reworded.
      Rejected: a note after a cross-version paste (`maintainer/proposals.html` P54). Rework 1
      2026-11-12 (`55b61937`, Opus, its session resumed; merge `af03939f`; the lead's
      rerun: 823 and 54 tests, clippy, fmt): all ten done; a Gameplan's whole record
      through the document comes back but for the bench's last nine places, which the
      format fills as the game does (the test pins that rule); a stats copy still needs
      every teammate's record. "S-clip r2" 2026-11-13 (two parts): 6 of 10 accepted, five
      asserts that could not fail and SE-GUI-72's clause for a tactics copy beside a
      player the export refuses (the plan, the lead); rework 2 (`f03528fe`, SWE-2; merge
      `8aa9c94e`). "S-clip r3": 1 of 2 accepted (all four auto flags set apart in the
      Gameplan test; the lead's edit, uncommitted until the Save editor's tests are rerun
      with the drop line's rework), which ends the SWE-2 loop; Carbon is left
      - [x] Carbon's round 1, 2026-11-15 (at `2f9b9c44`): 11 of 13 concerns accepted: a
        preset or formation press stayed the target after Down moved to a player, so Ctrl+V
        wrote a hidden preset; a row reached with no click took no paste; a team's own
        Gameplan pasted back dirtied a save holding 255 in the bench's last nine (DECISIONS
        2026-11-15 "A Team TOML import refills the bench's last nine only when it changes
        the eleven or the twelve"); Ctrl+C over text selected in
        a label copied the save; three tests that could not fail (CRLF, formations off
        preset 1, a mixed notes tail); the lead's text: the help's Copy and paste section,
        the plan bullet's stale lines, two changelog lines (`4705095d`)
      - [x] the rework (SWE-2 and the lead, 2026-11-15; merge `58e2aa12`): all six; a label
        test's copy assertion narrowed to text that is not the save's own
      - [x] Carbon's round 2, 2026-11-15 (at `766ccf6c`): 10 of 11 accepted: a preset or
        formation press stays the target after the selection reaches another team without
        a list press, and comes back with its team row; five tests that cannot fail; the
        help named the whole bars where only their buttons pick (`d95ac237`, the lead)
      - [x] the rework (SWE-2 and the lead, 2026-11-15; merge `3598dc7e`): a selector's
        target ends with its team row; the Edit menu's Copy and Paste
      - [x] Carbon's round 3, 2026-11-15 (at `3598dc7e`): 6 of 9 accepted: three tests that
        pass on wrong code; a hover gate egui already applies; the help's Copy and paste
        section, SE-GUI-56 and the changelog's Edit menu line (the lead's)
      - [x] the rework (SWE-2, 2026-11-15; `9307edd8`, merge `0434295b`): the Edit menu's
        hovers tested for every target, the notices' counts exact from the source save
      - [x] Carbon's round 4 (at `0434295b`): 3 of 3 accepted, which ends the loop: a hover
        test that passed on wrong code, the lapse test stopping short of 701, two comments
        naming the wrong row; the rework (SWE-2, `d84dda67`, merge `917a202a`)
  - [x] 0.0.2-statlbl 2026-11-12 (`e4bf0a92`, SWE-2 and the lead; merge `13fa465c`; plan
    and draft `43770f93`): the name of an ability stat the save's version does not store is
    dimmed with its `-`, in the colour of a version-gated card's name (SE-GUI-70). Seen
    in the built window 2026-12-04. The same rule for the editor's
    other gated fields is `maintainer/proposals.html` P53, unruled
    - [x] review round (tier 3), SWE-2 "S-statlbl r1", 2026-11-12: 1 of 3 concerns
      accepted (the dimmed name had no `PES NN+` tooltip, where its `-` and a gated
      card's name have one)
  - [x] 0.0.2-log 2026-11-12 (`d61750cb`, Opus; tier 2, reviewed with 0.0.2-upgall
    below): `--log-file <FILE>` appends a run's whole output to the file and leaves Info
    findings out of stdout, and the two launchers pass it (ST-CLI-04); the upgrade launcher
    run under a pseudo-console showed the warnings, a refusal's `error:` line and the
    progress line in the window and every line in the log. The bundle's readme names the
    logs, and the organizer's backup of `download/` and the list's upgrade as steps
  - [x] 0.0.2-upgall 2026-11-12 (`88c91de1`, Opus; tier 2): `upgrade`
    takes several exports or `--all <DIR>` in one run (8.22i), each as if alone under its
    naming line, with the tally at the end, and `quick_upgrade.bat` starts the exe once, so
    the progress line counts every export (EU-CLI-11, 13 to 15). The launcher run under a
    pseudo-console over two exports, one refused, drew `[ 0/2 exports ]` first and showed
    both blocks, the `error:` line and `Upgraded: 1. Not upgraded: 1.`
    - [x] review round 1 of both (SWE-2), 2026-11-12 (`be23aec1`, Opus): 12 of 19 concerns
      accepted: a crash's text in the log file, the launcher's last report kept when no run
      follows, the progress line's parts counter per export, and the cases of a run of
      several exports no test reached
    - [x] review round 2 of both (SWE-2), 2026-11-12: 3 concerns, two comments corrected,
      which ends SWE-2's loop
    - [x] the paid round (Carbon), 2026-11-12 (`27f7b59a`, SWE-2): 8 of 10 concerns
      accepted: `--all` skips an interrupted run's `.upgrading` folder, `--savefile` with
      `--loose` refuses the whole run before reading anything, the usage lines, the
      readme's Linux note, and three test gaps (the launchers' quoting, `--legacy-ids`, a
      referee export beside a team export)
    - [x] the SWE-2 round over `27f7b59a`, 2026-11-12: 2 of 4 concerns accepted, both
      wording (the help and the plan name the `.upgrading` folder `--all` passes over),
      which ends SWE-2's loop
    - [x] Carbon's round 2, 2026-11-15 (at `2f9b9c44`): 5 of 7 concerns accepted: no test
      ran a clean export after an unclean one; the panic hook's call of the hook before it
      untested; `FIRST_RUN`'s doc named removed commands; the lead's text: the help's
      "Team compiler" and its several-exports paragraph split in three (`4705095d`)
    - [x] the rework (SWE-2, 2026-11-15; merge `218ecaaf`): the three test and doc findings
    - [x] Carbon's round 3, 2026-11-15 (at `766ccf6c`): 6 of 7 accepted: the printers'
      mutant excluded under its old function's name; `upgrade --help` placing the output in
      the input's folder (it goes beside it); the plan's list of what the log file takes;
      seven `RunEvents` methods wider than their callers; two docs (`fb177097`, the lead).
      Rejected: `quick_upgrade.bat` passing the exe's exit code through
    - [ ] the `--help` text and the methods' visibility (the lead, needs a build), then
      Carbon's round 4
  - [x] 0.0.2-cli 2026-11-12 (`6fed2e3e`, Opus; tier 1, its review loops owed): with
    `check_for_updates` on, a tool command starts the check on its own thread and, when a
    newer release has answered by the run's end, prints one line last on stderr and in the
    log file; it never waits and stores nothing (ST-CLI-05,
    `plans/core/distribution.md` "The command line's notice"). Not run: a command against a
    served releases list printing a real offer (the tests cover the line in process)
  - [x] 0.0.2-se19 dropped 2026-11-11 (the maintainer: the tester's save is lost; DECISIONS
    "0.0.2 holds every open 0.0.2 step; the tester's PES 2019 report is dropped"): the writer was found sound, and what the edit
    flags gate in game is in `spec/pes_savefile/model.md` "What the player's edit flags gate
    in game"
  - [ ] 0.0.2-poc the first work after 0.0.1's cut (the maintainer, 2026-10-31): 8.36c and
    8.36d, then a proof-of-concept exe for VGL's organizer that
    upgrades and compiles a couple of example teams on PES 2019. 8.36c3 (the `<id>.copy`
    link) waits until after it: no player of the two example teams uses a copy id (the
    maintainer, 2026-11-04). A bundle is fine (the maintainer, 2026-11-04), else the exe
    with the three commands; the gates and the in-game check suffice, 8.36c4's Astra
    review and `mutants-diff` running beside it, their fixes in 0.0.2 → verify: the example teams'
    players show their compiled faces, boots and gloves in Edit mode on PES 2019. The example
    teams (the maintainer): /dbg/ and /4ccg/, the old exports `DBG Aesthetics Export VGL26`
    and `4CCG Aesthetics Export VGL26` in `C:/Data/4cc/Lab/VGL26/`, upgraded
    against the save `C:/Data/4cc/Saves/EDIT00000000_VGL26`. Dry runs 2026-11-05 over the 53
    VGL26 exports (`.tmp/0_0_2/poc/dry_run.py`, `all_run.py`, `tally.py`): their refusals
    and Errors answered by poc1 to poc7
    - [x] 0.0.2-poc1 a custom ID no folder claims becomes the hide ID, with a Warning
      (EU-SET-14, `custom_model_hidden`)
    - [x] 0.0.2-poc2 a texture nobody supplies is a Warning on Fox too (TC-MOD-100,
      TC-TEX-21)
    - [x] 0.0.2-poc3 the 53 exports again with poc1 and poc2's binary: every Error left
      diagnosed (2026-11-05, `4e69334c`, `.tmp/0_0_2/poc/all/`)
    - [x] 0.0.2-poc4 the maintainer's two cleanups: a worn ID's folder found by name, a `.dds`
      beside a `.ftex` resolved (EU-PLY-23, EU-MDL-23)
    - [x] 0.0.2-poc6 what no name pairs: `wearer_by_number`, `wearer_by_order`,
      `custom_model_unpaired` (EU-PLY-24 to 26)
    - [x] 0.0.2-poc5 a model hidden by distance dropped (`model_far_dropped`; EU-MDL-24)
    - [x] 0.0.2-poc7 anti-blur duplicates dropped (EU-MDL-25; TC-MOD-34 withdrawn, restated as
      TC-MOD-101): the 53 VGL26 exports' compile ends clean (2026-11-06)
    - [ ] 0.0.2-poc8 the bundle for VGL's organizer (found 2026-11-08: no step had it): the
      two launchers, `exports/` and `old_exports/` back in `release.py`'s `LAUNCHERS` and
      `EMPTY_FOLDERS`, the readme's VGL section and "pick your PES" step
      restored from `3d7fdc33^`'s `resources/bundle/README.txt`, the section gaining the
      plan's order (`core/development_plan.md` "The /vg/ League 27 (VGL)": the patch the last
      write, the official save's AATF check); `release_test.py`'s
      `test_the_bundle_ships_no_launcher_and_no_export_folder` rewritten, not deleted → verify:
      the staged bundle's file list; the PES 2019 rehearsal (/dbg/ and /4ccg/ through the
      launchers from the extracted bundle, checked in Edit mode). Landed:
      - main's half 2026-11-08 (SWE-2, brief `.tmp/0_0_2/poc/brief_poc8.md`): the two tuples,
        the readme, the CHANGELOG's `### New`; the version 0.0.2-poc.1 (DECISIONS "the PoC
        bundle is 0.0.2-poc.1"); Astra A-poc8 r1 and r2 over the readme, the loop ended
      - branch `vgl27` (named `poc/0.0.2-poc.1` until 2026-11-11), built 2026-11-08 and
        rebuilt with each later fix (earlier builds in `target/dist_prev_*`)
      - the rehearsal on PES 2019 2026-11-09 (`.tmp/0_0_2/ingame/rehearsal/findings.md`): both
        teams upgrade, the compile deploys and patches the save, 8 players show their own
        faces, bodies, boots and gloves
      - the official save's write path (A-savepath r1 and r2, S-savepath r1 and r2, loops
        ended): a written name sets the edited-player flag (SE-PAT-13); an in-place
        `apply-patch` that applies no player writes nothing (SE-PAT-12)
      - the VGL27 Friendlies through the bundle 2026-11-09 (39 teams): 37 upgrade and compile
        clean for PES 2019; /wuwa/'s note colour `##8C96C5` refuses its upgrade, which stays
        (DECISIONS 2026-11-09)
      Handed over: 0.0.2-poc.5, by the maintainer; the organizer has not tried it yet. The Linux tarball
      carries no `.bat` file (`release.py` `PLATFORMS`: Linux's launchers are none)
  - [x] 0.0.2-poc9 a legacy kit folder's file names lose their Studio tokens (DECISIONS
    2026-11-09, two entries; EU-MDL-28): an author's token written `kit_tex` (`975e68a7`)
  - [x] 0.0.2-poc10 the embedded teams list carries VGL27's allocation (DECISIONS "the
    embedded list carries VGL27's allocation"; done 2026-11-09, `6268280c`): 781–834
  - [x] 0.0.2-poc11 the upgrader writes no team ID and needs no teams list (DECISIONS
    2026-11-09 "the Studio format names no team ID"; done 2026-11-09): the save's team found
    by name, `gk_kitN` for a keeper's `u0XXXgN`
  - [ ] 0.0.2-poc12 (tier 1) no ambiguous Common spelling (the maintainer, 2026-11-09, ruling on
    poc11's *lead* choices after Astra's round). Rulings in DECISIONS 2026-11-09 "no ambiguous
    Common spelling" and "the kit stand-in is written `team_kit`", 2026-11-11 for slice 4: the
    team's Common is `team_common_folder/…` (long form
    `model/character/uniform/common/team_folder/…`), a game file below the uniform Common
    `common_folder/<name>`, a reference starting `common/` refused; an FMDL texture directory
    takes the same two short forms; the kit stand-in is `team_kit`/`team_gk_kit` (the
    compiler writes `dummy_kit…` in every output); every legacy spelling is refused by the
    compiler and respelled only by the upgrader
    - [x] spec: DECISIONS 2026-11-09 "no ambiguous Common spelling"; TC-XML-21, 22,
      TC-MOD-103, EU-MDL-34 to 39, EU-REF-14, EU-MF-10
    - [x] fixtures (lead, `cf80cf48`): the studio tracer's four FMDLs, `deep/boots_far.fmdl`
      and the three archives built from them
    - [x] the code (slice 1): `team_common_folder/`, SWE-2, `.tmp/0_0_2/poc12/brief.md` and
      `rework1.md`
    - [x] slice 2: the FMDL short forms (TC-MOD-104, 105, EU-MDL-40), `brief2.md`
    - [x] slice 3: `team_kit` (TC-MOD-106, TC-CMN-36, EU-MDL-41, 42), `brief3.md`, `brief3b.md`
    - [x] slice 3b: FoxDen's `02_kitswappers.lua` gets back the `dummy_kit`/`dummy_gk_kit`
      swapper; done, uncommitted in FoxDen's repository (the official scripts are the
      maintainer's)
    - [x] the PoC rebuilt 2026-11-09 (`f815f1b1`, again `19a7fb3f`): 36 of 39 Friendlies
      upgrade, no old spelling left
    - [x] slice 4: the legacy kit token refused in an export's file names and paths, naming
      the upgrader (`kit_token_old`; TC-STR-22, TC-MOD-107; `9382b068`, merged `abe8e0ff`)
      - [ ] review rounds. Astra A-poc12s4: 2 accepted (names below a player or shared folder
        and in `Common/` only; a bare `.mtl` name is the folder's own; DECISIONS 2026-11-11),
        its loop ended. SWE-2 S-poc12s4 r1 (two parts): part a 2 nits (`aa38922c`); part b 5
        accepted, the check wider than the upgrader's respelling (`Faces/`, collars,
        game-supplied names; the catalog row's text): rework by Opus sidekick `sk_kto`
        (`4cded58e`, merge `46fc9622`; DECISIONS 2026-11-11), then SWE-2 r2: 0 accepted (the
        paths it raised are in none of the 15,199 FMDLs under `C:/Data/4cc`; a doc nit
        fixed), its loop ended; Carbon owed
        - [x] Carbon's round 1, 2026-11-15 (at `2f9b9c44`): 10 of 11 concerns accepted: a
          player, Boots or Gloves FMDL naming the token in a game-folder path, which the
          upgrader rewrites to `./` (`/Assets/.../face/real/00000/sourceimages/u0XXXp1.dds`,
          as Blender's exporter writes it), compiled with no finding; five checks no test
          could fail; the catalog row's text, the help and two spec passages (`64d1981f`,
          the rest with the rework)
        - [x] the rework merged (`b03c533d`); round 1 had none of reach (a), so Carbon's
          loop ended
  - [ ] 0.0.2-poc13 VGL27 keeps the managers' boots and gloves IDs (the maintainer,
    2026-11-09, after the PoC): managers keep the old format and Red for their own tests, so
    an official DLC whose boots/gloves IDs differ from what they sent (Studio's slot-based
    40-per-team block, 3745 for team 792's slot 05, against the old exports' own `k`/`g`
    IDs in a 25-per-team block) breaks their test CPKs against the official save.
    - [x] poc13a spec (2026-11-10): the legacy IDs' plan section and the block table
      `legacy_boots_blocks.txt`, on the branch `vgl27` alone since 2026-11-22 (DECISIONS
      2026-11-22 "VGL27's legacy mode leaves main")
    - [x] poc13b the upgrader's `legacy_ids.toml` (2026-11-10, SWE-2, landed first time)
    - [x] poc13a2 re-spec (2026-11-10 evening; DECISIONS 2026-11-10): legacy mode is the
      upgrader's `--legacy-ids`, the compiler reads the file's presence
    - [x] poc13c the upgrader's `--legacy-ids` (2026-11-10, SWE-2, landed first time;
      EU-SET-15 to 17)
    - [x] poc13d the compiler's legacy packing (2026-11-10, SWE-2, landed first time;
      TC-LEG-01/02)
    - [x] poc13e the block check, brought into the PoC (2026-11-11, SWE-2, landed first time;
      TC-LEG-03/04): /utg/'s wrong IDs refused (DECISIONS 2026-11-11)
    - [x] poc13f a legacy merge that clashes keeps the folder shared, packed under its
      old ID (2026-11-11, SWE-2, landed first time; TC-LEG-05, EU-SET-17)
    - [x] poc13g an out-of-block old ID reported once, on the folder that would pack it
      (2026-11-11, SWE-2, landed first time; DECISIONS 2026-11-11)
    - [ ] the maintainer's asks for the PoC if they fit (2026-11-10), each checked first.
      Bats keep their `quick_` names (the maintainer, 11-10)
      - [x] why /nepgen/'s `SWITCH EXCLUSIVE` became a shared gloves folder with one wearer
        (answered 2026-11-11, no change: its textures differ from the boots folder's)
      - [x] poc14 (SWE-2, two reworks): `dpfilelist_outdated` and `cpk_name_unlisted` Fatal
        at the preflight (TC-DEP-05, 08); the bundle's commented `data/settings.toml`
      - [x] 0.0.2-poc.3 built (2026-11-11; branch `1a731a94`, archive SHA-256 `991cc670…`,
        the exe `v0.0.2-poc.3`) in `4cc-studio-temp/poc/target/dist`. Look: Pending looks
    - [x] the embedded `dpfl`'s `4cc_99_test` renamed `4cc_90_test` on the PoC branch alone
      (`301c8b46`); main keeps `4cc_99_test`
    - [x] 0.0.2-poc.2 rebuilt with poc13e/f (2026-11-11; branch `9eafbfad`, archive SHA-256
      `1cabaa13…`): the Friendlies with `--legacy-ids` upgrade 36 of 39 and compile with only
      the expected Errors. Not checked in game (look: Pending looks)
  - [x] 0.0.2-ux1 (tier 2) the CLI's progress line and finding times (the maintainer, 2026-11-10;
    DECISIONS 2026-11-10): ux1a and ux1b below
    - [x] ux1a the upgrader's line (EU-CLI-12): `PipelineEvent::ExportNamed` names the output
      half, the parts are the files written into staging (no test for a failed read's part)
    - [x] ux1b `--timestamps` on `check` and `compile` (TC-CLI-13): the time on the event
      envelope (`PipelineEventEnvelope.made_at`)
    - [x] review rounds over ux1a + ux1b (`03ce3612..2ea6e27c`): Astra's round is tier 2's one
      paid round, so no Carbon loop. Astra A-ux1: 2 accepted (a test of `write_batches`' finish
      times, the plan's `duplicate_path` timing), its loop ended. SWE-2 S-ux1 r1 (three
      parts): 1 accepted (TC-CLI-13's `check` test asserts no stderr), its loop ended
  - [x] 0.0.2-chk 2026-11-12 (the lead): the library's compile is measured against our own
    checkpoints, not Red (DECISIONS 2026-11-12; `spec/team_compiler/testing.md`, the
    library paragraphs): `scripts/library_parity/checkpoint.py` (`write`, `diff`), the
    README's rerun order, RUNBOOK and AGENTS. Checkpoint `p11` written with the p11 run's
    frozen binary (`.tmp/library_parity/checkpoints/p11/`): 419 of its 469 inputs are
    still on disk (45 of the 50 gone were under `C:/Data/4cc/Lab/VGL26`), every CPK hashing as in
    that run. `library.py`, split for it, gives the p11 run's rows again on two inputs,
    against a clean clone of Red (the maintainer's checkout has an uncommitted
    `teams_list.txt`, which the script refuses). No review round (scripts and docs)
  - [x] 0.0.2-acc withdrawn scenarios out of the way (the maintainer, 2026-11-09): whole
    withdrawn areas in `docs/spec/withdrawn_ids.md`, runs of withdrawn IDs as range lines
  - [x] 0.0.2a JPEG XL sources (DECISIONS 2026-10-30; TC-TEX-22): `jxl` =0.8.0 decoded
    directly, built without AVX-512 (DECISIONS 2026-11-11); tier 1: Carbon, then Astra
  - [x] 0.0.2-ids the team's manager id (+4, u32) and home stadium id (+10, u16) on PES 17
    and 18 (DECISIONS 2026-11-11; `8cb837d6`, merge `395e734c`); tier 1: Carbon, then
    Astra
  - [x] 0.0.2-st15 the home stadium id on PES 2015 and 2016 (DECISIONS 2026-11-11;
    `9975abe6`, merge `9ae8e390`): the u16 at +6, shown live. Checked in game 2026-12-06 on both
    (`spec/pes_savefile/codec.md`; shots `.tmp/ingame/stadium/run/*_homeground_crop.png`); tier 1: Carbon, then Astra
  - [ ] 0.0.2b (tier 1) no BC7 encoding until the GPU encoder (`spec/libs/dds_convert.md` "Target codecs
    and CPU encoder"; DECISIONS 2026-10-30): PES 19–21 encode as
    PES 15–18, BC7 sources kept; the Compiler's tests and goldens that expect BC7
    follow, and the library parity against Red re-run (Red ships BC3). Pulled into the
    0.0.2-poc bundle (the maintainer, 2026-11-06). With it, uncompressed sources stay
    uncompressed (`spec/libs/dds_convert.md` "In-process DDS conversion (replaces texconv)";
    DECISIONS 2026-11-06), a pre-Fox main kit texture excepted. → verify also: the
    maintainer's PES 21 test compile (`.tmp/release_0_0_1/0_0_1/manual_run2`, about 1:30
    with BC7) re-timed; its 45 DXT5 sources pass through either way, and its three
    uncompressed 4096 × 4096 sources (`kit.dds` twice, one `shirt.dds`) were the only BC7
    encodes and now encode nothing, so a run still slow after this step sends the profiling
    of 0.0.2d elsewhere. Landed:
    - the code (SWE-2, the commit "no BC7 encoding; uncompressed sources stay uncompressed"),
      the spec moved (the deferred GPU part stays in the plan); `just gpu-tests` not run
    - an uncompressed 1030 × 513 texture draws right in PES 2017, the same as one at 1032 × 516
      (2026-12-04, `.tmp/lead/ingame_div4/findings.md`)
    - re-timed 2026-11-06 (`.tmp/0_0_2/poc/retime.py`): 0.8 s wall where BC7 took about 1:30
    - in game on PES 2019 2026-11-07 (`.tmp/0_0_2/ingame/poc/findings.md`, `s42`-`s44`): the
      4096 `kit.dds` kept uncompressed loads and Edit mode draws the shirt; the seasonal
      logos not seen, which Edit mode never places (look: Pending looks)
    - Astra A-nobc7 r1 (3 accepted) and its rework 2026-11-08; SWE-2 S-nobc7 r1 2026-11-11
      (3 accepted, among them `texture_not_div4` skipping a pre-Fox texture written
      uncompressed, DECISIONS 2026-11-11; look: Pending looks), its loop ended
    - [x] Carbon's round, 2026-11-23 (at `ca8559a1`, rulings "C-nobc7 r1"): 6 accepted, none of
      reach (a), which ends Carbon's loop. The lead's texts `f05659ef`; the tests for each
      place that keeps or encodes an uncompressed source, SWE-2 slice N1, merged `6b5ace55`.
      SWE-2's round over both (rulings "S-n1 r1"): 3 accepted, none of reach (a); the lead
      widened the scenarios and the BC7 texts, and the two test helpers now check that the
      texture each writes is stored uncompressed (`64a79e9c`). Astra's round 2 through Devin
      (rulings "A-nobc7 r2"): 2 accepted, none of reach (a), a help line and a test comment
      (`65d2ee4d`); SWE-2's round over them ("S-a2 r1"): 2 accepted, none of reach (a)
      (`2544b106`). The review loops are done
    - the same run's PoC look passed: /dbg/ and /4ccg/ upgrade and compile clean (about 2 s
      for both), and the 8 players checked show their own faces and bodies
  - [x] 0.0.2c the illegal formation check (`plans/aatf_rules.md` "The illegal formation
    check (0.0.2)"; DECISIONS 2026-10-31, P46 accepted; 2026-11-12 "An illegal formation is
    one only a tool outside PES can make"): what the stock screens can produce, read from
    PES 2017's exe, then looked at in game on `PES2017.exe.old5`; then the plan's rule, its
    Acceptance, and the slice
    - [x] the first reading, 2026-11-12 (Opus, `.tmp/0_0_2/formation/research/report.md`):
      the Whack Patch's 25 runs read; no area refusal among them, a match-time rewrite of
      the line counts and the drag's re-pick switched off
    - [x] the second reading, 2026-11-12 (Opus, `.tmp/0_0_2/formation/research/report2.md`):
      the drop's offers per spot (two area tables, PES 2017's first equal to
      `team_widgets`'), the menu, the swap, the per-set positions; the test's four clauses,
      no line counts; a formation breaking each clause
    - [x] six defenders and seven midfielders tried in the stock screen (the maintainer,
      2026-11-12, two captures): the drop is refused with a no-entry sign, so the screens
      do count lines and the second reading's "no line count" is wrong
    - [x] the limits, from the maintainer's looks, 2026-11-12: forwards 1 to 5, midfielders
      1 to 6, defenders 2 to 5, each a refused drop; where the exe decides it is unread
      and not needed for the check
    - [x] the sixth clause (the maintainer, 2026-11-12: overlapping starters are refused,
      at the distance the editor's pitch already swaps at): two outfield starters no
      more than 8 units apart across and 2 up or down, each inside the other's marker box
    - [x] the game's own formations and the cup saves under the six clauses, 2026-11-12
      (Opus, `.tmp/0_0_2/formation/census/report.md`, the tally rerun by the lead): none
      of PES 2017's 3,198 own formations and none of the cup's in ten PES 2017 and ten
      PES 2021 saves breaks a clause; PES 2016 and 2019 saves hold 35 distinct breaks
      under PES 2017's tables; the preset list was not found in the game's data, and
      clause 6's box catches nothing anywhere (the plan's "Still open")
    - [x] each clause looked at in game under the stock exe, 2026-11-12 (SWE-2, pad and
      OBS; `.tmp/0_0_2/formation/ingame/findings.md`, the kept saves under the clauses in
      `.tmp/0_0_2/formation/census/looks/`): the game draws and saves a broken formation
      as stored (the keeper drawn on his own spot); a drop repairs the starter it moves;
      the fifteen presets pass; the screen swaps up to 11 across and 3 or 4 up or down,
      and clause 6 keeps 8 by 2 because the game's own formations hold pairs inside that
      box. The Whack Patch's exe is back as `E:/PES2017/PES2017.exe`. Ten other teams of
      the live cup save break clause 2 or 3 (made under the patch or a tool: what the
      warning is for)
    - [x] the plan's rest and its Acceptance 2026-11-12 (the lead; DECISIONS 2026-11-12):
      one warning per fielded set, the rule in `pes_savefile`, the fixtures, SE-AATF-09,
      SE-GUI-76
    - [x] the same looks on PES 2019, 2026-11-13 (SWE-2, pad and OBS;
      `.tmp/0_0_2/formation/ingame19/findings.md`, the kept saves under the clauses in
      `.tmp/0_0_2/formation/census/looks19/`): the same rule on every point, the fifteen
      presets equal to PES 2017's spot for spot, every set the game wrote passing under
      PES 2017's tables; the check runs on PES 2017 and PES 2019 (DECISIONS 2026-11-13).
      PES 2019 writes all three sets of a preset alike. The cup's PES 2019 save the looks
      ran on holds six other teams breaking clause 3 or 4 (/b/, /co/, /d/, /tg/, /toy/,
      /x/: a tool's work, what the warning is for). The live PES 2019 save (VGL27's
      Friendlies save, another profile's) is refused by this install with "Create Edit
      Data?", so the looks ran on a test save built on the maintainer's own save of
      2026-10-13; the live save is back in place, byte for byte
    - [x] slice a 2026-11-13 (`eb6b96e0`, Opus and the lead; merge `8c528582`; the lead's
      rerun of `pes_savefile`, `team_widgets` and `save_editor`, clippy, fmt):
      `Formation::illegal_breaks` and its `FormationBreak`s in `pes_savefile`'s
      `model/formation_rule.rs`, the area tables and the wide positions moved there from
      `team_widgets`' drop rule; tested on what PES 2017 and PES 2019 made themselves
      (938 and 506 formations in `tests/fixtures/game_formations_pes17.txt` and
      `_pes19.txt`, built by `.tmp/0_0_2/formation/fixture/make_fixture*.py`) and one
      formation per clause; `team_widgets` pins the rule's reaches to its marker box and
      its row reading to what a drop offers
    - [x] a's SWE-2 review 2026-11-13 (S-rule r1, 4 of 5 accepted, the loop ends;
      `dd28365b`)
    - [x] slice b 2026-11-13 (Opus, the same session, and the lead; merge `299551ad`; the
      lead's rerun of `pes_savefile`, `aatf`, `team_widgets` and `save_editor`, clippy,
      fmt; SE-AATF-09, SE-GUI-76): the host raises one `IllegalFormation` warning per
      fielded set that breaks the rule, on PES 2017 and PES 2019 saves, unless the
      ruleset allows illegal formations; it carries the eleven starters' names and
      positions for its words; it lands after the players' rows and before the script's
      own team rows. A team viewed from a Team TOML with no tactics would hold all-zero
      formations and warn: nothing reaches that today, the Team creator's check will
      (to settle in its phase). Look: checked 2026-11-15 at `4b9f2258`, card
      `look-illegal-formation`; the maintainer's look 2026-11-17: fine
    - [x] b's SWE-2 review 2026-11-13 (S-warn r1, 1 of 2 accepted, the loop ends): the
      pitch's own range let a member make what the check warns about, which is 0.0.2-range
  - [x] 0.0.2-range with illegal formations off, the pitch holds an outfielder in the game's
    movable range, x 5 to 99 and y 4 to 47, by a drop's snap and the popover's X and Y, on
    every version (S-warn-1; DECISIONS 2026-11-13; `plans/save_editor.md` "Editing UI", the
    popover's paragraph on X and Y; today `snap` and the steppers of
    `team_widgets/src/pitch/` use `GRID_X` 104 and `GRID_Y` 48)
    - [x] its Acceptance clauses 2026-11-13 (the lead): SE-GUI-42's last six, the range's
      four ends by a held marker and by the steppers, and a stored x 2 stepping in to 5
    - [x] the slice 2026-11-13 (`cb1ee954`, SWE-2 and the lead's rerun: `team_widgets`
      258, `save_editor` 852 + 57, clippy, fmt): `outfield_range` gives a drop's snap and
      the popover's steppers their ends; the same commit moves PES 2015, PES 2016 and
      PES 2018 to PES 2017's pitch (the maintainer's pictures, 2026-11-13, measured:
      `plans/save_editor.md`, "Each version draws its own screen's pitch"). Nothing
      else of the pitch treats PES 2017's screen apart: the keeper's marker and the
      spot mapping are one set of constants for every version
    - [x] its SWE-2 review 2026-11-13 (S-range r1, 3 of 6 accepted, the loop ends with
      its rework, SWE-2 and the lead's rerun: `pes_savefile` 419, `team_widgets` 260,
      `save_editor` 852 + 57, clippy, fmt): the arrow keys on the popover's focused X or
      Y stepped past the range's ends, so the number is clamped when it reports a
      change; the range is read from `formation_rule` (`MOVABLE_X`, `MOVABLE_Y`, now
      `pub`) instead of written twice; two tests' position asserted. Issues: the keys'
      step itself
  - [x] 0.0.2d 2026-11-13 (the lead): a compile timed against Red, after 0.0.2b. Ours
    6.16 s (5.90 to 6.34), Red 57.06 s (52.74 to 58.14): three runs each, wall time, the
    median, PES 2019, no deploy, ten of the VGL27 Friendlies' Day 1 exports (three more
    name teams no list holds), ours the release exe at `cb1ee954` on the exports our
    upgrader wrote from them (18.5 s once for the thirteen, archives unpacked), Red at
    `1a48fa5` in a copy of its folder on the old ones, its run unpacking the archives
    too. No stage of ours costs what Red's whole run does, so no step follows and no
    sampling profiler was run. Not the export the maintainer timed at 1:30 (`egg Midcup
    Big`): it predates today's format and no longer passes the checks; that run encoded
    BC7, which 0.0.2b took out. Not looked into: our CPK is 946 MB to Red's 1,286 MB.
    Scripts and logs: `.tmp/0_0_2/prof/`, `4cc-studio-temp/prof/`
- [ ] with Release 0.2.0 (the maintainer, 2026-11-12): the response-time gate at the
  checkpoint (`plans/core/development_plan.md` "Release 0.2.0"); its first step only
  reports the medians
- [ ] later, once enough tools ship for it to filter anything (the maintainer's idea,
  2026-11-12, to design then, not ruled): roles in the sidebar. Above the tool list, with
  a separator between, a member's role (Manager, Aesthetics maker, Aesthetics helper,
  Tactician, Organizer, Streamer), and the list then shows only that role's tools. Open
  points from the first discussion: a filtered list moves the icons when the role changes,
  against the rule that they never move (0.0.2-sel), so a role is a setting made once more
  than a switch; several roles at once, and an "every tool" choice as the default so no
  tool is hidden from a member who never picks; six rows above the list against one
  control; the role to tools table itself, the Save editor falling in nearly every role.
  The maintainer's additions: Manager is Aesthetics maker and Tactician together, those
  two being for members of a team's council who hold one part of it; and the program asks
  "So who are you?" at startup, the roles on a ring with an icon each and a "Don't ask
  again" checkbox in a corner (the lead's points on it: ask on the first start and while
  no role is set rather than at every start, the same choice reachable later from the
  sidebar or Settings, the ring usable from the keyboard). Settled with the maintainer:
  the sidebar shows the current role as one compact control, not the six listed, the
  ring being where a role is chosen
- [ ] after 0.2.0 (the maintainer, 2026-11-12: "no real need for it, but it's a nice to
  have"): a shorter text for the Save editor's Ctrl+C. The copy is a Team TOML document
  (0.0.2-clip), and the writer lists every unset key as a commented line: about 305 lines
  for a player's stats, 143 for a preset. A form without the unset keys needs a writer
  option in `pes_savefile`'s `team_toml`
- [ ] for Release 0.1.0 (the maintainer, 2026-11-17; DECISIONS 2026-11-17 "a tactical patch
  from the exports' Team TOMLs"): the Compiler's tactical patch, a team export's Team TOML's
  tactics gathered into one patch in the download folder and applied to the save only on
  the organizer's yes to the run's closing question (`plans/team_compiler/pipeline.md` "6.
  Post-processing"), from `team.toml` at the export's root (DECISIONS 2026-11-17); its
  scenarios first
  - [ ] before it: the maintainer's "universal export" (the Team TOML and music in one
    export), remembered as devised but written nowhere; to be talked through with the
    maintainer when its time comes (2026-11-17)
- [~] **pitchring** the Tactics pitch's turf meets its border in the corners, where grey showed between them (the
  maintainer, 2026-11-17, card `look-tactics-gaps`; then 0.1-pitchring). Built on the branch `sk/pitch` (`889b7f226`),
  which merges after 0.0.3's cut. Looked at in the built window at 100%; the look at 200% is owed. The
  batched Astra round reads it with the branch
- [ ] after 0.0.2 (the maintainer, 2026-11-15; DECISIONS 2026-11-15 "the File menu: the
  picker and the writes first"): the Ruleset editor's File menu takes the Save editor's
  layout: its picker, Save, Save as… with Ctrl+Shift+S, Recent files, Close file with
  Ctrl+W, Exit with Ctrl+Q (`plans/ruleset_editor.md` to edit first). It waits until the maintainer
  calls the editor's draft buildable
- [~] **ruleslines** the Ruleset editor's window lists a refused file's problems as text
  (`Line 12, column 39: …`, `tiers[1]: …`) in place of `key=value` fields, and the command line keeps every
  tool's shared form (DECISIONS 2026-11-15 "the Ruleset editor's findings read as text in its window").
  Built on the branch `sk/rulesundo` (`e4744bc47`)
- [ ] after 0.0.2 (the maintainer, 2026-11-15; DECISIONS 2026-11-15 "Each screen is measured
  against its draft in the tests (P57)"): each built screen compared with its draft by a
  headless test (`plans/core/gui.md` "Prototypes before implementation", the "Measured against
  the draft" bullet): the recording script (from `draft_compare.py`'s draft side) and its
  fixtures with the draft's hash; `draft_compare.py`'s matching rules ported to Rust test
  support; one test per screen of its list. Then, if still worth it: `egui_kittest`
  (dev-dependency) for the colour and weight checks
- [~] **shirtnum** a team file import writes a shirt number past the target's range as the range's end,
  listed among its notes, in place of refusing the file (DECISIONS 2026-11-15 "A shirt number past the
  target's range is clamped"). Built on the branch `sk/shirtnum` (`8020e2eb1`,
  now in `sk/findings`, worktree `4cc-studio-temp/sk_squad_s3b`), which merges after 0.0.3's cut: `gbfg_vgl27.ted` imports into a PES 2017 save,
  its 420 and 450 written as 255
  - [x] **S1shirtnum** 2026-12-04 its SWE-2.1 round, which ends the SWE loop: three accepted, fixed in `633aef440`. Then
    the batched Astra round
- [ ] after 0.0.2 (the maintainer, 2026-11-15): docstrings: every doc comment of the codebase reread under the Shakespeare rule's
  docstring part (`~/.claude/rules/shakespeare.md`: readings 1 and 2, reading 3 as
  reference text). The maintainer decides whether SWE-2 or Opus runs it. The trial,
  2026-11-13: SWE-2 on `fpc`
  and `vtree` (branch `text/docstrings`, worktree `4cc-studio-temp/docstrings`, one commit,
  not merged; brief and report in its `.tmp/docstrings/`): 104 blocks read, 15 edited,
  mostly chained sentences split, three pointers given their file, one stale claim found
  and reported (`StripStyle` "as booleans"); one slip in fifteen (a source pointer moved
  onto a sentence it does not support), corrected by the lead. For the full pass: one
  crate per brief, the trial's brief as the model, plus "a pointer or citation moves only
  with the sentence it documents"; the lead reads each edit against the code
- [ ] after 0.0.2 (from 0.0.1's la, b-3): `aatf`'s nine fixture modules' repeated tests
  become helpers (`.tmp/topics/lib_audit/rulings.md`)
- [ ] after 0.0.2 (from 0.0.1's cv13; the maintainer, 2026-11-01: "It can wait"): the
  window's first frame under load. The target is under one second, two at most: met at rest
  (528 ms as is, 419 with DX12 alone), missed under CPU contention (2.5 s, 1.8 s with one
  backend), which is not accepted where disk contention is
  (`.tmp/release_0_0_1/0_0_1cv/cv13_times.txt`, `.tmp/0_0_2/cv13/cv13_load.txt`). Next, on a
  quiet machine: more rounds of `cv13_load.py cpu` and `cv13_who.py` to find the process the
  start waits on (a WPR trace needs an elevated prompt, so it is the maintainer's); then
  whether eframe's wgpu runs on one backend (`studio_core` `shell/window_size/mod.rs`
  `native_options`; about 130 ms at rest)
- [~] **aatflist** Multi-team AATF's report draws the teams in view alone: the others' rows took about 21 ms of each frame. Built on
  the branch `sk/aatflist` (`7c59458ea`), which merges after 0.0.3's cut
  - [x] **S1aatflist** 2026-12-04 one SWE-2.1 round over it and over `pitchring`: nothing accepted. Then the batched Astra round
- [x] after 0.0.2 (from 0.0.1's cv23b and cv23c): a team was read again by each call into its rules file. Done 2026-11-27
  (**AATFSPEED**)
- [ ] after 0.0.2 (from 0.0.1's cv7): split the modules past a thousand lines, with the tests'
  pass below: `save_editor` `view/mod.rs` (1,672 lines), `view/interchange.rs` (1,484),
  `team_widgets` `pitch/mod.rs` (1,600) and `tactics/mod.rs` (1,292)
- [~] **rulesundo** the Ruleset editor's undo merges a run of steps to one value as the Save editor's does
  (`plans/ruleset_editor.md`, the undo paragraph). Built on the branch `sk/rulesundo` (`db2836d67`,
  now in `sk/findings`, worktree `4cc-studio-temp/sk_squad_s3b`), which merges after 0.0.3's cut
  - [x] **S1rules** 2026-12-04 one SWE-2.1 round over it and over `ruleslines`, which ends the SWE loop: two accepted, fixed in
    `7741bb94d`, where a save also ends the run, as in the Save editor. Then the batched Astra round
- [x] mutfast (2026-11-19, `7feea20c`, `aa9928dd`): mutation runs test each mutant with
  cargo-nextest, which stops at its first failing test: a caught save_editor mutant's tests
  took 28-162 s against 303-771 s under `cargo test`, and the whole suite about the same
  (444 s against 418 s). The VPS has cargo-nextest 0.9.146
  - [x] Carbon's rounds on the change (`7feea20c..aa0f62ee`), 2026-11-20: three rounds, 8, 8
    and 5 accepted, the last none changing a run's outcome; reworked in `246a988c`,
    `9a66b2b8` and `7fc3d374` (rulings `.tmp/duck_rulings_nextest.md`)
- [ ] after 0.0.2: a crate whose mutation-run estimate passes a budget (about an hour a
  side) runs detached from the checkpoint, which closes on the rest (save_editor's held one
  ~12.5 h before mutfast)
- [ ] after 0.0.2 (from 0.0.1's f6, the whole-crate mutation runs' two design findings):
  - `team_widgets` `pitch/popover.rs` `slot_popover`'s outside-press focus surrender is
    unobservable under egui 0.37 (`Focus::end_pass` drops an undrawn widget's focus; the
    DragValue commits as typed), so the block and its "cannot end on its own" comment look
    removable: check against an egui upgrade first
  - `save_editor` `abilities.rs` `playable_positions`' `column_width` measured 350 against
    an available 350 over the whole suite (9,008 frames), so its `max` and `+ CELL_PADDING`
    decide nothing where the tests look; whether a wider window or font ever makes them
    bind is unmeasured, its `+` -> `*` mutant a survivor until that is settled
- [ ] after 0.0.2 (from 0.0.1's f7; the maintainer, 2026-11-04: tests are code,
  `CONTRIBUTING.md` "Tests are code"): the tests' design-health pass. The ranking is
  `.tmp/after_cut/f7/files_w8.txt` (`clones.py --files --window 8`); `aesthetics_export`'s
  `validate/tests.rs` is done (split into eleven files, 15 of 29 clusters into tables and
  helpers). The window-8 ranking also counts a file's scenario idiom (one call over a
  listing, then one assert), which is not copied setup, so briefs target runs of ten shaped
  lines or more. The handoff's rules: `.tmp/after_cut/f7/handoff.md`.
  - the ranking's other top files, each split by concern as a pure move
    (`pure_move_check.py`, its own commit) before its helpers are extracted
  - every other test module past a thousand lines split the same way, in due time (117
    files at `69687460`); meanwhile a diff that grows one splits it first
  - for 0.1.0 (the maintainer, 2026-11-15: "That would never happen in real life, please
    be mindful of overengineering"): every test module read for tests of inputs no member
    makes, and the production branches that exist only for them (two inputs in one frame, a
    key in the frame between a state change and its dialog, bytes no game or tool writes,
    crafted files); each removal ruled by the lead with the reach it lacks, in the same
    brief as the module's split -> verify: per module the tests and branches removed with
    their rulings, the suite green after each
- [ ] after 0.0.2 (the maintainer, 2026-11-16): the Tactics editor's arrangement setting
  (`plans/save_editor.md`, the "one grid" paragraph's "arrangement"). Waits on the
  maintainer, who provides 4ccEditor's layout; then the draft, then one slice.
- [ ] after 0.0.2 (the maintainer, 2026-11-16): a Snap audit of stale comments, beside the
  citation audit: per function, its doc and inline comments, its body and the same file's
  functions it calls; Snap answers whether a comment states something the code does not do.
  Measure first: the comments the review rounds accepted as stale (`.tmp/duck_rulings.md`,
  reach (d)), each at the commit its reviewer read, against the same comment after its fix;
  build the recipe only if Snap separates them about as well as it does citations (AUC 0.995).
  It shares the Snap client (keys, cache, request) with `citation_audit.py`. It cannot see a
  comment wrong about another file (a doc listing its callers).
- [ ] after 0.0.2 (the maintainer, 2026-11-12: "it can wait"): the drafts draw from a palette as the app does (the maintainer,
  2026-11-12: "The draft should ideally use a palette like the app does"): every colour
  that follows the theme is a variable of the host page named as `studio_core`'s
  `theme.rs` names it, with a light value beside the dark one, and the settings' Theme
  choice switches them; the colours that follow no theme (the pitch, the medals, a
  name's own codes, the sample data) stay literals, marked as such. Measured 2026-11-12
  (`.tmp/0_0_2/undo/colour_census.py`): 160 hex literals outside the 17 variables, 75
  distinct, 116 of them in `save_editor.js`. A pure refactor first, proven by
  `draft_shots.py` showing no changed shot on the dark theme; then the light values.
  Opus, when no draft edit is in flight
- [x] **undobar** 2026-12-04 the unsaved changes list's sideways scroll bar at its bottom edge (the maintainer, 2026-11-13:
  "something we will have to fix"). Nothing to fix: the built list already draws it there, on a list both tall and wide,
  before any scrolling. The pictures that showed it missing were a browser's drawing of the list, not the app
- [ ] after 0.0.2 (the maintainer, 2026-11-14): PES 2017's two numbers, the live caller
  trace. The maintainer plays one exhibition with the automatic levels on while
  `.tmp/num17/watch.py`, extended to log the return address and ECX at the field copier's
  hit (`0x0311e929`), names the match code that copies the presets; that destination's
  readers are the match's converted form (`4cc-studio-temp/pes17_re/out/report_re.md`
  section 4). If it shows the two numbers unused, SE-GUI-71's labels and second lock are
  revisited
- [ ] after 0.0.2 (the maintainer, 2026-11-14), each version's turn as its support is stated:
  whether PES 18 to 21 read the two numbers. Marco's PES 21 finding (both ignored,
  `spec/pes_savefile/model.md` "Player/team/tactics model") is a claim to verify; PES 20 is
  expected to match PES 21, and PES 18 and 19 may not use the bytes either. Until then
  SE-GUI-71's labels and locks hold on PES 17 to 21 alike
- [ ] after 0.0.2: the Tactics pitch of the versions not measured yet (`plans/save_editor.md`
  "Each version draws its own screen's pitch"; until then PES 2015 and PES 2016 draw PES
  2017's, the maintainer, 2026-11-13: "more similar to 17", moved by 0.0.2-range). Settled
  2026-11-13: PES 2019 is PES 2021's, PES 2018 is PES 2017's (0.0.2-range moves it), and
  PES 2020 is taken as PES 2021's unmeasured (the maintainer). PES 2015's is a third
  screen, not a third `PitchLook`: on the maintainer's two pictures
  (`C:/Data/Pictures/ShareX/2026-11/PES2015-1.1.9.2-wip_2026-11-13_06-18-22.png` and
  `_06-19-09.png`) the pitch is 348 by 454 where ours is 320 by 384 (0.77 wide to tall
  against 0.83), with touchlines, solid white lines, a centre spot, about eighteen bands
  of 25 rows under a brightness gradient (dark at both ends, `#055e01`, to `#157808` at
  the halfway line), and its markers are dots with the name above, no portrait and no
  badge. So it needs its own canvas shape, its own mapping of the stored spots and its
  own markers, each to measure. PES 2016's is between the two (three pictures,
  `PES2016_2026-11-13_06-23-03.png`, `-18` and `-24` in the same folder): PES 2017's
  seven bands at PES 2017's row scale (the inner five 53.4 tall, edges on rows 46, 100,
  153, 207, 260, 313 of 360) and its penalty box (133 wide) and goal area (60), but the
  pitch is 275 wide by 360 (0.76, PES 2015's shape), the turf olive (`#426522`,
  `#4d712a`), the lines stronger, with touchlines and a centre spot, and a marker is the
  name over a position badge over the overall, no portrait. So it too needs its own
  canvas width, mapping across and markers
- [ ] after 0.0.2: Live AATF in a native window of its own (the maintainer, 2026-11-01; the
  embedded one is cv28): an egui viewport (`show_viewport_immediate`, the embedded window as
  its fallback where the platform has no second window), not always-on-top (desktop-wide, so
  it would cover other programs; a member moves it off Studio's window instead) → first
  measure what a second viewport costs per frame on the maintainer's machine, and what focus
  and the keyboard shortcuts do across the two windows; then the plan's paragraph, its
  scenario and a slice
- [ ] after 0.0.2: the pitch's name scroll delays as the game's (the maintainer, 2026-11-01;
  `plans/save_editor.md` "Tactics editor", the marker bullet's scrolling name: the editor
  starts every name together, the game staggers them by a rule not established) → first measure in PES
  2017 on captures of a whole lineup whose names overflow, over several 13.5 s periods: each
  name's delay from the team screen opening to its first scroll, against its slot, its
  position and its width; PES 2019 the same if 2017's rule is unclear; then the plan's
  sentence, a scenario and a slice
- [ ] after 0.0.2: the pitch's portraits from the team's aesthetics export first (the
  maintainer, 2026-11-01): before the PES folder's `download/` CPKs (`plans/save_editor.md`
  "Tactics editor", the Portraits bullet), the Save editor looks in the exports folder
  (`exports_folder_path`) for the shown team's aesthetics export and takes every portrait it
  holds from there; `download/` stays the fallback for each player the export has none for,
  and the placeholder after both → first read how the Compiler finds an export's team
  (`aesthetics_export` `resolve_identity` over the teams list) and which player a portrait
  belongs to (`spec/aesthetics_export/player_folders.md` "Savefile identity" and
  "Portraits": a player folder's `portrait.*` or the standalone `Portraits/NN.*`, any
  accepted format, a conflict between the two), and reuse both rather than a second reading.
  While any shown portrait came from the export, a Refresh button, a symbol button (the
  suite's icon set, a tooltip naming it), stands at the pitch's top right and reads the
  export's portraits again, so a member iterating on a portrait sees each change without
  reopening the save (the maintainer, 2026-11-01). Then the draft (the button's place
  against the Set PES path button's bottom right), the plan's paragraph (what a malformed
  or ambiguous export does, off the UI thread as the CPK read is), its scenarios, and a slice

### Release 0.0.3

- [ ] **NEON** the paid review rounds owed to Gemini 4 Carbon, run on Gemini 4 Neon High since the maintainer's ruling
  (DECISIONS 2026-12-05). Each named item holds its surface, its commits and its rulings; the round's ID is
  `N<round><surface>`. Which login runs Neon, and when it can, is in the `duck` skill's routing table; the
  handover's Waiting line says what these rounds wait for. Launch with `launchcheck.py neon && run_detached.py
  ... duck.py --reviewer neon <brief>`, after `git add -A` in the run's folder: since 2026-12-06 Neon runs commands as the
  SWE-2.1 rounds do (the `duck` skill, section 2d). In order, the cost of a wrong result first:
  - [ ] the Tier 1 debts of 0.0.2: `0.0.2-revdebt`'s "interchange and export settings" and "the Export upgrader's poc
    fixes", and `0.0.2-cli`, each Neon's loop before Astra's
  - [ ] the Tier 2 rounds: `0.0.2-similar/p61`, `0.0.2-revdebt`'s other surfaces, `0.0.2-sel`'s round 2, `0.0.2-inst`,
    `0.0.2-upgall`'s round 4 (after its `--help` item), `0.0.2-wheelside`, and `0.0.2-frames`' edges part if no round
    has read it yet; `SQUAD/s5/leavegp` (its SWE loop ended 2026-12-06: `f1305eb4b` and its tests' fix), ahead of
    the 0.0.2 debts since it ships in 0.0.3; `CLOSEFLASH` (its SWE loop ended 2026-12-06: `1d4244546` and the
    plan's Wayland sentence): `N1closeflash` is ruled and fixed (the issue `CLOSEFLASH` has its counts); `N1leavegp`
    is ruled, its fixes the item's `leavegpfix`;
    the stat names (`d3b`): one round over all their commits together (`70e8bf0be`, `17816ba55`, `7618a558d`,
    `d1e0584a0`, and `names21`'s merge `0d0428e4d`), never one over `70e8bf0be` alone. Round `N1statnames` is
    briefed: `.tmp/statnames_n1.md` in `4cc-studio-temp/review_statnames_n1` (at `0d0428e4d`, the diff from
    `70e8bf0be`'s parent cut to the change's paths, the SWE rulings, `duck_rulings.md` and the games' crops beside it),
    ruled 2026-12-06 (`.tmp/lead/rulings_statnames.md`): 7 of 8 accepted, three tests that skip rows of the names'
    table and four texts listing too few surfaces or the stats' order without PES 2020's two last, none of reach
    (a), so the stat names' reviews end. The plan's item and the draft's comment are fixed by the lead (uncommitted)
    - [x] **statnamesfix** the tests and doc comments, one slice on SWE-2 Flash, landed first time (`784493c24`,
      merge `4c600d66d`): every stat on every version asserted, each test red on its named wrong versions by
      `perturb_check.py` (rerun by the lead); its fixes owe no round
  - [ ] **hair** the hair the game loads by name on PES 15-17 (`REL003/hair` and its `noxml`, with `SURV1205`'s removal
    of the clause), Tier 1: merged with SWE-2 rounds only (`S1hair`, `S2hair`), so it owes Neon's loop, then Astra's,
    each round over the six commits together (`af6d806b0`, `7c28dadb5`, `44c8dd8e0`, `c4d47fa43`, `1a398d861`, and
    `S1surv`'s fixes `f1b25ba06`). Round `N1hair`, brief `4cc-studio-temp/review_hair/.tmp/n1hair.md` (a worktree at
    `5bdb6bd70`, with the diff `hair.diff` and the SWE rulings `rulings_hair.md` beside it), ruled 2026-12-06
    (`.tmp/lead/rulings_hair.md`): 6 of 9 accepted, none of reach (a), so Neon's loop ends. The by-name hair in a
    folder with no `face.xml` still had its materials compared (no real export reaches it: the 7 such folders on this
    PC are referee source models); three tests passed on wrong versions; the help, the catalog row, the spec and a
    module doc still said an own `face.xml` packs only what it names.
    - [x] **hairfix** the six fixes, one slice on SWE-2 Flash, landed first time (`846369ffa`, merge `69306e35a`):
      each test seen red on its named wrong version by `perturb_check.py`; the lead added TC-XML-25 for the subfolder
      test and the hair's exception to `pipeline.md`'s step 4, which the sidekick flagged
    - [ ] Astra's loop over the hair commits and `hairfix`, its brief copying the rulings' real-data counts; waits,
      as the other Astra rounds of 0.0.3 do, on the maintainer's choice of route (questions card "The last three
      Astra rounds of 0.0.3")
  - [ ] `HELDA1`, below, by tier, after `A1mips`
  - [ ] **extra** an extra pass over the most vital code (the maintainer, 2026-12-05: Neon is known as a quirky model, so
    it may see latent issues the other reviewers missed). Each part is one whole-module read at main's HEAD against its
    spec sections, not a diff: since `v0.0.2` the reviews read diffs, and the code under them was last read whole at its
    phase's converge. Ranked by what a defect costs: bytes a member's save or the game reads written wrong and silently,
    then lost data, then a crash on a real input, then a test that passes on wrong code. One round per part; its
    accepted concerns are fixed in a slice with a SWE-2.1 subloop, and a part gets a second Neon round only by the round
    rule. A part is one surface, a crate or a group of modules doing one job, whatever its size, with no size cap (the maintainer,
    2026-12-05); a part past about 300 KB is read in rounds over its module groups, since a whole-crate round of
    1.6 MB read a quarter of its files and listed all clean (`savefile`, 2026-12-06), and every round's reads are
    counted against its files before it is ruled. The parts that cover a Tier 1 debt above take its Neon loop,
    the debt's commits named in the brief as a focus. Sizes are of code with its inline tests. Each part's brief
    states under Settled which format variants the files on hand use (a census of them run before the brief, as
    `.tmp/lead/cpk_census.py` did for `cpk`; it counts the repository's own folders, `4cc-studio` and
    `4cc-studio-temp`, as a group of their own, and each Settled row names where its variant lies: members' exports,
    the games' files, the community's tools, or tests only), that a concern about a function's input names the caller passing it,
    and that speed is weighed per file or per entry against the work beside it (a disk read, the entry's content).
    In order:
    - [x] **cpk** first, as Neon's trial: `cpk` and `fpk` (about 115 KB), the archives every compile writes; its result
      (accepted concerns, usage spent) decides whether the rest goes on as planned. Round `N1cpk`, brief
      `4cc-studio-temp/review_neon/.tmp/n1cpk.md` (a worktree at `1a2d00029`), ruled 2026-12-06
      (`.tmp/lead/rulings_cpk.md`): 6 of 15 accepted, five tests that pass on wrong code and one wrong doc comment,
      none of reach (a), so Neon's loop on the part ends. Three of the rejected concerns imagined CPKs storing
      tables in ways none of the 2,412 on this PC do (census `.tmp/lead/cpk_census.log`). The trial's result,
      2026-12-06: the pass goes on as planned, with one change. Neon found real test gaps and wrong doc lines here,
      and the savefile part's first round a real defect, but that round read only a quarter of its 1.6 MB
      surface and called the rest clean; so a part past about 300 KB is read in module groups with each round's
      reads counted (below), and `sfA` and `sfB` read their groups whole. What the rounds cost is read from the
      account, not written here
      - [x] **cpkfix** the six fixes, one slice on SWE-2 Flash, landed first time (`ec4ae570c`, merge `ec7a43534`):
        ten wrong versions, each red by `perturb_check.py`; the CRILAYLA error tests build their streams in the test
      - [x] **S1cpkfix** its SWE-2.1 round over `ec4ae570c` (the `extra` pass's subloop for a fix slice), ruled
        2026-12-06 (`.tmp/lead/rulings_cpk.md`): 5 of 5 accepted, none of reach (a), so the subloop ends. Two tests
        still passed on likely rewrites (a sort by lower case or file name, a copy loop checking its length
        first), two doc comments were wrong and two tests copied one stream; the lead's fixes `197dc4786`, each
        rewrite seen red, merge `d2a94eb2c`
    - [~] **savefile** `pes_savefile` whole (about 1.6 MB with its tests): the save's bytes, encryption and
      checksums, every field's place per game version, the aesthetics patch and the interchange file, covering
      `0.0.2-revdebt`'s "interchange and export settings" (its commits `fb42b800`, `7b2e9ea2`, `3667be9b`, `b222d710`
      named as a focus, their diffs in the brief's folder). Its census (`.tmp/lead/savefile_census.py`, log
      `savefile_census.log`): 238 distinct saves load, the other 69 files named like a save are shortcuts, bundles,
      TOMLs and archives, one truncated copy and the known CP1252 name. It listed `EDIT0000*` names only and so
      missed every save named `EDIT.bin` (PES 2015's, the cup's official PES 2015 saves among them, and PES 2014's):
      rerun 2026-12-06 with those names (log `savefile_census2.log`): 250 distinct saves load, 12 of them PES
      2015's; it refuses PES 2014's (another game) and two scratch files of an old experiment
      (`.tmp/akko7/EDIT_rt.bin`, `EDIT_smoketest.bin`, a name not UTF-8). The briefs from `sfC` on carry these
      counts. Round
      `N1savefile` (brief `4cc-studio-temp/review_savefile/.tmp/n1savefile.md`, a worktree at `961c59a6a`), ruled
      2026-12-06 (`.tmp/lead/rulings_savefile.md`): 2 of 7 accepted, one of reach (a), an Aesthetics-only import
      writing names PES 2019 shows as PLACEHOLDER. But the round read about 20 of the crate's 80 files (its
      context near 231K tokens) and listed every file clean, six that do not exist among them, so the part is
      read again in module groups, each a fresh Neon round whose reads are counted before its ruling
      (`.tmp/lead/neon_reads.py <events.json> <crate src>`), its brief naming this round's rulings:
      - [x] **savefilefix** N1savefile-1 and -5: a changed name or shirt name sets the edited-player flag (plan
        "A written player name shows", DECISIONS 2026-12-06), and `TeamToml::apply`'s doc on the roster; one slice
        on SWE-2 Flash, landed with one lead fix (`19bb19fd4`, merge `d86614eb3`): the brief missed a journal test
        the new flag line changes, which the lead updated (a wrong version, the flag never set, red on it). Five
        wrong versions red by `perturb_check.py`; `pes_savefile` 472, `save_editor` 1,284 and `export_upgrader`
        tests, clippy and fmt passed. The spec's `model.md` says what an import does with the flag. Owed, the
        in-game stop being lifted on the evening of 2026-12-06: PES 2019's Edit mode showing the names of an
        Aesthetics-only import with the fix, the first in-game run, ahead of `k5d`. Briefed
        (`.tmp/savefilefix/19/brief_savefilefix19.md`, SWE-2.1 High): team 711's first player, PLACEHOLDER with the
        flag clear in the live save, renamed by a names-only Team TOML (`rename711.toml` there). Its start is fixed:
        when `mcheck` ends, no new cargo job starts but these, in order: (1) the release build at main (`just cargo
        build --release -p studio`: `target/release/UTW.exe` predates the fix); (2) its `import-toml` of
        `rename711.toml` onto `live/EDIT00000000` into `renamed/EDIT00000000`, `export-toml --team 711` showing
        `edit_flags.player = true`; (3) `just driver hold --lane pc`, then wait until no `cargo.exe` runs (a
        sidekick going then finishes first); (4) the run, `duck.py --reviewer swe21` on the brief from main;
        (5) the lane released when it ends, and `k5d`'s PES 2018 rerun next on the same hold. Steps 1 to 4 done on
        2026-12-07: the build (`.tmp/savefilefix/19/build.log`), the import (`renamed711_check.toml` there: the
        name written, `edit_flags.player = true`), the lane held with no cargo running, and the run launched (log
        `savefilefix19.run.log`, findings `run/findings.md` there). Passed on 2026-12-07: PES 2019's Edit mode shows
        `/cgl/`'s first player as `UTW NAME SHOWN` in the player list and on his pages, with `Name Print` `SHOWN`,
        where the unfixed import left `PLACEHOLDER` (shots `20_cgl_selected.png` and `23_player_name_page.png` there,
        read by the lead); the live save was restored and its hash checked (the findings' cleanup outputs)
        - [x] **S1savefilefix** its SWE-2.1 round over `19bb19fd4`, ruled 2026-12-06 (`.tmp/lead/rulings_savefile.md`):
          5 of 6 accepted, none of reach (a), so the subloop ends. Its finding that SE-TOML-04 no longer stated the
          import's outcome was worse than reported: that scenario's CLI test failed on main, since the rename now
          sets slot 3's flag. The lead fixed the test (the clear start asserted, the flag expected set) and the
          scenario's text, the wrong version red. Its three test gaps in `team_toml` go to `sfefix`
      - [x] **sfA** `container/`, `codec/`, `file.rs`, `discovery.rs`, `portrait.rs`, `lib.rs`, `fixtures.rs`,
        `test_support.rs` (about 210 KB): brief `.tmp/sfA.md` in `4cc-studio-temp/review_savefile` (moved to
        `d37072dcc`), which the later groups' briefs copy, changing the title, the group sentence and the file list.
        Ruled 2026-12-06 (`.tmp/lead/rulings_savefile.md`): every file of the group read; 3 of 5 accepted, none of
        reach (a), so its loop ends (a doc claiming `to_bytes` refuses a NUL, no test of the roster or PES 15/16
        appearance write-back, discovery tested on three of seven games)
      - [x] **sfB** `schema/` (about 240 KB, mostly per-version tables), brief `.tmp/sfB.md` there. Ruled
        2026-12-06: every file read; 3 of 5 accepted, none of reach (a), so its loop ends (three untested arms of
        `TacticsSchema::has`, a doc naming the wrong field, a `pub` constant no other crate uses)
      - [x] **sfabfix** the six accepted concerns of `sfA` and `sfB`, one slice on SWE-2 Flash, landed first time
        (`53c692e59`, merge `821bcb09a`, brief `4cc-studio-temp/sk_sfabfix/.tmp/brief_sfabfix.md`). The sidekick
        found the brief's PES 16 test passed on its own named wrong version (records written in player order
        still decode) and added a check of where the bytes land; the lead made the record swap unconditional (the
        fixture keeps player order). Ten wrong versions red by `perturb_check.py` on the lead's tree; `pes_savefile`
        468 and `save_editor` 1,283 tests, clippy and fmt passed
        - [x] **S1sfabfix** its SWE-2.1 round over `53c692e59` (the `extra` pass's subloop for a fix slice),
          ruled 2026-12-06 (`.tmp/lead/rulings_savefile.md`): 3 of 3 accepted, none of reach (a), so the subloop
          ends: two tests edit the first team or player of a loop, and the discovery test has no save in the
          layout a version does not use
          - [x] **S1sfabfix/fix** the lead's three test fixes, each wrong version seen red (four by
            `perturb_check.py`; `pes_savefile` 468 tests, clippy, fmt), landed `3f56f34b3`, merge `e526ea01e`; owes
            no round. Its own commit `4cba0396a` drops the discovery test's comment calling its Steam ID the
            maintainer's, which it is not, and no comment may say so of any account (the maintainer, 2026-12-06)
      - [x] **sfC** `model/` and `ops/` (about 300 KB), brief `.tmp/sfC.md` in `review_savefile`. Ruled 2026-12-06:
        every file read; 5 of 7 accepted, none of reach (a), so its loop ends (four tests that pass on wrong code,
        and the spec calling `catching` PES 15's alone, fixed by the lead in `spec/pes_savefile/model.md`)
      - [x] **sfD** `settings_toml/` with its tests (about 325 KB), brief `.tmp/sfD.md` there. Ruled 2026-12-06:
        every file read; 7 of 11 accepted, none of reach (a), so its loop ends (three tests that pass on wrong
        code, three wrong doc lines, a key table copying one literal per face slider)
      - [x] **sfcfix** `sfC`'s four test fixes, one slice on SWE-2 Flash, landed first time (`e2112c0dd`, merge
        `fa3b7ddc7`); the brief's count of the abilities the weights read was wrong (19, not 23), which the
        sidekick's sweep corrected. Eight wrong versions red by `perturb_check.py`; `pes_savefile` 470 and
        `save_editor` 1,283 tests, clippy and fmt passed
        - [x] **S1sfcfix** its SWE-2.1 round over `e2112c0dd`, ruled 2026-12-06: 6 of 6 accepted, none of reach
          (a), so the subloop ends (three tests that pass on wrong code, three comments stating the code wrongly);
          the fixes go to `sfefix`
      - [x] **sfdfix** `sfD`'s seven fixes, the same way, landed with one lead fix (`85d67d897`, merge
        `3a7417771`): the strip flag test now compares all five flags per key, a flag read from two keys red on it.
        Eleven wrong versions red by `perturb_check.py`; `pes_savefile` 471 and `save_editor` 1,283 tests, clippy
        and fmt passed. Worktree `4cc-studio-temp/sk_sfdfix`
        - [x] **S1sfdfix** its SWE-2.1 round over `85d67d897`, ruled 2026-12-06: 3 of 3 accepted, none of reach
          (a), so the subloop ends (the strip flags read at one worn value each, the presets' strip tested on Hide
          alone)
          - [x] **S1sfdfix/fix** the lead's fixes in `settings_toml/tests/fpc.rs` (a `short_winter_long` and a
            `right` row, an Unhide test), landed `90ef823cb` with `S1sffix/fix`: `pes_savefile` 483 tests and fmt
            passed, four wrong versions red by `perturb_check.py`; owes no round
      - [x] **sfE** `interchange/team_toml/` with its tests (about 330 KB), brief `.tmp/sfE.md` in `review_savefile`.
        Ruled 2026-12-06: every file read; 6 of 8 accepted, none of reach (a), so its loop ends (two wrong doc lines,
        four tests that pass on wrong code)
        - [x] **sfefix** `sfE`'s accepted fixes (sfE-2 to sfE-8) and `S1savefilefix`'s three `team_toml` test gaps
          (S1savefilefix-2, S1savefilefix-3, S1savefilefix-5), and `S1sfcfix`'s six (S1sfcfix-1 to S1sfcfix-6, in
          `ops/` and `model/overall/` tests), one slice on SWE-2 Flash, then its SWE-2.1 subloop: briefed
          (`4cc-studio-temp/sk_sfefix`, branch `sk/sfefix` at `e526ea01e`, `.tmp/brief_sfefix.md`), ran
          2026-12-06, report `.tmp/brief_sfefix.notes.md` there. Landed first time with three comments reworded by
          the lead (`85f2bab2c`, merge `a35c4b28f`): eleven wrong versions red by `perturb_check.py`; `pes_savefile`
          485 and `save_editor` 1,284 + 62 tests, clippy and fmt passed
          - [x] **S1sfefix** its SWE-2.1 round over `85f2bab2c`, run 2026-12-06 in `sk_sfefix` (brief
            `.tmp/s1sfefix.md`, findings `.tmp/s1sfefix.findings.md` there). Ruled
            (`.tmp/lead/rulings_savefile.md`): 5 of 5 accepted, none of reach (a), so the subloop ends (a doc
            stating the foreign-key note rule without the skill the source version lacks, four tests passing on a
            likely wrong version, one under a comment of the lead's that was false)
            - [x] **s1sfefix** its fixes, one slice on SWE-2 Flash, owing no round: ran 2026-12-06 in
              `4cc-studio-temp/sk_s1sfefix` (brief `.tmp/brief_s1sfefix.md`, report `.tmp/brief_s1sfefix.notes.md`
              there). Landed with the lead's rewording of `NotInThisVersion`'s doc (`522384619`, merge
              `db388f1ef`); its one contradiction held (the review's SS position has no jump weight, so the
              keeper test sets body control 50, which puts LB, RB and DMF at the rounding edge). Four wrong
              versions red by `perturb_check.py`, two shown failing on their assertion; `pes_savefile` 488 and
              `save_editor` 1,292 + 62 tests, clippy and fmt passed
      - [~] **sfG** the debt's Save editor files (about 230 KB: `session/import_sections.rs`, `player_ops.rs`, the
        Appearance screen and its tests, two help pages), with `fb42b800`, `3667be9b` and `b222d710`'s Save editor
        diffs as the focus, brief `.tmp/sfG.md` in `review_savefile`. Ruled 2026-12-06: every file read; 8 of 14
        accepted, one of reach (a), so it owes a second round. The (a): Copy and Swap stats, and a Stats-only
        import, wrote the source's edited-player flag under the target's kept name, so a source with it clear hid
        that name on PES 2019; decided (DECISIONS 2026-12-06) that the flag goes with the names. The lead fixed the
        plan's title gap (6 points, as SE-GUI-84)
        - [x] **sfgfix** `sfG`'s accepted fixes (sfG-1 to sfG-14 but sfG-7 and sfG-12), one slice on SWE-2 Flash
          owning the Save editor's files, then its SWE-2.1 subloop: ran 2026-12-06 in `4cc-studio-temp/sk_sfgfix`
          (brief `.tmp/brief_sfgfix.md`, report `.tmp/brief_sfgfix.notes.md` there). Landed first time
          (`ae3f27bba`, merge `cdc881dd3`): ten wrong versions red by `perturb_check.py`; `save_editor` 1,292 + 62,
          `pes_savefile` 480 and `draft_help` tests, clippy, fmt and `comment-refs` passed. sfG-2's pane-fit case
          passed on the old layout, so no layout changed and no capture is owed. Its CHANGELOG line (with
          `savefilefix`'s) rides with the worklog commit
          - [x] **S1sfgfix** its SWE-2.1 round over `ae3f27bba`, in two parts (`_a` the code and help, `_b` the
            Appearance tests), run 2026-12-06 in `sk_sfgfix` (briefs `.tmp/s1sfgfix_a.md` and `_b.md`, findings
            `.tmp/s1sfgfix_a.findings.md` and `_b` there).
            Part a is ruled (`.tmp/lead/rulings_savefile.md`): 4 of 6 accepted, none of reach (a) (a palette doc
            naming a removed stem, a test doc saying PES 19 lacks a table it holds part of, a help line promising
            Show default body shows a player his model's boots ID hides, no test of the dribbling control's shown
            value). Part b is ruled: 3 of 5 accepted, none of reach (a) (checkbox tests blind to a box inverted
            on both sides, edit-flag cases checking one neighbour, Copy from ID tested on a version without the
            Base copy flag). The round: 7 accepted, none of reach (a), so the subloop ends
            - [x] **s1sfgfix** its fixes, one slice on SWE-2 Flash owing no round: ran 2026-12-06 in
              `4cc-studio-temp/sk_s1sfgfix` (brief `.tmp/brief_s1sfgfix.md`, the help sentence dictated there;
              report `.tmp/brief_s1sfgfix.notes.md`). Landed with one lead comment on the PES 2018 test's
              selection (`bfec7d623`, merge `53dedd04f`): five wrong versions red by `perturb_check.py`
              (`.tmp/perturb_s1sfgfix.py` there); `save_editor` 1,292 + 62 and `draft_help` tests, clippy and fmt
              passed. Its help line corrects one v0.0.2 shipped, so it has a CHANGELOG line under Minor fixes.
              Its one contradiction held (the abilities flag is a `bool`, not an `Option`). Next: the look below,
              then `sfG2`.
            - [x] **S1sfgfix/look** the fix slice's help edit (S1sfgfixa-3) ends with a look the lead owes: the
              built Help window's Appearance and Player pages, captured and read where they stand. Done
              2026-12-07 on the release build of `9d4f40906` (`.tmp/look_sfgfix/03_appearance.png`,
              `04_player_menu.png`): the Player menu's sentence now says Show default body keeps a model's own boots
              ID instead of promising to show him, and both pages fit the pane. `sfgfix`'s own change to `docs/prototypes/help.js` was that file
            regenerated from the build by `just draft-help` (a `studio` test fails while it differs), the two
            help pages' text and no draft edit; a fix brief names the recipe, never a hand edit of the file
        - [x] **sfG2** a second Neon round over `sfgfix`'s diff, owed by `sfG`'s reach (a): run 2026-12-07 in
          `4cc-studio-temp/review_savefile` at `de3ae0e74` over `ae3f27bba` and `bfec7d623` (brief `.tmp/sfG2.md`,
          findings `.tmp/sfG2.findings.md` there). Ruled (`.tmp/lead/rulings_savefile.md`): 3 of 4 accepted, none of
          reach (a), so `sfG`'s loop ends: three Save editor tests that pass on wrong code (the rename-sets-the-flag
          import test kept the fixture's own set flag; the Appearance dropdowns and number boxes are never read
          before a write, so a control showing another field's value passes). Rejected: a help line said to leave a
          member with no next step, where the next step proposed would undo a full-body model's hide
          - [x] **sfg2fix** its fixes, one slice on SWE-2 Flash owing no round (the loop's closing fixes), tests
            only, in `crates/tools/save_editor/src/session/import_sections.rs` and
            `src/view/tests/appearance/controls.rs`: launched 2026-12-07 in `4cc-studio-temp/sk_sfg2fix`, branch
            `sk/sfg2fix` from `37c878d6c` (brief `.tmp/sfg2fix.md`, report `.tmp/sfg2fix.notes.md` there). Ended
            and reviewed: the diff is the brief's, no lead fix; its red runs are in the report (the old rename test
            passed with the whole rule removed, the edited one fails on both wrong versions; each control's
            assertion fails on its wrong getter). Rerun by the lead: `save_editor` 1,292 + 62 tests, clippy and fmt
            pass (`.tmp/sfg2fix_lead_test.log` there). Committed `11f01fb1f`, merged `3e0862927`
      - [x] **sfF** `interchange/` `texport`, `legacy`, `aesthetics_patch` with their goldens and tests (about
        260 KB), brief `.tmp/sfF.md` in `review_savefile`. Ruled 2026-12-06: every file read; 5 of 8 accepted, none
        of reach (a), so its loop ends (four tests that pass on wrong code, a member-facing error naming 4ccEditor);
        sfF-1 parked on `docs/maintainer/questions.html` "A squad file imported onto another team": a `.4ccs` imported onto
        another team makes its players copy the source team's faces, as 4ccEditor's import does
      - [x] **sffix** `sfF`'s accepted fixes (sfF-2 to sfF-7), one slice on SWE-2 Flash, landed with one lead fix
        (`8a66f4dc8`, merge `0fc9c2f47`): the round trips edit the last slot and player, so a writer stopping after
        the first fails (two wrong versions added). Fifteen wrong versions red by `perturb_check.py`; `pes_savefile`
        469 and `save_editor` 1,283 + 62 tests, clippy and fmt passed. Worktree `4cc-studio-temp/sk_sffix`
        - [x] **S1sffix** its SWE-2.1 round over `8a66f4dc8`, ruled 2026-12-06 (`.tmp/lead/rulings_savefile.md`):
          3 of 3 accepted, none of reach (a), so the subloop ends (a names-only patch never tested on a stripped
          player, a PES 16 boots edit too small to reach the field's high bits, a doc claiming a record the test
          never edits)
          - [x] **S1sffix/fix** the lead's fixes (a names-only test in `aesthetics_patch/tests/apply.rs`, the
            boots id's 14 bits flipped and the doc in `texport_golden.rs`), landed `90ef823cb` with
            `S1sfdfix/fix`: four wrong versions red by `perturb_check.py`; owes no round
      Whether the fix slices share a worktree, as `HELDA1/one`'s did, is on `docs/maintainer/questions.html` "One
      worktree per fix slice"; until it is answered each keeps its own.
      The first brief had Neon read `b222d710`'s Appearance screen only for what reaches the crate; `sfG` reads it
      whole, and its look is checked by captures, not by review
    - [~] **compile-out** the Compiler's `output`, `compile` and `bins` (about 460 KB): what reaches the CPK and the
      install. Two module groups of about 230 KB, each a fresh Neon round as the savefile groups were: `coA`
      `output/` (`writer.rs`, `deploy.rs`, `parts.rs`, `savefile.rs`, `sink.rs`, `teamnotes.rs`, `patch.rs`), `coB`
      `compile.rs` and `bins/`. Each brief's Settled names the format variants the files on hand use, from a census
      run before it: `co_map`, a SWE-2.1 search mapping the files written, the variants the code branches on and
      which the installs hold, running since 2026-12-06 in `4cc-studio-temp/review_compile` (at `0fc9c2f47`; brief
      `.tmp/co_map.md`, findings `.tmp/co_map.findings.md` there), ended 2026-12-06. Both rounds ran 2026-12-06 in
      that folder (briefs `.tmp/coA.md` and `.tmp/coB.md`, their Settled lines carrying its install facts) and are
      ruled (`.tmp/lead/rulings_compile.md`), every file of each group read:
      - [x] **coA** `output/`: 3 of 8 accepted, none of reach (a), so its loop ends (a spec sentence promising the
        previous `livecpk/` stays when its replacement fails, a savefile test a fresh salt satisfies, four doc
        comments)
      - [~] **coB** `compile.rs` and `bins/`: 4 of 11 accepted, one of reach (a), so its loop ends unless coB-7
        becomes real. The (a): a multi-CPK promotion to the output folder renames CPK by CPK, so one held open
        leaves a mixed set. Also a side event's `teams2` compile rebuilds the shared bins CPK without the main cup's
        teams, its fix waiting on `docs/maintainer/questions.html` "A side event's bins"; and two test gaps. coB-7
        (a `/refs/` export disabled by `NO_USE` still makes a deploying run check the referees CPK and abort on a
        list without it) was first ruled (a), then re-ruled on the overseer's note, since no disabled referees
        export exists on this PC: it waits on "A disabled referees export" there
      - [~] **cofix** the accepted fixes of `coA` and `coB` but coB-1 and coA-2, one slice on SWE-2 Flash, then its
        SWE-2.1 subloop: ran 2026-12-06 (`4cc-studio-temp/sk_cofix`, branch `sk/cofix` at `90ef823cb`, brief
        `.tmp/brief_cofix.md`, report `.tmp/brief_cofix.notes.md` there). Its diff is reviewed: every deliverable
        as briefed, plus a guard the sidekick added so a folder at a CPK's path still fails the commit (TC-OUT-05);
        the lead reworded `promote_all`'s and `finish_team`'s docs. Its deliverable 2 (coB-7's fix) is taken out of
        the tree and kept as `.tmp/lead/cob7_held.patch` until the maintainer's answer. Landed (`fbc0d9327`, merge
        `8e998ec36`): seven wrong versions red by `perturb_check.py`, three of them shown failing on their
        assertion; `team_compiler` 1,038 + 681 and `studio` tests, clippy and fmt passed. coA-2
        is the lead's sentence in `spec/team_compiler/pipeline.md` "5. Writer" step 5 (read against
        `promote_tree`'s arms), committed on main with the worklog, and read by `cofix`'s SWE-2.1 round
        - [x] **S1cofix** its SWE-2.1 round over `fbc0d9327` and the coA-2 sentences, run 2026-12-06 in
          `sk_cofix` (brief `.tmp/s1cofix.md`, findings `.tmp/s1cofix.findings.md` there). Owed in its fixes whatever it finds: `deploy.rs`'s `Installed` docs still name `download/` alone,
          though `promote_all` now installs into the output folder through it (the lead's own reading). Ruled
          (`.tmp/lead/rulings_compile.md`): 6 of 7 accepted, none of reach (a), so the subloop ends (two spec
          sentences, fixed by the lead on main; two comments; a caller test; a premise)
          - [x] **s1cofix** its fixes but the spec's, with `Installed`'s docs, one slice on SWE-2 Flash owing no
            round: ran 2026-12-06 in `4cc-studio-temp/sk_s1cofix` (brief `.tmp/brief_s1cofix.md`, report
            `.tmp/brief_s1cofix.notes.md` there). Landed (`233d79d02`, `f152f0ae8`, merge `3b630a81e`) with two
            lead fixes: the new CLI test's one-caller helper inlined, and TC-OUT-05 widened to the multi-CPK
            case the test proves, which it now cites (the acceptance check had listed it as the only CLI test
            citing no scenario; the report's claim that its neighbours cite none was wrong). Its wrong version,
            the promotion called CPK by CPK, red by `perturb_check.py` on its assertion (the bins CPK replaced);
            `team_compiler` 1,038 + 682 and `studio` tests, clippy and fmt passed
      - [ ] **coB2** a second Neon round over `cofix`'s diff, owed only if the answer on coB-7 makes it real (then
        5 accepted, two of reach (a))
    - [~] **textures** `ftex` and `dds_convert` (about 290 KB, one round): its census of the DDS, FTEX and image
      files on this PC (`.tmp/lead/tex_census.py`, log `tex_census.log`) ran 2026-12-06, its facts in the brief's
      Settled. Round `tx` ran 2026-12-06 in `4cc-studio-temp/review_textures` (at `ee759fbb7`; brief `.tmp/tx.md`,
      report `.tmp/tx.report.md` there), every file of both crates read, and is ruled (`.tmp/lead/rulings_textures.md`,
      checked against the census and two scans of the 4cc folders): 3 of 8 accepted, none of reach (a), so the loop
      ends (a member's boots FTEX whose frame record carries an `ftexs` number no test reads, `probe`'s docs naming
      fewer reasons a probed texture fails to decode than `decode` has, a resample doc promising a colour moves by one
      where a faint one moves by up to about 128)
      - [~] **txfix** the three fixes, made by the lead (two tests, four doc comments, in `ftex` and `dds_convert`), in
        `4cc-studio-temp/sk_txfix` (branch `sk/txfix`). Landed (`9094a1f70`, merge `0359eb284`): three wrong versions
        red by `perturb_check.py` (`.tmp/perturb_txfix.py` there), two shown failing on their assertion; both
        crates' tests, clippy and fmt passed. The first run left one wrong version green (a floor in the divide
        back), so the test now also asserts the straight colour's bound the doc states
        - [x] **S1txfix** its SWE-2.1 round over `9094a1f70` in `sk_txfix` (brief `.tmp/s1txfix.md`, findings
          `.tmp/s1txfix.findings.md` there), ruled 2026-12-06 (`.tmp/lead/rulings_textures.md`): 6 of 6 accepted,
          none of reach (a), so the subloop ends (four doc wordings of the lead's, an older `ftex` doc of the
          same class, the spec's copy of the probe text, a resample test that never moved blue). The spec is
          fixed on main (`515fa3426`); the lead's code fixes landed (`343925d11`, merge `deec8f240`), owing no
          round: four wrong versions red by `perturb_check.py`, W4 (the premultiply skipping blue) shown
          failing on the per-texel bound; both crates' tests (81 and 49), clippy and fmt passed
    - [~] **models** `fmdl`, `pes_model` and `model_convert` (about 1.2 MB, each crate about 415 KB): model
      conversion. A Flash search mapped the file-format variants the three crates branch on (`mo_map`, ran
      2026-12-06 in `4cc-studio-temp/review_models`, a worktree at `515fa3426`; findings `.tmp/mo_map.findings.md`
      there): glTF import is not built and no crate reads `materials.toml`, and no `.gltf` or `materials.toml`
      exists on this PC. Its census (`.tmp/lead/models_census.py`, log `models_census.log`) counts those variants
      over every `.fmdl`, `.skl`, `.model` and `.mtl` here, by group (ran 2026-12-06; `.skl` rerun as
      `models_census_skl.log` after a name-offset slip in the script); its facts are each brief's Settled lines
      (`.tmp/lead/census_fox.txt`, `census_prefox.txt`). One it found for the rounds to weigh: Konami's own PES
      2019 FMDLs (socks, tapings, sleeves) hold fewer bone matrices than bones, while `fmdl::model`'s doc says 64
      bytes per bone in Konami files and `ops::merge` drops the matrices of a part not holding 64 per bone. Then
      six module groups, each a fresh Neon round in `review_models` (briefs `.tmp/moA.md` to `moF.md`, logs
      `.tmp/<round>.run.log` there) whose reads are counted before its ruling, the briefs copying `sfA`'s shape.
      All six ran 2026-12-06; rulings in `.tmp/lead/rulings_models.md`. The fixes go in two slices, one per crate,
      each starting with a pure move of a test module past CONTRIBUTING's thousand lines:
      - [~] **moA** `fmdl`'s `format/`, `model/`, `check.rs` (about 225 KB): ruled, 4 of 11 accepted plus the
        lead's census finding (`moL-1`, the bone-matrix doc), none of reach (a): the loop ends; fixes in `mofixa`
      - [~] **moB** `fmdl`'s `ops/` (about 190 KB): ruled (`.tmp/lead/rulings_models.md`), 6 of 10 accepted, one of
        reach (a): anti-blur stripped from a model still split leaves an empty split-mesh group, which the
        upgrader's write-off writes and the Compiler then refuses. The count (`.tmp/lead/antiblur_split_census.log`,
        2026-12-06) finds 593 FMDLs here holding a split-mesh group of anti-blur copies only, 422 of them in cup
        exports, mostly boots. Fixes in `mofixa`; the round owes a second:
        - [x] **moB2** a second Neon round over `fmdl`'s `ops/`, after `mofixa` merges: ran 2026-12-07 in
          `4cc-studio-temp/review_models` (detached at `f11006bd8`; findings `.tmp/moB2.findings.md` there).
          Ruled (`.tmp/lead/rulings_models.md`): 7 of 8 accepted, none of reach (a), so `moB`'s loop ends: six tests
          that pass on a wrong version (moB2-1 to moB2-6) and two unreachable index re-checks the spec rules out
          (moB2-8, the twin of `pes_model`'s moD-11); moB2-7, two needless mesh clones, fixed in passing
          - [x] **moB2fix** the fixes, one slice on SWE-2 Flash in `fmdl`, with `pes_model`'s twins of
            `permute_vertices` and `nontopological_encoding`; owes no round (a loop's closing fixes). Ran
            2026-12-07 in `4cc-studio-temp/sk_moB2fix` (report `.tmp/moB2fix.notes.md` there): every wrong version
            red, `pes_model`'s encoding already held, its reorder got a test. Landed with one lead fix: the
            encoding test's string `match` with an `unreachable!` arm became a list of named setters, its four wrong
            versions red again (`.tmp/lead/moB2fix_check.log`); `fmdl` 202, `pes_model` 185 and `model_convert`
            190 tests, clippy and fmt pass. Committed `45ee73bae`, merged `9e5b0a1b7`
      - [~] **moC** `pes_model`'s `format/`, `model/`, `check.rs` (about 245 KB): ruled, 5 of 13 accepted, none of
        reach (a): the loop ends; fixes in `mofixb`
      - [~] **moD** `pes_model`'s `ops/` (about 170 KB): ruled, 6 of 11 accepted, none of reach (a): the loop ends;
        fixes in `mofixb`
      - [x] **mofixb** `pes_model`'s fixes (moC, moD): the split tests' pure move, eight tests made to fail on
        the wrong versions named, three docs, the re-checks the spec rules out; sidekick (SWE-2 Flash) in
        `4cc-studio-temp/sk_mofixb` (brief `.tmp/mofixb.md` there), stopped 2026-12-06 with the other jobs midway
        through its step 2 (the move and the moC and moD tests reported in `mofixb.notes.md`, the tree's edits left);
        its session resumed the same evening (brief `.tmp/mofixb_r1.md`, log `mofixb_r1.run.log`) and finished
        (report `mofixb_r1.notes.md`). The lead's review: the split's move is pure (`.tmp/lead/move_check.py`: every
        test unchanged but the two moD-7 and moD-8 changed), the four re-checks it removed (moD-11) are unreachable
        as it says (`encode`'s validation and parent checks, `decode`'s enumerated groups, every bone keyed when
        skinned). Rerun by the lead: `pes_model` 183 and `model_convert` 182 tests, `just bindings`, clippy and
        fmt pass, and `.tmp/lead/perturb_mofixb.py`'s eleven wrong versions all red (moD-8's rests on the
        sidekick's pasted red run). Committed `233beb259`, merged `41841bb52`. Owed: its SWE-2.1 round, and:
        - [x] **mofixb/red** the wrong versions rerun with `perturb_check.py`, which now prints a Rust test's
          panic and its assertion: all thirteen of `.tmp/lead/perturb_mofixb.py` (the two of `S1mofixb`'s fixes
          among them) red on 2026-12-06, each on its test's assertion but moD-7's, an index panic in `combine` the
          wrong version causes (logs `.tmp/mofixb_red.log`, `mofixb_red2.log`)
        - [x] **S1mofixb** one SWE-2.1 High round over `233beb259` (the fix slice's subloop), naming
          `.tmp/lead/rulings_models.md`'s moC and moD rulings as settled; ran 2026-12-06 in
          `4cc-studio-temp/review_mofixb` (findings `.tmp/s1mofixb.findings.md` there). Ruled
          (`rulings_models.md`): 4 of 5 accepted, none of reach (a): two `expect` messages that say what fails, not
          why it cannot; the degenerate-face test reaching only the first lower level; the lower levels' remap never
          tested through a collapsed loop; `split_key`'s doc overstating what `combine` matches. Under five, so the
          subloop ends and its fixes owe no round. The lead made them (about 40 lines) in `sk_mofixb`, with the stale test
          labels as a nit; `pes_model` 184 tests, clippy and fmt pass (`.tmp/s1mofixb_fix.log`), and their two
          wrong versions are red (`mofixb/red`). Committed `9169584c1`, merged `a128dc51f`
      - [x] **mofixa** `fmdl`'s fixes (moA, moB): the three oversized test files split by a pure move, tests made
        to fail on the wrong versions named, the anti-blur decode removing the split groups it empties, `fmdl`'s
        split inverting a supplied hierarchy as `pes_model`'s does, two docs; ran on SWE-2 Flash on 2026-12-06 in
        `4cc-studio-temp/sk_mofixa` (at `e1b29c6fd`, session `glory-knight`; report `.tmp/mofixa.md.notes.md`
        there). The lead's review (`.tmp/lead/mofixa_review.md`): the moves are pure but for the edits the report
        lists; one test likely passes with four of its permutes dropped, the split tests copy their new setup nine
        times, and the lead fixed `fmdl`'s two split-key docs (S1mofixb-5's class). Owed, once a cargo slot is
        free: the tests, clippy and fmt rerun, `.tmp/lead/perturb_mofixa.py` (21 wrong versions, the lead's four
        expected green), then a rework resuming `glory-knight` on what stays green, then the commit and merge.
        Five stayed green (the lead's four and the brief's combine tangent order), all on inputs where every
        vertex held the same value; the rework (`.tmp/mofixa_r1.md` there) made them differ and shared the split
        tests' setup in one helper. Rerun by the lead: `fmdl`, `model_convert` and `export_upgrader` tests,
        clippy and fmt pass, all 21 red (`.tmp/mofixa_r1_check.log`). Committed `07fb94e27`, merged `f11006bd8`
      - [~] **moE** `model_convert`'s `formats/` and `materials/` (about 200 KB): ruled, 4 of 10 accepted (two of
        reach (a): a hidden mesh's findings filed though it is left out, and an empty bone-matrix block reported as
        a dropped value), under five, so the loop ends; fixes in `mofixc`
      - [~] **moF** `model_convert`'s `convert.rs`, `ir/`, `ops/`, `skeletons/`, `affine.rs`, `loss.rs` (about 210 KB):
        ruled, 10 of 15 accepted, one of reach (a): a full-body model with hand weights, compiled for PES 15, is
        retargeted whole to the hand table before the face task splits it at the wrists, so the body keeps the hand
        pose's forearm matrices. Owes a second round, `moF2`, after `mofixc`
      - [x] **mofixc** `model_convert`'s fixes (moE, moF), in two slices one after the other, since both touch
        `model_convert`:
        - [x] **mofixc1** the face task splits at the wrists before it retargets, so the body conforms to `body`
          and the gloves to the hand table (moF-1; `team_compiler`'s `prefox_face.rs` and `model_convert`): brief
          `.tmp/lead/mofixc1.md`: a new `model_convert::convert_hand_split` splits, then conforms each part
          alone, and both pre-Fox arms of the face task call it. It first measures whether PES 18-21's body and hand
          tables part too, which would put the Fox face path (`model.rs`) in the same case, a slice of its own.
          Ran on SWE-2 Flash in `4cc-studio-temp/sk_mofixc1` (at `6b488698d`, report `.tmp/mofixc1.notes.md`
          there): its measurement finds only PES 15's hand tables off its body table (0.50 on the wrist chain; PES 16
          to 21 within 1.3e-5), so the Fox face path is sound. The lead's review: the diff follows the brief; one
          fix, the split reading its model inside the memory budget's charge as the conversions it replaces did (the
          brief's signature had the callers read it first), which also brings back the unreadable-model test; three
          nits in `split_convert.rs`, and a test pinning the `.model` arm, which the engine test inverted left
          green (`.tmp/lead/mofixc1_review.md`). The slice carries the lead's paragraph in
          `docs/spec/model_conversion/hand_split.md` "Pipeline integration" (split, then each part conformed).
          Rerun by the lead: `model_convert` 188 and `team_compiler` 1039 and 684 tests, clippy and fmt pass; the
          wrong versions of the lead's fix red (`.tmp/lead/perturb_mofixc1.py`, `perturb_mofixc1_cli.py`), the two
          engine ones seen failing on their assertions, the read failure's not seen (the tool printed no reason).
          `just bindings` passed on the sidekick's tree and was not rerun: the lead's edits to `model_convert` are
          one line inside `convert_hand_split`'s body and its tests, which the lib test build compiled.
          Committed `cf877684f`, merged `d13a285cc`. Owed:
          - [x] **S1mofixc1** one SWE-2.1 High round over `cf877684f` (its subloop), run 2026-12-06 in
            `4cc-studio-temp/review_mofixc1` (findings `.tmp/s1mofixc1.findings.md` there). Ruled
            (`.tmp/lead/rulings_models.md`): 4 of 5 accepted, one of reach (a): a full-body model compiled for PES 15
            reports two `skeleton_retargeted` rows, one per part. Under five, so the subloop ends; its fixes owe no
            round:
            - [x] **mofixc1/r1** the fixes: one `skeleton_retargeted` per model (the parts' counts summed), tests of
              the bone mapping (or a report that no path renumbers bones) and of the union `.mtl` with several
              materials, `FaceSource::Member`'s doc. Brief `sk_mofixc1/.tmp/mofixc1_r1.md`; ran 2026-12-06 on the
              sidekick's session `petite-fiction` (report `mofixc1_r1.notes.md` there): a path does renumber
              bones, so the bone arm got its test. The lead's review (`.tmp/lead/mofixc1_review.md`) accepts its
              measured change to the merge test's model, and made the merge's count parse an `expect`. Rerun by the
              lead: `model_convert` 190 and `team_compiler` 1040 and 684 tests, clippy and fmt pass, the four wrong
              versions of `.tmp/lead/perturb_mofixc1r1.py` red (`.tmp/mofixc1r1_check.log`); `just bindings`
              passed on the sidekick's tree, the lead's edit being inside a function body. Committed `b70397f23`,
              merged `9d4f40906`
        - [x] **mofixc2** the rest: moE-1, moE-2, moE-3, moE-10, moF-2 to moF-5, moF-10 to moF-12, moF-14, moF-15,
          and `SURV1207`'s surviving mutants (a test for each still alive). Ran 2026-12-07 on SWE-2 Flash in
          `4cc-studio-temp/sk_mofixc2` at `dc1bd65cb` (brief `.tmp/mofixc2.md`, report `.tmp/mofixc2.notes.md`
          there). An FMDL's empty bone-matrix block and a hidden material no longer file findings, which takes 25
          lines out of the CLI tests' expected logs. The lead's review (`.tmp/lead/mofixc2_review.md`) kept the hand
          split's parts on the mesh's hand-set custom box, which the brief had them clear on a reviewer's aside the
          ruling never accepted, and gave the unweighted-bone retarget test a bone group that lists the bone; the
          three wrong versions red (`.tmp/lead/perturb_mofixc2.log`). Rerun by the lead: `model_convert` 200 and
          `team_compiler` 1040 and 684 tests, clippy and fmt pass (`.tmp/mofixc2_test.log`); `just bindings`,
          which the report says passed on the sidekick's tree, was not rerun, the lead's edits being inside a
          function body and tests. Committed `2d28031e5`, merged `de3ae0e74`. Owed:
          - [x] **S1mofixc2** one SWE-2.1 High round over `2d28031e5` (its subloop, as `S1mofixc1`), in two halves
            run 2026-12-07 in `4cc-studio-temp/review_mofixc1` (briefs `.tmp/s1mofixc2a.md`, the format code, and
            `.tmp/s1mofixc2b.md`, the hand split and the retarget; findings beside each). Ruled
            (`.tmp/lead/rulings_models.md`): 7 of 8 accepted, one of reach (a): a vertex blended between a moved
            and an unmoved bone is re-posed while the unmoved bone keeps its cached box, which a Fox model's export
            then writes; the rest are a test blind to two finding kinds, comments naming the Blender add-on (from the
            brief's own wording), a doc and two summaries stating old behaviour, a copied test helper. So the
            subloop runs again:
            - [x] **mofixc2r1** the fixes, one slice on SWE-2 Flash in `4cc-studio-temp/sk_mofixc2`, branch
              `sk/mofixc2r1` from `b785e0ac3` (brief `.tmp/mofixc2r1.md`, report `.tmp/mofixc2r1.notes.md`
              there). Landed first time with one lead doc fix (`Bone::local_position`: the exporter takes the
              model-space positions, not `matrix` alone); its red runs are in the report (the box fix red both
              ways, the hidden-material test red on the two findings it adds). Rerun by the lead: `model_convert`
              201 and `team_compiler` 1040 and 684 tests, clippy and fmt pass (`.tmp/mofixc2r1_lead_test.log`
              there); `just bindings` passed on the sidekick's tree, not rerun (a doc edit since). Committed
              `ab9de9b69`, merged `c25da1c48`
            - [x] **S2mofixc2** the subloop's second SWE-2.1 round, over `ab9de9b69`: run 2026-12-07 in
              `4cc-studio-temp/review_mofixc1` at `c25da1c48` (brief `.tmp/s2mofixc2.md`, findings
              `.tmp/s2mofixc2.findings.md` there). Ruled (`.tmp/lead/rulings_models.md`): 3 of 3 accepted, none
              of reach (a), so the subloop ends: two comments stating more than the code does (`to_file`'s empty
              bone-matrices block; every standard bone re-bound, where one within the moved tolerance keeps its
              pose) and the hidden-material test blind to the Fox-native texture arm
              - [x] **mofixc2r2** the loop's closing fixes, the lead's own on `sk/mofixc2r2` in
                `4cc-studio-temp/sk_mofixc2` (owing no round): the test's wrong version red
                (`.tmp/lead/perturb_mofixc2r2.log`); `model_convert` 201 and `team_compiler` 1040 and 684 tests,
                clippy and fmt pass (`.tmp/mofixc2r2_lead_test.log` there). Committed `e9105549d`, merged
                `ed06539d7`
      - [x] **moF2** the second Neon round over `model_convert`'s core, after `S1mofixc2`'s loop: run 2026-12-07 in
        `4cc-studio-temp/review_models` at `fd6d2481d` (brief `.tmp/moF2.md`, findings `.tmp/moF2.findings.md`,
        the fixes' diff since `moF` `.tmp/moF2_core.diff` there), every file read whole. Ruled
        (`.tmp/lead/rulings_models.md`): 12 of 12 accepted, none of reach (a), so Neon's loop on the core ends. A
        retarget leaves an unmoved child of a moved bone its old parent-relative position (moF-4's class); eight
        tests pass on wrong code; three files past the split line; a module public with no outside user; three
        wrong or legacy-naming texts
        - [~] **mofixc3** the twelve fixes, with a SWE-2.1 subloop, in `4cc-studio-temp/sk_mofixc3`, in two slices
          so the review sees the moves apart from the edits:
          - [x] **mofixc3a** the four files past the split line (the three named and `formats/pes_model/tests.rs`,
            the same class) split as pure moves: SWE-2 Flash, ran 2026-12-07 on `sk/mofixc3a` at `fd6d2481d`
            (brief `.tmp/mofixc3a.md`, log `.tmp/mofixc3a.run.log`, report `.tmp/mofixc3a.notes.md` there). The
            lead's review: the moves are pure (`.tmp/lead/move_check.py`: only the `mod` lines, `use super::*`, the
            fixtures' paths one folder deeper and four rustfmt joins differ); the spec's crate tree and the wrist
            fixture's script name the new paths; `model_convert` 201 tests, clippy and fmt pass
            (`.tmp/lead/mofixc3a_verify.log`, `mofixc3a_count.log`). Committed `28676d1f4`, merged `4e8d5a348`
          - [x] **mofixc3b** the retarget's fix, the eight tests (each seen red on the wrong version the ruling
            names), the module's visibility and the texts (the three named and three more comments that name a
            legacy converter): SWE-2 Flash, ran 2026-12-07 on `sk/mofixc3b` at `4e8d5a348` (brief
            `.tmp/mofixc3b.md`, log `.tmp/mofixc3b.run.log`, report `.tmp/mofixc3b.notes.md` there), no suppression.
            The lead's review read the whole diff: the retarget's clear indexes the bone list after its rebuild, each
            test's red run is pasted, the shader and sampler names are the ones the crate's other tests use; the lead
            reworded one vague comment (`pes_model/export.rs`, the encoders' order, and its stale `fmdl.rs` pointer)
            and restored a test comment the slice had broken. `model_convert` 206, `team_compiler` 1040 and 684 tests,
            clippy, fmt and `just bindings` pass (`.tmp/mofixc3b_lead_verify.log` there). Committed `ce7766dca`,
            merged `d0bcfc67a`
          - [x] **S1mofixc3** the SWE-2.1 round over both slices: ran 2026-12-07 in
            `4cc-studio-temp/review_models` at `d0bcfc67a` (brief `.tmp/s1mofixc3.md`, findings
            `.tmp/s1mofixc3.findings.md` there). Ruled (`.tmp/lead/rulings_models.md`): 4 of 5 accepted, none on a
            real input, so the subloop ends, and with it the review of `model_convert`'s core: no further round is
            owed on the models part. Two tests pass on wrong code (a distance summing its axes; a vertex key
            dropping a lane under the selection threshold), two comments state what the code does not
          - [x] **mofixc3c** the round's fixes, the loop's own (no round): a diagonal distance assertion, a vertex
            pair differing only in a lane under the threshold, `fold.rs`'s doc naming its fixed folds by their
            bones (it named the legacy tools' table, and called them "the first entries" of a table sorted by
            name), the pre-Fox delta comment. The lead's, 2026-12-07: the four wrong versions red
            (`.tmp/lead/perturb_mofixc3c.py`), the crate's tests, clippy and fmt pass
            (`.tmp/lead/mofixc3c_verify.log`). Committed `7cfe34f2c`, merged `cf391f175`
          - [~] **LEGACYREFS** `scripts/gates/comment_refs.py` gains a kind for the legacy tools' names
            CONTRIBUTING lists and the tables and functions the spec names of them (`missingBones`,
            `movedBones`), parity tests and fixture READMEs excepted, with its test: S1mofixc3-4's control. The
            class reached shipped code three times (moF2-12, three more comments `mofixc3b` found, `fold.rs`'s
            table name), each costing a fix slice. Scripts: one SWE-2.1 round. Briefed:
            `.tmp/lead/legacyrefs.md` (the kind read for `crates/` comments only, its names measured by
            `.tmp/lead/legacy_hits.py`, `Red` and `Blue` left out as colour and ruleset words). SWE-2 Flash, ran
            2026-12-07 in `4cc-studio-temp/sk_legacyrefs` on `sk/legacyrefs` at `a9e1fedf9` (brief
            `.tmp/legacyrefs.md`, report `.tmp/legacyrefs.notes.md` there), no suppression. The lead read the whole
            diff: the two rewritten retarget test comments claimed more than the tests check ("keeps its
            weights"), so they say their old claims without the table's name; the CONTRIBUTING clause said every
            legacy name, narrowed to the gate's list. The four wrong versions red
            (`.tmp/lead/perturb_legacyrefs.py`), the tests pass on Windows and Linux
            (`.tmp/lead/legacyrefs_wsl.log`), the gate passes on the tree. Committed `e6705845d`, merged
            `0338504f4`
            - [~] **S1legacyrefs** its one SWE-2.1 round, running since 2026-12-07 in
              `4cc-studio-temp/review_legacyrefs` at `0338504f4` (brief `.tmp/s1legacyrefs.md`, findings
              `.tmp/s1legacyrefs.findings.md`, log `.tmp/s1legacyrefs.run.log` there)
    - [~] **ucheck** the checkpoint after `mofixc3c`, `upfixa`, `upfixb`, `updfix` and `LEGACYREFS`, merged 2026-12-07 (the two
      upgrader slices never ran their tests together before main): `just pipeline --remote` at `0338504f4`, running
      since 2026-12-07 (log `.tmp/pipeline_0338504f.log`)
    - [x] **mcheck3** the checkpoint after `mofixc2r1`, `mofixc2r2` and `sfg2fix`: `just pipeline --remote` at
      `fd6d2481d` (log `.tmp/pipeline_fd6d2481.log`): passed the checkpoint and the Linux gates on the VPS,
      2026-12-07
    - [x] **mcheck2** the checkpoint after `moB2fix` and `mofixc2`: `just pipeline --remote` at `de3ae0e74`
      (log `.tmp/pipeline_de3ae0e7.log`): passed the checkpoint and the Linux gates on the VPS, 2026-12-07
    - [x] **mcheck** the checkpoint after `pes_model`'s and `model_convert`'s first fix slices (`mofixb`,
      `mofixc1`) and `commit.py`'s scan fix: `just pipeline --remote` at `d13a285c` since the evening of
      2026-12-06 (log `.tmp/pipeline_d13a285c.log`), the first with its Linux gates on the VPS: passed the
      checkpoint and the Linux gates on 2026-12-07 (the log's last lines, exit 0). Its hour of waiting
      on its mutation jobs held a build slot while it built nothing here, which the maintainer ruled it should not
      (DECISIONS 2026-12-07):
      - [x] **waitslot** a remote or local pipeline leaves `.tmp/pipeline.waiting` once its checkpoint waits on
        the driver, and `launchcheck.py` stops counting it (`pipeline.py`, `mutants_diff.py`, their tests;
        `launchcheck.py` and its test in claude-config-share); written by the lead, five wrong versions red
        (`.tmp/lead/perturb_waiting.py`, `perturb_launchcheck_waiting.py`). The script tests pass on Linux
        (`.tmp/waitslot_wsl2.log`; a first run failed 13 HEAD-reading tests because the lead merged during it).
        Committed `800bbfb40`, claude-config-share `be1420e`. Owed:
        - [x] **S1waitslot** its one SWE-2.1 round over `800bbfb40` and `be1420e` (scripts: no second round):
          ran 2026-12-07 (findings `.tmp/lead/s1waitslot.findings.md`). Ruled (`.tmp/lead/rulings_waitslot.md`): 6
          of 10 accepted, one of reach (a): the checkpoint's gates inherited the file's name, so `driver_test.py`'s
          own wait tests would have freed the slot while the gates still built. The lead's fixes, owing no round:
          the gates run without the variable, the wait test checks the file stands during the wait, both sides'
          tests hold the literal path, the launch check's test reads the pipeline's own folder, a test name and a
          comment corrected. Five wrong versions red (`.tmp/lead/perturb_s1waitslot.log`); the three script tests
          pass on Linux (`.tmp/s1waitslot_wsl.log`); claude-config-share `3992c7f`
    - [x] **xcheck** the checkpoint after the pass's fix slices: `just pipeline` at `75bdabcd` (2026-12-06, log
      `.tmp/pipeline_75bdabcd.log`) failed one script test, `mutants_test.py`'s Windows-only scan, since `fbc0d9327`
      (`compile-out`'s fixes) added a `#[cfg(windows)]` test to `deploy.rs` with no entry in that file's tables. The
      entry is added (the test drives `promote_all`'s failed-rename arm, which TC-OUT-05's folder test reaches on
      Linux), and, as the failure cost a checkpoint run, `commit.py` now runs that scan on every commit changing a
      crate's Rust file, its test beside the acceptance gate's, two wrong versions red; `commit_test.py` and
      `mutants_test.py` pass on Windows and in WSL. The rerun at `e1b29c6f` (log `.tmp/pipeline_e1b29c6f.log`) got
      through every gate; it was stopped in its mutation stage when the maintainer stopped all jobs on this PC
      (2026-12-06); the rerun at `6b488698` passed the checkpoint and the Linux gates, its mutation run over
      `ftex`, `pes_savefile` and `team_compiler` leaving no survivor (log `.tmp/pipeline_6b488698.log`).
      WSL's VM runs at normal priority, read 2026-12-06 with the VM up (`vmmem` and `vmwp.exe` at base priority 8,
      the `wsl.exe` that started it at 6): the checkpoint's Linux gates are the one part of the work that does not
      yield to the maintainer's programs (issue `WSLPRIO`). The gate's one SWE-2 round:
      - [x] **xcheck/S1** (fixes `ae4e32b82`) one SWE-2.1 round over the two commits (`b793e23ec`, `e1b29c6fd`; Tier 3: its fixes owe no
        round), in `4cc-studio-temp/review_xcheck` (brief `.tmp/xcheck_s1.md`, findings
        `.tmp/xcheck_s1.findings.md`, log `.tmp/xcheck_s1.run.log` there); stopped midway 2026-12-06 with the other
        jobs, its findings file partly written; its session resumed the same evening (log
        `.tmp/xcheck_s1_r2.run.log`) and ended. Ruled (`.tmp/lead/rulings_xcheck.md`): 3 of 4 accepted. The scan
        now also runs on a commit of its tables, names `RecheckWindows`' cross-table test too, and is refused while
        the commit leaves a table change out. The lead's fix: three wrong versions red (`.tmp/lead/
        perturb_xcheck_s1fix.py`), `commit_test.py` green on Windows and in WSL
    - [~] **upgrader** the Export upgrader (about 620 KB), covering `0.0.2-revdebt`'s poc fixes; read in module
      groups, as it is past 300 KB. In `4cc-studio-temp/review_upgrader`, a worktree at `fd6d2481d`:
      - [x] **upmap** the map of which old-export variants the upgrader branches on, for the census its briefs'
        Settled sections need: a SWE-2 Flash search, 2026-12-07 (brief `.tmp/up_map.md`, findings
        `.tmp/up_map.findings.md` there: 16 input kinds, each branch with its file:line and finding code)
      - [x] **upcensus** the census of the old exports on this PC by those variants (`.tmp/lead/up_census.py`, log
        `up_census.log` beside it), 2026-12-07: 266 old exports in members' and cup folders and 55 in the
        community's tools (a `.7z` counted by its listing only); its counts are in each group brief's Settled
      - [x] **upchecks** the real-input checks the rulings rest on (Notes opening with a byte-order mark, kit-token
        folders and the names that clash in them, the token folders inside archives, the Studio names tokens
        respell to, a `.dds` beside a `.ftex`), run on 2026-12-07 as six one-off scripts in `.tmp/lead/` beside
        `up_census.py`: made one script with its test and a `just` recipe, so the maintainer can rerun what a
        ruling rests on, before `uA2` and `uB2` are briefed, whose Settled sections cite these checks (the
        overseer's note of 2026-12-07; the rule that a command reached for twice becomes a recipe). Its home is
        `scripts/library_parity/`, the upgrader's own census, whose `find_folders.py` and `find_archives.py`
        already list the old exports (folders through Everything, archives through 7-Zip) that `up_census.py`
        found again by itself; the census index (`scripts/census/`) opens no archive and reads no Note. A
        sidekick slice (scripts: one SWE-2.1 round), after `upfixb` takes a build slot. Briefed:
        `.tmp/lead/upchecks.md`. SWE-2 Flash, ran 2026-12-07 in `4cc-studio-temp/sk_upchecks` on `sk/upchecks` at
        `82317d801` (report `.tmp/upchecks.notes.md` there, with each question's counts beside the one-off's: the
        differences come from the finders' list, archives included, and are explained there). The lead read the
        whole diff: the README and docstring pointed at the scratch scripts, reworded to stand alone; the finders'
        skip named the music drive's old letter, so listing archives stalled on it (the slice's run lost time to
        it), now its current one; a test helper's dead branch removed. Two wrong versions red again
        (`.tmp/lead/perturb_upchecks.py`), tests pass on Windows and Linux (`.tmp/lead/upchecks_wsl.log`).
        Committed `54bc58781`, merged `0da11fff3`. Its one SWE-2.1 round (`S1upchecks`) is owed
        - [ ] **S1upchecks** its one SWE-2.1 round over `54bc58781` (scripts), briefed like `S1legacyrefs`, in a
          review worktree at `0da11fff3`
      - [~] the four group rounds, all four run 2026-12-07 on Neon (brief `.tmp/<group>.md`, findings
        `.tmp/<group>.findings.md`, log `.tmp/<group>.run.log` in the worktree; the census counts in each brief's
        Settled), each over `src/` files with their `tests/cli/` files and the spec's steps
        (`spec/export_upgrader.md` "What it does"), the debt's commits as each group's focus (`6fed2e3e`, `0.0.2-cli`,
        is `studio`'s and the updater's, so it goes to `updater`). All four ruled 2026-12-07
        (`.tmp/lead/rulings_upgrader.md`, with the real-input checks each ruling rests on: a gbpen VGL 27 export
        holds a face folder and boots folders whose kit textures respell to one name, uB-3); 22 of 45 accepted:
        - [~] **uA** the frame: `lib`, `cli`, `upgrade/`, `source`, `staging`, `naming`, `note`, `roster`,
          `messages`; tests `cli`, `input`, `loose`, `report`, `roots`, `common`, `upgraded_golden` (about 295 KB);
          steps 1, 2, 6, 10, 11, "CLI", "Message catalog"; focus `14241e1d`, `8ac5658c`, `6268280c`. Round `N1uA`
          ruled: 6 of 11 accepted, one on a real input (a refused run printing a finding), so the loop goes on
          - [ ] **uA2** [after upfixa, upchecks] Neon's second round over the frame; its brief carries the rulings' real-input
            checks under Settled and "a variant the census counts at zero is no real input"
        - [~] **uB** players and referees: `players`, `referees`, `face_xml`, `far`, `model_names`; tests
          `players`, `referees` (about 280 KB); steps 3, 4, 9, 12; focus `2b028e34`'s pairing. Round `N1uB` ruled: 6 of
          9 accepted, one on a real export (uB-3), so the loop goes on
          - [ ] **uB2** [after upfixa, upchecks] Neon's second round over players and referees, briefed as `uA2`
        - [x] **uC** kits and settings: `kits`, `kit_magic`, `settings`; tests `kits`, `settings` (about 180 KB);
          steps 5, 8; focus `975e68a7`. Round `N1uC` ruled: 4 of 9 accepted, none on a real input: its loop ends
        - [x] **uD** carried folders and materials: `carried`, `materials/`, `texture_pairs`; test `carried`
          (about 190 KB); step 7; focus `2b028e34`'s `.dds` beside a `.ftex`, `975e68a7`'s `materials` part. Round
          `N1uD` ruled: 6 of 16 accepted, none on a real input: its loop ends
      - [x] **upmove** the three files the fixes add tests to, past the split line (`players.rs`, `kits.rs`,
        `materials/tests.rs`), split as pure moves first, as `mofixc3a`: SWE-2 Flash, ran 2026-12-07 in
        `4cc-studio-temp/sk_upfix` on `sk/upmove` at `4e8d5a348` (brief `.tmp/upmove.md`, report
        `.tmp/upmove.notes.md` there). The lead's review: `scripts/review/pure_move_check.py` shows only the `mod`
        and `use` lines, the kit configs' fixture paths one folder deeper and two asserts rustfmt re-laid with the
        same tokens (`.tmp/upmove_pure.log` there); the 135 moved tests keep their names; 458 tests, clippy and fmt
        pass (`.tmp/upmove_lead_verify.log`). `players/mod.rs` stays at 1,262 lines, the code alone. Committed
        `698cee300`, merged `7ee3e2010`
      - [~] **upfixa** the frame's and the players' fixes (uA-3, uA-4, uA-6, uA-8, uA-9, uA-10, uB-1, uB-2, uB-3,
        uB-5, uB-8, uB-9; `test_support::data_dir` and `kind_state`'s duplicate set removed in passing), each with a
        test seen red, one slice with a SWE-2.1 subloop; owns `upgrade/`, `messages.rs`, `test_support.rs`, `help/`,
        `players/`, `referees.rs`, `far.rs` and their tests. SWE-2 Flash, ran 2026-12-07 in
        `4cc-studio-temp/sk_upfix` on `sk/upfixa` at `7ee3e2010` (brief `.tmp/upfixa.md`, log `.tmp/upfixa.run.log`,
        report `.tmp/upfixa.notes.md` there), no suppression; each red run pasted. The lead's review read the whole
        diff. uA-3's test held `colors.txt` from a thread that had to win a race against the run's own rename (the
        race `staging.rs` already records losing on a loaded machine): the lead moved the run's end into
        `publish` (rename or removal, then the verdict line) and tests it against a file held before the call, the
        thread test removed. uB-8 is reported, not changed: no finding names the untouched path, so no test can
        observe its spelling. `same_files` (two shared folders compared before their merge) still folds paths
        raw, which only keeps two folders apart that could have merged: nothing is refused or lost, so no fix.
        The lead read every file of the diff, its tests' files included (the overseer's note at 05:15). The spec's
        sentences on the changed behaviour (uB-1's pairing, uB-3's dedupe) are the lead's, after the slice. The
        lead's fix red on its wrong version (`.tmp/lead/perturb_upfixa.py`), the crate's tests, clippy and fmt pass
        (`.tmp/lead/upfixa_verify.log`); the new Windows-only test got its row in the mutation tool's table, which
        `commit.py` asked for. Committed `310da9c51`, merged `06d705c4f`
        - [x] **S1upfixa** its SWE-2.1 round, ran 2026-12-07 in `4cc-studio-temp/review_upfixa` at `06d705c4f`
          (brief `.tmp/s1upfixa.md`, findings `.tmp/s1upfixa.findings.md` there). Ruled
          (`.tmp/lead/rulings_upgrader.md`, its S1upfixa section): 4 of 4 accepted, none on a real input, so the subloop ends;
          its fixes go to `upfix2`
      - [~] **upfix2** the fixes of the two slices' SWE-2.1 rounds, the loops' own (no round): from `S1upfixa`, a
        folder an ambiguous ID's wearers name paired with neither, the referee flatten's stem check on the written
        names, the repeated team's report tested with the output already there, `IdInvalid`'s doc; from
        `S1upfixb`, the referee dummy test's fixture without its local texture. One SWE-2 Flash slice when a build
        slot frees. Briefed: `.tmp/lead/upfix2.md`. Running since 2026-12-07 in `4cc-studio-temp/sk_upfix2` on
        `sk/upfix2` at `b03715c0d` (log `.tmp/upfix2.run.log` there)
      - [~] **upfixb** the kits' and materials' fixes (uC-2, uC-3, uC-7, uC-8, uD-1, uD-2, uD-9, uD-12, uD-14,
        uD-15), each with a test seen red, one slice with a SWE-2.1 subloop; owns `kits/`, `kit_magic.rs`'s docs,
        `settings.rs`'s doc, `materials/`, `texture_pairs.rs`, `carried.rs` and their tests. SWE-2 Flash, ran
        2026-12-07 in `4cc-studio-temp/sk_upfixb` on `sk/upfixb` at `7ee3e2010` (brief `.tmp/upfixb.md`, log
        `.tmp/upfixb.run.log`, report `.tmp/upfixb.notes.md` there), no suppression, each red run pasted. The lead
        read every file of the diff: `texture_claim`'s doc had gained a reason that does not hold (a
        `.model.common` link is a model's), dropped; the local kit set test checked members marked but no
        non-member left alone, so it gained a texture outside the set (red when the member check goes,
        `.tmp/lead/perturb_upfixb.py`). The spec already says a `./sub/` reference resolves relative to the
        referencing file (`aesthetics_export/player_folders.md`). Tests, clippy and fmt pass
        (`.tmp/lead/upfixb_verify.log`). Committed `9e58242c2`, merged `a9e1fedf9`
        - [x] **S1upfixb** its SWE-2.1 round, ran 2026-12-07 in `4cc-studio-temp/review_upfixb` at `a9e1fedf9`
          (brief `.tmp/s1upfixb.md`, findings `.tmp/s1upfixb.findings.md` there). Ruled
          (`.tmp/lead/rulings_upgrader.md`, its S1upfixb section): 1 of 2 accepted (a referee test whose fixture suppresses the
          link by itself), none on a real input, so the subloop ends; its fix goes to `upfix2`
    - [~] **updater** `studio_core`'s `updater` (about 100 KB with its tests): the swap that replaces the installed
      app, with `0.0.2-cli`'s notice (`6fed2e3e`) as its focus. Round `N1updater` ran 2026-12-07 in
      `4cc-studio-temp/review_updater` at `fd6d2481d` (brief `.tmp/n1updater.md`, findings
      `.tmp/n1updater.findings.md` there). Ruled (`.tmp/lead/rulings_updater.md`): 6 of 7 accepted, none on a real
      input, so Neon's loop ends
      - [~] **updfix** the fixes (N1updater-1 to N1updater-6; `UpdatePoll::Running`'s spelled-out alias in passing):
        the releases page read at 100, three texts, the notice's tests on a run that succeeds and through the
        binary's wiring, the unparseable skipped version; each test seen red, one slice with a SWE-2.1 subloop.
        `main.rs`'s tests move to `studio/src/tests.rs` first (the file is past the split line). SWE-2 Flash,
        ran 2026-12-07 in `4cc-studio-temp/sk_updfix` on `sk/updfix` at `4e8d5a348` (brief `.tmp/updfix.md`,
        log `.tmp/updfix.run.log`, report `.tmp/updfix.notes.md` there), no suppression, each wrong version's
        red run pasted. The lead read every file of the diff; `pure_move_check.py` shows the move pure but for
        rustfmt's rewraps. The slice had replaced the refused command's notice test with the succeeding one,
        losing the notice's only test after a refused run: the lead restored it beside the new one, which now
        asserts the log's two lines exactly. `fetch_releases`' doc said "about a megabyte and a half" at 100
        releases, where each release is about 7 KB besides its notes (the real page, measured): reworded to "a
        few tens of kilobytes" each. The lead's three wrong versions red (`.tmp/lead/perturb_updfix.py`), both
        crates' tests, clippy and fmt pass (`.tmp/lead/updfix_verify.log`); the moved Windows-only test's row in the
        mutation tool's table now names `tests.rs`. Committed `71fa55ee9`, merged `6f6a3ba2b`
        - [x] **S1updfix** its SWE-2.1 round, ran 2026-12-07 in `4cc-studio-temp/review_updfix` at `6f6a3ba2b`
          (brief `.tmp/s1updfix.md`, findings `.tmp/s1updfix.findings.md` there). Ruled
          (`.tmp/lead/rulings_updater.md`, its S1updfix section): 2 of 3 accepted, none on a real input, so the
          subloop ends; its fixes go to `updfix2`
      - [ ] **updfix2** the round's fixes, the loop's own (no round), in `crates/studio/src/`: the wiring test's
        tool waits (bounded by `GUARD`) for the fake fetch's call before it returns, so a check started after
        `run_loaded` fails it; a checks-off run through `run_command_after_startup` asserts the fetch is never
        called; `run_command_after_startup`'s doc says `run_loaded` gets the receiver the reply arrives on. Each
        test seen red on its wrong version. Small: the lead's own or a SWE-2 Flash slice, when a build slot frees
    - [ ] **compile-in** the Compiler's `processing` and `plan` (about 1.2 MB): how an export becomes the files packed
    - [~] **gamefiles** `kit_config` and `fox2` (about 230 KB): the kit configs and Fox entity files the game reads.
      In `4cc-studio-temp/review_gamefiles`, a worktree at `7ee3e2010`:
      - [x] **gfmap** the map of which file variants the two crates branch on, for the census its brief's Settled
        needs: a SWE-2 Flash search, 2026-12-07 (brief `.tmp/gf_map.md`, findings `.tmp/gf_map.findings.md`
        there): the kit config's WESYS wrapper and length, the sleeve bytes' named and raw values, the undecoded
        bits kept, the shirt model and collar values `validate` flags, the texture names, PES 15's pattern;
        `fox2`'s header, entity and property layout. It found `fox2` with no caller in the workspace: no member's
        file or game file passes through it today, so the round reads `kit_config` alone, and `fox2` gets its
        round when a tool first uses it (the lead's call, reversible: the pass ranks parts by what a defect costs,
        and a defect in code nothing calls costs nothing yet)
      - [~] **gfcensus** the census of the kit configs on this PC by those variants, for the brief's Settled: a
        `kit_config` example (`examples/census.rs`) run through a `just` recipe, decoding with the crate's own
        reader rather than a copy in Python, over the loose `*_realUni.bin` files (old exports' Kit Configs
        folders through `scripts/library_parity/`'s lists, and the community tools' bundles) and every
        `UniformParameter*.bin` found loose (the tests' PES 18, 19 and 21 fixtures among them), each variant
        counted by where it lies (members' exports, the games' files, the community's tools, tests only). The
        games' own containers inside their CPKs are read through the fixtures taken from them, and the brief says
        which game versions that leaves uncounted. A sidekick slice when a build slot is free, after `upfixb` and
        `upchecks`. Briefed: `.tmp/lead/gfcensus.md` (recipe `kit-config-census`, the outcomes TSV of the census
        kit, a variant tally by where each config lies, the classes file `.tmp/gfcensus/kit_config_classes.tsv`
        copied to the gitignored `.census/`); a review tool, so one SWE-2.1 round. SWE-2 Flash, running since
        2026-12-07 in `4cc-studio-temp/sk_gfcensus` on `sk/gfcensus` at `0338504f4` (brief `.tmp/gfcensus.md`,
        log `.tmp/gfcensus.run.log`, report `.tmp/gfcensus.notes.md` there); ended 2026-12-07, the lead's review of
        every file next (it declares two `#[expect]` on clippy's print lints, to weigh against CONTRIBUTING)
  - Not here: `deep`, the mutation machinery's paid loops. Since the freeze of 2026-11-29 the machinery is Tier 3, one
    SWE-2 round per change and no paid round.
- [ ] **HELDA1** the paid rounds owed by the branches that merge after 0.0.3's cut, whose SWE-2.1 loops have ended. Since
  the Neon ruling (DECISIONS 2026-12-05) each branch's tier decides them, read from the RUNBOOK's "Review rounds" before
  its first round: a Tier 2 branch gets one Neon round in place of the Astra round planned below, a Tier 1 branch Neon's
  loop and then Astra's. A Neon round runs on Devin, not Codex. What follows was written for Astra and holds for its rounds. One
  round per slice; two slices of one surface share a round only within about 500 new lines (rule "Astra review batching";
  the overseer's firing 202 caught the first plan, one round over nine branches and one over `sk/findings` whole). On Codex,
  one after another, in this order (the cost of a wrong result first). Astra's sandbox runs
  no git command (and `duck.py` refuses a brief naming one), so each round runs in a folder holding its branch, with its
  brief, its diff and the SWE rounds' rulings (`rulings_held.md`) in that folder's `.tmp/`: `sk/findings`'s rounds in
  `4cc-studio-temp/sk_squad_s3b`; the others in `4cc-studio-temp/review_held`, a worktree moved to the round's branch
  (`git -C <folder> checkout --detach sk/<branch>`) while no run is in it, or a second such worktree for a round beside it.
  Launch from that folder:
  `launchcheck.py astra && run_detached.py --in <folder> <folder>/.tmp/<round>.run.log python
  ~/.claude/skills/duck/duck.py --reviewer astra <folder>/.tmp/<round>.md`, then a probe counting `^exit` in its run log.
  The first drafts (`a1held.md`, and `a1findings.md` in `sk_squad_s3b/.tmp/`) are the model for the briefs' wording.
  The ranges were checked against git before any round (2026-12-05, `.tmp/lead/verify_held_rounds.py`, after the overseer's
  firing 203). The held rounds' bases are their merge bases with main, their heads the branches' tips, and every diff file
  matches. The findings slices hold every commit of `sk/findings` but its 13 merges and two docs commits. Only one of the
  merges resolves a conflict, in a spec's text. The mips slices hold `sk/mips`'s own commits; its merge of main resolves
  only plan text.
  - The tiers, read from each branch's commits (2026-12-05). Tier 1, Neon's loop then Astra's: `sk/findings`'
    `marker` (the referees' marker's picture inside the CPK) and `collars` (a kit refused for the referees' collar
    is left out of the CPK), `sk/saveearly` (the compile's savefile step) and `sk/shirtnum` (a shirt number imported into the
    save). Tier 2, one Neon round each: `sk/findings`' other slices (`check`'s findings and their texts), `sk/pitch`,
    `sk/portraits`, `sk/firstrun`, `sk/rulesundo`, `sk/music` (which warcry plays, not a file the game reads) and
    `sk/aatfplayer` with `sk/aatflist`
  - [ ] **A1findings** `sk/findings`, by its slices: `marker` (the referees' marker on collar 255, `842fdbec1` to
    `6a6e40823` but `cdadd78f0`), `collars` (`0ccfaa880`, `0325c52b9`, `9e1ecf8c0`), `kitconfigs` (`d97da18cd`,
    `4edfaf406`), `conflict` (`ad2db5171`, `8026cc9a1`), `fmdl` (`1f594ccca`, `44564e8d5`), `variants` (`d1ecc2b87`), `kits`
    (`962aa1cb3`, `e8ddc03d8`), `parts` (`2a7e9427d`, `c3022727c`), `closest` (`384a287dc`, `6767eedac`, `343d71861`),
    `warnings` (`misplaced` `5803d0aab` and `nokits` `a83aabe31`), `context` (`634b4c787`, `5b313fee1`), `phrase`
    (`6cb658b9e`, `cdadd78f0`)
  - [ ] **A1held** the other held branches, one round each: `sk/saveearly`, `sk/shirtnum`, `sk/pitch`, `sk/portraits`,
    `sk/firstrun`, `sk/rulesundo`, `sk/music`, and `sk/aatfplayer` with `sk/aatflist` (one surface, about 175 new lines).
    `sk/pitch` and `sk/portraits` change one file from different bases: the later of their two rounds asks whether both
    still work once merged
  - [~] **HELDA1/one** the squad slices' five worktrees made one (the maintainer, 2026-12-06): `sk/firstrun`,
    `sk/aatfplayer`, `sk/shirtnum` and `sk/rulesundo`, built in them, are merged into `sk/findings` (merges
    `d26954c00` to `8ecc2f3cb`; one plan-text conflict kept the held branch's wording plus main's later sentence),
    and the four worktrees other than `sk_squad_s3b` are removed, their branches kept (C: from 46 to 124 GB free).
    The rounds above still read each slice's own range. The workspace tests on the merged `sk/findings` passed
    2026-12-06 (`sk_squad_s3b/.tmp/one_tests.log`: 7,288 passed, none failed, 6 ignored). Whether the four stay merged and the six other held branches join is on
    `docs/maintainer/questions.html` "Which held branches join the findings branch"
  - Before the held branches merge, `.tmp/lead/held_id_clash.py` lists any scenario ID that two unrelated ones add. On
    2026-12-05 it found none left once `sk/cttarget`'s SE-GUI-110, which `sk/pitch` also took, became 112 (`149c45a0a`)

- [ ] **REL003** Release 0.0.3: the fixes and finished features since 0.0.2, with work still
  in flight hidden from members (the maintainer asked 2026-12-03). The Compiler and the
  Export upgrader stay CLI-only on main's sidebar (ST-SIDE-08, ST-SIDE-11), so the
  Compiler's view (`GRID`) needs no hiding. The Save editor's Squad screen was hidden at first, and
  ships since 2026-12-04 (`squad` below).
  The course, put to the maintainer 2026-12-03:
  - [x] **hide** The Squad screen's segment of the Save editor's toggle left out of the
    release build: shown only when the version ends in `-dev` (plan "The Squad screen",
    DECISIONS 2026-12-03); built in `SQUAD/s1/hide`, merged `0340f4f1`
  - [~] **squad** The finished Squad screen ships in 0.0.3 (DECISIONS 2026-12-04): `SQUAD/s5` shows it
    in every build, then its paid review `SQUAD/s4/A1squad` and a look by the maintainer, whose few
    small changes go on top
  - [x] **worktrees** The sidekick and review worktrees under `4cc-studio-temp` cut to those
    still in use (the maintainer, 2026-12-03: 307 were registered, filling the disk). The
    `target/` of every merged clean one was cleared first (33 to 61 GiB free); then
    `.tmp/lead/remove_worktrees.py` (dry run read: 259 to remove, each one's `.tmp/` copied to
    `4cc-studio-temp/_archive/<name>/` first; the eight that held a slice's edits applied on
    main matched one commit each) removed all 259 on 2026-12-03 (log
    `.tmp/lead/remove_worktrees.log`; 94 GiB free after). Of the 27 it kept with edits
    matching no single commit or a HEAD in no kept branch, 26 were removed the same day by
    `.tmp/lead/archive_kept.py`, each one's edits first saved as a patch checked to apply
    (`_archive/<name>/edits.patch`; `pes14_open`'s four commits of a superseded first cut
    of 0.0.2-pes14.1 as `commits/`); 97 GiB free after. `sk_apk` stays (PITCH/reader)
  - [x] **similar** `0.0.2-similar`'s review closed: `S4ab` ruled and fixed (`fixs4ab`
    merged `0b01775a`), then its paid round `P1ab` on Astra, ruled 2026-12-03 (4 accepted,
    the loop ends), its fixes `fixp1ab` merged `1ac213da` (the test file split by concern
    first)
  - [x] **hair** PES 15-17 players keep the hair their `face.xml` doesn't list. The game loads `hair_high_win32.model`, `hair_d_win32.model` and `hair.mtl` by name: every face of PES 2017's own has
    them, and none of its 1,379 `face.xml` files lists them. The Compiler left them out of the CPK with a Warning, which 110 compiles of the library's parity run hit (RD-47).
    Merged, and reviewed in `S1hair`. The hair is paired with `hair.mtl` for its textures only: comparing its materials too would have dropped 287 of the library's 1,267 such folders.
    - [x] **look** 2026-12-05 a real player on PES 2017 with and without it: he has his hair, and is bald without the files
    - [x] **noxml** 2026-12-05 a player with no `face.xml` keeps his hair too: the Compiler packed it renamed and listed as `parts`, and the game stretched it down to his ankles (RD-48). Four real
      exports hold such a player. Seen right on PES 2017 (`44c8dd8e0`); round `S2hair` accepted two, both on texts
  - [x] **manager** 2026-12-05 the Save editor refuses to write a save in which two teams share a manager, or a team names one the save lacks. Merged (`bfc6bbf34`); round `S1manager` accepted four.
    PES 2019 throws such a save out and offers to create new edit data. The check is in `EditFile::save`, not `to_bytes`, since a repro bundle holds the save as it is
  - [ ] **converge** The converge and design-health pass over what 0.0.3 ships (RUNBOOK
    "Cutting a release"), the closure mutation run after the cut. Since `v0.0.2` the crates
    changed by about 55,000 lines added, most in the Save editor and the Compiler, so it runs
    in parts, each gap found becoming a step here:
    - [x] **audit** the lead's audit: each `[Unreleased]` line of `CHANGELOG.md` traced to
      its plan section and acceptance IDs, each ID proven (`just acceptance`), each section
      read against the code it describes. Found 2026-12-03 (working notes in
      `.tmp/rel003/`):
      - `just acceptance` at `79817b80`: 900 scenarios, 72 unproven, all in `docs/plans/`.
        Those not manual are for work 0.0.3 does not ship: the Compiler's and the Export
        upgrader's views (CLI-only), the Squad screen (hidden by `hide`), the Ruleset
        editor's random rulesets, repro bundles' replay, the transplant panel. The manual ones
        that 0.0.3 changes are the `manual` step below.
      - The 154 `feat` and `fix` commits on the crates since `v0.0.2` against the
        `[Unreleased]` lines: every change a member would notice has its line, and nothing in
        flight has one. Left for the `changelog` step to weigh: the placeholder portraits
        (the install's own `player-dummy.png`, else a drawing of the suite's), the
        Compiler's help in two topics, `unpack-session`, and two fixes met on PES 2014 (a
        stored value wider than its field, a CPK listing its files by number only)
      - The Important and New checks lines read against the code: a leftover
        `legacy_ids.toml` is `root_file_unexpected` (`validate/root.rs`), and a number in a
        key that takes a name is refused as "a string" (`settings_toml` and
        `aesthetics_patch` tests). The plan's code blocks for the new formats (the session
        folder, Team TOML's names) are left to `review`'s briefs. The other lines' sections
        were read against their code in each slice's review, and not again here
    - [x] **health** the design-health pass over the changed crates: the design sweep over
      the largest new modules, `just citation-audit` with every flag ruled, every new `pub`
      item with the consumer that justifies it. Done 2026-12-03:
      - `just citation-audit`: 8 new flags ruled in `scripts/gates/citation_rulings.md`,
        7 accepted by widening SE-GUI-95 and SE-GUI-108 (Squad's layout and its press on a
        row's number), 1 rejected; the rerun flags none unruled
      - of the 134 `pub` items added since `v0.0.2`, three have no consumer outside their
        crate and go to `pub(crate)` in the shell's fix slice: `earlier_sessions` and
        `EarlierSession` (re-exported by `studio_core::repro`), `Dock::set_expanded`. The
        rest unnamed elsewhere are test helpers of their crate's own tests, or types a public
        function returns
      - size: about 30 files already passed 1,000 lines of code at `v0.0.2`; since then
        `studio_core`'s `repro.rs` grew from 1,017 to 1,554 and the new `repro/session.rs`
        holds 1,076, while the Save editor's `view/mod.rs` (1,997), `info_strip.rs` (1,495)
        and `player_list.rs` (1,323) grew by 190 to 280 each. The design sweep itself (the
        `karpathy-guidelines` stop signs and `helium` section 5's signs) goes into each
        `review` brief over its crate's changes, since one reading by the lead cannot cover
        about 45,000 lines
    - [~] **review** the cross-family converge review, one brief per surface (the Save
      editor; the shell and `studio`; the Compiler and the Export upgrader; the Ruleset
      editor and the libraries), after the lead's audit and its fixes. Sized by RUNBOOK
      "Review rounds" into nine parts, each a diff since `v0.0.2` and its plan sections,
      briefs `.tmp/rel003_<part>.md` in the worktree `4cc-studio-temp/review_rel003` at
      `79817b80` (the generator `.tmp/rel003/make_briefs.py`). Round `C1` on SWE-2.1 High
      first, then one Astra round per part (a model that wrote none of the code), each part
      looping by the round rule; rulings in `.tmp/rulings_rel003.md`. Every Astra round runs
      on Codex (`--reviewer astra`): `C1b`, `C1g` and `C1h`'s two parts, put on Astra through Devin on
      2026-12-03, came back to Codex on 2026-12-06 (the maintainer: that route is a last resort for a
      tight deadline). Their briefs come from two scripts run over a fresh detached worktree at main's
      HEAD, with the parts `shell widgets save_editor_src save_editor_tests`: `python
      .tmp/rel003/write_diffs.py <worktree> <parts>`, then `python .tmp/rel003/make_briefs.py <worktree>
      <commit> <parts> --astra`, which writes `.tmp/astra_<part>.md` there. The four are written
      (2026-12-06, `4cc-studio-temp/review_rel003` at `3d0a6d0e1`; the last three written again at `c8e5c6737`, since
      the stat names moved the Save editor's tests) and run one per Codex window, a wrong
      result's cost first: `save_editor_src` (ruled, `A1ha`), `save_editor_tests` (round `A1hb`), then
      `widgets`, `shell`. `A1hb` failed on 2026-12-06 (cause found, recorded in the `duck` skill's
      `accounts.md`): Codex cut it off ten minutes in, and the run ended with no report, so nothing of it was
      kept. The three rounds left wait on the maintainer's choice of route
      (`docs/maintainer/questions.html`, "The last three Astra rounds of 0.0.3"); written again first if their crates' code has moved since:
      - [x] `C1a` sessions: the window's sessions, the crash monitor, Report a problem.
        Ruled 2026-12-03 (`.tmp/rulings_rel003.md`): 3 accepted and fixed (`fixc1ab`), so its SWE-2 loop
        ended
        - [x] **A1a** 2026-12-04 its Astra round: one accepted, a comment, so the part's reviews are closed
      - [~] `C1b` shell: `studio_core`'s shell and widgets. Ruled 2026-12-03
        (`.tmp/rulings_rel003.md`): 2 accepted, so its SWE-2 loop ends; next a fix slice
        (`C1b-2` the Help window keeps its
        draft's 420 x 200 minimum, and the three `pub` items the health pass named), then
        its Astra round
        - [x] `fixc1ab` the fix slice of `C1a` and `C1b`: SWE-2 Flash, merged 2026-12-03
          (`c9bb2333`). The lead put the app's start back inside the crash guard and the
          browser build's condition on a re-export. `C1b-1` is rejected on its red run: egui's
          bottom panels do not resize by default
      - [x] `C1c` compiler_src: the Compiler's code and help. Ruled 2026-12-03
        (`.tmp/rulings_rel003.md`): 4 accepted, so its SWE-2 loop ends; next a fix slice
        (`C1c-1` `check`'s installed-portrait lookup tested, `C1c-2` a help sentence,
        `C1c-3` the DpFileList Effects name the command alone, `C1c-4` a pre-Fox boots-only
        face's diff, red run first, `C1c-6` PES 2017's portrait spelling tested), then its
        Astra round
        - [x] `A1c` 2026-12-04 the Compiler's Astra round: three DpFileList findings now say that `upgrade-dpfl` installs
          the official list only with `--yes` (`827c50efc`), and the part's reviews are closed
      - [x] `C1d` compiler_tests: the Compiler's tests. Ruled 2026-12-03
        (`.tmp/rulings_rel003.md`): 2 accepted, so its SWE-2 loop ends; four concerns were
        `C1c`'s again. Its fixes (`C1d-5` the referee boots and gloves tests read the packed
        model, not only its name; `C1d-6` three comments give the archive fixture's real
        size; `C1d-7` the fixture README's table) join `C1c`'s fix slice, then its Astra
        round
        - [x] `fixc1c` the fix slice of `C1c` and `C1d`: SWE-2 Flash, landed first time, merged
          2026-12-03 (`7b38368d`). `C1c-4` is rejected on its red run: on PES 2015 to 2017 a
          player's boots are part of his face, now said in `pipeline.md`
        - [x] **A1d** 2026-12-04 its Astra round: three tests did not prove the scenario they cite (`c6072904c`), and the part's reviews are closed
      - [x] `C1e` exports: `aesthetics_export`, `export_upgrader`, `cpk`. Ruled 2026-12-03
        (`.tmp/rulings_rel003.md`): 2 accepted, so its SWE-2 loop ends; next a fix slice
        (`C1e-1` the upgrader's `boots_folder`/`gloves_folder` comments name the modelless
        case, `C1e-2` the merge-clash check as a plain `if let`, `C1e-3` a loose `.model`
        export with a portraitless player is not warned about, and a Fox one is), then its
        Astra round
        - [x] `fixc1e` the fix slice: SWE-2 Flash, landed first time, merged 2026-12-03
          (`b3160c94`)
        - [x] `A1e` 2026-12-04 the exports' Astra round: two sentences of the Export upgrader's help
          corrected, and the part's reviews are closed. The next Codex rounds, one after another,
          each started from its folder with `launchcheck.py astra`, then `duck.py --reviewer astra
          <brief>`: in `4cc-studio-temp/review_rel003` `.tmp/astra_savefile.md`, then
          `.tmp/astra_sessions.md`; in `4cc-studio-temp/review_rel003h`
          `.tmp/astra_compiler_src.md`, then `.tmp/astra_compiler_tests.md`
      - [x] `C1f` savefile: `pes_savefile`, `pes_strings`, `fpc`. Ruled 2026-12-03
        (`.tmp/rulings_rel003.md`): 3 accepted, so its SWE-2 loop ends; next a fix slice
        (`C1f-1` `aatf`'s sample Team TOML exported again, as the plan says; `C1f-2`
        SE-TOML-05's CLI test checks the converted bytes against values of its own, not the
        import's; `C1f-3` SE-TL-06's test reads that the working list is never read), then
        its Astra round
        - [x] `fixc1f` the fix slice: SWE-2 Flash, landed first time, merged 2026-12-03
          (`580ea437`)
        - [x] `A1f` 2026-12-04 the savefile's Astra round: one fix, a refused value named by the file's number
          (`0e255eee`), and the part's reviews are closed
      - [~] `C1g` widgets: `aatf`, `team_widgets`, `color_tools`, `ruleset_editor`. Ruled
        2026-12-03 (`.tmp/rulings_rel003.md`): 4 accepted, so its SWE-2 loop ends; next a fix
        slice (`C1g-1` the picker's hex comment names the three spellings, `C1g-2` the
        Abilities help no longer lists what a tier reads, `C1g-4` a group Make reads each
        team once per click, `C1g-5` an R, G or B edit through grey keeps the chosen hue),
        then its Astra round on Codex
        - [x] `fixc1g` the fix slice: SWE-2 Flash, landed first time, merged 2026-12-03
          (`63f981a7`). The lead cut a help sentence its brief had dictated, which repeated
          the one before, and made the test's teams alternate
      - [~] `C1h` save_editor, in two parts along the view's boundary, each running on
        SWE-2.1 since 2026-12-03 at `006a20f1` in `4cc-studio-temp/review_rel003h` (briefs
        and logs `.tmp/rel003_save_editor_{src,tests}.{md,run.log}` there):
        - [~] `C1ha` the code and the help. Its first run stopped after Devin summarized its
          context, calling its review partial with most view files unread; resumed on the
          same session, it read the whole map (and every Devin run's note now says a summary
          is not the end of the task). Ruled 2026-12-03: one nit, fixed in `fixp1ab`, none
          accepted, so its SWE-2 loop ends
          - [x] **A1ha** its Astra round on Codex (`.tmp/astra_save_editor_src.md` in
            `4cc-studio-temp/review_rel003`, at `3d0a6d0e1`): ran 2026-12-06, 3 concerns, all accepted, ruled
            2026-12-06 (`.tmp/rulings_rel003.md`), so its loop ends: Down in the open Nation list no longer ends the
            opening's undo entry; the help's Copy/swap Destination follows "a plain click" again; the range pictures'
            result reads "written to:". Fixed in `9adb46efa`
        - [~] `C1hb` the tests. Ruled 2026-12-03: 2 accepted, so its SWE-2 loop ends; next a
          fix slice (`C1hb-2` a formation picture carries the active ruleset's medal
          outlines; `C1hb-3` the floating windows open against a larger window's edges),
          then its Astra round on Codex
          - [x] `fixc1hb` the fix slice: SWE-2 Flash, landed first time, merged 2026-12-03
            (`01e8f765`)
  - [x] **check** The checkpoint over the fix slices and the text pass: passed 2026-12-03 at
    `53270545`, Linux gates included
  - [x] **check2** The checkpoint over the commits since `5bdb6bd7` (the stat names, the Squad screen's and the
    close's fixes among them). `just pipeline` over `0cbceb6f` failed 2026-12-06 (`.tmp/pipeline_0cbceb6f.log`): the
    drafts' `help.js` differed from the build's help, since `A1ha`'s fix `9adb46efa` changed a help page without
    `just draft-help`. Fixed with `help.js` regenerated, and `commit.py` now refuses a help topic committed without it
    (tests seen red on three wrong versions; passed on Windows and Linux). Passed 2026-12-06 at `aca44fcc`, Linux
    gates included, its mutation jobs (`pes_savefile`, `studio_core`) with no survivor
    (`.tmp/pipeline_aca44fcc.log`). It was first reported passed from the line printed after its gates, while
    the mutation jobs and Linux gates still ran; that line no longer says "passed" (`checkpoint.py`)
    - [x] **S1ckline** one SWE-2 round over the commit changing that line (a script: one round, never a second),
      with the commit's RUNBOOK, plan, draft and PREVENTION texts, ruled 2026-12-06 (`.tmp/lead/rulings_ckline.md`):
      7 accepted. The line pointed at a last line only the pipeline prints, no test read it, and four texts
      overstated (the plan's surfaces, the RUNBOOK sentence, two PREVENTION rows); fixed by the lead, the new test
      seen red on the old wording, passed on Windows and Linux
  - [x] **text** A full pass over the text members read in what 0.0.3 ships, cutting what
    states the obvious and fixing what else the three Shakespeare readings find (the
    maintainer, 2026-12-03): help pages, messages, tooltips, labels, dialogs, the bundled
    readme, the comments written into settings files. The lead makes it, tool by tool, with
    `.tmp/lead/ui_strings.py` listing a crate's strings and their copies: the work is reading,
    and a sidekick's table of edits would take as long to review. The first
    part is committed (`887b4478`):
    - [x] **upgrader** the Export upgrader's help and its own messages
    - [x] **compiler** the Compiler's help and messages, with the "When" texts the upgrader
      copies from them word for word
    - [x] **save_editor** the Save editor's help, messages and tooltips
    - [x] **widgets** the Ruleset editor's help, messages and `--help` lines (its window's
      text is 20.8b's); the widgets it shares with the Save editor
      needed no edit
    - [x] **shell** the core help pages, the settings' tooltips and the update dialog. The other
      dialogs and tooltips were read and need no edit
    - [x] **bundle** the bundled readme and the changelog's `[Unreleased]` lines; the settings
      files' comments needed no edit
    - [x] `S1text` the one review round over the pass, for a sentence the product does not do
      and a removed fact a member needs (SWE-2.1, briefs, logs and findings `.tmp/text_*` in
      `4cc-studio-temp/review_text`, rulings in `.tmp/rulings_rel003.md`):
      - [x] `S1textb` the Save editor, the Ruleset editor and the window: ruled 2026-12-03,
        3 accepted
      - [x] `S1texta` the Compiler and the Export upgrader: none accepted, since the reviewer
        wrote most of it from a summary. Run again in two smaller parts:
      - [x] `S1textc` the Compiler's two help pages: ruled 2026-12-03, 2 accepted
      - [x] `S1textd` the messages and the Export upgrader's page: ruled 2026-12-03, 2 accepted
      - [x] `fixtext` the 7 accepted concerns' fixes, with `just draft-help` and the tests of
        `save_editor`, `ruleset_editor`, `team_compiler` and `studio`
  - [x] **manual** 2026-12-03 the manual scenarios whose behaviour 0.0.3 changes, on a bundle built
    from main after `hide` merged (`just release 0.0.3-dev` at `0340f4f1`, in
    `4cc-studio-temp/rel003_manual`):
    - ST-RUN-04: the crash monitor is a new child process, and no console window may open
      beside the GUI. Done on the `0.0.3-dev` bundle: started through Explorer it opened
      only its window, its crash monitor running as its child (`--crash-monitor`), and both
      ended with code 0 on close; `UTW compiler check` run in a console printed there
      (`.tmp/rel003/st_run_04.py`, `st_run_04_cli.py`; the first Explorer run stopped at a
      wrong title match before listing the processes, so it was run again). The proof line:
      ST-RUN-04 manual: checked 2026-12-03
    - ST-RUN-08: the crash dialog's new order. Done 2026-12-03 on a release build of the
      bundle's commit with a panic planted in the Ruleset editor's Show preview toggle (undone
      after): the dialog named `utw.log`'s path and repeated the panic's message, the
      process exited with 101 once it was closed, and the log held the panic's message, its
      location and a backtrace, followed only by the session's closing line
      (`.tmp/rel003/st_run_08.py`, the dialog `st08_dialog.png`). The proof line:
      ST-RUN-08 manual: checked 2026-12-03
    - ST-REP-12 and ST-REP-05: an earlier session in a saved report. Done on the
      `0.0.3-dev` bundle with a copy of the PES 2017 save, the system dialog read and filled
      by `.tmp/rel003/save_dialog.py`: it offered `utw-report-2026-12-03-1848.zip`; the zip
      held ST-REP-02's files and the save under `state/`, and Explorer's zip handler listed
      them. Reopened, the box listed "3 Dec 18:47: opened EDIT00000000; wrote at 18:48;
      closed", and ticked, the report held it under `sessions/`. ST-REP-12's last clause
      names `save-editor replay`, not built yet (DECISIONS 2026-11-23), so it waits for
      `replay`; `unpack-session` rebuilt both saves byte for byte. The proof lines:
      ST-REP-05 manual: checked 2026-12-03
      ST-REP-12 manual: checked 2026-12-03 (its `replay` clause waits for `replay`)
    - SE-GUI-29 for PES 2017, a Texport carrying the clover thumbnail imported in game: done
      on 2026-11-20 (`13938d02`); the Texport writer has not changed since. The proof line:
      SE-GUI-29 manual: checked 2026-11-20

    Each proof is a `<ID> manual: checked <date>` line here.
  - [ ] **ci** CI green on the candidate: `CIFAKE`'s fix pushed and confirmed
  - [~] **changelog** The 0.0.3 section approved by the maintainer, and the tasks page run. It
    is `[Unreleased]` as it stands: the four changes the audit left to weigh get no line. Its
    card is `tasks.html#changelog-0-0-3`
  - [ ] **cut** The version bump, the tag `v0.0.3` and the release workflow

### Phase 10 — Music tools

The phase's steps are itemized when Phase 9 closes; its format crate was built ahead of it:

- [x] 10.0 `libs/music_export`: the `.4ccm` format crate (`music_player.md` "The `.4ccm` format")
  (10.0a-10.0e: model, parser, writer, evaluation, selection, resolution; `just mutants
  music_export` 0 missed; DECISIONS 2026-10-18)
- [x] 10.0f the legacy-behavior audit against Rigdio v2.2.0 (`RUNBOOK.md` "Before a tool
  phase"; `.tmp/phase_10/10_0f/rigdio_audit.md`): done 2026-10-21 (DECISIONS 2026-10-21, "A
  `.4ccm` reads as Rigdio reads it")
- [x] 10.0g the crate to the audit's rulings: in-order conditions, `once` spent when reached,
  `TeamLists` with one shared `goal` fallback per team. Done 2026-10-21 (`dff1548f`,
  `5cf02863`)
- [x] 10.0h the Music export editor's legacy-behavior audit against RigDJ v1.16.0
  (`.tmp/phase_10/10_0h/rigdj_audit.md`): 42 rows ruled into the plan and four DECISIONS
  entries; PROPOSALS P40
- [x] 10.0i 10.0f's part 2, Rigdio's player controls against `plans/music_player.md`. Done
  2026-10-27 (DECISIONS "The Music player's controls, ruled against Rigdio v2.2.0")
- [x] 10.0j the other half of `music_export`'s audit, `select.rs`, `eval.rs`, `resolve.rs`, `state.rs` and `write.rs`. Done 2026-12-04
  - [x] **S1music** the review of those five files on SWE-2.1: 3 accepted. The fix, a warcry that was skipped keeps its `once`, is on `sk/music` (`cf9b5b3f0`), which merges after 0.0.3's cut

### Phase 12 — Kit config editor

The phase's steps are itemized when it opens; prepared ahead:

- [x] 12.0a the tool's GUI plan against Kit Manager's recovered behavior. Done 2026-10-27
  (`.tmp/phase_12/12_0a/kitmanager_audit.md`; DECISIONS "The Kit config editor saves on Save,
  and the rest of Kit Manager's audit"; PROPOSALS P41-P42)
- [x] 12.0b in game (PES 2016): a long-sleeve badge on undershirt-only long sleeves (0x02 =
  0xBB) draws no badge on the forearm; stopped 2026-10-27, the editor grays the four fields

### Phase 13 — Refs arranger

The phase's steps are itemized when it opens; prepared ahead:

- [x] 13.0a the plan's readiness audit: `plans/refs_arranger.md` against what it relies on
  (`.tmp/phase_13/13_0a/refs_audit.md`; DECISIONS "The Refs arranger's plan checked against
  FoxDen and the export library")
- [ ] 13.0b in game, when the phase opens (PES 2021 with FoxDen copied in for the test and
  removed after, pad and OBS): which of positions 0..4 is the main referee, the linesmen and
  the other two (`plans/refs_arranger.md` "Open questions"); FoxDen's files are not in any
  game folder today

### Phase 14 — Balls compiler

The phase's steps are itemized when it opens; prepared ahead:

- [x] 14.0a the legacy-behavior audit of the 4cc balls compiler 2.03
  (`.tmp/phase_14/14_0a/balls_audit.md`): 49 rows ruled into the plan, five DECISIONS entries

### Phase 16 — Polish and distribution

Steps are itemized when Phase 15 closes; four are fixed already:

- [ ] 16.k the Kit slot assignments dialog's columns further apart and its grid centred across
  the dialog (DECISIONS 2026-11-17; `plans/save_editor.md` "Editing UI"): draft first, then
  the build -> verify: the built window beside the draft

- [x] 16.w the release exe's platform floor and size (maintainer, 2026-10-15; DECISIONS
  2026-10-15): Windows 10 x64 and Linux, `+crt-static`, `rhai` `only_i64` (16.w1-16.w3)

- [ ] 16.x `dds_convert` GPU BC7 (deferred from 2.5b to Phase 4, decision entry 2026-09-21, then
  past Release 0.1.0, decision entry 2026-09-28; plan `libs/README.md` "Desktop GPU
  BC7"; it may follow 1.0.0): `block_compression`'s wgpu backend on a Vulkan/Metal device, CPU fallback with the
  fallback reason reported, cold pipeline creation and upload/readback measured first, then the
  texture step's bounded batches → verify: GPU and CPU outputs decode within the same tolerance
  on the `dds_convert` fixtures; the fallback path exercised by forcing no adapter
  - [x] 16.x a `dds_convert`'s half, built ahead and unwired (2026-10-19, DECISIONS "the GPU
    BC7 encoder is built ahead of 0.1.0"): `gpu::GpuEncoder`, `just gpu-tests`
  - [ ] 16.x b the Compiler's texture step on the encoder, after 0.1.0: the CPU starts at
    once and the GPU joins when its device is ready, started when the run has BC7 work
    (`plans/libs/README.md` "Desktop GPU BC7"); start it after the window's
    renderer is up, a failed start this run's CPU fallback with its reason in the report
    (`.tmp/phase_16/16x/findings.md`, the transient adapter failure seen under load). The system log
    (checked 2026-10-21) has no driver reset at any of those failures (04:07, 04:15 and later
    on 2026-10-19); that day's one reset, 03:16:41, which Adrenalin reported twice (two
    `LiveKernelEvent` reports), was the probe's single-submission DX12 run of an 8192 chain.
    So the adapter blip is not a timeout: most likely the Vulkan loader with several processes
    opening it at once, unexplained
  - [ ] 16.x c the BC7 speed probe, after all of DBC's work, the GPU encoding study with it once
    0.0.1 is out (the maintainer, 2026-10-30, after a 2048² face's CPU BC7 chain took 31.7 s of
    CPU against 128 ms for DXT5, `.tmp/release_0_0_2/jxl_bench/findings.md`; VGL 27's PES 2019 compiles are
    BC7 throughout) (the maintainer, 2026-10-21;
    `plans/libs/README.md` "The workload the speed is judged on"): on the RX 9060 XT and its
    CPU, real kits (4096² and 8192²) and faces, time and PSNR for `block_compression`'s BC7
    presets (`ultra_fast` to `basic`) on GPU and CPU, `intel_tex_2`'s on CPU, BC3 as the
    quality floor; a team's ~30 chains in flight on the GPU at once against one at a time; the
    share of flat 4×4 blocks in real kits and faces, and the time a direct write of them saves
    → verify: a table per encoder and preset, and a recommendation: the preset and CPU encoder
    to ship, or the BC3 fallback, with a decision entry; our own encoder only if every lever
    falls short

- [ ] 16.y a settings panel where a member customizes the palette (the maintainer,
  2026-10-29: after Release 0.2.0), on ov11a's `studio_core::theme::Palette` (`plans/core/gui.md`,
  the Dark/light theme row): each named colour editable with the suite's colour picker,
  saved in the settings, reset per colour and whole; `theme::palette` then returns the
  member's edited copy, the built-in dark and light instances its defaults. To plan first:
  whether egui's own `Visuals` colours (text, widget fills, the accent) are editable too,
  or the palette grows fields that set them; a draft, then the plan section

### Phase 20 — Ruleset editor (post-release)

Opened 2026-10-23, pulled forward for DBC (`plans/core/development_plan.md` "Divegrass Before
Christmas"); itemized as 20.3 onward below. Its GUI was drafted ahead of it, at the maintainer's
request (2026-10-14), to show the members who offered to help shape the ruleset format:

- [x] 20.0 The Ruleset editor's GUI draft (`docs/prototypes/ruleset_editor.html`), with the
  coverage tables of Clouds' proposal and the DBC7 rules in `aatf_rules.md` (20.0a-20.0e;
  DECISIONS 2026-10-20, 2026-10-21)
  - [x] 20.0c the draft brought up to date (maintainer's request, 2026-10-15): the five other
    embedded rulesets as working templates and a sixth, "Clouds' proposal, every item (from
    VGL26)". Done 2026-10-15 (SWE-2)
- [x] 20.1 Autumn 26 against the official 4ccEditor's Autumn 26 edition: six differences
  ruled against the wiki's `Appendix:Rules` (DECISIONS "Autumn 26 follows the wiki's written
  rules"). Done 2026-10-21
- [x] 20.2 Autumn 26 takes the 4cc organizer's answers (DECISIONS 2026-10-22). Done
  2026-10-22
- [x] 20.3 the Acceptance section (lead, 2026-10-23): `plans/ruleset_editor.md` "Acceptance",
  logic version 1 frozen at the 0.0.1 cut (DECISIONS 2026-10-23). Done 2026-10-23
- [x] 20.4 `libs/aatf`'s writer (`src/writer/`, `Ruleset::to_data_block`): every ruleset
  reads back equal from what it writes. Done 2026-10-23
- [x] 20.5 the tool crate's egui-free core (`plans/ruleset_editor.md` "Crate layout"):
  `document.rs`, `summary.rs`, the CLI's `validate`, `update-logic`, `summary`. Done
  2026-10-23
- Set aside on 2026-10-24 (the maintainer: not in 0.0.1, after Release 0.1.0;
  `plans/core/development_plan.md` "Phase 20"): 20.6a2a, in flight then, is reviewed and
  landed, and the steps below wait until after 0.1.0.
- [ ] 20.6 the view (`plans/ruleset_editor.md` "The editor", the draft
  `docs/prototypes/tools/ruleset_editor.js`), as slices:
  - 20.6a the window's frame and the plain forms, as subslices:
    - [x] 20.6a1 `settings.rs`, the templates and Blank, undo, the start page, the toolbar,
      the rail, the preview, General, Custom checks and Summary (RE-GUI-01, 02, 13 to 15,
      RE-SUM-01, RE-FILE-01 to 03, 05, 07). Done 2026-10-23, its review reworks to 2026-10-24
    - 20.6a2 Tiers with the medal systems, Cards, Universal rules with the team settings,
      Suggestions (RE-GUI-03 to 06, 08, RE-FILE-04, 06), as two subslices (one is past a
      review's size):
      - [x] 20.6a2a Tiers and the medal systems, the tier expander's per-stat targets and free
        cards (RE-GUI-03, RE-GUI-04's tiers half, 05, 06, RE-FILE-04, 06). Done 2026-10-24,
        reviewed (`74dcf473`)
      - [ ] 20.6a2b Cards, the team settings, Suggestions (RE-GUI-08)
      - [x] 20.6a2c Universal rules without the team settings (RE-GUI-20), for the illegal
        formations checkbox (cv14; the maintainer, 2026-10-31: "a very simple page", the
        team settings may wait): `sections/universal.rs`, after cv14a lands
  - 20.6b the condition editor, the effects editor, Heights and Specials (RE-GUI-07, 09 to 12,
    and RE-GUI-04's height-systems half, whose test joins the tiers half's)
- [ ] 20.7 Randomize (`plans/ruleset_editor.md` "Randomize"): `random/`, the start page's and
  toolbar's entries, the CLI's `random` (RE-RND, RE-CLI-04) → verify: 1,000 seeds per preset,
  and the share of seeds that needed a redraw measured and reported
- [ ] 20.8 the help chapter, and the Ruleset editor active on the shell's sidebar
- [ ] 20.8a the built window beside the drafts, page by page (`draft_compare.py rs_general`,
  `rs_tiers`, and a screen for each page they do not list): every row within 1 point.
  General and Tiers were off page-wide on 2026-11-17 (the numbers in 0.0.2-gaps' Tiers item)
- [ ] 20.8b the window's text read with the three Shakespeare readings, cutting what states
  the obvious, once its draft is buildable (the rest of the suite's was, `REL003/text`)
- [ ] 20.9 converge (RUNBOOK.md "Closing a phase"), RE-GUI-16 checked by hand

---

## Pending looks

Checks only the game or the built window can make, which the lead's in-game or window-capture
harness makes, one line each: what to look at, the PES version, the step or decision it
belongs to. Ordered by the cost of a wrong result, game-facing writes first. A look leaves this
list when its finding or `manual:` line lands in its step. Those only the maintainer can make
are cards in `docs/maintainer/tasks.html` (since 2026-11-15; a step line's "Pending looks" for
one of them means that page).

- The Friendlies compiled with `--legacy-ids` (`4cc_90_test.cpk` and the patched save), boots
  and gloves under their old IDs in Edit mode; PES 2019; 0.0.2-poc13's poc.2; harness. Held: `--legacy-ids` left
  main for the branch `vgl27` (DECISIONS 2026-11-22 "VGL27's legacy mode leaves main"), so this look runs only if
  that branch is built for a cup again
- A motion and a face edit in Edit mode on a save with a compiled team's patch: which keys the
  record then holds; PES 2021; 8.23a; harness
- SE-GUI-29: each Texport the panel exports, imported by the game's team import; PES 2018 to
  2021; 8.9k's k5d; harness
- Whether a team-file import writes the DLC team bin's name into the save, as on PES 2017; PES
  2015, 2016, 2018 to 2021; 8.9k's k5g; harness
- The seasonal logos on an uncompressed 4096 main kit, looked at in the pre-match menu (its
  two demonstration players, when they wear the default kit models) or in a match: Edit
  mode never places them, no competition type being chosen there. With it, whether the
  player still draws see-through under an opaque texture (the first capture's test pattern
  had alpha about 68, `.tmp/0_0_2/ingame/poc/s42_egg_body.png`); PES 2019; 0.0.2b; harness
- Each launcher prints in its console and its `pause` waits, on 0.0.2's bundle; any PES;
  0.0.2 (from 0.0.1l); harness
- The Live AATF pitch's warning cross (`#D29922` from 0.0.2-noticeerr), drawn for a Warning-severity position mark (no
  real save under 4cc Autumn 26 raises one); any PES; 8.9m's m4; harness

---

## Issues

Bugs, unexpected behavior, things to revisit. `open` / `resolved (date)`. Resolved issues are
pruned when their phase closes; they stay in git history. A question only the maintainer
can answer is not an issue: it goes to `docs/maintainer/questions.html`, and an issue that waits on one
points there.

- [x] **WSLPRIO** resolved 2026-12-06 — WSL's VM (`vmmem`, `vmwp.exe`) runs at normal priority whatever starts
  it, while every other job runs below normal, so the checkpoint's Linux gates competed with the maintainer's
  programs (read with the VM up: base priority 8 against `wsl.exe`'s 6). The maintainer's answer: the Linux gates
  run on the VPS (`just pipeline --remote`), WSL only when a deadline is tight and the VPS is busy (RUNBOOK,
  DECISIONS).
- [x] **AMX** 2026-12-07, the maintainer's ask — `game.py pad-serve` closes AntiMicroX before it plugs the pad in,
  since AntiMicroX types each pad press as a key into the window in front and can be left running. It is asked to close first, then ended after 10 s; one that survives stops `pad-serve`. Written by the
  lead with `game_test.py`'s five new tests, five wrong versions red on a copy (`.tmp/lead/perturb_antimicrox.py`,
  since `k5d`'s PES 2018 run called main's `game.py` meanwhile). On Linux the file's tests are skipped, as they
  need Windows (`.tmp/amx_wsl.log`). Owed:
  - [x] **S1amx** its one SWE-2.1 round (scripts: no second round): ran 2026-12-07 in `4cc-studio-temp/review_amx`
    (findings `.tmp/lead/s1amx.findings.md`). Ruled (`.tmp/lead/rulings_amx.md`): 2 of 8 accepted, none of reach
    (a): no test gave the ask its wait, and two texts said the ask closes it "as from its own menu" (it asks
    through the window). The lead's fixes, owing no round: a test of an AntiMicroX slow to close when asked, the
    texts corrected, the failure message's one look, the usage line and README worded around "it"; six wrong
    versions red on a copy (`.tmp/lead/perturb_s1amx.log`); `game_test.py` passes, skipped on Linux
    (`.tmp/wslmark_wsl.log`). Committed `4b218866c`
- [x] **WSLMARK** closed 2026-12-07 with its round's fixes (`1572e764f`) — the lead merged `mofixa` into main while its own `just test-wsl` run read
  main's tree, and 13 tests that read HEAD failed; the rerun cost a commit's wait. The rules against changing a
  tree a run reads (RULES "Undo before the run", "Edits under running jobs") did not hold, so the control is a
  refusal: `wsl_tests.py` leaves a marker naming its pid in the tree it tests, removed when it ends, and
  `commit.py` refuses a commit or merge in that tree while the marker's process lives. Written by the lead
  2026-12-07 (`scripts/gates/wsl_tests.py`, `scripts/commit.py`, their tests): the file is
  `.tmp/wsl_tests.running`, and one naming a dead pid (a killed run's) is ignored; five wrong versions red
  (`.tmp/lead/perturb_wslmark.log`), the two that reach a merge seen red again once the merge test ran on a clean
  tree, where git itself had refused the merge (`perturb_wslmark2.log`). The three script tests pass on Linux
  (`.tmp/wslmark_wsl.log`), that run's mark seen naming its own `wsl_tests.py` in main's tree and gone after it.
  Committed `b785e0ac3`. Owed:
  - [x] **S1wslmark** its one SWE-2.1 round (scripts: no second round), in `4cc-studio-temp/review_waitslot`
    (findings `.tmp/lead/s1wslmark.findings.md`). Ruled (`.tmp/lead/rulings_amx.md`): 3 of 10 accepted, none of
    reach (a): no test ran the `--in` form, a subfolder or a second linked tree against a mark, and the refusal
    named the mark's file by a relative path. Four rejections had one gap, what each way the scripts can fail
    leaves the person, which S1amx's ruling had named but put in no document: RUNBOOK "Review rounds" now has
    a script's reviewer brief settle it. The lead's fixes, owing no round: the refusal names the absolute path
    and says to run the command again (a merge too), a linked-worktree test, three wrong versions red on a copy
    (`.tmp/lead/perturb_wslmark3.log`); `commit_test.py` (71) and `wsl_tests_test.py` pass on Windows and on
    Linux (`.tmp/s1wslmark_wsl.log`). Committed `1572e764f`
- [x] **SURV1207** closed 2026-12-07 with `mofixc2` (merged `de3ae0e74`): the right glove's `!` and the import's
  findings each gained a test that kills it, the bone lookup's `==` and the union `.mtl`'s `push` were already
  killed by `mofixc1/r1`'s tests, and `kept` is a `bool`. Opened as: the five mutants `mcheck`'s mutation run over `d13a285c` left alive
  (`4cc-studio-temp/gate/mutants.diff/missed_all.txt`), read by the lead against that commit's code:
  - `split_convert.rs:59:37`, the `!` of `glove_r`'s `!part.meshes.is_empty()` deleted: no test splits a model whose
    right glove has meshes (`glove_l`'s twin was killed);
  - `split_convert.rs:92:22`, `kept += 1` made `-=`: an equivalent mutant. `kept` is an untyped literal, so an
    `i32`, and is only compared with 0: -1 counts as kept as 1 does (its log shows the split tests passing with
    it, no overflow). A `bool` (`any_kept`) leaves nothing to mutate;
  - `split_convert.rs:52`, `findings.extend(imported.findings)` deleted: no test of a cross-engine hand split
    asserts the import's own findings reach the result;
  - `split_convert.rs:166:85`, the `==` of the source bone lookup in `source_terms` made `!=`, and
    `prefox_split.rs:69`, the union `.mtl`'s `push` deleted: `mofixc1/r1` (merged after `d13a285c`) added
    `part_bone_findings_name_the_source_model_s_bones` and the union-material test, which look aimed at both;
    unchecked.
  Given to `mofixc2`, which owns those files: each planted at HEAD, a test for each still alive, `kept` made a
  `bool`.
- [ ] **PIPELOCK** open 2026-12-06 — `just pipeline` refused to start after the run before it had been stopped by
  `taskkill /F` (the maintainer's pause of all jobs): its lock, `4cc-studio-temp/gate/.tmp/pipeline.running`, still
  named the dead pid 1860. It was removed by hand once that pid was shown gone (`.tmp/lead/drop_pipeline_lock.py`),
  and the run restarted at once, so the cost was one refused launch. To weigh: `pipeline.py` taking over a lock
  whose pid is dead, as the driver takes over a killed run's hold. Small, but it changes a gate, so it waits for
  a second refusal or the maintainer's yes ("Machinery serves the work").
- [x] **PES21REFUSE** closed 2026-12-06, no fault of ours — PES 2021 on `H:/Games/PES2021` refused the installed save's
  edit data on opening Edit ("Unable to load because data is from different version") and offered to create new Edit
  Data (`.tmp/ingame/statnames_fox/run/findings.md`, `pes21_nav05.png`). Not new: the dataorder runs of 2026-12-05
  met the same "Create Edit Data?" prompt on the same save (EDIT hash `370fee7a`) and accepted it after `saves.py
  backup` (the `dataorder` item's `runs` findings, "Oddities"), so no recorded run has loaded that save's edit
  data on this install; the earlier entry's "the night before reached Edit" was wrong. Not the README's known cause:
  `game.missing_cpks` reads the install's `DpFileList.bin` and finds none missing. The cause is the save itself, by the
  game's own message: its edit data comes from another version of the game's data than this install's. Runs on
  PES 2021 that need Edit create Edit Data after the backup (the stat names' run does)
- [~] **CLOSEFLASH** open 2026-12-06 — the window flashes white as it closes, on the dark theme too (the
  maintainer): it should flash black at least, the theme's background at best. Cause (eframe 0.37's
  `save_and_destroy`, winit 0.30's window class): eframe drops the wgpu surface before the window, and in
  between Windows shows the window's redirection surface, never painted (winit registers no background
  brush). Fix: a close no tool holds sends `ViewportCommand::Visible(false)` on its frame, which eframe
  applies before it tears down, so nothing shows (plan `core/gui.md`, ST-RUN-15). Committed `1d4244546`, each
  test seen red on its wrong version (never hiding; hiding a held close too). Owed: the maintainer's look on the
  tasks build (`tasks.html#close-flash`). Its SWE loop ended with round `S1closeflash`
  (`.tmp/lead/rulings_closeflash.md`): 1 accepted, the plan now saying Wayland cannot hide a window. Neon's round
  `N1closeflash`, ruled 2026-12-06: 2 accepted, both fixed (a test that reads an ordinary frame too, seen red on
  hiding every frame; the fix's comment saying Wayland cannot hide), none of reach (a), so the reviews are done. A screen
  grab of the close saw the IDE, not the window, so the flash is not checked on screen
- [x] resolved (2026-12-06, claude-config-share `8e5b5ac`, not pushed) — **USAGEFB** the watcher printed a stale reading as current: with the API refusing a read
  (HTTP 429), `usage_now.py` fell back on a status-line record from before the weekly window reset. Fixed in
  claude-config-share `69d0513`: the fallback drops a window whose reset has passed, and fails the read when
  none is left; the fix and two wrong versions (no filter, the comparison inverted) run by
  `.tmp/lead/usage_fallback_check.py`, both wrong ones red. The record was stale because only the status line
  wrote it, and Devin Desktop runs none. `f8d913e` saved every good read there too, which limited no request
  and was taken out again: the cause of the refusals is that `usage_now.py` asked the endpoint on every call
  (each watcher's every few minutes), beside devin-patches' quota status bar, whose Devin windows share one
  request every few minutes through `devin-patches-claude-quota.json` in the temp folder because frequent
  requests are refused. Since `7508012` it reads that shared answer while it is current and asks the endpoint
  only when it is not (Devin Desktop closed); `.tmp/lead/usage_shared_check.py` counts the requests: none for
  a current answer, one for one past due or empty, one in every case on the version before
  - [x] **review** a SWE-2.1 review loop over `69d0513`, `f8d913e` and `7508012`, with `48f8f91` (the watcher's
    docstring line) (the maintainer, 2026-12-06: a loop, not the one round of a tool's change). Round
    `S1usagefb` (`claude-config-share-temp/review_usagefb`) ruled 2026-12-06 (`.tmp/lead/rulings_usagefb.md`):
    4 of 9 accepted, under five, so the loop ends; fixes `8e5b5ac`: numbers kept from a failed try marked
    not current and never an alarm's input, no request on a current answer with no numbers, a 10 s grace
- [x] resolved (2026-12-05) — **PUSH1205** main's commits from `a0ea5b2a1` to `e85a735a7` (23) went up under the
  maintainer's push yes of 2026-12-05, once the checkpoint over `e85a735a7` passed with its Linux gates
  (`a0ea5b2a1..e85a735a7`). Commits after it wait for the next yes: main from `605530a63` on, and claude-config-share's
  commits from `0c231bb` on
- [x] resolved (2026-12-05, `1a398d861`, `f1b25ba06`) — **SURV1205** a test for the one mutant the checkpoint over `e85a735a7` left alive: deleting the `!` of
  `!model.in_common` in `names_model` (`team_compiler/src/processing/prefox_face.rs`), so a player's own hair beside a
  linked shared face's `face.xml` would get an appended entry of its own. No test had that case: the hair test of
  TC-XML-23 uses the player's own xml. The new test, beside TC-XML-14 in `tests/cli/prefox_user_xml.rs`, compiles that
  case on PES 17 and asserts the hair packed under the names the game loads it by, with no entry in the xml. It passes, and it **also passes
  with the mutant planted** (rebuilt, seen compiling): the hair is never listed anyway (`listed` in the same file,
  `!loaded_by_name(&packed_path)`), and `pack_hair` packs it under those names. The test stays, for the case no test had.
  Found 2026-12-05: the clause, from `af6d806b0`, kept the hair out of the xml until `44c8dd8e0` added `listed`'s guard;
  since then its one effect was to pack that hair as it is, skipping the skeleton pre-check that
  `spec/team_compiler/pipeline.md` "Per-model-folder parallel steps (rayon)" (its format conversion) spares only a
  member's own xml's models. The mutant sent the hair the appended models' way, pre-checked
  (`pack_hair` skips a name packed already), so it changed the CPK only for a hair the pre-check flags. The clause is
  removed, and the hair beside a shared xml is pre-checked like his other models (TC-MOD-108, red first: on the old
  code the stock cap as his hair, compiled for PES 15, lacked its three conversion lines); `pipeline.md` now names the
  hair beside his own xml among the models not pre-checked. Tier 1.
  - [x] **S1surv** its SWE-2 round, on SWE-2.1 High, over `1a398d861`, ruled 2026-12-05 (`.tmp/duck_rulings.md`): no
    wrong CPK found; four accepted, none of reach (a), so the loop ends. Fixed by the lead: TC-MOD-108 runs both ways
    round, his hair under one of the names the game loads and the shared face's under the other, the shared one packed
    byte-identical; the comment and `pipeline.md` corrected. Its paid rounds are `NEON`'s hair part
- [x] **READBACK** 2026-12-05 a scratch script the lead wrote runs only once read back whole. The rule that the lead
  reads such a script back from its file before running it broke three times in one evening, and one report told the
  maintainer a read had happened that never did (the overseer's firing 5). The Bash hook `readback_guard.py`
  (claude-config-share `787a486`) refuses a `.tmp` script written or edited in the session until a whole Read of it
  follows; its eight wrong versions red (`.tmp/lead/perturb_readback.py`), and a live probe refused, then run once
  read. With it, `5950ace` brought a share test up to date with the Stop hooks. Tier 3, a hook:
  - [x] **S1readback** its one SWE-2 round, on SWE-2.1 High, ruled 2026-12-05 (`.tmp/lead/rulings_s1readback.md`:
    6 accepted, 8 rejected) and its fixes committed (claude-config-share `dba63d3`). A script given to a runner
    (`run_detached.py`, `perturb_check.py`) now counts, a command that only names one (`grep`, `cat`) passes, and the
    transcript is read as bytes, only the lines naming the script parsed: 1.3 s on this machine's 469 MB transcript,
    where it took 5.6 s of the hook's 10 s. Each fix's wrong versions are red in `.tmp/lead/perturb_readback.py`, and
    the install test now checks the Bash hooks in order. A Tier 3 hook: no further round
- [x] resolved (2026-12-05) — **VPSHOLD** a `just remote` run that is killed no longer leaves the VPS mutation lane held for good. On
  2026-12-05 a sidekick killed its `just remote cargo check` while it waited for the lane's shard; the run's `finally`,
  which deletes the hold it made, never ran, and the later sidekick runs left the hold alone as one made before them.
  The lane took no shard from 09:22 to 17:10, so the checkpoint `PUSH1205` waits on stood still for four hours, until
  the lead released it by hand. Fix: `remote_gates.py` writes its process into the hold it makes, and a run that finds
  a hold naming a process that no longer runs takes it over and deletes it at its end, as `just gates-wsl` already
  does with the PC lane's hold. Tests in `mutants_test.GatesRemote`, each wrong version seen red
  (`.tmp/lead/perturb_vpshold.py`); RUNBOOK's lane-hold paragraph says so. A killed run with no later remote run
  still leaves its hold until one comes. Committed `944cc1769`.
  - [x] **S1vpshold** its one SWE-2 round, on SWE-2.1 High, ruled 2026-12-05 (`.tmp/lead/s1vpshold_rulings.md`): six
    accepted, four rejected as states the PC and VPS do not reach. Fixed by the lead with no round of its own: the test
    pins the hold's whole shell command, the pid asked about and no write to a hand-made or live hold; the takeover goes
    through the call timeout and says so when its write fails; `owns_hold` is `take_hold`; the texts say a stale hold
    is one a run left without deleting it, killed or not. Each wrong version seen failing
    (`.tmp/lead/perturb_vpshold.py`, `perturb_vpshold2.py`)
- [x] resolved (2026-12-05) — **CTXLOAD** the lead's context right after its post-compaction routine is about 130K tokens, which looks
  more than it needs (the maintainer, 2026-12-05). After the next compaction's routine, measure it
  (`context_usage.py --session <id>`) and find which large parts are loaded, such as hook outputs, skills restored whole
  and the files the routine reads. Then propose what can go without losing anything the work needs: low-hanging large
  parts only, nothing cut that matters.
  Measured 2026-12-05 13:22: 100K tokens at the first request after the compaction, 121K once the routine had read
  `RULES.md`, `docs/LEAD.md` and the handover. The largest parts, in tokens (characters / 4):
  - the tool definitions, 26K, of which 14K are four tools the project's settings deny (Artifact alone 9K). The
    session began before those settings, and a session keeps the tools its start loaded. Since 13:30 the settings also
    have `enableArtifact: false` and `disableWorkflows: true`, which dropped Artifact and Workflow at once;
  - the skills used before the compaction, restored, 19K: `helium` and `duck` are cut at 20,000 characters, so a
    brief or review after a compaction invokes them again whole (about 11K more);
  - the rules Claude Code loads (`CLAUDE.md`, `~/.claude/rules/`, `AGENTS.md`, `MEMORY.md`), 20K, all needed;
  - `RULES.md` with the handover, read by the routine, 12K, needed; the handover was then read a second time;
  - the lists of skills (6K, of which unused bundled skills are now off in the settings), deferred tools (5K, mostly
    the stealth browser's ~110 tools) and agents (2.5K), the output style (4.6K), the summary (3.6K), the files read
    last before the compaction (3.5K) and the Claude Docs connector's instructions (1.5K).
  Done the same day, on the maintainer's word: `helium` and `duck` are stubs whose text is the `FULL.md` beside each
  (claude-config-share `0c231bb`), so a compaction restores no cut copy; the Claude Docs connector is denied in the
  user settings, for every project; the wiki is read by `~/.claude/tools/wiki_text.py`, so this project denies the
  stealth browser's tools.
- [x] resolved (2026-12-05) — **VDISPLAY** a virtual FHD monitor at 100% for the built-window checks, since the FHD
  screen they run on is to be replaced by a second 4K at 200% (the maintainer). The Virtual Display Driver (IddCx 1.11)
  never brought its monitor up on this Windows 10 and was uninstalled. The maintainer installed nomi-san's parsec-vdd
  (Parsec's signed driver). `scripts/built_window/vdisplay.py on` adds a 1920x1080 monitor at the primary's top-right
  corner, kept alive by a detached keeper's pings; `off` removes it, and no administrator rights are needed. `gui.py
  place`, which `launch.py` runs, prefers that monitor. Seen working: the app's window opened on it at 96 dpi and its
  capture was clean. Its SWE-2.1 round joins `S1scripts1205`.
- [x] resolved (2026-12-05) — **launchguard** PES 2021 refused every save as "data from a different version" while the
  game's CPK list (`download/DpFileList.bin`) named `4cc_90_test.cpk` and `download/` lacked it: SE-GUI-34's compile had run
  with `--no-deploy`. A bisect over eight saves (`.tmp/segui34/run_bisect/`) cleared every value the save editor wrote, and
  with the CPK in place the save opened. `game.py launch` now refuses such an install and names the missing CPK
  (`scripts/ingame/game_test.py`).
  - [x] **S1scripts1205** the one SWE-2.1 round owed by four scripts of mine, ruled 2026-12-05 (`.tmp/lead/s1scripts1205_rulings.md`:
    11 accepted, 8 rejected) and its fixes committed with the worklog's close: the hook reads the transcript only for a
    turn ending with the sentinel (it took 2.6 s at every turn's end), `launch.py` waits for a slow first window,
    `vdisplay.py` sets the mode to 1920x1080 and restarts a keeper whose display was dropped, the guard gains a test
    of a complete install. The scripts: this guard; the Stop hook
    `~/.claude/tools/compact_check.py` with its test (claude-config-share `a5d7c5c`), which blocks a turn ending with the
    compaction sentinel under 300K once; `scripts/built_window/launch.py` running `gui.py place` (the maintainer asked for
    it on 2026-12-05, after a window opened on the scaled 4K main monitor); and `scripts/built_window/vdisplay.py`
    (`VDISPLAY`), with `place` preferring its monitor
- resolved (2026-12-04) — **GLOVES17**: on PES 2017 a compiled outfield player with the game's own face has bare hands,
  whatever gloves he brings. The game does it, and no PES 2015 to 2017 export on record gives such a player gloves, so
  the compiler stays as it is (`docs/spec/aesthetics_export/player_folders.md`, "`ingame_face` marker"). Shots in
  `.tmp/lead/ingame_gloves2/findings.md`
- [x] **APPLOCK** The Save editor's locked Appearance screen ("Aesthetics from exports" on) departs from its draft in two
  places, found 2026-12-04 when the two were compared with the lock on for the first time
  - [x] **gap** 2026-12-04 the "Apply aesthetics patch" link stood 7 points lower than the draft's, with everything under
    it: fixed and merged (`8d637971`), seen in the built window and reviewed
  - [x] **dim** 2026-12-04 the draft dims each group whole, as the build does (the maintainer), Physique's boxes included.
    The build showed a dimmed 1 for the Dribbling motion on the games without one, and now shows the `-` of every
    other missing number
- [x] **popclick** 2026-12-04 a click on a player on the Gameplan pitch opens his popover even when its press and release
  come in one frame, as a touchpad's tap can: before, the popover closed as it opened. Merged (`b9ae5c81`)
  - [x] **S1popclick** its SWE-2.1 round, read within `SQUAD/s3/S1s3`: no concern
- resolved (2026-12-04) — **SLOTBUSY**: `scripts/ingame/install.py install 17` failed to put the CPK in the test
  slot ("Access is denied" on the rename) while a Save editor window was left open: its portraits keep the game's
  CPKs open. An in-game run now checks that no `UTW.exe` runs before it installs. The Compiler moves the old CPK aside
  first, which an open reader allows
- resolved (2026-11-30) — **WATCHSTOP**: the lead stopped the watcher to silence paused
  runs, so nothing woke it within the prompt cache's hour, and a cron's wake paid for the
  whole context afresh. Fixed: the Stop hook `watcher_check.py` blocks a turn's end once while
  no watcher runs for the session (claude-config-share `fc89aa3`, 7 tests, the session check
  and the project check each seen red when dropped by hand).
  - [x] **S1watchercheck** 2026-12-01 the lead's own script's round, one SWE-2.1 round
    (scripts' tier) over share `fc89aa3`, owed since the commit and made visible at the
    overseer's firing 92: 7 accepted, one of reach (a) (an orphaned `watch.py`, its task's
    shell stopped, still counts as a watcher), 3 rejected, 2 nits (rulings "Round
    S1watchercheck" in `.tmp/duck_rulings.md`; findings
    `4cc-studio-temp/review_watchercheck/.tmp/S1watchercheck/findings.md`)
  - [x] **FS1watchercheck** 2026-12-01 (share `2817640`) its fixes in one slice of the
    lead's in the share, owing no round. An orphaned watcher no longer counts: the hook reads
    Git Bash's process table (`ps -el`) and drops a process whose Git Bash parent has ended.
    The ruled fix, "while its parent process lives", would have passed the orphan, because a
    stopped task leaves the watcher's Windows parent, Git Bash's exec stub, running too
    (measured with a stand-in). Also: end-to-end allow tests, the reason's drop-then-restart
    order tested, the install test's two Stop hooks, the `watch` descriptions, the nits.
    Eight wrong versions red (`.tmp/lead/perturb_watchercheck.py`), and the install one
- resolved (2026-11-30) — **COUNTPROBE**: three reviewers' ends, each waited on by a watcher
  probe counting its log's `exit` lines (`grep -c ^exit <log>`), went unseen for up to 50
  minutes. While a run goes, `grep -c` counts no line and exits 1, and the watcher took any
  exit but 0 as no reading: the probe's first reading was the run's end, after which nothing
  changed. Fixed: `watch.py` takes grep's exit 1 with its "0" as a reading, and its test runs
  a real `grep -c` on a log before and after its `exit` line, red on the old check
  (claude-config-share `f794d5f`).
  - [x] **S1countprobe** 2026-11-30 the lead's own script's round, one SWE-2.1 round
    (scripts' tier) at share `f794d5f`: 2 accepted (rulings "Round S1countprobe"), fixed in
    share `b8bddb9` (a probe printing 1 and exiting 1 stays unread, red on the wrong
    version; the usage text names the exception), with no round of its own
    over `f794d5f`, the script having given a wrong result in real use; its fixes owe none
- resolved (2026-11-30) — **UTWLOCK**: the lead's `help_cli` build on main failed with
  "failed to remove file `target\debug\utw.exe`". The cause: the in-game run `gamecheck`
  r4 swept the vanilla save's team ids with main's `target/debug/utw.exe save-editor
  export-toml`, hundreds of calls, and one held the binary while the build linked. The
  rerun passed. The lead's first `gamecheck` brief had named main's binary; `RUNBOOK.md`'s
  in-game paragraph now says such a brief names a copy in the run's own folder.
- open — **JOBCOUNT**: `launchcheck.py` printed 2 cargo jobs at 02:51 on 2026-11-30 while three
  or four ran by the rule (the driver lane, the in-game run `gamecheck` r3, the sidekick
  `tchelp`, perhaps `subst`'s r1); at 03:41 it counted 3, the true count (the driver lane,
  whose `low_priority.py` wrapper and `driver.py` count once; the in-game run r4; a cargo
  build of the lead's). Cause not found yet. What it cannot see by design: a lead's own gate
  chain counts only while one of its cargo processes runs, not between its steps. At the
  next launch where the count looks low, list the job processes beside it. 04:20: a count
  of 1 looked low and was right (`rgbshown-a` had ended, the driver lane was held between
  shards), checked against the process list.
- open — **SKTARGETS**: C: fell to 37.6 GB free on 2026-11-30 (the watcher's LOW).
  `scripts/builds/clear_targets.py` cleared 39 merged worktrees' `target/` (back to 46.2 GB),
  but skipped 11 whose trees hold uncommitted changes. Most of those are sidekick diffs the
  lead applied on main as a patch (`sk_uncolours`, `sk_rgbshown_a`, `sk_tomlsubst`,
  `sk_scroll`, `sk_tchelp`, `sk_fp1c1`), which by its check never become clean, so their
  builds pile up. Fix to weigh: once a patch's commit lands, remove the worktree whole
  (`git worktree remove --force`, the diff being on main), as a step of the merge. The run
  had no dry run, which the cleanup rule asks for: before the next cleanup,
  `clear_targets.py` gets a strictly parsed `--dry-run` that prints what it would remove.
  The next cleanup (2026-12-01, 36 to 80 GB free) still ran without it, the overseer's
  firing 95 finding the miss; the option was then added (argparse, no abbreviations: a
  misspelled option stops the script), its two tests red on the old script, a dry run that
  deletes failing them, and the RUNBOOK's cleanup line names it.
  At 39.4 GB the same day, the one-off `.tmp/lead/clear_applied_targets.py` (a dry run
  unless `--apply`) cleared five such worktrees' `target/` whose whole diff applies in
  reverse to main (30.4 GB; 62.4 GB free), leaving the worktrees; a second use makes it a
  recipe, or the merge step above makes it unneeded.
- resolved (2026-11-30) — **DRAFTACCOUNT**: the account folders in the Save editor's draft
  (`76561199320748656`, `292733975847239680`) are generic, not the maintainer's (their
  answer), so they stay, in the draft and in `pes_savefile`'s fixtures alike.
- resolved (2026-11-28) — **LANEWATCH**: nothing watched the VPS lane. Its service failed at
  every start from 17:01 to 19:31 on 2026-11-28 (**DEPLOYSET**, below), restarted by systemd
  once a minute, and the lead saw it only when it read the lane's log before a deploy: the
  watcher read this PC's log alone. Fixed in the lead's watcher (`~/.claude/tools/watch.py`):
  a `--probe` command, run every 2 minutes, wakes the lead when its output changes, and the
  lead's watcher probes the VPS service's restart count (`systemctl show studio-driver -p
  NRestarts`).
  - [x] **S1probe** 2026-11-28, claude-config-share `f4cde5c`: the lead's own script's round,
    one SWE-2.1 round (scripts' tier) over `--probe` in `watch.py` (claude-config-share
    `55b5412`), ruled (`.tmp/lead/rulings_s1probe.md`): 18 concerns, 11 accepted, the fixes
    the lead's, owing no round. A probe now runs with no shell (a hung ssh is killed with it)
    and no stdin, the lead's probe with `BatchMode=yes` and `ConnectTimeout=20`; the PROBE line
    names the first good reading; the lifetime counts from before the first probes; the `ok`
    line names a probe never read. The probe's cases are tested in-process on a scripted
    probe, two probes through the watcher; the nine wrong versions are red
    (`.tmp/lead/perturb_watch_probe.py`).
- resolved (2026-11-28) — **RESUMEFINISH**: `fixp1pcmap`'s SWE-2 run deleted a scratch file,
  the delete was denied, and the denial ended the run before any file of the slice was edited,
  though the launcher's worker note forbids deletes. Its one automatic resume asked only for
  the report, so the lead resumed it by hand with a continuation brief. Fixed in
  `devin_sidekick.py` (claude-config-share `4c3f8cc`): that resume now asks the run to go on
  with the brief, never repeating the denied command, and then to report.
  - [x] **S1resumefinish** 2026-11-28, fixed in claude-config-share `3f3343c`: 5 of 10
    concerns accepted, so the round's fixes owe none. A resumed run that dies before its
    export keeps its session, and the resume asks for the brief's report sections. The five
    rejections came from the brief's unanswered conditions (**BRIEFSETTLED**). Rulings in
    `.tmp/lead/rulings_s1resumefinish.md`.
- resolved (2026-11-29) — **DEVINCUT**: at 22:51 every Devin session on this PC ended at once on
  `Internal error: "response to session/prompt never received: oneshot canceled"`: three
  `S2d4b` parts, `S1skillgate`, `fixp1pcmap`'s resume and the overseer's firing 35. None was
  resumed by `run_devin` (`~/.claude/skills/duck/duck.py`), since a run that dies this way
  writes no export, and its automatic resume reads the session id only from the export. The
  lead found each session in `sessions.db` by its working folder
  (`.tmp/lead/devin_sessions.py`) and resumed the four reviews through
  `.tmp/lead/resume_review.py` (logs `<stem>_r1.run.log`) and `fixp1pcmap` on
  `continue2.md` (log `run3.log`). The cause of the incident is not known. At 23:32 it hit
  again, but only the overseer's firing 36, at its start, while the four review sessions
  resumed at 23:19 kept running. Fixed in claude-config-share `0c080d7`: when a run leaves no
  export, `run_devin` resumes it once to carry on, under the caller's session or the one
  session `sessions.db` shows started in its folder during the run; with several there, it
  resumes none and logs them. No probe or wait first: a resume that dies too is resumed by
  hand, as before. Its tests' 15 wrong versions are red (`.tmp/lead/perturb_devincut.py`, run
  on a copy), and `perturb_check.py --cover` passes over the change. The live overseer's loop
  imported `duck.py` before the fix and keeps the old code until it restarts: its firing 37
  died on the same error at its start (2026-11-29 00:23) and was not resumed. That is the
  third hit, each one at an overseer firing's start.
  - [x] **S1devincut** 2026-11-29, the lead's own script's round, one SWE-2.1 round
    (scripts' tier), over `0c080d7`: 5 of 12 concerns accepted, none of reach (a). Rulings
    `.tmp/lead/rulings_s1devincut.md`; its fixes owe no round;
    - [x] **fixs1devincut** 2026-11-29, claude-config-share `b4f6058`: an unreadable session
      record finds no session, the hand resume carries on, both skills name a resumed run's
      own session, and tests pin the steps after a carry-on resume and the code returned.
- resolved (2026-11-28) — **SKILLGATE**: after a compaction the lead read files and ran
  commands before invoking `karpathy-guidelines`, and wrote two briefs before invoking
  `helium` (the overseer's firing 34), while the hook `~/.claude/tools/karpathy_gate.py`
  held only edits until the first skill. Fixed: it now holds every read, search, command and
  edit until `karpathy-guidelines` is invoked. Until `helium` is, it holds every write of a
  Markdown file named as a brief, a launch prompt or a rulings file. Its tests' 16 wrong
  versions are red (`.tmp/lead/perturb_skillgate.py`, run on a copy).
  - [x] **S1skillgate** 2026-11-28, fixed in claude-config-share `c18607c`: 8 of 20
    concerns accepted, none of reach (a), so the round's fixes owe none. The texts now say
    which calls the hook sees, and four untested paths have tests and wrong versions. Rulings
    in `.tmp/lead/rulings_s1skillgate.md`.
- resolved (2026-11-28) — **BRIEFSETTLED**: `S1skillgate` rejected 12 of its 20 concerns and
  `S1sedguard` 12 of 24, most of them over conditions their briefs named with no answer or
  behaviour that was deliberate. The helium skill already asks a reviewer's brief to list
  what is settled, and neither brief had the list. Fixed: `duck.py` refuses a brief with no
  `## Settled` section, and the duck skill says that section answers every condition the
  brief names (claude-config-share `7ffba87`).
  - [x] **S1briefsettled** 2026-11-28, the lead's own script's round, one SWE-2.1 round
    (scripts' tier) over `7ffba87`: 4 of 8 concerns accepted, none of reach (a), so its fixes
    owe none. The settled section is now a paragraph of its own in the duck skill, with the
    rule's carve-out for a question left to the reviewer, and the tests fail on a marker
    matched anywhere or a whole-line match (claude-config-share `42c5f85`). Rulings in
    `.tmp/lead/rulings_s1briefsettled.md`.
- resolved (2026-11-29) — **PERTURBCOVER**: `S2d4b` found ten new branches with no test that
  fails without them (an `except` arm, a `continue`, a shell `&&`, a return value), and
  `S1briefsettled` two parts of a pattern with no wrong version. Each slice had passed the
  lead's perturbation pass, whose lists held the wrong versions the lead thought of, not
  one per branch. The rule that asks for one per branch held in text only. Fixed:
  `scripts/review/perturb_check.py --cover <base> <list>...` lists each line the change adds
  to a non-test Python file that opens a branch (an `if`, `elif`, `else`, `while`, `except`,
  `continue`, `break`, or a shell `&&`/`||` inside a string) and that no perturbation's old
  text spans, and exits 1 until each has one or a reason in the list's `UNCOVERED`. Its
  wrong versions: `.tmp/lead/perturb_pcover.py`, run on a copy.
  - [x] **S1pcover** 2026-11-29, the lead's own script's round, one SWE-2.1 round (scripts'
    tier), over `a684c940`: 9 of 14 concerns accepted, one of reach (a), an `UNCOVERED` entry
    exempting every line with its text. Rulings `.tmp/lead/rulings_s1pcover.md`; the scripts'
    tier is one round, so its fixes owe none;
    - [x] **fixs1pcover** 2026-11-29, `7d8f2c6c`, the lead's fixes: an exemption is one line's, the texts say "spans"
      and take any line holding `&&`, and tests reach each branch kind, a replaced line, a
      new file, two files and two lists. Wrong versions in `.tmp/lead/perturb_pcover.py`.
- resolved (2026-11-28) — **SEDGUARD**: the lead made a script from another with `sed`
  substitutions of paths (`verify_fixs2pcmap.sh`, 2026-11-28; the overseer's firing 33),
  where its rule says such substitutions go in Python. The rule held in text only. Fixed: the
  Bash hook (`~/.claude/tools/background_guard.py`) refuses a `sed` run as a command whose
  substitution's pattern or replacement holds a `/`, pointing at a Python script; its tests'
  six wrong versions are red (`.tmp/lead/perturb_sedguard.py`, run on a copy, since the hook
  guards the lead's own calls).
  - [x] **S1sedguard** 2026-11-28, claude-config-share `4698d62`: the lead's own scripts'
    round, one SWE-2.1 round (scripts' tier) over the hook's `sed` refusal (`aefb950`) and
    `run_detached.py`'s refusal of a log climbing out of `--in`'s root (`89375cf`), ruled
    (`.tmp/lead/rulings_s1sedguard.md`): 24 findings, 10 accepted (two of reach (a)), the
    fixes the lead's, owing no round. The hook's lexer reads no comments, since a `#` inside
    a word (an unquoted `s#a/b#c#`) dropped the rest of the command from every check; its
    message says it checks for a `/`; four branches gained their tests and wrong versions
    (`.tmp/lead/perturb_sedguard.py`, `perturb_run_detached.py`), `run_detached` its first
    test file.
- resolved (2026-11-28) — **DEPLOYSET**: `driver.py deploy` installed only `scripts/mutation/`,
  and since `56ddfab6` `extra_mutants.py` imports `scripts/gates/process_tree.py`, so the VPS
  lane deployed at 17:01 stopped at its first import. Fixed with this line: the deploy
  installs that file too, and a test runs the installed `driver.py` from the deployed tree
  alone, red on the old deploy.
- resolved (2026-11-28) — **PERTURBLOCK**: `scripts/review/perturb_check.py` put a perturbed
  file back with one `os.replace`, and Windows denied it once (a handle the antivirus or an
  indexer held), ending the run with the perturbation in place. Its `write` now retries a
  denied replace for up to a minute, as `mutants.move_results` does, and past the bound names
  the `.perturb` file holding the bytes; three tests, five wrong versions all red
  (`.tmp/lead/perturb_perturblock.py`). With it, the lead's prevention for a script test's
  wait bound that only the checkpoint read (`select_tests_test.py`'s 20 and 15 seconds,
  dictated by `pcmap`'s brief): `scripts/commit.py` runs `wait_bounds.py` on a commit that
  changes a script test; three tests, three wrong versions red
  (`.tmp/lead/perturb_commitgate.py`).
  - [x] **S1perturblock** 2026-11-28, ruled (`.tmp/lead/rulings_s1perturblock.md`): one
    SWE-2.1 round over `f0a3c3a5` and `032f8820` (scripts get one round, RUNBOOK "Review
    rounds"), none of reach (a), so the round closes once its fixes are in; its two
    concerns on `select_tests_test.py` went to `fixpcmap`;
    - [x] **fixperturblock** 2026-11-28, committed with this line, the lead's: the
      denied-restore test checks the bytes kept and the bound reached; the retry test's
      fake counts its replaces, so a loop with no sleep fails rather than spins; the
      commit gate's tests commit a script with its test, and a script test through a
      passing gate; the refusal says the gate failed; `commit.py` and CONTRIBUTING say a
      merge is not gated. Eight wrong versions red, the earlier eight still red
      (`.tmp/lead/perturb_{fixperturblock_write,fixperturblock_commit,perturblock,commitgate}.py`);
      both test files pass on Windows and Linux;
- resolved (2026-11-28) — **DRAFTLAYOUT**: the drafts spelt save paths by hand from
  `pes_savefile::save_layout`, and a row the code lacks (`2014`) came into the Compiler's
  from memory (`P1loglines-6`). The Export upgrader's default save path was `PRO EVOLUTION
  SOCCER <year>\save\EDIT00000000` for every version, right only for PES 2018 (2015's file
  is `EDIT.bin`, 2020's and 2021's folders have other names, and from 2019 on an account's
  folder comes before `save`). Now the Compiler's, the Save editor's
  and the upgrader's drafts read one table, `SAVE_LAYOUT` in `docs/prototypes/save_layout.js`,
  and `just draft-save-layout` (a gate, `scripts/gates/draft_save_layout.py`, in `just
  gates`) fails when it differs from `save_layout`'s `match`. Every wrong version of its
  tests is red (`.tmp/lead/draftlayout/perturb_draftlayout.py`); the Compiler's and the
  Save editor's paths are the same as before, byte for byte
  (`.tmp/lead/draftlayout/same_paths.js`), and the upgrader's is captured before and after
  (`.tmp/vet/draftlayout_upgrader.html`).
  - [x] **S1draftlayout** 2026-11-28, the gate's SWE-2.1 round over `77a1f64f`, ruled
    (`.tmp/lead/draftlayout/rulings_s1draftlayout.md`): nine concerns, three accepted, the
    round closing; fixed with this line by the lead: a test with two differences, the gate
    also refusing a save path's end (`save\EDIT`) spelt in any other draft, and the justfile's
    and CONTRIBUTING's lines saying what is compared. 17 tests on Windows and Linux, 25 wrong
    versions red (`perturb_draftlayout.py`). No review owed.
- resolved (2026-11-28) — **UNITCITE**: a scenario cited by a unit test (`gui_run`'s tests
  citing `TC-GUI-34`), against CONTRIBUTING's rule that unit tests cite none, passed every gate and
  `just citation-audit` (`P1loglines-3`). Sized by a census of the citations the acceptance
  scanner reads (`.tmp/lead/unitcite_census.py`): 932 in crates' `tests/`, 533 in view-test
  folders under `src/`, and 357 in other `src/` files across about 60 of them. Judged by
  those files (not test by test), most are GUI scenarios driving the shell headless
  (`studio_core/src/shell/`), which the rule allows.
  A check by path would flag all 357, and one by content cannot tell a unit test from a
  headless GUI test, so no check is built: the control stays the review rounds' citation
  reading.
- resolved (2026-11-28) — **UNREACHPUB**: an item `pub` with no caller outside its crate
  (`message_body`, `P1loglines-12`) passes clippy as configured. The lint the issue named,
  rustc's `unreachable_pub`, flags a `pub` item the crate's public API cannot reach (one in a
  private module), and `message_body` sat in `studio_core`'s `pub mod events`, so it would not
  have flagged it; no rustc or clippy lint flags a reachable item no other crate uses. The
  control stays the diff review's design sweep ("public items with no caller outside their
  module").
- resolved (2026-11-27) — **TESTDIALOG**: a mutant could make the `utw.exe` a crash test
  starts raise a blocking dialog on the maintainer's desktop (`unclean_notice` with `==`
  turned to `!=`, in the driver's `studio` job), until the test killed it after its 120 s
  wait. Now a `--crash-test` run shows no dialog (DECISIONS 2026-11-27 "a crash-test run
  shows no dialog"): the unclean-session notice goes to its log, a failed startup to the exit
  code alone; `tell` takes the dialog as a parameter, so unit tests check both sides on every
  platform. `a882af54` (SWE-2 High, brief `.tmp/lead/brief_testdialog.md`), its review
  fixes `49347123`, `e2dc13a4` and the commit closing the paid round.
  - [x] **S1testdialog** 2026-11-27, rulings `.tmp/lead/rulings_s1testdialog.md`: SWE-2.1
    High round 1 accepted five (the tests saw a dialog only as a timeout on Windows, the
    normal start's dialog arm had no test, the notice's level was unchecked, two texts
    wrong), round 2 one (the normal-start test ran one level), so the loop closed; the paid
    round (Carbon) one (the plan's paragraph named one trigger of three). Closed;
- resolved (2026-11-27) — **AATFSPEED**: each per-player call into a rules file
  (`tier_values`, `card_limits`, `player_tier`, and so `apply_tier`) worked out the team's
  height system first, reading the whole team under each candidate system, and under DBC7
  running every check under each: 88 ms a call in a test build, so a team's 23 medals took
  about 2 s. Now the host reads a team once and passes the system to each call
  (`spec/aatf_rules.md` "The host", "One team reading per team"; DECISIONS 2026-11-27 "the
  per-player rules calls take the team's height system, read once per team").
  - [x] **reading** 2026-11-27 (merge `be595ca3`, Opus): `team_height_system` in the logic,
    `Rules::team_reading` and `TeamReading` on the host, the Save editor's callers reading
    once per trigger. Measured (test build): a 23-slot medal run under DBC7 took about
    115 ms against 2.0 s; `aatf`'s suite 109 s of summed test time against 133 s and
    `save_editor`'s 352 s against 374 s (nextest, 4 test threads, warm, twice each).
    Checkpoint: `86dab4ed` passed it (2026-11-27, `just pipeline --local`; its mutation run
    left no survivors), after the run on `f5e460f2` failed in `release_test.py`, whose
    bundled-settings test still read the rulesets table's old row type (the `names` slice
    changed it). Its Linux gates stay owed while the VPS runs the rolling job.
  - [x] **S1reading** 2026-11-27, SWE-2's round over it in two halves: 6 accepted, none of
    reach (a) (stale texts on the calls' cost and wiring, the spec's pairing claim, fixture
    closures reading at every call), so the loop ended.
  - [x] **P1reading** 2026-11-27, Astra's round: 3 accepted (a test of the real logic
    reading a player under the reading's system, one more fixture reading reused,
    `TeamReading::height_system` test-only), so the loop ended.
  - [x] **S2reading** 2026-11-27, SWE-2's round over P1reading's fixes: 1 accepted (a test
    that `player_tier` reads under the reading's system, as `tier_values` already had), so
    the loop ended and the reviews are closed. `card_limits` has no such test, because no
    embedded ruleset sets card limits by height system.

- open (2026-11-26, the maintainer: "eventually") — **SANDBOX**: a SWE-2 reviewer or sidekick
  is fenced only by Devin's deny list (deletes, git commands that discard work), not by
  where it may read or write. A SWE-2.1 trial run handed a brief naming the main repository worked
  there instead of its worktree, read the earlier reviewer's findings and wrote over them.
  Devin's `Write(<path>)` rules cannot hold it either, since bypass mode lets it run
  `python`, which writes anywhere. To weigh: a separate Windows user whose rights reach only
  the worktree (and the toolchains it runs), Windows Sandbox, or WSL, each against what the
  runs need (cargo's caches, the Windows-only tests, Everything's index).
- resolved (2026-11-26) — The Compile menu's tests missed three things TC-GUI-11 promises
  (found by SWE-2.1 trial reviews): the sideload mode's pick and click, a pick lasting past
  a run's closing check, and the sideload entry's tooltips. SWE-2, merged `6012ef17`.
- resolved (2026-11-26, merge `e13bd5e5`) — The logo slices' texts and tests: the Compiler's
  catalog rows, help and CHANGELOG say `logo_missing` and `portrait_missing` cover team
  exports; the upgrader's help names the old export's `Logo/` folder; three tests (a
  fit-tagged logo, a `Portraits/` file mapped through `players.txt`, TC-ROOT-17's exit code
  and players) and the installed walk's doc comments.
- resolved (2026-11-27) — **TESTSCRATCH**: tests left their scratch folders behind. Each
  `save_editor` unit test empties its folder (`test_support::scratch`) when it next starts,
  never when it ends, so after a run all its folders stay: `target/debug/save_editor_tests`
  held 13.5 GiB of the main tree's 40 GiB `target/`, and the integration tests'
  `target/tmp` 5.3 GiB more. Every worktree and every mutation copy that runs the suites
  carries its own set. The fix: a test removes its folder when it passes and keeps it when
  it fails, so a failure's files stay to look at. It is not a guard returned by `scratch`,
  like `team_compiler`'s `ScratchFolder`, because helpers such as `fixture` return a path
  inside the folder, and the guard would drop before the test used it. Instead `scratch`
  records the folder in a thread-local list that removes it when the test's thread ends,
  unless a panic hook marked the thread as failed. Slices:
  - a: done 2026-11-26, merge `0b32f8a3`: `save_editor`'s unit tests and in-process sandbox,
    through `test_support/scratch.rs`. A full run left 14.5 GB + 1.0 GB before, and nothing
    after, under `cargo test` and nextest alike. A scratch name holding a path separator is
    refused, since the folder it nested stayed behind.
  - b: done 2026-11-26, merge `2fb4e028`: slice a's code is the dev crate `test_scratch`,
    which every integration suite's sandbox under `target/tmp` and `ruleset_editor`'s unit
    tests use. A green run left 4.6 GB in 12,153 files before, and nothing after, under
    `cargo test` and nextest alike.
  - c: done 2026-11-27, merge `e48c3895`: the unit tests that made a `<name>_<process id>`
    folder in the system temp folder, which no later run emptied (78 runs of
    `export_upgrader`'s `upgrade_processed` held 0.6 GB), make it under their crate's
    `<crate>_tests` folder through `test_scratch`. A run under `cargo test` and one under
    nextest each left the temp folder's count as it was (before: 48 more folders per
    `cargo test` run), and no file in the new folders. What stays is empty: a few folders
    that a test's worker thread, never joined, makes again after the test's cleanup
    (`session_link_stalled`, three `team_compiler` view tests), and the upgrader's shared
    data folder, kept on purpose.

  A failed test's folder stays until its next run, and `scripts/builds/clear_caches.py` clears
  the `*_tests` folders in a tree no job runs in. Owed: review rounds on slices b and c
  together, shipped test code: a SWE-2 loop, then one paid round.
- resolved (2026-11-26) — **COPYGROWTH**: a local mutation run's tree copies grew without
  bound. `%TEMP%\studio-mutants` held 65 GB, all of it copies left by stopped runs, since a
  run that ends normally removes its own. Counted by folder, most of each copy's `target/`
  is the Save editor tests' scratch (14.4 of 22 GB, 5.1 of 8.4, all of 2.2). The
  incremental cache is 10-15% of it, so `incremental = false` in the `mutants` profile stays
  untried: it would slow every mutant's rebuild to save a small share of a copy that goes
  at the run's end anyway. The scratch went with `TESTSCRATCH`. The copies a stopped run
  leaves were for the mutation `driver` to delete at its start, which it did not do until
  2026-12-04, when they held 76 GB and C: ran low.
- resolved (2026-11-26) — **TARGETGROWTH**: a long-lived tree's build folder kept every older
  build and cache: the main tree's `target/` held 49 GB, of which 14.5 GB Save editor test
  scratch, 14.3 GB incremental caches, 5.7 GB in `tmp/` and 6.8 GB of older builds in
  `debug/deps`. `just pipeline` now runs `scripts/builds/clear_caches.py --over 30` on main
  and the gate before each run, which removes the caches, the scratch and the older builds
  and keeps the current build (main's then held 7.8 GB), in place of the `cargo clean` first
  agreed, which costs a cold build (DECISIONS 2026-11-26). `stale_deps.py` now groups builds
  by root source and kind of output, since grouping by name took in-use builds too (every
  crate's `cli` test, two versions of one dependency, a clippy check beside a build). Set
  aside: `cargo-sweep` (it reads access times, which Cargo does not update on Windows), and,
  since none saves disk here, sccache (a cache hit is copied into `target/`), a shared
  `build.build-dir` (it shares only dependencies and locks the whole folder) and
  `-Zembed-metadata=no` (nightly only).

- resolved (2026-11-28; reopened by the maintainer for `save_editor` on 2026-11-27) — **LEAN**: the test suite is
  heavy and likely redundant (the maintainer's idea): for example, one test per instance of
  a button where a single test of the button's class, plus light per-instance tests, would
  do. A mutant runs every test covering its line, so the weight is paid again by every
  mutation run: the `save_editor` backfill slowed from about 14 s a mutant to minutes in the
  view code. Coverage must not drop: a light per-instance test still checks what belongs
  to that instance (its label, what clicking it does, when it is enabled), since a presence
  check alone lets a mis-wired button survive.
  - [x] **census** 2026-11-27: per-test times of the heaviest crates' suites (nextest, 4
    test threads, `.tmp/lean/`), where a test's setup goes, and the tests each mutant
    selects. Two test-build optimizations came of it (DECISIONS 2026-11-27): `pes_savefile`
    (a view test's fixture and open fell from ~350 ms to ~36) and egui with its text and
    raster crates (save_editor's suite from 988 s of test time to 676, a cold build of egui
    35 s longer). What stays fixed per test is the view's own first draw (~160 ms). In
    `save_editor`'s coverage map the median mutant selects 33 tests, but a tenth select 859
    or more of the 1,192, and the 25 tests weighing most (times selected by own time) are a
    quarter of a run's test time (`.tmp/lean/selection_census.py`). An A/B's override goes
    in a throwaway worktree's `.cargo/config.toml`: a `cargo --config` before `nextest`
    never reaches nextest's build;
  - [x] **patterns** 2026-11-27: the shapes in CONTRIBUTING "A test spends its time on what
    it checks" (`caab0e71`), from SWE-2's reading of the 25 heaviest save_editor tests
    (`.tmp/lean/swe_heavy_tests.findings.md`). Slices **p1** (merge `ce6239fb`, Opus: one
    headless frame waits out a pause on egui's clock, `wait_out`, `Headless::frame_after`),
    **p2** (merge `7204f255`, SWE-2: four tests narrowed to the smallest input that keeps
    their case, the menus' overlap test on one save) and the SWE-2 round **S1lean** (3
    accepted, none of reach (a), fixes `3a29e6c2`; no review owed). Measured
    (`.tmp/lean/suite_ab3.sh`, the whole suite twice each side at `6fedcf50` and after,
    nextest, 4 test threads, warm): its wall time 157 s to 143, its summed test time 589 s
    to 538, and a whole-crate mutation run's summed test time, weighted by the census's
    coverage map, 559,960 s to 505,415 (about a tenth). The helium rules asking for a test per
    call site stay: the heavy tests came from clock waits and whole-save inputs, not from
    them; helium got a line on a test's input and waits instead. Heaviest left, each a
    candidate for pilot's "the rest": the pictures dialog's range runs (7.8 s, selected
    1,475 times, about half of it each picture's rasterizing: see rest), the Multi-team AATF
    every-team test (7.9 s, its own all-teams check beside the dialog's), the toolbar's
    shortcut test (a save opened per case, twelve times);
  - [x] **pilot** [after patterns, driver/d2a] 2026-11-27: the lighter tests measured on
    whole runs (DECISIONS 2026-11-27 "the lighter tests' pilot runs on `aatf`, about an hour
    a run"). `aatf`'s filed rolling run (from `a2a97e42`) against one run through the
    driver (`20261127T105300-aatf`, three shards), both on the VPS and both selecting each
    mutant's tests. On the 409 mutants both runs tested, the summed test phases fell from
    77.2 to 37.3 minutes (−52%), and the whole run from 55 minutes to about 34 of wall
    time. No mutant newly survives: both runs missed the same two `official_file` mutants,
    two lines lower now. The runs also differ by the driver's sharding, and the VPS was
    otherwise idle for the second while the first's load is not known
    (`.tmp/lead/pilot_compare.py` compares them);
  - [x] **rest** [after patterns] 2026-11-27, closed with no further slice. Once `everyteam`
    had landed, no test weighed over 1% of a run, and `pilot` measured a whole run's test
    phases halved. What is left is every view test's floor of about 0.11 s: the process's
    start (30 ms), the 11 MB fixture save written (28 ms) and opened (33 ms), and the first
    frame. Only the write could go, by keeping one written fixture for every test process,
    which would save an estimated twentieth of a run for a file shared between processes
    (the floor is about a quarter of a run's weighted test time, the write a quarter of the
    floor). Its slices below took the heaviest tests first, each measured by the weighted
    estimate as patterns was, starting with the pictures tests (11% of a run's weighted
    test time), which spent about half of each picture's 2.3 s in our rasterizer,
    unoptimized in test builds (1.2 s for a 448 by 1238 picture;
    the dialog's frames take 2 to 3 ms, and the image and PNG crates optimized saved 7%);
    - [x] **raster** 2026-11-27 (merge `577415f0`, SWE-2): `view/pictures/raster.rs` moved
      to the `epaint_raster` lib crate, optimized in test builds (DECISIONS 2026-11-27 "the
      formation pictures' rasterizer moves to its own lib crate"). The pictures tests took
      21.6 s of summed test time against 83 s (nextest, 4 test threads, warm), and a whole
      `save_editor` run's test time, weighted by the census's coverage map, 469,676 s
      against 502,055. SWE-2 round **S1raster**: 2 accepted, none of reach (a), so the loop
      ended; guardrail 3 now names the crate's case. Owed: one paid round, batched with the
      next `save_editor` slice. The heaviest tests left each weigh under 2% of a run, while
      every test pays the view's first draw (~160 ms), an estimated third of a run's test
      time (213 tests a mutant on average);
      - [x] **P1raster** 2026-11-27, Astra's round over raster and everyteam together: 1
        accepted (the spec's "Crate structure" now names guardrail 3's exception, and
        CONTRIBUTING's guardrails ask for every text stating a rule to be amended), so the
        loop ended;
      - [x] **S2raster** 2026-11-27, SWE-2's round over P1raster's fix: 1 accepted (the core
        spec's decisions summary now names guardrail 3's exception too), none of reach (a),
        so the loop ended; no review owed;
    - [x] **firstdraw** 2026-11-27, a probe test (five runs, each its own process, warm build;
      `.tmp/lean/firstdraw_probe*.log`). A view test of about 270 ms spends about 115 ms of it
      on the view's first frame loading its ruleset (`aatf::builtin`, for each new view): 85 ms
      checking the sample team (load step 3), 17 ms building that team and 9 ms compiling the
      script. The ruleset picker's `builtins()` takes 29 ms once a process, loading all seven
      rulesets' data. Writing the fixture save takes 28 ms and opening it 33, drawing the frame
      about 15 and starting the process 30; fonts and egui's start take under 1 ms. With `aatf`
      optimized the check took 79 ms against 85 (Rhai is already optimized), so it stays
      unoptimized;
    - [x] **samplecheck** 2026-11-27 (merge `cfaab0d0`, SWE-2): the embedded rulesets load
      without step 3 (DECISIONS 2026-11-27 "the embedded rulesets load without the sample
      team's check"; `spec/aatf_rules.md` "Loading and validation"). `Rules::from_data_block`
      skips it, and `every_embedded_ruleset_passes_load_step_three` runs it on every embedded
      block. Measured (nextest, 4 test threads, warm): `save_editor`'s suite took 395 s and
      397 s of summed test time against 525 s and 523 s, 99 s of wall time against 131 s;
      `aatf`'s 133 s summed against 172 s. SWE-2 round **S1samplecheck**: 1 accepted (the
      spec's load step 1 now names `player_tier`), so the loop ended. Owed: one paid round.
      Left after it: the `builtins()` 29 ms a process (`names`). The fixture's write and open
      stay: a second probe found them the price of an 11 MB save in the optimized
      `pes_savefile` (24 ms to build and encrypt it, 24 ms to decrypt and parse it, 7 ms more
      for the open's baselines), the file's write and read 2 ms each.
    - [x] **names** 2026-11-27 (merge `228248bc`, SWE-2): the ruleset dropdown reads the
      embedded rulesets' descriptions from a table in `aatf` (DECISIONS 2026-11-27 "the ruleset
      dropdown reads the embedded rulesets' descriptions from a table"; `spec/aatf_rules.md`
      "Embedded rulesets"), `every_description_is_its_files_name` keeping it equal to the
      files. Measured (nextest, 4 test threads, warm): `save_editor`'s suite took 376 s and
      374 s of summed test time against 395 s and 397 s, 94 s of wall time against 99 s; a
      whole `save_editor` run's test time, weighted by the census's coverage map, came to
      317,455 s after samplecheck and names (`.tmp/lean/census_after_names.txt`), against
      469,676 after raster. SWE-2
      round **S1names**: 1 accepted (the test now reads `builtin_descriptions` itself), so the
      loop ended. Weighted, the heaviest test left is Multi-team AATF's every-team test, 2.6%
      of a run: it widens the range to the save's last team, so every team is checked twice,
      by the dialog and by the test's own oracle. The journal test, 10.9 s on its own, weighs
      0.6% (184 mutants select it). The next heaviest, a pictures range run, weighs about 1%,
      and every other test less. A view test's floor is
      now about 0.11 s.
      - [x] **P1aatf** 2026-11-27, Astra's round over samplecheck and names together: 1
        accepted (the spec and the decision now say the names' load was paid by every test
        because nextest runs each test in its own process), so the loop ended.
      - [x] **S2names** 2026-11-27, SWE-2's round over P1aatf's fix (`9b98ef41`): 2 accepted
        (two worklog figures' wording), none of reach (a), so the loop ended; no review owed.
    - [x] **everyteam** 2026-11-27 (merge `f69e9688`, SWE-2): the every-team test widens the
      range to the save's fifth team instead of its last, its oracle checking those five and
      the sixth asserted unlisted, and narrows to the fifth. SE-GUI-41 asks for every team of
      the range listed, not for a whole save. Every team of the PES 17 sample has issues
      under Autumn 26, so the count is pinned as a premise. The test took 0.75 s against
      7.8 s (nextest, warm), about 7,500 s less of a whole run's weighted test time (1,059
      mutants select it). Left after it: no test weighs over 1% of a run, and what remains is
      every view test's floor of about 0.11 s, weighed against pilot's whole runs before any
      further slice.
      - [x] **S1everyteam** 2026-11-27, SWE-2's round over it: 2 accepted, none of reach
        (a), so the loop ended; no review owed. The test now also reads the second combo's
        popup down to the save's last team, and narrows by moving the second end down, as
        the old test did.
  - [x] **save_editor** 2026-11-28 (asked by the maintainer, 2026-11-27) `save_editor`'s
    tests optimized completely, closed with `close`'s measurement below. The lever left is a
    coverage map for this PC's shards (`costs`), the driver's next step (`driver/pcmap`); the
    first whole run once the crate is back in the runs is owed under `driver/d5`. The step:
    the crate is left out of every mutation run until its tests are optimized and the driver's slices
    (`driver/d4`, `d5`) are done (DECISIONS 2026-11-27 "save_editor is left out of the
    mutation runs for now", `mutants.EXCLUDED_CRATES`). Its first whole run once back
    measures what it changed meanwhile. The floor `rest` left (every view test's ~0.11 s)
    is where to start. Its "before" is a driver job of the main pass alone, queued
    2026-11-27 with the exclusion lifted for that one call (the maintainer's yes;
    `.tmp/lead/driver/queue_save_editor.py`), filed under `mutants.rolling/save_editor/`:
    no whole main pass existed, since both earlier runs stopped early (the remote half of
    the one from `cdf62953` died after 194 mutants; the one from `fae23b90` was stopped
    after 184). Their extra passes are complete: `cdf62953`'s filed (841 caught, 156
    missed), `fae23b90`'s left on the VPS under `~/studio-mutants/`, never collected.
    The "before" ended 2026-11-28 08:43 at `4f565dd4` (80 shards, 131 missed or timed out,
    none untested; a mutant's tests took about 80 to 95 s), filed in
    `mutants.rolling/save_editor/`. The optimization itself comes before the main work
    (`GRID`) resumes (the maintainer, 2026-11-28).
    - [x] **costs** 2026-11-28, from that run (`.tmp/lean/before_costs.py`,
      `lane_split.py`, output `before_costs.txt`). This PC's shards ran every test for each
      mutant (1,188, until the first failure): 1,131 mutants, a median of 28 s of tests, 12.8 h
      in all. The VPS's shards ran each mutant's covering tests: 1,700 mutants, a median of
      4.1 s, 10.1 h. The PC lane has no coverage map because the map is built on Linux alone
      (DECISIONS 2026-11-27 "a job's extra pass runs as shards of its own"); giving the PC's
      shards the map would cut more than any test change: the driver's step `pcmap`. Of the
      PC shards' summed test time, view tests take 64%, replay 9% and
      the session tests 9%. The heaviest single test is the journal's
      `every_model_change_records_its_steps` (4.6%, 15 s a run): each of its journal reads
      writes a whole bundle through `test_support::journal_lines`, the 11 MB save deflated
      into it, and that helper has 53 calls in 13 files;
    - [x] **timed** 2026-11-28, the suite warm at `3a4fdb1e` with the PC lane held
      (`.tmp/lean/timed_suite.py`, `timed_sum.py before`; 4 test threads, two runs each): nextest
      96 s and 98 s of wall time, `cargo test` 78 s both times. Nextest stays, since it ends a
      mutant's tests at the first failure (`.cargo/mutants.toml`'s header). Summed test time
      334 s over 1,188 tests, median 0.22 s; only the journal test stands out (10.7 s), the rest
      a long tail on the floor above;
    - [x] **zipprobe** 2026-11-28 (`.tmp/lean/zip_probe.sh`, in `lean_probe`, three runs a
      side): with zip, crc32fast, flate2 and the TOML crates optimized, the journal test took
      9.4 s against 10.0 (the deflate is zlib-rs, already optimized), a clipboard test 0.20 s
      against 0.27 and a rules import 1.29 s against 1.5;
    - [x] **deps** 2026-11-28, those crates optimized on the whole suite
      (`.tmp/lean/deps_suite.sh`, the lane held, two runs a side, alternating): summed test time
      323.0 s against 328.8 (the faster of each test's two runs), wall time 93 s and 94 s
      against 95 s and 96. Not kept: under 2% does not pay for the slower cold builds;
    - [x] **journal** 2026-11-28 (merge `ddc26842`, SWE-2): the tests read the step lines from
      the recorder (`Recorder::step_lines`; DECISIONS 2026-11-28 "the Save editor's tests read
      the journal's step lines from the recorder"), a bundle written only where a test reads
      its kept files (`test_support::journal_bundle`). The test of every model change took
      0.13 s against 10 s (nextest, warm, three runs each);
      - [x] **S1journal** 2026-11-28, SWE-2.1's round over `3a4fdb1e..ddc26842`: 3 accepted,
        none of reach (a), so the loop ended (rulings `.tmp/lean/rulings_journal.md`): the
        review brief named a decision not yet committed, and two comments now say what the
        code does. Owed: one paid round over `journal` and `fixture` together;
    - [x] **fixture** 2026-11-28 (merge `a9f5d61a`, SWE-2, two lead fixes): `fixture_save`
      keeps each version's save in a file beside the test binary, stamped with the binary's
      time and size (DECISIONS 2026-11-28 "a test binary keeps each fixture save in a file
      beside it"). Its probe (`.tmp/lean/fixture_suite.sh`, the lane held, two runs a
      side, alternating): the save editor's summed test time 318 s against 347 s (the faster
      of each test's two runs), wall time 95 s and 96 s against 102 s and 104. The lead's
      fixes: the temporary file's name counts the process's writes (`cargo test` runs a
      binary's tests on threads of one process), and the test removes the kept file before
      its first call, so a file an earlier run left cannot pass it;
      - [x] **P1lean** 2026-11-28, Astra's paid round over `journal` and `fixture` together
        (`3a4fdb1e..a9f5d61a`): 2 accepted, none of reach (a), so its loop ended (rulings
        `.tmp/lean/rulings_journal.md`): the test of `fixture_save` now reads the stamp
        too, and a test sees the temporary file's name count the process's writes (fixes
        `aea943da`, each new assertion seen red on its wrong version);
        - [x] **S2lean** 2026-11-28, SWE-2.1's round over those fixes
          (`a9f5d61a..aea943da`): 2 accepted, none of reach (a), so the loop ended; no review
          owed. The name's test now also reads the process id, and `kept`'s doc says a
          failed write or rename keeps no copy (committed with this line);
    - [x] **close** 2026-11-28, the whole suite timed as in `timed`, at `a9f5d61a`
      (`.tmp/lean/timed_suite.py after`, `timed_sum.py after`; 4 test threads, two runs
      each, the PC lane held): nextest 91 s and 96 s of wall time against 96 s and 98 s,
      `cargo test` 67 s both times against 78 s. Summed test time 308 s against 334 s (the
      faster of each test's two runs). The journal test no longer stands out: the heaviest
      left is a replay test at 3.5 s, and the median test takes 0.21 s against 0.22
  - [x] **noop** 2026-12-04 a spot check for tests that check nothing (asked by the maintainer):
    no survey or removal follows. Read whole (`.tmp/lean/noop_survey.py`): 60 of the crates' tests
    picked at random, and 90 picked for a weak shape (no assertion in their own body, or only
    ones like `is_none()`). By reading them, each of the 60 would fail on a likely wrong version. Of the
    90, a few check next to nothing, such as `the_repro_state_is_empty_with_no_save_open`. The
    Python scripts' tests were not read

- resolved (2026-11-24) — `scripts/commit.py -a` left a new file out silently, as `git commit
  -a` does: `9ac41d0a` needed an amend for `docs/spec/core/design.md`. With `-a` it now
  commits nothing while a file is untracked and not ignored, and names it (`69e1ac60`).

- resolved (2026-11-24) — on Windows every test process started Python (`scripts/gates/
  test_runner.cmd`, the 6 GB cap), and Defender scanned its standard library at each start,
  the likely cause of the maintainer's input lag while tests ran. Slice RUNNER (`8750fd70`):
  the compiled `utw-test-runner`, installed by `just install-test-runner`; the `.cmd` falls
  back to Python where it is not installed. Reviewed ("vital scripts' first reviews").

- resolved (2026-11-24) — the compiled runner's branch of `test_runner.cmd` returned 0 for
  every test: `exit /b` inside a parenthesized block does not keep the child's code when
  cargo starts the `.cmd`. From its install (03:02) to the fix, a failing test on this
  machine reported success to cargo; the test binaries' own `test result:` lines still said
  FAILED, and no mutation run used it (the trial had ended, the backfill runs on Linux). The
  `.cmd` now has no block, and a test runs it on both branches as cargo does.

- resolved (2026-11-24) — the app drew the opened sidebar above every window, where the
  maintainer wants every window above it (DECISIONS 2026-11-24 "every window stands above the
  opened sidebar"). Slice WINSB (`2b3f8d6b`): the sidebar's layer is now under every window,
  menu and modal. SWE-2 round 1: 2 accepted (a test gap, a stale doc), the loop ended. Owed:
  one paid round (shipped code), batched with the next `studio_core` slice.

- open (2026-11-23) — the grid's detail window grows for a few frames after it opens: when it
  replaces a smaller pinned window, it grows about 27 points a frame for four frames (387 to
  485 points tall) before it settles, measured in `export_grid`'s tests by G5a. The findings'
  `ScrollArea` sizes itself to the space the `Area` had last frame, so the window reaches its
  height a step at a time. It predates G5a (the same growth with G5a's change undone). Due: a
  look in the built window to see whether a member notices it, then a fix if one does.
- open (2026-11-23) — `just corner-radius` reads only `CornerRadius::same(` and
  `.corner_radius(`, so a painter's `rect_filled(rect, 2.0, …)` passed (`export_grid`'s detail
  top box, Carbon "C-grid3-11"). Widening it to a numeric radius of `rect_filled` and
  `rect_stroke` (0 allowed: a square rectangle) also flags the dock's grip,
  `studio_core/src/widgets/dock.rs` `paint_grip`, painted with 1.0: that grip's radius wants a
  look against its draft first, then the gate's change.
- open (2026-11-23) — `team_compiler`'s test sandbox (`src/testing.rs` `sandbox`) writes a
  teams list holding `792 /egg/`, a pairing no user sees: the real list
  (`crates/libs/teams_list/data/teams_list.txt`) has 792 as `/END/`, and `/egg/` is not in
  it. Every test through `sandbox` inherits it, and fixtures name `egg` exports. Fix: a real
  row from the list in `sandbox`, and the tests asserting `/egg/` moved to it. Found by the
  1c-ii sidekick.
- open (2026-11-23) — the GUI tests' shape helpers are copied crate by crate: a function
  collecting the strokes painted over a widget's bounds (`strokes_over`) is in
  `team_widgets`' `test_support.rs` and `save_editor`'s `view/tests.rs`, and the 1c-iii-c
  slice adds one to `team_compiler`'s `view/tests/upgrade_dpfl.rs`; the selection-edge slice
  writes the same filter out inline in `studio_core`'s help window and log panel tests and in
  the Ruleset editor's preview and problems tests. `rect_of_fill_at` and the `Headless` test
  window are copied the same way.
  Each crate stays under `CONTRIBUTING.md`'s third-copy line, but each new look test copies
  them again. Fix: one home for them that every crate's tests can use, which `studio_core`
  does not offer today (no test-support module or feature). That is a crate-boundary choice,
  to be ruled before it is built.
- open (2026-11-22) — Panics on file content (DECISIONS 2026-11-22 "What a file holds is never
  an invariant an `expect` rests on"; `CONTRIBUTING.md` "Code style", the Errors bullet). A
  census of the 885 `expect`, `unwrap`, `panic!`, `unreachable!` and `assert!` calls in
  production code at `ffa45247` (lists `.tmp/nopanic/part_{a..d}.txt`, made by
  `.tmp/nopanic/surface.py`), each classed as resting on a file, on our own code, on the
  environment, in a developer tool, or unsure (SWE-2, `.tmp/nopanic/census_*.findings.md`).
  Result: one call rests on a file (`team_widgets` `tactics_term`'s byte, PES 2015 and 2016
  storing a lineup slot in 32 bits), 13 on the environment (poisoned locks, impossible input
  counts), the rest on our own code, three of those on a schema's field width
  (DECISIONS 2026-11-22 "A decoded value keeps the type it was decoded into"). Slice
  nopanic-1 (SWE-2, `sk/nopanic1`) fixes the four: boots and gloves IDs carried at `u32`
  through `fpc`, the Appearance page's check showing an error line, `settings_toml`'s byte
  read returning an error, the tactics wording showing the stored number. The `pes14`
  branch's own code gets the same census after it merges.
- open (2026-11-22) — The Compiler's test teams lists pair ids with names the bundled list
  does not: `team_compiler/tests/common/mod.rs:18-19` and `src/testing.rs:277` hold `790 /dbg/`,
  `792 /egg/` and `793 /esg/`, where `crates/libs/teams_list/data/teams_list.txt` holds
  `789 /dbg/`, `790 /domg/`, `792 /END/`, `793 /feg/`, and no `/egg/` or `/esg/`; the comment at
  `common/mod.rs:15-17` says each row is the bundled list's own. `/egg/` is the tracer's team,
  which the bundled list lacks, so its row stays and the comment says why; the others take
  their real ids (the test-data rule). Small, SWE-2, beside the builder's slice 3.

- open (2026-11-22) — The Compiler's tests that write their own teams list
  (`team_compiler/src/testing.rs`, `output/savefile.rs`, `tests/cli/deep.rs` and `logo.rs`) use
  the bundled list's rows from before its VGL27 allocation (`6268280c`, 2026-11-09): `790 /dbg/`
  and `792 /egg/`, where the list now reads `789 /dbg/` and `790 /domg/` and holds no `/egg/`.
  Nothing fails, the lists being the tests' own, but test data copies today's real rows: update
  them when those files are next touched.
- open (2026-11-20) — A checkpoint's diff mutation run pays each crate's fixed costs however
  few mutants it holds. On `969e1cb6`, `team_widgets`' one mutant took 567 s wall:
  - a baseline of 133 s build and 199 s test, though the gates had just passed the same tree;
  - a split with `bonfire` that sent it no mutant.

  Two changes to weigh in `scripts/mutation/`:
  - skip the baseline's test when the gates passed (`cargo mutants --baseline=skip` needs an
    explicit `--timeout`, which the baseline now sets);
  - run a crate of one or two mutants on this machine alone.
- open (2026-12-06, `S1sfgfix`) — **SWEEPLIT**: a diff review tool that lists each string literal a diff removes and
  that still occurs in the repository, as a line of `scripts/review/review_sweep.py`'s output. `sfgfix` removed the
  Save editor's strip palettes and left `"Gloves color"` as a palette label in `Palette`'s doc: the rule that a
  brief lists the names it removes (RUNBOOK "What a brief names here") did not reach the strings the removed arms
  carried (S1sfgfixa-1)
- open (2026-12-05, mips b2) — **COMMONSTEM**: two `Common/` textures of one stem (`body.png` beside `body.dds`, and now
  `body.png` beside `body_mips_alpha255-0.png`) end the whole compile with `cpk_write_failed` (a duplicate path in the CPK), where a
  player folder reports `texture_stem_conflict` on the folder. `Common/` has no stem-conflict check of its own; one, in
  `aesthetics_export`'s validation, would name the two files instead.
- open (2026-11-20) — **RDCHECK**: the differences from Red's output still marked Not checked in `spec/team_compiler/red_divergences.md`. 51 of the 53 are settled on real exports. Two were bugs
  of ours (`REL003/hair`). Left:
  - RD-65 checked for gloves on PES 2021 (2026-12-05, `.tmp/ingame/rd65/`): a modelless official's hands are his own model's with
    no package and with Red's empty one; the spec entry says so on `sk/findings` (`ef3cd1cb4`); its boots half is not seen;
  - RD-5's pre-Fox half waits for the cup to return to a pre-Fox game
  where ours is wrong. Also owed: the parity rows' reasons, the spec's "unlike Red" sentences
  and `scripts/library_parity/classes.md`'s I-classes point at the entries, not restate them.
- resolved 2026-12-05 — tests left their scratch folders in `%TEMP%`: fixed by `TESTSCRATCH`
- open 2026-11-17 (the lead): the checkpoint's `wasm_check.py` warns that
  `ShellCondition`'s `SettingsSaveFailed`, `UpdateAvailable` and `UpdateReady` are never
  constructed (`studio_core/src/status.rs`): the code that builds them is native only. It
  also warns that `theme.rs`'s `CORNER_RADIUS` is never used (still both at `6eb5f71f`). The
  gate passes, and the warning was already in earlier runs (`pipeline_1117_rw5.log`), but it
  is noise every run prints, and a new warning could hide behind it.
- open 2026-11-17 (the lead): with `WGPU_BACKEND=gl` the release build of `26ae8f7c` never
  shows its window: the process spins one core and stops answering messages (window
  remembered on the 100% monitor).
- open 2026-11-14 (the lead, 0.0.2-dlgroom's sweep): two built dialogs differ from their
  drafts in ways the step did not touch.
  - The settings window (`.tmp/dlgroom/look/compare_settings.log`, `pair_settings.png`): the
    draft's window is wider and lists The Compiler's section, which the build leaves out,
    so its labels stand 12 points further right of the title and its Save editor section
    20 lower; its rows also stand 3 to 4 points lower against the title than the build's.
  - The range picture dialog's team selectors: the build writes each team's ID before its
    name (`701 /3/`), the draft only the name (`/a/`): resolved 2026-11-17, the maintainer
    keeps the build's (DECISIONS 2026-11-17), the draft follows.
- open 2026-11-17 (the lead, the answers recheck): with a 200% primary monitor and a 100%
  one beside it, two things go wrong on the 100% one (Windows 10, the release build of
  `a9ec4919`).
  - A window remembered there (`window_main` with scale 1.0) reopens at the primary's 200%,
    twice its size, straddling both monitors, and records scale 2.0 on close: the window is
    created at the primary's scale, and Windows moves it to 100% only when most of it lies
    on the 100% monitor. Seen with the place at (-1608, 453) on a 100% monitor at
    (-1920, 323); a place far enough left, (-1900, 330), came back at 100%.
  - Once the window is at 100% there, UI Automation (AccessKit) reports every widget's
    rectangle at twice its screen position and size (`uia_dump.ps1`: `v0.0.1 pre-alpha` at
    -3768,2240 160x26 for -1884,1120 80x13): a screen reader would point at the wrong
    places. Likely egui's AccessKit adapter keeping the creation scale: check upstream
    before a fix. `.tmp/lead/looks/compare_halved.py` halves the rectangles for
    `draft_compare.py` meanwhile.
- open 2026-11-12 (a member's 0.0.1 report, relayed by the maintainer): "importing a team
  on a PES 2021 save deleted every team, everyone is a placeholder". Not reproduced from
  the three files sent (the team file, a save named as the one before, the saved file;
  scratch `.tmp/report21/`): the saved file equals the earlier one but for teams 876 and
  886, both holding the file's 23 players, and 876 holds what the command line's `import-toml`
  writes (no difference in `diff` or in the team's export); the teams that were
  placeholders (156 of 220) were so before. The saved file is two bytes longer than the
  earlier save, which fits a serial (the writer's Windows account) one character longer,
  not read out: another account or the game wrote it last, or the earlier save sent is
  not the one that was open. Waits for the member to reproduce on 0.0.2 with its report button.
  One thing found on the way is in `docs/maintainer/questions.html` (the manager id a team file brings
  onto another team).
- open 2026-11-11 (the worklog's collapse) — What the collapse left for the lead, from its
  report (`.tmp/sidelead/sk_wl.report.md`): (1) the closed issues' in-game results, Tests 2,
  4, 4b, 4c and 5 (the BootsList and GloveList rows, the referee collars on PES 17 and 21),
  are in git history only (`git show 85d6d966:docs/WORKLOG.md`): check the spec holds each,
  and move in what it lacks; (2) five rulings recorded only in the worklog get their
  DECISIONS entries (the PoC branch's `4cc_90_test`, 0.0.2-chk's checkpoints, 0.0.2b in the
  PoC bundle, the bats' `quick_` names, 0.0.2-acc's archive rule); (3) states to settle:
  open children under closed parents (ux1, poc12 slice 4, 4c's r2, f4a-c), items open though
  recorded done (k5b, k5b2, 8.36c4, f1e to f1g, poc13's asks), closed items still naming
  something open (8.36b, 20.6a1), the tags 8.9m and 0.0.1g each used twice.
- open 2026-11-12 (the readability findings): `spec/aatf_rules.md`'s sentence that a VGL25
  goalkeeper rated A at GK is still told of an unused A position comes from reading
  `crates/libs/aatf/logic/logic.rhai` (`a_positions` makes no goalkeeper exception): no
  fixture asserts that suggestion. A test with the ruleset's next change.
- open 2026-11-12 (the readability findings, item 9) — the comments of a kit's generated
  `config.toml` (`crates/libs/kit_config/src/toml_form.rs`, `to_toml`) give the old editor's
  ranges, which the game's fields can exceed (`x  # 0-14` in a field of 0-15). The two that
  stock configs do exceed are corrected (the collar's, per PES version, and the chest
  number's `y`); whether each of the others follows the old editor or its field is settled
  with the Kit config editor's plan (Phase 12), from what the game draws past the editor's
  limit.
- open 2026-11-23 (the Export upgrader's view) — its draft's More menu stands flush on the
  arrow, where the Compiler's draft leaves 2 px; the build's shared `menu_above` gives 2.
  When the upgrader's toolbar slice is briefed, its draft takes the 2 px (a
  `ui_decisions.html` card with both pictures), or `menu_above` takes a gap per caller.
- open 2026-11-12 (0.0.2-upd, the look in the built exe) — a dialog whose button row is
  wider than its body draws the buttons out past the body's left edge
  (`widgets::modal_buttons` lays them out from the right in the body's width). Seen on the
  update offer with one-line notes and versions long enough to wrap, where the notes' box
  also hugs its text instead of spanning the dialog as the draft's does; a release's real
  notes fill the width and show neither. A fix would measure the row and widen the body.
  `Update ready`'s sentence now wraps with two words on its second line (the dialog is as
  wide as a fresh one, about 600 points): a look for the maintainer.
- open 2026-11-11 (the census index, `.tmp/sidelead/sk_census.report.md`) — (1) 603 upgraded
  or Studio FMDLs still carry an old Common path in their strings that no texture reference
  uses (a raw-bytes search finds 8,783 files, the references 8,180): which tool leaves the
  string, and whether the game reads it, is untraced. (2) `spec/export_upgrader.md`'s census of "6,053
  FMDLs in export folders" names no folders, so no query reproduces it (the index reads
  4,793 with repositories skipped): restate it from the index. (3) The team library holds no
  `Collars` FMDL at all: the 146 counted for S-poc12s4 were copies under this repository's
  `.tmp/`, so the issue below stays unmeasured on real exports.
- open 2026-11-11 (S-poc12s4 r1; `export_upgrader` `kit_magic.rs` `respell_outputs`) — The
  Export upgrader respells the old kit token only below `Players/`, `Boots/`, `Gloves/` and
  in `Common/`, and `kit_token_old` follows it there. Whether Red's kit magic also rewrote
  tokens in collar models (`Collars/`) is unchecked: if it did, an old export's collar
  naming `u0???pN` compiled right under Red and ships the token verbatim now, and the
  upgrader should respell collars too (and `kit_token_old` follow). Check Red's
  `path_id_change` callers on `main`.

- open (2026-11-11) — `scripts/derive/derive_savefile_schema.py` no longer reproduces `schema/fields.rs`
  (from `Tools_4cc/4ccEditor-1` or `DBC7-Editor`): the file was edited by hand after it was
  generated (the serde derives, `ABILITY_FIELDS`, two doc comments). The version tables
  `pes15.rs`..`pes20.rs` still regenerate byte for byte (checked 2026-11-11, with `coaches`).
  Either the generator emits those additions, or `spec/pes_savefile/codec.md` stops naming
  `fields.rs` among its outputs.

- open (2026-11-09) — One Compiler for every export kind (DECISIONS 2026-11-09): before Phase
  9's acceptance is written, the plans naming the Balls and Stadium compilers (about 30 files)
  are respelled for the Compiler and the Balls arranger, and the crate layout is chosen.
  The layout waits on whether guardrail 3 (`spec/core/architecture.md` "Workspace
  guardrails") is amended for test cost, which the maintainer wants only if worth it:
  measured mutation cost per mutant (build + tests) is about 217 s for `save_editor`, 91 s
  for `pes_savefile`, 50 s for `team_widgets`, 23 s for `team_compiler`. First,
  `.tmp/lead/test_times.py <crate>` (nextest per-test times, the libtest wall time with and
  without each binary's slowest tests) over those crates, on an idle machine, to see whether
  a few tests dominate; a split pays only where slow suites are many tests, not a few. After
  0.0.2-poc ships (the maintainer: the PoC first).

- resolved (2026-12-04) — a member's `Collars/` FMDL is packed as it is on PES 18-21, so a texture folder it names by `team_folder` keeps that word. No real collar does: the 123 on
  this PC are one model, which names the game's common folder alone
- open (2026-11-07) — Repro bundles in every tool (`plans/core/architecture.md` "Repro
  bundles", the maintainer's request after the 0.0.2-se19 report). To slice before briefing:
  (1) the button and dialog drafted in `docs/prototypes/` and looked at by the maintainer
  (done 2026-11-07: `index.html` `drawReport`, the sidebar tail's "Report a problem",
  looked at by the maintainer, its wording theirs; the icon is the warning glyph until
  one of its own is drawn);
  (2) `studio_core`'s journal type and bundle writer, with the Save editor's journal taken at
  `Session::changed` and its file operations, its inputs kept, and the test that every model
  change goes through the journal (done 2026-11-07, SWE-2; reviewed to 2026-11-08: SWE-2 r1-r11,
  Astra X1, Argon A1-A3, reworks to `eef1a9e1`; the loop's `mutants-diff 188cf158^..` done
  2026-11-08: 60 mutants, 3 missed, all Write's `NotFound` guard, `generate.rs:333`, tested in se_kills_2a); (3) `utw save-editor replay` (the plan's "Replay reads a typed
  change", DECISIONS 2026-11-08), in three slices: (3a) the player side end to end below
  the command: the step's `op` in `studio_core`, written and read back from a bundle, the
  kept files' indexes, the open's and the save write's ops and every player row's (serde on
  `PlayerDiff`, the face run's unused bits, `pes_savefile`'s apply and a file's salt), and
  replay run over a bundle a `Session` recorded (done 2026-11-08, SWE-2, one rework;
  Astra first, `.tmp/repro/rulings_3a.md`, round A-repro3a r1: 4 test gaps accepted, their rework
  landed; open: the SWE-2 loop over 3a and it, then Argon);
  (3b) the `replay` command, its messages and SE-REP-01 to 06; (3c) the team, roster and
  tactics rows, `Session::apply_patch`'s field lines, and a test per `Session` mutator that
  replaying its journal rebuilds the model. 3b and 3c wait until a member's bundle needs
  them (the maintainer, 2026-11-08, DECISIONS): until then a bundle is read with
  `save-editor diff` of its kept input against its written save beside the journal; (4) the
  "Report a problem" button and dialog in the shell (the draft's `drawReport`), each tool's
  current state through the tool interface, and replay comparing that state last: slice 2
  built the writer and nothing calls it outside tests yet, so no member can write a bundle
  until this lands, and it lands after (3) so the first bundles members post replay; (5)
  earlier sessions, after 0.0.2 (the maintainer, 2026-11-17): each window's crash monitor
  writes the session to the data folder as it happens, the last five kept, the saves
  decrypted, and Report a problem's unticked box adds them (`plans/core/architecture.md`
  "Repro bundles", "Earlier sessions are kept on disk"; ST-REP-06 to 12, SE-REP-07; the help
  page's line). It replaces the panic hook's bundle, which was never built; (6) the Compiler
  and the Export upgrader; the rest as each tool is built. Before (5), on its own after
  0.0.2 (the maintainer, 2026-11-17): the crash monitor's start tried once more after a
  failure at once (`plans/core/architecture.md` "Diagnostic logging", "A failed start is
  tried once more"; ST-RUN-13). Each slice gets SWE-2, Argon and Astra rounds (a new `pub` interface across
  crates).
- open (2026-11-06) — Whole-crate mutation runs on the VPS alone (`RUNBOOK.md` "Mutation
  runs and the VPS", the maintainer's directive). Slice 1 done 2026-11-09 (SWE-2 sidekick,
  `.tmp/mutation_vps/brief_vps_only.md`; `mutants_test.py` 79, 9 perturbations red): a whole
  run refuses without a host, runs every mutant there, its extra kinds first in the same
  service (`--remote-extra`) and fetched with the rest; the launch record says whether a
  local half exists, which the summary, `collect` and `local_refusal` read; the wait holds
  no run lock, and `mutants-diff` runs here while the VPS is busy. Its review (tier 3: one
  SWE-2 round, five parts, 2026-11-12, "S-vps r1" in `.tmp/duck_rulings.md`): 8 of 27
  accepted. A `mutants-collect` from a tree with no launch record counted that tree's stale
  results as the run's local half and is now the remote half alone; four tests tightened;
  three RUNBOOK sentences corrected (`9e38f13e`). The SWE-2 round over those fixes and the
  floor's change ("S-vps f1"): one concern, a message, accepted; the review is closed.
  Then, as a second slice: a stopped run
  resumes where it stopped (the VPS needing an update mid-run is the case), its tested
  mutants kept, never retested and never lost from the summary; first check whether
  cargo-mutants' `--iterate` (skips mutants an earlier run caught) does this for a half
  stopped mid-run, before writing our own. A vital script: SWE-2 rounds over the changed
  functions
- open (2026-11-06) — files past a thousand lines that recent diffs grew. `team_compiler`,
  in 8.36c's review fixes (review S-36c r3): `src/output/writer.rs`'s inline test module
  (~2,100 lines) and `tests/cli/models.rs` (~3,150). `export_upgrader`, in 0.0.2-poc6 and
  poc5/7 (reviews S-poc6c r1, S-poc57u r1): `src/players.rs` (2,993, its inline test module
  ~1,730), `tests/cli/players.rs` (1,248), `tests/cli/carried.rs` (1,178) and
  `src/materials.rs` (2,321). `save_editor`, in se_kills_2a: `src/view/tests.rs` (the
  helpers hub, 1,688), whose new helpers had no smaller home; `view/tests/live_aatf.rs`
  (2,682) and `view/tests/strip.rs` (1,807) grew only a `mod` line, their new tests in
  child files. Split each by
  concern as pure moves (the `fmdl` and `aesthetics_patch` splits' way: a parent keeping
  the shared helpers, one child file per concern, a helper used by one child moved with
  it), with no cargo-mutants run holding the crate.
- open 2026-11-01 — the vital scripts' first reviews (`RUNBOOK.md` "Review rounds", checkpoint
  (e); DECISIONS 2026-11-01): each reviewed whole by SWE-2 rounds once, in this order:
  - [x] the mutation runs' `mutants.py`, `mutants_diff.py`, `extra_mutants.py` (and
    `mutants_test.py`): SWE-2 rounds 1-3 (S-scripts), the loop ended (`bde2eafb`); then
    `scripts/`' root sorted by job (`6f37bf18`)
  - [ ] `run_tests.py`, `test_runner.py`, `remote_gates.py`
  - [x] the compiled test runner, `crates/dev/test_runner` and `test_runner.cmd` (RUNNER):
    SWE-2 round 1, nothing that misreports a result; 2 test gaps fixed, the loop ended
  - [x] `release.py`, `build_remapped.py`, `make_candidate.py`: SWE-2 rounds 1-2 (S-release),
    the loop ended (`82a5ca93`)
  - [ ] `scripts/census/`, `scripts/library_parity/`
- open 2026-11-01, 0.0.2 — two more resamples run on straight alpha (found by the cv18-cv26
  rework, `aeb8c917`): `export_upgrader` `carried.rs` `at_128` and `team_compiler`
  `kit_layout.rs` call `dds_convert::resize`, which fringes an edge against transparency the
  way the event logo did. Check first whether either input carries partial transparency on
  real exports, and what Red's output is there (library parity), before moving either to
  `resize_straight_alpha`
- open 2026-10-30, Phase 20 — a tier id's rename carries its key in the medal systems alone
  (`plans/ruleset_editor.md` RE-GUI-17), so renaming a tier that a special's `when.tiers`, a
  per-tier effect map or another tier's `counts_as` names leaves an "unknown tier id"
  problem the bottom bar lists until the tier is renamed back (found at cv8c: renaming
  Autumn 26's Gold makes Save refuse four specials). In 0.0.1 the specials cannot be edited,
  so renaming back is the only way out. Revisit with 20.6a2b/20.6b: carry the rename through
  every reference, or keep the problem as the member's cue.

- resolved 2026-12-04 — two member-facing errors numbered a roster slot from 0, where the
  player list numbers it from 01: a Texport import's refusal and the Make actions' error for
  an empty place. Both name the list's place, with a test each

- open 2026-10-28 — `studio_core`'s first-run tests depend on the portable hint's width
  (8.29b): a hint of about 100 characters made three of them fail as if a click were lost
  (`the_first_run_dialog_writes_the_settings_file_to_the_user_folder`,
  `the_portable_choice_writes_next_to_the_program`,
  `a_failed_write_keeps_the_dialog_open_with_the_error`), with the old hint back they passed;
  78 characters pass. The dialog's layout moves with the text and the tests' two-frame settle
  no longer finds the button. Fix when next touched: settle until the layout stops moving
  (bounded), or click the button by its id, so a rewording cannot pass for a broken click
- open — `plans/core/gui.md` "Dark/light theme" says a disabled selector's selected entry
  "keeps the selection's colours, faded, as the drafts' locked formation picker does
  (`.fsel.off`)", but the draft dims it (`.fsel.off .sel.on { background: #2b2b2b; color:
  #5a5a5a; }`, and `.rate.off .sel` alike). The rate rows follow the draft since the frames
  rework of 2026-11-17; the formation picker and the plan sentence are to be checked against
  the draft and made to agree (found at that rework's review)
- open — Studio Web (phase 18): `theme::install_fonts` is native-only, so on wasm the named
  families the views draw in, `icons` (the sidebar) and `label` (the Tactics pitch's formation
  name, 0.0.1x4), are unbound, and epaint warns and draws no glyph for them (read in epaint
  0.37's `font_definitions.rs`, not run). The web frontend installs the same fonts when it
  starts (found by x4's sidekick, 2026-10-27)
- open — `plans/core/distribution.md` "Changelog and version display" was never moved to the
  spec although the version label it specifies is built (status bar, About, `--version`, the
  log's first line): `version_label`'s doc comment pointed at the spec heading that does not
  exist, across a line break the pointer check did not read; 0.0.1k's rewrap exposed it and
  the pointer went (2026-10-26). The built part moves to `spec/core/distribution.md` under
  the same heading, the changelog's unbuilt rest staying in the plan
- open (SWE-2 S3 on 20.6a2a, 2026-10-24; for the Ruleset editor's resumption after 0.1.0) — a
  Ctrl+Z pressed while a tier's drag handle is held restores the tiers under the drag, whose
  payload is the row index: the release moves whichever tier now holds that index, and panics
  when the undo left a shorter list (`sections/tiers.rs`, the `dnd_drag_source` payload). A
  two-handed gesture, rejected for 20.6a2a as an edge case; the fix to weigh then is the
  tier's id as the payload, resolved at release
- resolved 2026-12-05 — tests built on the default settings could reach the real install: none does. The shell's
  tests and the Compiler's set a test folder, and the other tools' tests never ask for the game's
- open — repetition in the code (the maintainer, 2026-10-23, after the writer's review let
  `aatf`'s `writer/mod.rs` keep one six-line shape over 40 times): CONTRIBUTING's "The third
  copy is a function" had no check, so neither the sidekick nor the lead's sweeps applied it.
  A shape detector (`.tmp/topics/dup_audit/clones.py`: identifiers, strings and numbers blanked,
  declarations and table rows set aside; a run of 4 shaped lines found 3 times in a crate, or
  of 10 found twice, is a cluster; `--across` for runs in two crates) measured HEAD
  `8aeb0193`: about 260 non-test clusters (pes_savefile 70, aatf 30, team_compiler 31,
  save_editor 23), 81 across crates (`fmdl`'s and `pes_model`'s `ops/split/build.rs` share
  about 180 lines), and some 65,000 repeated shaped lines in tests. The work: (1) SWE-2 rules
  every non-test cluster, five groups (`.tmp/topics/dup_audit/swe_dup_<a-e>.md`, findings beside
  them), the lead rules the findings; (2) one rework brief per crate for the accepted ones,
  between the slices in flight, each gated and measured by `mutants-diff` like any rework,
  `writer/mod.rs` first after 20.6a1; (3) the test clusters, the same way; (4) the detector
  moves to `scripts/` with a `just clones` recipe, the thresholds the audit's rulings settle,
  and a committed keep list (each kept cluster's shape and its one-line reason, which the
  detector then skips), and runs at two points (the maintainer's question of 2026-10-23):
  in `just gates`, failing on any cluster the keep list does not hold, so a diff that adds a
  copy is fixed or ruled before it lands, with no reliance on a reviewer noticing; and at
  every phase's close, whole-crate, in the design-health pass (`RUNBOOK.md` "Closing a
  phase", beside `just mutants` and `just citation-audit`), where the keep list's entries for
  the phase's crates are read again, since a kept pair that grew a third copy is no longer
  a pair. `AGENTS.md` and CONTRIBUTING "Code style" say both. State: (1) done, the rulings in
  `.tmp/topics/dup_audit/rulings.md` (group IDs `A-F<n>` to `E-F<n>`, the lead's own `C-L<n>`; keep
  that file until (2) ends); (2) the first brief, `aatf` and the Ruleset editor's summary,
  `.tmp/topics/dup_audit/brief_rework_aatf.md`, done 2026-10-23 (SWE-2; `aatf`'s source clusters 30
  to 21, the summary's 7 to 5; one `push`, `check_empty`, `check_unique`, `id_known` and
  `check_id` in the checker, `push_set` and `push_some` in the writer, the new `pub`
  `PlayerValue::key` spelling a `ranges` key once for the writer, the reader and the
  summary; the writer's bytes and the summary goldens unchanged), reviewed 2026-10-24 (SWE-2
  S1 3 of 6, Astra A1 2 of 2, S2 none; the lead's fixes `ff88177d`: `id_counts`,
  `number_list`, `check_color_code`, the summary's `group_label`; `mutants-diff b8ed279f`:
  `aatf` 84 caught, none missed; over the fixes, `mutants-diff 86d79c92`: none missed), then
  the other crates' briefs; reworks touching `fmdl` or `pes_model` also run `just bindings`, and the first of them adds each mirrored file's header
  naming its twin (`spec/libs/format_crates.md`, "`ops/` are format-native transformations":
  the two `ops/split/build.rs`, `ops/split/combine.rs`, `ops/vertex_enc.rs`, `check.rs`, and
  `model/validate.rs`); (4)'s check also flags a keep-list entry that no longer matches, so a
  change to one copy of a kept pair stops the gates until both copies agree or the entry is
  re-ruled
- open 2026-10-23 — a command's `Report` (`events.rs`: its findings sent as events, the worst
  severity deciding the exit code) is copied in `save_editor` and `ruleset_editor` (20.5a),
  about 40 lines each, the Save editor's with one more method (`output`). Two copies are not
  yet a pattern; when a third tool needs it, it moves to `studio_core` and the copies go
- open 2026-10-21 — the 4ccEditor source audit's rows that need a measurement or a check of
  built code (the rest are in `plans/save_editor.md`'s parity table and "Editing UI", and in
  8.9b1's rework): (1) a custom skin of 7 on PES 18+ becomes 0 in 4ccEditor (`main.cpp`
  `show_player_info` and the squad load), where `spec/pes_savefile/model.md` `SkinColor::Preset`
  and the cross-version conversion reset it to 1: which one the game shows as the intended
  skin, checked in Edit mode; (2) 4ccEditor clamps a shirt number to 231 below PES 19 (its
  number field and the squad load), where the info strip takes the field's bit width: why 231,
  checked in game; (3) 4ccEditor's ALL hides players on no team and its team list hides a team
  whose first slot is empty (`pes20.cpp`), lists both in record order: compare with 8.9a's
  selector and list, and rule. (4), the motion randomizer's ranges, is in the plan
  (2026-10-22: from 1 to the measured tops, never the dribbling motion; DECISIONS)

- open 2026-10-19 — the maintainer saw AMD driver timeouts during the BC7 encoding tests
  (`dds_convert`'s `gpu.rs` tests, 16.x a). Logged so far: one Windows GPU reset (System log,
  event 4101 "Display driver amduw23g ... stopped responding and has successfully recovered")
  at 03:16:41, while 16.x's probe (`.tmp/phase_16/16x/gpu_probe/`, edited 02:50-03:09) dispatched whole
  mips in one submission, before `gpu.rs`'s bounded slabs (`SUBMISSION_PIXELS`, c68ef99 at
  04:36); none logged since. Still to rule out: the tests' own load, each GPU test building its
  own device and `cargo test` running them in parallel, several worktrees' gates at once, a
  `dds_convert` mutation run's parallel jobs. Parked (the maintainer, 2026-10-19): no
  investigation now; during every later BC7 test (16.x b, a `dds_convert` mutation run) check
  the System log for event 4101 (`Get-WinEvent -FilterHashtable @{LogName='System'; Id=4101}`)
  against the run's times, and if one recurs, reproduce (the GPU tests looped, alone and in
  parallel processes) and serialize the tests' device use or lower the budget, whichever the
  measurement points at.

- open (2026-10-15, 5.6c census) — PES 2014 files read as PES 15 and then fail with a
  misleading error: `SaveContainer::decrypt` labels a PES 2014 `EDIT.bin` or `TEXPORT0N.bin`
  `Pes15`, and the decode fails on a player name (not UTF-8) or a tactics byte. Loud, never a
  wrong write, but it should be refused as PES 2014 (unsupported): measure what separates the
  two versions' containers (PES 2014's EDIT is 4,799,651 bytes, its texport 5,389,806; no real
  PES 15 texport is on the machine) and refuse it by name. `.tmp/phase_05/5_6/audit_notes.md`.
- open (2026-10-16, 5.6b mutation runs) — three GUI views are placeholder lines no test reads:
  `save_editor`'s `view` and `settings_view` and `team_compiler`'s `settings_view`
  (`lib.rs`), each a survivor when replaced with `()`. Their tests come with the views they
  stand in for (the Save editor's window, the Compiler's settings editor, Phase 8), with
  `team_compiler`'s headless `view/mod.rs` harness.
- open (2026-10-15, Astra review B.A1 of 5.3b) — nothing refuses an `output_folder_path` that
  resolves to the PES folder's `download/` (or inside the PES install): a degraded or
  `--no-deploy` run then installs into the game past every deployment check, and a savefile
  failure's rollback promotes the new CPK over the old one it just restored. Fix when the
  settings get their validation pass (Phase 8's settings view at the latest): refuse such a
  path on the command line and in the settings view, comparing the canonical paths.
- open (2026-10-11, Phase 5 Acceptance) — a referee export's `settings.toml` reaches no table or
  patch: a referee's look is the template's `RefereeAppearance.bin`
  (`team_compiler/referees.md`), whose rows nothing writes, and `team_compiler/referees.md` has
  `fpc_off` apply its settings preset to a referee on PES 18-21. Settle with a Fox refkit (the issue on a referee's body under `fpc_off`): which
  route a referee's settings take (the aesthetics patch, as team 999, since 8.36 writes no
  player tables, or the template's table), and TC-REF-19's outcome then; with it, lift
  `settings_id_messages`' team-only gate (`validation.rs`).
- open (2026-10-11, 5.0c; deferred until the cup next plays a pre-Fox version) — what Red does
  on PES 15-17 that Studio does not (`.tmp/phase_05/5_0c/xml.md`, `checks.md`), most noticed first:
  - a member's `face.xml` that does not list `hair_high_win32.model` (1,248 of 1,263 such
    folders on the maintainer's machine): Red packs the file and the game loads it by its fixed
    name (inferred), while Studio reports `xml_model_unlisted` and leaves it out, so the head
    compiles bald
  - a generated `face.xml` lists `hair_high` as a `parts` entry, while Red leaves
    `hair_high_win32.model` out of the xml and packs it under its own name; the in-game effect
    is unknown
  - a `.mtl` Common path that only an installed CPK supplies keeps its `XXX`, while Red's
    `txt_id_change` writes the team ID in every `.mtl` (the answer to the question
    `messages.md` leaves for the pre-Fox parity step)
  - a Common model or `.mtl` that a member's xml names and only an installed CPK holds: Red
    accepts it, Studio reports `xml_model_not_found`
  - a WESYS-wrapped `face.xml` (48 on the machine): Red unwraps it, Studio reports `xml_broken`
  - a `.mtl` Common path whose team folder is not 3 characters: Red reports an Error, Studio
    nothing
  - a `<model>` with no `material`: Red reports an Error, Studio writes it (TC-XML-01)
  - `mtl_state_nonrecommended` misses Red's `alphablend 0` with `zwrite` other than 1 (Info)
  - two models packing to one name (`hat.model` beside `oral_hat_win32.model`)
  - the dummy team-ID respelling of file names (`Common/u0XXXg1.dds` named as
    `.../common/XXX/u0XXXg1.dds`, 9 exports): the file and the path are respelled together or
    not at all
  - DECISIONS 2026-10-09 sends the xml's `<dif>` on PES 15-17 beside a `face_diff.bin`, while Red
    lets the `.bin` replace it; the two differ in 36 of 53 such folders
  - `boots_edit.model` and `glove_edit.model`, the Edit-mode models (2 found), and a member's
    own `glove.xml`
  - a member's `face.xml` path in a game-path form other than `model/character/face/common/…`:
    Red reports an Error for a model or `.mtl` (a Warning for a texture), Studio keeps it with
    `xml_path_unchecked` (W); DECISIONS 2026-09-12's "Red waved unresolvable game paths through
    silently" holds for that one form only (`messages.md`, the `xml_path_unchecked` paragraph)
- open (2026-10-11, 4.y-mattable row 27; deferred until the cup next plays a pre-Fox version) —
  the cup wiki says a `.mtl` splits a path at spaces, and 212 of 60,027 texture names in real
  FMDLs hold one (`Kit 1_u0XXXp0.dds`), so a Fox model converted for PES 15-17 may write a
  `.mtl` path the game cuts short. Unverified in game.
- open (2026-10-11, S19.1-B3) — which material files a glTF in a player or shared folder's
  subfolder reads (`model_format.md` "Name matching" is written for one flat folder; the
  `.mtl` search's two folders, the file's then the model folder's, are the likely answer):
  for Phase 7's plan pass, when glTF sources are planned.
- open (2026-10-09) — a Fox referee's body under `fpc_off` waits on a Fox refkit, an FMDL
  body the maintainer will make ("We'll make one later"; `team_compiler/referees.md` "The referee
  body"): then the Fox referee template ships it and a step merges it into an `fpc_off`
  referee's face package. Until then `fpc_off` applies its settings preset alone on Fox.
- open (2026-10-09) — per-kit face packages on Fox wait on FoxDen (`model_format.md`
  "Kit-dependent assets", DECISIONS 2026-10-09): each kit number gets a face package of its
  own, merged from that number's variants of any file kind, once FoxDen loads one per kit
  picked; the layout it reads is decided with FoxDen's work, then a step in the phase open
  at the time builds it and retires `kit_variant_model_fox`. FoxDen is a work in progress.
- open (4.y-fix17's review, 2026-10-10) — a PES 17 `.model` collar compiled for PES 15 or 16
  keeps its `uni_collar` material, packed as is when the pre-check does not flag it (PES 16)
  or moved onto the skeleton when it does (PES 15), while those versions' `uniform.mtl`
  defines no `uni_collar` (the FMDL conversion names `uni_shirts` alone for them, DECISIONS
  2026-10-09). What the game draws for a collar material its `uniform.mtl` lacks is unknown:
  an in-game check on PES 16 (the F: install), and if it draws nothing, the same-engine
  collar gets the version's names as the converted one does.
- open (converge census, 2026-10-09) — a pre-Fox face of several `.model` parts converted
  for PES 18-21 fails to merge: each part's conversion generates its own skeleton (the bones it
  uses) and the face merge refuses the differing skeletons (`skl_merge_conflict`,
  `skeleton=differs` or a `bone=`), nine referee folders in seven of the cup's current referee
  exports (FAA, germanbro, coolguy, geodude, donte, ...). Red never converted a `.model` for
  Fox, so these referees were never on PES 21; the fix is the converted parts of one folder
  sharing one generated skeleton (the union of their bones, or the target's full table), a
  `model_convert` and `fmdl` merge question for Phase 7, when the conversion work resumes.
- open (converge census, 2026-10-09) — on PES 18-21 a member's own `face.xml` is ignored
  (`xml_ignored_fox`), so a pre-Fox referee folder with Red-packed names
  (`oral_fixed_kit_win32.model`, five `.mtl` files) converted for Fox pairs each model with
  the `.mtl` search's choice (`apc.mtl`, the first by name) where the xml names `fixed.mtl`, and
  `model_material_undefined` drops the folder (ANF, four cup exports). The xml's `material`
  attributes could drive the conversion's pairing on Fox; a plan ruling first. Low priority:
  these referees are pre-Fox material.
- open (found at 4.14b's review) — pre-Fox faces: two files of one face packing under one
  name (`hat.model` beside `face/hat.model`, two `.mtl` of one name in the folder and
  `face/`, or a member's own `dummy.mtl` when the dummy is added) fail the face task at
  `compile` (`folder_pack_failed`, folder dropped) while `check` reports nothing. No finding
  code exists for it; a planning check naming both files would make `check` agree. No real
  export is known to do it.
- open (found at 4.14c2's review) — pre-Fox Common: a texture link whose target only an
  installed CPK holds is still `common_link_missing` on PES 15-17
  (`installed_common_textures` is empty there; the Fox walk's stems are `.ftex` paths). A
  later step can read the installed CPKs' `common/character1/.../common/{team}/` `.dds`
  stems the same way.
- open (found at 4.14c2's review) — pre-Fox: two `.model.common` links to one Common model in
  one folder (`legs.model.common` and `boots/legs.model.common`) give one `face.xml` entry,
  the first in file order, though their positions could type them differently. Fox merges
  them as one part too. No real export is known to do it.
- open (found at 4.14c1's review) — pre-Fox: a file a task does not use is still read and
  charged (a shared face's model or `.mtl` the player's file replaces, a shared boots
  folder's `.mtl` its model does not use): `TaskKind::files` lists every role. Harmless.
- open (found at 4.14b's review) — pre-Fox faces: every `.mtl` of a player folder is packed
  into the face, one no model uses included (a blank face too), as Red packs the whole
  folder. Harmless to the game; revisit if a census shows stray `.mtl` files are common.
- open (2026-10-08) — the PC blue-screened three times during a local mutation run (4.14c2's
  half, 4.14e1's and 4.14e2's; MEMORY_MANAGEMENT at the first), never otherwise: the two
  cargo-mutants jobs each built a copy of the tree, the heaviest load the machine got while
  `team_compiler` ran locally whole. The maintainer memtested the RAM (clean), turned XMP off
  after the second, and after the third set the paging file to 32 GB, the size it had before
  the crashes began. A killed run leaves its two `%TEMP%\cargo-mutants-4cc-studio-*.tmp`
  copies (3.6 GB each; `.tmp/lead/rm_mutant_copies.py` removes them, clearing the read-only flag
  a test leaves on one file). If a run crashes again at 32 GB, the next lever is one job
  (`--jobs 1` in `scripts/mutation/mutants.py`'s local config).
- open (2026-10-08, 4.14e3's plan) — pre-Fox: a hand-weighted model behind a `.model.common`
  link is listed whole by its Common path, not split (`spec/model_conversion/hand_split.md`
  "Pipeline integration"): the game then loads a body with hands on the body skeleton. Splitting it
  means packing a copy into the face. Build it when an export has one. Likewise (4.14e3,
  decision entry) a hand-weighted model whose `.mtl` is a Common file fails its folder with
  `model_conversion_failed` instead of reading that file for the split.
- open (found at 4.14e2's review) — pre-Fox combined folders: when a player's `.mtl` replaces
  a linked folder's of the same name and a linked model he does not replace used it, that
  model is listed with his `.mtl`, which the deep pass never compared with its materials
  (it checked the linked `.mtl`): a material his lacks is undefined in game with no finding.
  The combined face behaves the same way. Rare (two `.mtl` files of one name, the linked
  model kept); a fix checks the material names against the `.mtl` that is packed.
- open (found at 4.18's review) — hand auto-split: a split glove beside an authored glove
  of the same hand may not merge. The split prunes the bones no vertex of a glove uses, so
  a split `sk_hand_l` can lose its parent `sk_forearm_l` where an authored glove keeps it,
  and `fmdl`'s merge reports `skl_merge_conflict`, leaving the gloves out (seen with the
  tracer's glove beside the lead's fixture, whose bones are all roots; unmeasured on a real
  full-body model). A player holding both is unlikely; revisit if one appears (the fix
  would be the split keeping a used bone's ancestors, a `model_convert` change).
- open (found at 4.18's review) — hand auto-split: a face model whose hand-weighted
  vertices sit in no face gives `model_hand_split` an empty `gloves` value and an empty
  gloves package. No real file is known to reach it.

- open (found at 4.26c's review) — when an all-or-none install's undo cannot move an old
  CPK back from `.cpk.old` (`deploy.rs` `undo`), the failure is only logged: `download/`
  then lacks a CPK its list names, so the game loads none of the folder, and the member
  sees only the `old_cpk_locked` or `deploy_target_unwritable` that started the undo. The
  move back renames a file the run itself just moved, so nothing real is known to fail it;
  the plan names no finding for it. Revisit if a member meets it.

- open (found at 4.26b's review) — a multi-CPK run promotes its CPKs to `output/` one
  rename at a time, so a rename failing part-way leaves `output/` with some new CPKs and
  some of the previous run's. The plan settles all-or-none for the installation only
  (`spec/team_compiler/pipeline.md` "Deploy CPKs"); the output folder is the maintainers' build folder, and the
  next run rewrites every CPK. Revisit if a maintainer meets it.

- open — the `livecpk/` replacement is not atomic (4.23a): the previous tree is removed before
  the staged one is renamed in, so a copy that fails partway (the output folder on another
  drive) or a removal that fails partway (a file the runtime holds open, unverified for FoxDen)
  leaves `livecpk/` partial or empty, reported as `output_commit_failed`. A swap through a
  sibling folder would narrow it; decide with the first in-game sideload test.
- open — the compiler reports only two of `kit_config::validate`'s findings (the two a
  version's encoding clamps, as `kit_config_version_clamped`, step 4.9a). The maintainer's
  rulings (2026-10-10): the three "requires model 144 or 160" warnings are reported as one
  Warning, `kit_config_option_ignored` (step 4.y-kitwarn); the two Infos
  (`kit_shirt_model_unknown`, `kit_unknown_sleeve_value`) stay unreported (step 4.y-ingame2
  (e): the game draws both values, no crash; DECISIONS 2026-10-10);
  `kit_collar_zero` (the lib's one Error; `messages.md` says `kit_config_invalid` covers a
  config that "fails to validate", which the deep pass does not do) waits for a collar
  census: before a kit is dropped for a zero collar, count how many real configs carry one
  (the AET exports' `Kit Configs/` and the installs' CPKs), eventually.

- open (4.y-fix11's review, 2026-10-10) — read in the Fox-to-pre-Fox direction,
  `KIT_LAYOUT_REMAP` puts two right-sock stripes (pre-Fox 2008-2040 and 1656-1688)
  exactly 6.00 units off their range's centre, TC-KIT-19's tolerance: the test passes
  at its edge, and one texel more would fail it. Nothing in game shows it (the
  maintainer's PES 21 view of design A sits as drawn, 4.y-ingame2). Check the right
  sock's column of the table against the models at the design-health pass before
  widening the tolerance.

- open — the headless egui test harness (a frame with AccessKit on, a node by label, a click as
  press and release frames) exists twice, in `studio_core/src/shell/mod.rs` and
  `team_compiler/src/view/mod.rs` (3.y design sweep). The next tool view in Phase 8 would be
  the third copy: extract it then into `studio_core` behind a test-support feature, rather
  than a third copy.
- open — for Phase 8's settings menu, the first code that saves `settings.toml`: the `[common]`
  table is read into `CommonSettings`, so a key it does not know (a newer version's) is lost on
  save, while a tool's table keeps unknown keys (`core/gui.md`). Settle whether `[common]` keeps
  them too before that save path lands (review S2.1).
- open — the deep pass reads everything `compile` reads again (4.7): each checked file is
  read once by the pass and once by its task, and a solid `.7z` is decompressed twice (its
  check, then its tasks; three times before 4.7f for an export holding a metadata file).
  For a folder the second read comes from the system's file cache; for a `.7z` it is a whole
  extra decompression per export, about 2 s for a 0.6 to 1 GB export (4.7f's timing): about
  2 s of a 5.2 to 6.8 s compile. The buffer is not kept from the check to the tasks because
  planning needs every export validated first, and holding every `.7z` until then is the
  residency the budget forbids (`spec/libs/pipeline.md` "What a solid `.7z` is charged"). The
  maintainer's answer (2026-10-10): a small archive is kept, step 4.y-7z, done the same
  day: the `.7z` half of this issue is closed; the folder half (the file cache's second
  read) stands.
- open — u16 face indices cap a reassembled split mesh (found at 2.20f review): `fmdl::Mesh`
  and the IR (`spec/model_conversion/ir.md` "IR struct") store faces as `[u16; 3]`, so `fmdl::ops::split::decode`
  refuses (loud `VertexMismatch`) an add-on file whose components together reference more
  than 65536 vertices, and vertex-limit splitting of an IR mesh can only move loose vertices.
  The 2.20h conversion census found 114 real files over it. Since 2.20h such a group stays
  split rather than erroring (`conversion.md` split rules), so nothing refuses them now. The
  face type is still Phase 7's decision (glTF brings u32 indices).
- open — texture names and case on Fox (found at 4.4b2): stems now compare case-folded when a
  player's sources share one, but `processing/model.rs` still points a model's texture path at the
  player's folder only when the referenced name matches a stem exactly (since 4.3), so a model
  naming `Shirt.dds` beside `shirt.dds` keeps its original directory; the written `.ftex` keeps
  one source's spelling while each model keeps its own. Whether the game's CPK lookup is
  case-insensitive is unmeasured; measure it (or fold both sides) before 4.20 opens every export.
  Also: per-stem conflict decisions are independent, so with two conflicts in one folder a
  package can be dropped over a stem whose winner is a package already dropped for another stem
  (rare; needs two differing stems across three packages).
- open — `model_convert` converge questions (2.20): (1) Fox decal shaders (`translucent`,
  `3ddc`, `eyeocclusion`) infer `Shaded` *exact* through the `3ddf` rule, so the highneck
  fixture converts to an opaque `Basic_C`, where the 19to16 converter wrote `Overlay` with alpha
  blending; the format plan deliberately gives decals no family — decide whether the rule should
  at least mark them approximate. (2) Hand split: a face inside both hands' selections goes to
  both gloves; unused materials/textures are not pruned from the split parts. (3) `retarget`
  returns `ConvertError::Validation` after mutating the IR (no rollback). (4) `.model` tangent `w`
  is 1.0 on import (plan bullet); the bitangent-derived handedness is untested in game.
  (5) A `Metal` material without an `Environment` texture exports `Basic_CNSR` with no
  `EnvironmentMap` sampler; the format plan assigns the template-cubemap fallback to the
  compiler's texture step (Phase 4), which must add the sampler, not just the file. (6) Konami
  FMDLs carry a 64-byte-per-bone `bone_matrices` block the IR does not; the add-on writes it
  empty and its files work in game, so the export drops it with a finding; what the block holds
  and whether it is derivable from `Bone.matrix` is unmeasured.
- open — `pes_savefile` the kit-slot rows: the ten-slot kit block is measured on 18 (+0x1C),
  19 (+0x20) and 21 (+0x30), with what Strip > Add writes (`spec/pes_savefile/model.md` "Kit
  slots and the strip table"); the tables carry `KitSlot*` rows for PES 17 alone. Add the rows
  for the other versions when the Save editor needs kit bindings. (The PES 21 team colours,
  this issue's other half, were measured in Edit mode on 2026-10-13 at the tables' bits.)
- open — FoxDen's PES 2021 gloves trampoline discards `GloveList.bin` (step 4.0, runs 4-7):
  `build_botch_21` in `Tools_4cc/FoxDen/scripts/01_patches.lua` (and the patched exe it
  reproduces) loads the gloves id from `[rsi+0x2C]` for outfield players and goalkeepers,
  overwriting the value the original code chose in `[rsp+0x70]`, which for a player whose save
  appearance id is -1 is his `GloveList.bin` row (the stock exe showed it; the patched exe showed
  bare hands). Request for FoxDen's maintainer: keep the original value when the player has no
  save appearance record, for outfield players too (p1 routes them through the goalkeeper path),
  then an in-game retest with a `GloveList.bin` row for an outfield and a goalkeeper player.
  The Compiler's gloves output on Fox depends on it. Probably moot since 8.36: no
  `GloveList.bin` row is written, and the patch writes the record's gloves id, which
  `[rsi+0x2C]` probably holds (not checked); 8.36d's in-game check settles it. On 2026-12-05 it showed
  the patched gloves on PES 2021, with the cup install's exe (not the stock one, whose copies lie beside it; whether it is
  `build_botch_21` itself was not checked), so the Compiler's gloves reach the game through the patch.
- open — `pes_savefile::ops::fpc::is_fpc_player` finds no FPC player in a real cup save (step
  4.0 survey of the 2023 Winter Cup save): FPC teams there give each player a blank boots and
  gloves id of his own (`/a/`: 126/126 ... 148/148) rather than 55/11, which its doc comment
  already calls indistinguishable. The Save editor cannot use it to tell FPC teams apart; a hide
  strip (long sleeves, tucked, short socks) plus boots no other player wears marked them in the
  survey (`.tmp/phase_04/4_0/apptest`, `fpc` subcommand). Settle with the FPC toggle, built with the
  Save editor's view in Phase 8 (DECISIONS 2026-10-15 "the session wiring only the view
  drives").
- **Texport write is unverified in-game** (2.17h): `Texport::new` synthesizes 18-21 files from
  measured templates and `to_bytes` rewrites read files; both round-trip byte-identical, but no
  generated file has been imported by the game yet (`plans/pes_savefile/verification.md` "Texport write": manual,
  per version; a `new` file and an edited round-tripped one). PES 15/16/20 texports have no
  fixture at all (offsets/key index are the reference's; PES 20's size is derived).
- open — FoxDen's LiveCPK gaps that sideload mode depends on (forwarded by the maintainer to
  FoxDen's maintainer, 2026-10-03; source `Tools_4cc/FoxDen/src/livecpk.c`, `patterns.c`):
  (1) the call sites are found on PES 2018 only, 2019 and 2021 still to locate; (2) PES 2020 is
  not recognised (proxy only); (3) a served path is limited to about 99 characters (redirect plus
  name in the read request's 0x80-byte field; a face texture's folder alone is 59), longer names
  silently fall back to the CPK; (4) only boot-time shader loads are verified in game, model,
  texture and kit-bin loads under `livecpk\` are not (Sider's buffered-copy and CPK-size hooks
  were not ported). Phase 4's sideload acceptance waits on them; recheck FoxDen when itemizing.
  FoxDen session 3 (2026-10-14, PES 2019 on the stock 1.6.0.0 exe, scratch
  `.tmp/release_0_0_2/foxden/plan.md`): (5) FoxDen's own build runs proxy-only on every PES 2019 exe here:
  `host_is_game()` wants a static `dinput8.dll` import, which neither exe has, on disk or in
  the running image (the game loads DirectInput at run time); (6) with that check relaxed
  (test copy), the game dies right after the livecpk Lua state is created, on the stock exe as
  on the patched one: `lua_tolstring` resolves to a misaligned address (RVA 0x4bbba5f, the
  pattern's second pass), most likely mid-function. FoxDen session 4 (2026-10-20, its new
  version on the same stock exe, scratch `.tmp/release_0_0_2/foxden/plan.md`): (5) and (6) are fixed (the
  host check reads the version resource; `lua_tolstring` resolves aligned), the game runs
  with every script loaded, and the kit-swapper script works on a Studio CPK: kit 1 in Edit
  mode and kit 2 in a match each load the per-kit face package (`<id>p<K>`) or the `kitK`
  texture, falling back to `kitN` when neither exists. Not yet checked: the team as away,
  boots and gloves packages, `dummy_kit`, a `kitN/` folder set.
- open — a run that does not end cleanly leaves its staging (3.z): closing the window while
  the GUI's compile runs ends the process mid-run, and the coordinator's `Cancelled` path does
  not discard the staging either, so `output/.staging/<run>/` can be left beside the previous
  CPK (which stays intact). Fixed with cancellation (`spec/core/gui.md` "Cancellation", Phase 8): the
  window stops the run and the cancelled path calls `deploy::discard`. The same step adds the
  check between a texture task's textures (4.6's slice (c)); a test cancels a real run partway.
- open — a texture link beside a combined shared folder's texture of the same stem (4.11d):
  a player holding `hair.dds.common` and a link to a shared face whose folder holds
  `hair.dds` compiles with no finding; the shared folder's copy wins, the link is ignored,
  and `hair` is packed twice (the player's home and the team's Common output).
  `texture_stem_conflict` covers the player folder's own files alone. The plan is silent;
  the likely rule is a conflict finding, since collisions are rejected and never silently
  resolved, and it belongs with the stem namespace in `aesthetics_export` or with the
  textures task's conflicts. Rare: it needs a shared folder combined into a player who
  also links one of its stems to `Common/`.
- open (2026-10-09, 4.y-fix4) — the deep pass answers "does this link feed the player's own
  package" with an empty hand-weighted set (`deep/mod.rs` `FaceUse::of_player`), because it
  is the pass that finds the hand-weighted models, while planning and validation answer
  with the real set. For a Fox player whose gloves link combines only through his split
  hands, the linked folder's textures do not count for his `.mtl` paths there, so a
  `mtl_texture_not_found` Warning may be spurious (read, not run); nothing is dropped.
  `FaceUse::combined`'s doc comment ("Empty for a team player ...") was already untrue on
  Fox. Fix: find the hand-weighted models before the face use is built, or build the face
  use after them.
- open (2026-10-11, 5.0e review S3) — a disallowed file a lenient run keeps in a `Common/`
  subfolder no link reaches (`Common/sub/x.doc`) is reported twice on Fox:
  `common_file_disallowed` and `file_not_used` (`validation.rs`, `read_by_no_task`'s
  `!is_read_common_file` arm), where `messages.md` `file_not_used` says a file the
  structure pass already named is not reported (read, not run). Fix: skip a file the
  structure pass reported.
- open (2026-10-15, step 20.0c) — a `stat_bonus` on a stat a tier already targets at 99 gives
  an exact target no player can reach (99 is the game's top), and nothing says so: the first
  Clouds template's "Medals at giga: +2 to every stat" made every gold 101, so `check-aatf`
  placed no player in gold (a TierCount violation on every VGL26 team) instead of naming the
  rule. `aatf_rules.md` is silent. Settle with the next interpreter step: clamp a raised target
  at 99 (the bonus then means nothing for that tier), or refuse it on load where a tier's
  value plus a special's bonus passes 99 (a special's condition may never meet that tier, so
  a load rule could refuse a playable file). The same logic version change fixes the Phase 5
  converge audit's finding (`.tmp/phase_05/5_6/audit_shapes.md` row 1.7): an explicit `()` on an
  optional `Condition` or `Effects` key (`captain: ()`, `fielded_only_at: ()`, `forbid: ()`)
  reads as `None` in Rust but as present in the logic, which tests the key's presence; the
  logic's `num`/`list`/`table`/`flag` helpers already treat `()` as absent. Only a hand-written
  file reaches it.

- open 2026-10-29 — the 120 s hang guards in the Save editor's tests (`frames_until`,
  `portraits`' `served`) cost a mutation run up to 120 s per mutant that silences a worker
  (they were 2 s and 30 s before, both failing correct code under load). At the next
  `save_editor` mutation run, read those mutants' durations from its outcomes; if they add
  notable time, lower the bound to the longest a loaded machine was measured to need
- open 2026-11-02 (f1g9a) — `studio_core/src/shell/mod.rs` reached 1313 lines with the update
  check's poll and its three tests (1089 before; past the thousand already). After 0.0.1's
  cut, move the update poll and its tests beside `updater.rs`, and the shell's tests into a
  `tests.rs` of their own, as `settings_menu` has

---

## Log

The dated log is `docs/LOG.md`.
- 2026-11-05 — 0.0.2-poc1/poc2 (the maintainer's answers): a custom boots or gloves ID no folder holds
  becomes the hide ID with a Warning (`custom_model_hidden`), and Fox's missing texture is a Warning keeping
  the package. All 53 VGL26 exports run on copies first: 31 upgrades refused, 279 players. SWE-2 sidekick.
