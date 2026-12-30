# Unlimited Tool Works: AATF rules plan

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

What exists of this is in `spec/aatf_rules.md` "Unlimited Tool Works: AATF rules spec".

## The rules file

What exists of this is in `spec/aatf_rules.md` "The rules file".

## The ruleset schema

What exists of this is in `spec/aatf_rules.md` "The ruleset schema".

DBC7 ("DBC7" below) adds five things the schema cannot say (worklog 20.0d, 20.0e): a choice
between several medal counts, height systems told apart by their counts, a pool of centimetres
shared by the team, a band above a stat's target that warns rather than errs, and a cap on a
player's stats added up.

```rust
pub struct Ruleset {
    // ... every field in the spec, and:
    /// The event's page, opened by a click on its logo: an `http://` or `https://` address.
    /// `None`: the logo opens nothing.
    pub page: Option<String>,
    /// The event's logo: a PNG of at most 64 KB, base64. Written as the data block's last
    /// key, so the keys a person reads come first. `None`: the Save editor draws none.
    pub logo: Option<String>,
    /// Alternative counts for some tiers, of which the team's must equal one (DBC7: GGG,
    /// GGSS, GSSSS, SSSSSS). Empty: each tier's own `count`.
    pub medal_systems: Vec<MedalSystem>,
}

pub struct Tier {
    // ... every field in the spec, and:
    /// Points an `at_most` ability stat may sit above its target with a warning, past which it
    /// is an error (DBC7: 7 for a regular, 5 for a silver). 0: any point above is an error.
    pub stat_warning: u8,
    /// The player's `at_most` ability stats, added up over the stats the version has, are at
    /// most the sum of their targets (DBC7's regulars and silvers), an error.
    pub total_within_targets: bool,
}

pub struct Effects {
    // ... every field in the spec, and:
    /// Replaces the tier's `stat_warning` (DBC7: 5 for a Manlet regular at 175, so his
    /// warning stops short of a silver's 88). Not a `choice` option's: it raises no limit.
    pub stat_warning: Option<PerTier<u8>>,
}

pub struct MedalSystem {
    pub label: String,
    /// A tier another system names and this one does not has 0 here.
    pub counts: BTreeMap<TierId, u8>,
}

pub struct HeightSystem {
    // ... every field in the spec, and:
    /// The system holds only when the team, read under it, meets its quotas (the pool's
    /// checks included), as well as `any_player`.
    pub by_quotas: bool,
    pub extra_height: Option<ExtraHeight>,
}

/// Centimetres the whole team may add above the bracket heights (DBC7's giga system: 50,
/// no player above 210).
pub struct ExtraHeight {
    pub total: u8,
    /// No player is taller, before any allowance.
    pub max: u8,
}

pub struct Universal {
    // ... every field in the spec, and:
    /// The cup plays a game that keeps any formation (PES 2017's Whack Patch), so a starter
    /// may stand anywhere at any outfield position: the Save editor's pitch then sets his
    /// spot and his position apart. The file's logic never reads it.
    pub illegal_formations: bool,
}
```

**Illegal formations.** The stock game sets a dragged starter's position from where he is
dropped and refuses a formation that rule cannot make. A cup that plays the Whack Patch, a
PES 2017 exe that keeps any formation, lets its members field one (4cc Autumn 26, TTC7 and DBC7).
The flag tells the Save editor which pitch to give a member
(`plans/save_editor/tactics.md` "Illegal formations").

The flag sits in `universal` because it is the cup's rule for every team. It sits in the data
section, never the logic's, since the logic never reads it: the logic's hash and version
ignore it, as they ignore the logo. Left out, it is `false` (the empty value,
`spec/aatf_rules.md` "The ruleset schema"), so every file written before it loads unchanged and
keeps the game's rule. The built-in Autumn 26, TTC7 and DBC7 set it; the others leave it out.

**The illegal formation check (0.0.2).** An illegal formation is one that only a tool
outside PES can make (4ccEditor's Tactics tab, a patched exe's free drag): the game's own
screens could not have produced it. Under a ruleset without the flag, a team whose
formations hold one gets an `IllegalFormation` warning naming the preset, the formation and
what in it the game could not have made, in Live AATF and `check-aatf` alike, so a member
who edited a team in 4ccEditor-1, or brought one from a cup that allowed them, sees it
before the cup's own check does.

The test is therefore what the stock screens can produce, read from PES 2017's executable. It is
no refusal of the game's, which has none. Read where the Whack Patch differs from the exe it was
made from (`E:\PES2017\PES2017.exe.old5`, 70 bytes in 25 runs), the patch switches off two
things:

- a match-time rewrite of a formation's line counts (one keeper in the first slot, two to five
  defenders, one to six midfielders, one to five forwards: positions outside them are changed,
  in slot order);
- the drag's re-pick of a dropped starter's position.

It switches off no comparison of a starter's spot with his position's area: the one area test
in the exe refuses a drop in one group of screens and is left as it was.

Its main clause is the drop rule's: every starter's position is one the game's drop offers at
his spot, since the stock screens never leave a starter otherwise (the maintainer, 2026-11-12,
from play). The second reading of the exe found the same: the drop and the Select Position menu
write a position the spot offers, a swap exchanges whole spot-and-position pairs, and nothing
else moves a starter. So the earlier objection, that a later drag never moves an earlier starter
back, names nothing that needs moving.

The test, per preset and per formation set, over the eleven slots:

1. The first slot is the keeper, at x 52, y 3.
2. Every other spot lies in the movable range, y 4 to 47 and x 5 to 99.
3. Every other position is one the spot offers: its band's default (CB to y 15, CMF from 16 to
   34, SS from 35) or the one other position whose area in the drop rule's first table holds
   the spot.
4. Each of LB, RB, LMF, RMF, LWF and RWF stands at most once in the set, as the drop offers a
   wide position only while no other starter of the set holds it.

No overall enters it (the drag picks between a spot's two positions by rating, the menu gives
either).

A fifth clause counts the lines, per set: two to five defenders (CB, LB, RB), one to six
midfielders (DMF, CMF, LMF, RMF, AMF), one to five forwards (LWF, RWF, SS, CF). The stock screen
refuses a drop that would leave a line outside them, showing a no-entry sign on the held starter
(the maintainer's looks, 2026-11-12, PES 2017's stock screen, both limits of each line; the
second reading had inferred, wrongly, that nothing in the screens counts lines). These line
limits are the limits the match-time rewrite holds a formation to, so the game enforces one rule
in two places.

A sixth clause refuses starters too close together (the maintainer, 2026-11-12), because the
stock screen cannot put one starter on another: a drop inside a teammate's marker exchanges the
two. The distance is the one the editor's pitch already swaps at (`team_widgets`'
`swap_target`: a release inside another marker's box, 50 points wide, 57 above its centre and 20
below, a unit of x being 2.827 points and one of y 6.793). A pair could have been made in either
order of dropping, so it is refused only when each starter's spot lies in the other's box: no
more than 8 units apart across and no more than 2 up or down. (What the editor does with a
starter let go this close to a teammate is in `plans/save_editor/tactics.md`.) The keeper's
marker takes no swap and is left out.

What the game ships passes all six, as it must, being no tool's work: PES 2017's own data
holds 3,198 formations (the per-team tables `TacticsFormation.bin` and
`TacticsFormation4.bin`: 533 teams, two tactics each, three sets a tactics) and none breaks a
clause. Neither does any formation of the cup's teams in the ten PES 2017 saves of the cup
library (1,706 distinct) or, read under the same tables, the ten PES 2021 saves (1,658). The
tables' layout was established by matching: 92 teams of a PES 2018 save reproduce all nine of
their formations from it, since no PES 2017 save in the library holds a team outside the
cup's slots. Under PES 2017's tables the cup's PES 2016 and 2019 saves do hold formations
breaking clause 3, 4 or 2 (5 and 30 distinct ones, 12 teams). PES 2019's are a tool's work,
its screens holding the same rule ("Looked at in PES 2019" below). PES 2016's exe is unread
and its screens unseen, so whether a tool made its five is not known, and the check does not
run there.

Looked at in PES 2017 under the stock exe (pad and screen captures, a 4-4-2 changed in one
starter by a tool for each clause):

- **The game takes a broken formation as it is.** Team Sheet draws every starter on his stored
  spot, the LB at x 2 beyond the pitch's line, a CF among the centre-backs and a second LMF
  alike, and a save written from Edit mode holds every formation byte for byte. Only the keeper
  is drawn elsewhere: his marker stands on the keeper's spot whatever y is stored, and the
  stored y stays. So the game refuses nothing and repairs nothing by itself, and a tool-made
  formation lives on until a member moves that starter.
- **A drop repairs the starter it moves.** Picked up and released where he stood, the LB at
  x 2 is stored at x 5, the range's edge; the CF at (52, 10) becomes a CB and the second LMF a
  CMF, the positions their spots offer. The keeper cannot be picked up at all: the button
  starts a swap. These are clauses 2, 3 and 4 seen from the screen.
- **The Game Plan menu's presets pass.** Its Change Formation list holds fifteen formations,
  the game's own; a pick writes the one set on screen. Each was picked into a team and
  saved, and none breaks a clause.
- **The screen's swap box is larger than clause 6's.** A held starter shows the swap sign
  while he is up to 11 units from another across, and 3 up or down (4 on one side); he drops
  alone from 12 across or 5 up or down. The clause keeps its 8 by 2 all the same: the game's
  own formations hold pairs inside the screen's box (two DMFs 9 apart on one line), which no
  drag made, so the screen's box would warn on formations the game ships. At 8 by 2 it warns
  on none of them, and on none of the cup's.

Run under the clauses, the saves those looks kept flag each of the four changed formations
under the clause it was made to break, and none of the formations a drop repaired.

Looked at in PES 2019 the same way (the cup's install, whose exe is unread and carries the
cup's two kit patches; the same 4-4-2 and the same four changed starters), every point came
out as in PES 2017:

- a broken formation is drawn and saved as stored, the keeper alone drawn on his own spot;
- a drop repairs the starter it moves, to the same values: the LB to x 5, the CF at (52, 10)
  to a CB, the second LMF to a CMF, and the keeper cannot be picked up;
- the movable range is x 5 to 99 and y 4 to 47, each of its four edges reached with a starter
  pushed against it;
- the Change Formation list is PES 2017's, all fifteen formations spot for spot;
- a drop is refused with the no-entry sign for a sixth defender, for a drop leaving one
  defender, for a sixth forward, for one leaving no forward and for one leaving no midfielder
  (a seventh midfielder could not be reached from the 4-4-2);
- the swap sign shows up to 11 units across and 4 or 5 up or down, and a starter dropped 12
  across or 5 up from another is stored there.

Every set the game wrote during those looks (the fifteen presets, the three repairs, the
drops near the areas' edges, the range's and a swap box's) passes the six clauses under
PES 2017's tables, and so do the 484 distinct formations of the game's own teams in the
cup library's PES 2019 saves. So PES 2019 is read with the same tables and the same six
clauses. One thing differs, and the check does not depend on it: PES 2019's Team Sheet and
its Change Formation write all three sets of the preset alike, where PES 2017 writes the one
set on screen.

**What is checked and what the warning says.** Only the sets a preset fields are read
(`TacticsPreset::fielded_formations`: Kick-off alone, or all three under Fluid formation): the
game never plays the others, and the fielded positions check reads the same sets. Each fielded
set that breaks a clause gives one warning on the team, so a team has nine at most. The warning
carries the preset, the set and every break found in it, a break being one of:

| Break | Clause | Carries |
|---|---|---|
| the keeper off his spot | 1 | nothing |
| a starter outside the movable range | 2 | his formation slot |
| a position the spot does not offer | 3 | his formation slot |
| a wide position twice | 4 | the position and the slots holding it |
| a line outside its limits | 5 | the line and its count |
| two starters on each other | 6 | the two slots |

A starter outside the movable range breaks clause 2 alone: the screens could not have stored
his spot at all, so clause 3 would only say the same thing twice. Its text names the preset and the set, then
each break in a clause's words, clause by clause, the starters by name and position: `Preset 1,
Kick-off: illegal formation. The goalkeeper is not on the keeper's spot; SMITH (LB) is outside
the area a starter can be moved in; JONES (CF) holds a position the game does not give at his
spot; LMF is held twice (BROWN, WHITE); 6 defenders, where the game keeps 2 to 5; GREEN and
BLACK stand on each other` (the words of each break as here; a set breaking one clause holds
that one alone; a wide position held by more than two is `held 3 times`; a formation slot with
no starter reads `Slot 5`). The warning carries the eleven starters' names and positions as
the host read them, since the words are made where no roster is at hand.

The rule itself is `pes_savefile`'s, as the roster order's is (`Formation::illegal_breaks`, the
breaks of one set), since it is the game's rule about a stored formation and the Save editor's
pitch may come to ask the same question; the host calls it per fielded set, before the script
runs, and turns each set's breaks into one `ViolationKind::IllegalFormation { preset, formation,
breaks }` of warning severity.

The check is the `libs/aatf` host's, in Rust beside the checks the host runs around the file's
logic, never in the logic: the rule is the game's, the same for every cup, and in the logic it
would copy the game's tables into every file and take a logic version. The ruleset's flag only
turns it off. The tables it reads live in `team_widgets` today (the drop rule's, taken from PES
2016), which `libs/aatf` cannot depend on, so they move to `pes_savefile` for both.

The check runs on PES 2017, where it was read from the executable and confirmed in game, and
on PES 2019, where the cup plays next: its executable is unread, but its screens were seen to
hold the same rule on every point looked at, and what the game itself wrote there passes. A
save of another version gets none, rather than a rule guessed for it: PES 2021's saves in the
cup library pass under the same tables, but its screens are unseen, and PES 2015's pair on G:
could not be read (its patch is a memory dump with detours outside the image, and no clean
exe of its build is there).

**Medal systems.** A tier a medal system names has no `count` and no `counts_as`, and no tier
`counts_as` it; the tier that is the rest of the squad takes what the team's system leaves.

The team's system is the first whose counts equal the team's counts of the named tiers (a tier a
system leaves out counting 0 in it, so a system with no counts is "no medal players"). When
none does, the team gets one `MedalSystem` violation, and the rest of the squad is what the
team's named-tier players leave, so a wrong medal count is reported once, not again as the
regulars' `TierCount`.

We do not give each tier a list of allowed counts instead: DBC7's systems tie the counts
together (two golds go with two silvers, never with four), which lists per tier cannot say.

**Height systems by quotas.** "How a player is read" step 1 becomes: the first system whose
`any_player` holds and, with `by_quotas`, under which the team's quota and pool checks (step
4's part for heights) find nothing, every player read under that system (step 2). Reading the
team under each candidate is what lets an allowance or a tier that a special gives under one
system count toward that system's quotas.

DBC7's organizer and its editor tell the systems apart by how many players stand at each
height. No condition on one player says that: a giga team can hold a 195 cm player, so "any
player at 195" would misread it as the Height bracket.

**A team no quota system takes.** The last system takes every other team (DBC7's
GigaHeight), so step 1 never picks it: a team that meets none of the systems before it is read
under the system nearest its total height.

A system's baseline is its quotas times their brackets' heights, summed (DBC7: Height 4230,
Manlet 4160, Universal 4255). A system with a pool spans its baseline to the baseline plus the
pool (GigaHeight 4145 to 4195), and a total inside the span is 0 cm from it. A bracket stands in
a baseline at its height, an `exactly` bracket with several heights at the lowest, an `up_to`
bracket at its top (no built-in ruleset has either).

Every system within 15 cm of the team's total is a candidate. That total takes each height
read less its allowance, with the team read under that candidate, since an allowance can depend
on the system; a player with no tier is read at no allowance.

The team is read under the candidate whose check reports the fewest errors, every error of the
team counted, its players' included, warnings not. Ties go to the nearer, then to the file's
order. With no candidate, the team is read under the last system. A green team is unaffected:
under the last system it has no error, and every other candidate, being a quota system it does
not meet, has at least one.

15 cm is a constant, not a ruleset field. It decides only which errors a team that already
fails is shown, never whether a team passes, and only a ruleset with several quota systems
reaches it; DBC7's organizer set it as about three players a bracket off.

We do not read such a team under the last system alone. DBC6's /cookie☆/, one 180 where
Manlet wants a 185 (total 4155), met GigaHeight's quotas and pool, so its Manlets' +5 bonus
showed as six Stat total errors where the organizer looks for the one team-wide height issue;
read under Manlet, it gets "Tall 9 of 10" and "Mid 8 of 7".

Nor do we read it under the fewest errors alone: a team far from every quota system would be
read under whichever its errors happen to favour. The 15 cm keep the choice among the systems
the team's heights could have meant.

**The pool.** Under a system with `extra_height`, the quota brackets are filled tallest first.
Players are taken by height less allowance, highest first, each into the tallest quota bracket
with room whose height is at most his, and the centimetres he stands above that height are drawn
from the pool. The findings:

- A player above `max`, or below every quota bracket's height, is a `Height` violation and takes
  no bracket, as a height no bracket takes does under any system.
- The pool overdrawn is one `ExtraHeight { used, total }` on the team.
- A bracket left short or overfilled is `BracketQuota`, as elsewhere.

Tallest first draws no more than any other order that fills the quotas (what is drawn is the
players' heights less the quotas' heights, the same for every such order); the order decides
only whether the quotas fill.

A condition naming a bracket still sees the bracket the player's own height takes (none,
between two heights): the assignment is the team's, made after every player is read, and DBC7
names no bracket in a condition.

We do not make the pool a custom check: a custom check runs after every player is read, so a
team whose giga players stand between bracket heights would already have failed the built-in
height checks, and the Manlet system's stat bonus needs the system that the pool decides.

**Recognition before choices.** "How a player is read" step 2 compares the player's rating
with the tier's expected rating *before* its choices are resolved: an option only raises a
target, so a player who rates the tier without it is that tier. Read after them, DBC7's optional
Manlet bonus would make a silver at 92 (taking 4 of the 5) fall to regular, since the option,
used, raises his expected rating to 93. Three Manlet teams of the maintainer's PES 2017 save
carry such a silver, and VGL25's optional manlet bonus had the same gap with no cup save to show
it. A mandatory effect still moves the threshold, as the Green silver giant's does.

New violation kinds: `MedalSystem { systems: Vec<String> }` (the team; every system's label, so
the message lists the counts the team may have),
`ExtraHeight { used: u16, total: u16 }` and `StatTotal { slot, total: u16, limit: u16 }`.

**A team's check says which systems it was read under.** `Rules::check_team` returns the
team's violations with the medal system its counts matched and the height system it was read
under, the one step 1 or "A team no quota system takes" chose:

```rust
/// One team's check: what is off, and the systems the team was read under.
pub struct TeamCheck {
    /// What is off, in the order `Rules::check_team` gives.
    pub violations: Vec<Violation>,
    /// The medal system the team's medal counts match, by its label; `None` when the
    /// ruleset has no medal systems or the team matches none (a `MedalSystem` violation).
    pub medal_system: Option<String>,
    /// The height system the team was read under; `None` when the ruleset has no height
    /// systems or no system's `any_player` holds.
    pub height_system: Option<SystemId>,
}
```

The violations alone named a system only when something was off (a `BracketQuota`, a
`NearestSystem`), so a green team's system could not be told. Multi-team AATF counts the teams
under each system from these fields (`save_editor/aatf.md` "Multi-team AATF counts the teams under
each system").

The logic's `check_team` returns them as `#{ violations, medal_system, height_system }` (a
system's label or id, `()` for none). A rules file carrying logic from before the systems were
reported returns a list alone, which names no system, so such a file keeps loading and checking.

The tier helpers that read a player under his team's height system (`tier_values`,
`card_limits`, `player_tier`, `apply_tier`) read the system this choice makes, never step 1's
alone: a Manlet team read under Manlet gets its players' +5, and a quick action under another
system would set targets the check then flags.

**The height findings name their players.** A height row that says only what is off leaves the
organizer to work out who: DBC7's organizer, checking DBC6's height teams, could not tell which
players stood in a bracket or where GigaHeight's extra height went.

`BracketQuota` gains `players: Vec<(u8, u8)>`, each player counted in the bracket as his roster
slot and the height read (his own less his allowance); under a pool, the players its slots took.
Under a pool, a player for whom no quota bracket he reaches has room counts toward the tallest
of them, past its quota, and still draws nothing. So seven 175s for the Manlet bracket's six
slots are a `BracketQuota` of 7 for 6 listing all seven, since any of them is the one left, where
before only the bracket left short (a Mid at 9 of 10) said anything.

`ExtraHeight` gains `draws: Vec<(u8, BracketId, u8)>`, each player standing above his slot: his
roster slot, the slot's bracket and the centimetres drawn. Players read at one height are placed
from the last roster slot up, which decides only who is named in which bracket, never a count or
the draw.

And when a team is read under the last system ("A team no quota system takes") and its height
checks find something there, one `NearestSystem { system: SystemId, off:
Vec<(BracketId, u8, u8)> }` warning on the team names two things:

- the quota system nearest its total height, in centimetres as that choice measures (ties in
  the file's order; a system whose `any_player` fails is no candidate);
- that system's brackets off their quotas, with count and quota.

DBC6's team 868, read as GigaHeight with two of its brackets off at 4185 cm, is pointed at
Manlet (25 cm away), not Height (45). Counting players short instead named Manlet for teams
whose six Giants stood at 194, plainly Height teams.

`NearestSystem` is a warning, not a suggestion, because suggestions are drawn only on request
and `check-aatf` prints none, while this one is needed exactly when the team fails. It is not an
error, since the height errors above it already fail the team.

All three are the logic's (`height_findings`, `team_checks`), so they land before logic version
1 is frozen.

**The stat band.** A `Stat` violation carries a severity: a warning while the stat is at most
`stat_warning` above its target, an error past it, so a regular's 84 against 77 is one warning
and his 85 one error.

The band is the tier's, or the last `stat_warning` effect's. It applies to `at_most` ability
stats only (a target that must be met exactly has no band), and recognition does not see it (a
regular's 84 still rates under a silver's 88). We do not give the band to `at_most`'s list, per
stat: DBC7's band differs by tier and by the Manlet bonus, not by stat.

The stat total compares the player's values with his targets after every effect and chosen
option, so a Manlet regular who takes the bonus is held to an all-82 sum.

New load-time rules:

- a medal system's label is not empty, it names existing tiers, and those tiers have no `count`
  and no `counts_as` and no tier `counts_as` them;
- every system's counts plus the fixed counts fit the squad of 23, and equal it when no tier is
  the rest of the squad;
- every height system but the last has a non-empty `any_player` or `by_quotas` with quotas (with
  none, no quota fails); the last has neither (else a team could fall through every system);
- a system with `extra_height` gives quotas only to `exactly` brackets of one height, and its
  quotas add up to 23.

**The event's logo and page.** A cup other than 4cc runs its event on its own file, and its
members should see their event's mark. `logo` and `page` sit in the data section, never in the
logic section, so the logic's hash and version ignore them. Both are optional.

Loading refuses, each with its key path, as any other key's error:

- a `logo` that is not base64, does not start with the PNG signature or decodes to more than
  64 KB;
- a `page` that is not an `http://` or `https://` address.

The Ruleset editor writes only valid ones, so only a hand-edited file meets the refusal, and a
logo dropped in silence would leave its organizer wondering why it never shows.

`libs/aatf` checks the bytes (the workspace's `base64`) but never decodes the picture: the hosts
that draw it decode it (`image`, a workspace dependency through `dds_convert`). Each embedded
ruleset carries its event's logo and page (the event's wiki page, and the logo it shows).

## Embedded rulesets

What exists of this is in `spec/aatf_rules.md` "Embedded rulesets".

## DBC7

A built-in ruleset in `rulesets/dbc7.rhai` (`spec/aatf_rules.md` "Embedded rulesets"), for
Divegrass Before Christmas 7 (PES 2017, exports due 2026-11-18).

Its source of truth is the wiki page
`https://implyingrigged.info/wiki/Divegrass_Before_Christmas_7:_Melty_Under_The_Christmas_Tree`,
"Tactical export Rules" (read through a browser, since a plain fetch gets HTTP 403; unchanged
between 2026-10-19 and 2026-10-20). How its rules are checked is in the organizer's fork of the
official editor, DBC7-Editor (`RockAnon/DBC7-Editor`, `aatf.cpp` at `ee73917`), a reference where
the two differ.

| Feature | DBC7 |
|---|---|
| Tiers | gold 99 and silver 88 by the medal systems GGG, GGSS, GSSSS, SSSSSS (`medal_systems`); regular 77, the rest; no per-stat targets; every ability stat at most its target, a regular's up to 7 above it and a silver's up to 5 with a warning (`stat_warning`), and a regular's or silver's ability stats adding up to at most their targets' sum (`total_within_targets`) |
| Tier recognition | rating alone (the official rating stats) |
| Heights | four brackets of one height each (175, 180, 185, 195); three systems `by_quotas` in the organizer's order, Height (6, 6, 5, 6 from 195 down), Manlet (0, 10, 7, 6) and Universal (0, 23, 0, 0), then GigaHeight (0, 7, 10, 6 with `extra_height` 50, at most 210) for every other team; a player counts in the bracket of his own height alone (a 180 is a Mid, never a Tall), so a team with a player shorter than its slot fits no quota system and is read as "A team no quota system takes" says (DBC6's /cookie☆/ as Manlet, 893 and 897 as Height); a registered goalkeeper at 189 counts as 185 (`height_allowance: 4`) in every system, after the pool under GigaHeight, as the page says |
| Specials | the GK allowance; a goalkeeper at 189 holds at most one A position (`max_a_positions: 1`, an error; that it is the registered one is the registered-position warning's); under Manlet, players at 175 may take +5 on every stat, regulars and silvers (the page's "silvers can also be buffed"; a gold is at 99 already), a one-option `choice` since the page allows the bonus rather than requiring it, and a Manlet regular's band narrowed to 5 (`stat_warning`), so his warning stops short of a silver's 88; the registered position not rated A, a warning (a `forbid` special over the 13 positions) |
| Cards, positions, form, weak foot, injury resistance | none: "No tactical export rules for anything else … go crazy". Non-free cards 48 (the 41 skills of the version with the most, and 7 COM styles), 13 A positions, B ratings allowed, form, injury resistance and weak foot at most the game's maxima |
| Universal | none of the official file's checks; `max_skill_cards` 41, so no cap |

The page and the fork differ on seven points; the organizer chose one side for each
(2026-10-21), and the data block follows the choice:

- The fork's warning band is kept: a stat above its target by up to 7 (a regular) or 5 (a
  silver, a Manlet regular) is a warning, past that an error, where the page's "Non-Medals are
  77 rated, Silvers are 88 rated" reads as a cap. The organizer adds what the fork lacks: a
  regular's or a silver's ability stats, added up, may not exceed the sum of their targets (an
  all-77 or all-88 player's), an error, so the band trades a few points between stats and never
  raises a player overall.

  The sum runs over every ability stat the version has, a goalkeeping stat of an outfielder
  included, against each stat's own target, a Manlet bonus taken included. So a Manlet regular
  who takes the +5 is held to an all-82 player's sum, not an all-77 one, which would leave his
  bonus nothing but points to trade, and no list of the stats that matter per role is needed.
- The registered position not rated A, which the fork errs on, is a warning: the page leaves
  it free, and the organizer wants the member alerted.
- A 189 cm goalkeeper with a second A position, which the page leaves free, is an error as in
  the fork: a team of registered goalkeepers at 189 would otherwise reach a full squad of
  "185s" and play its other positions through A ratings.
- What the page leaves free and the fork errs on stays free: an age outside 15 to 50, a weight
  outside the official range, no captain, no registered goalkeeper.

No card is capped: the game does not hold a player to ten skill cards in play (the organizer's
finding of 2026-10-21; the fork checks no card count either), so the block caps neither skill
cards nor non-free cards below every card the game has.

Where the data still reads differently from the fork:

- The fork assigns GigaHeight's brackets in roster order and puts a player with no room left
  in the lowest bracket his height reaches, past its quota, drawing for him too.
- The pool places no one past a quota, and counts such a player toward the tallest bracket he
  reaches without drawing for him.

On a team that fills the quotas the two place the same counts and draw the same total. On one
that cannot (a stripped save's 23 placeholders at 180) both report the overfilled bracket and
the short one, but only the fork also reports the draw of the players it overfilled.

## Coverage of the DBC7 rules

Each rule of the page's "Tactical export Rules", with the fork's `aatf_single` for how it is
checked:

| Rule (page; fork) | Schema |
|---|---|
| Height bracket: 6x 195, 6x 185, 5x 180, 6x 175 (`usingGreen`, counts equal) | `Heights::brackets` of one exact height each; a `HeightSystem` with `by_quotas` and `quotas` |
| Manlet bracket: 10x 185, 7x 180, 6x 175 (`usingRed`) | the same, the second system |
| Universal: 23x 185 (`usingCommie`) | the same, the third system |
| GigaHeight: 7x 185, 10x 180, 6x 175 and 50 cm to add to any player, at most 210 (`usingGiga`, every other team) | the last system, `quotas` and `extra_height` |
| The two-210 variant: 2x 210, 5x 185, 10x 180, 6x 175 | GigaHeight: two 185s raised 25 each |
| Manlet: stats for 175 cm players increased by 5, silvers too (`silverManletBonus`, gold 0) | a special: `when: #{ systems: ["manlet"], height_max: 175 }`, `choice: [#{ stat_bonus: … }]`, 5 for regular and silver |
| 185 cm goalkeepers may be 189, after GigaHeight's 50 cm (`heightTallGK`, a GK at 189 counted as 185 with no pool drawn) | a special: a registered GK at 189 gets `height_allowance: 4` |
| Non-medals 77, silvers 88, golds 99 (the rating's thresholds, each stat at most the target) | `Tier::rate`; recognition by rating; `StatRules::at_most` holding every ability stat |
| The organizer's choices (2026-10-21): a stat up to 7 above a regular's target or 5 above a silver's or a Manlet regular's is a warning (the fork's `warningRateBonus`) | `Tier::stat_warning`; a special's `stat_warning` for the Manlet regular |
| A regular's or silver's stats added up at most an all-77 or all-88 player's (the organizer's; the fork has none) | `Tier::total_within_targets` |
| The registered position rated A, a warning (the fork's error) | a special: `forbid` with `severity: "warning"`, over `any` of 13 positions each `not` `rated_a_at` itself |
| A goalkeeper at 189 has no second A position (`heightTallGK` with `countA > 1`) | a special: `max_a_positions: 1` |
| Medal systems GGG, GGSS, GSSSS, SSSSSS (the four count pairs) | `Ruleset::medal_systems` |
| No rule for anything else (cards, footing, formations) | tiers at the game's maxima, `universal` off, no card cap (the game holds none in play) |

No row is a custom check: the five new fields are the gaps, each one a form ("The editor" in
`plans/ruleset_editor.md`).

## VTL12 Friendlies

A built-in ruleset in `rulesets/vtl12f.rhai` (`spec/aatf_rules.md` "Embedded rulesets") for
/vt/ League 12 Friendlies, named `/vt/ League 12 Friendlies`. The cup is played on PES 2021: its
exports are due 2027-01-17 at 23:59 UTC, and its matches run from 22 to 24 January. The ruleset
joins the dropdown as VTL's latest, before `/vt/ League 11`. VTL10 leaves the list and stays in
`rulesets/` as a test ruleset with its fixtures, as the spec's rule for a new edition says.

Its rules are the wiki's, which wins over every other source:

- the league's rules page (`/vt/ League Rules`, "Section 3: Squad") gives the stat rules, as
  the Friendlies page says ("stat rules only, rest is below");
- the Friendlies page (`/vt/ League 12 Friendlies`) changes one of them: a player may hold 15
  player skills in total, where the rules page allows 11.

The rest of the Friendlies page (conditions, difficulty, weather, the preset used, substitutions,
penalties) is how the matches are played, which no check of a save reads.

VTLEditor's update for the cup (`VTL7/stats.h` and `aatf.cpp` at `387bd8b`, its two commits
after VTL11's `ab5f0e2`) is a reference, not a source. The wiki, VTLEditor and `vtl11.rhai` are
compared before the data block is written, and the comparison becomes a "Coverage" table below
this section, as DBC7's has. Each row gives a rule, how VTLEditor checks it, and the schema
field, custom check or new field that says it. Where VTLEditor reads a rule differently from the
wiki, the ruleset follows the wiki and the row names the difference. Where the wiki says nothing
and VTLEditor checks, the check stays: the Friendlies page links the cup's own editor, most likely
a build of VTLEditor (its update for the cup matches the page rule for rule), so a team the
ruleset passes and that editor fails would still be sent back to its member. The cup's organizer
chose the editor's side on the four checks where it held a team to more than the pages said:
injury resistance 1, weak foot exactly 4/4, a minimum of three cards that counts no trick card,
and a medal's name carrying his colour code. The rules page has stated the first of them since,
and not yet the other three.

It is verified as DBC7's is:

- **Parity.** The data block against VTLEditor's checker at `387bd8b`, built headless, on PES
  2021 saves, every team; each difference is one the Coverage section names, or a fix. No cup
  save holds teams built for these rules yet, so the saves include some made for the check: the
  fixtures' legal team, with a few random edits to each player.
- **Fixtures.** One for each rule the ruleset adds over VTL11's.
- **Validation.** One failing file per new load-time rule.

## Tag Team Cup 7

A built-in ruleset in `rulesets/ttc7.rhai` (`spec/aatf_rules.md` "Embedded rulesets") for Tag Team Cup 7, an
invitational played on PES 2017, its exports due 2027-01-03 at 15:59 UTC. It joins the dropdown as the newest
invitational, before Divegrass Before Christmas 7, which stays.

Its source of truth is the "Ruleset" section of the wiki page `https://implyingrigged.info/wiki/Tag_Team_Cup_7`, as
read on 2026-12-27. Most of its sentences are those of the 4cc's own rules page. Where the two pages share a sentence,
the ruleset reads it as Autumn 26 does, because the 4cc's organizer has answered how those are meant
(`spec/aatf_rules.md` "The official ruleset").

The page contradicts itself on two points. Its list asks for five players at 185 cm and six at 180, and its table for
six and five. The ruleset follows the table: its total of 4224 cm is right for its own counts alone, and they are the
4cc's own Green heights.

The second is the cards of players at 175 cm or below, where it follows the table too. The list gives them "one additional card", as the
4cc's page does, and the table a skill card and a COM style, which is what the cup's organizer says is meant.

## Coverage of the Tag Team Cup 7 rules

| Rule of the page | Schema |
|---|---|
| Exactly 23 players | every ruleset's (`SQUAD_SIZE`) |
| At least one registered goalkeeper, rated A at GK, every other position C | `min_goalkeepers: 1`, `registered_position_a`, `no_b_ratings`, `gk_not_second_a`, which also refuses a goalkeeper's second A |
| An outfielder rated A at his registered position, every other position C | `registered_position_a`, `no_b_ratings` |
| One captain | `captain_required` |
| Two golds at 99, four silvers at 89, all outfielders; seventeen regulars at 77, goalkeepers among them | the tiers' `count` and `rate`; a goalkeeper tier that `counts_as` regular, since its card limit differs; a `forbid` special for a medal registered at GK |
| At most two golds and three silvers on the pitch | a custom check of the starting eleven, which a save holds once for all three presets: more than three silvers is an error. Two golds is the squad's own number |
| Attacking Prowess and Defensive Prowess may be lower, never higher | `at_most` |
| Form 8 for medals, 4 for the others | the tiers' `form`, exact |
| Injury Resistance 3, 2 and 1 | the tiers' `injury_resistance`, in `at_most` as in Autumn 26 |
| Weak foot free for medals and for players at 175 cm or below, at most 2 and 2 for the others | the tiers' `weak_foot` in `at_most`; 4 and 4 from the special for the lowest bracket |
| Non-free cards: 3 for a goalkeeper, 4, 5 and 6 for a regular, a silver and a gold | the tiers' `cards` |
| Eight trick cards free and without a limit | a `free_cards` special. `max_skill_cards` 41, so no cap: the page has no total, where the 4cc's has ten |
| A free COM style for a silver, two for a gold | the tiers' `free.com` |
| The captain's Captaincy card is free | a `free_cards` special |
| One extra A position free for an outfielder; each further one for a card, never at GK | `a_positions: 2`, the card economy, `gk_not_second_a` |
| Six players at 194 cm, six at 185, five at 180, six at 175 or below | four brackets and one system with those quotas |
| No medal at 194 cm | a `forbid` special |
| A goalkeeper of the 185 cm bracket stands at 189 | Autumn 26's two specials: 189 counts as 185, and 181 to 188 is an error |
| Players at 175 cm or below: "1 additional skill and COM card and an additional A position", weak foot 4 and 4 | a "Manlets" special with one more card and one more free COM style, where Autumn 26's has the card alone, and the A position in a special of its own, for outfielders alone |
| Regulars at 175 cm or below may have 6 more on every stat | a one-option `choice`, for goalkeepers too: on every stat or on none |
| In the first preset, every starter stands at one of his A positions | `fielded_at_a: [1]` |
| Every support setting off but "switch preset tactic" | `team_settings`: automatic substitution, offside trap, preset change, attack and defence levels, and Auto Lineup Select off |
| A player's one Playing Style counts toward no card limit | nothing to check: unlike a COM Playing Style, it is no card |

The page's "switch preset tactic" is not the automatic change of preset, which the ruleset wants off. It is the
tactics menu's option offering all three presets instead of one, and a save holds it from PES 2019 on alone
(`spec/aatf_rules.md` "VGL26"), so nothing checks it.

Auto Lineup Select stands in the game's Support Settings menu beside the others, and its "Unedited" is read as off. 4ccEditor
doesn't read it. On "By Ability" the game picks the lineup in the manager's place.

A height below 155 cm is refused too, as the page gives 155 to 174 cm as the lower heights a player may have. An age
from 15 to 50 and a weight within the official editor's limits are checked as in Autumn 26, though the page names neither.

Illegal formations are allowed, as in Autumn 26 and Divegrass Before Christmas 7, the other cups played on PES 2017. The page
doesn't say whether the cup is played on the patched game that keeps them, and we take it that it is.

Nothing in a save shows the rest of the section: whether two teams share a player's name, and how the support settings
may change after the deadline.

## Coverage of the VTL12 Friendlies rules

Each rule of the rules page's "Section 3: Squad", with the Friendlies page's one change, beside
how VTLEditor checks it (`stats.h` and `aatf.cpp` at `387bd8b`). Every stat target, height,
count, card list and A-position allowance below is the same in both. No row needs a new field.

| Rule (page; VTLEditor) | Schema |
|---|---|
| Exactly two goalkeepers, registered at GK and rated A there, every other position C (`numGK`; "GKs may not have any second A positions") | `min_goalkeepers: 2` and VTL11's custom check for more than two; for their A positions, the fields of the next two rows |
| An outfielder rated A at his registered position, every other position C by default, no B rating (`regPosToPlayPosMap`; "No B positions allowed") | `registered_position_a`, `no_b_ratings` |
| No player has GK as an extra position ("Has GK as second A position") | `gk_not_second_a` |
| One captain, designated in the game (not checked) | `captain_required` |
| A non-medal is not the captain ("Regulars can't be captain") | VTL11's `forbid` special |
| Two golds and three silvers, all outfielders; eighteen non-medals (`gold::count`, `silver::count`) | tier counts 2 and 3, and 10 and 8 for the two non-medal tiers; VTL11's `forbid` special for a medal registered at GK |
| Golds 99: Defensive Awareness 55; Place Kicking, Speed, Ball Winning, Stamina, Acceleration and Physical Contact 93 (`gold`) | the gold tier's `rate` and `stats` |
| Silvers 88: Heading, Jump and Tight Possession 95; Defensive Awareness 66 (`silver`) | the silver tier's |
| Non-medals 77 with the shared adjustments, then their bracket's: ten at 185 cm, eight at 180 (`buffed`, `nm`) | the `buffed` and `regular` tiers' `stats`, absolute values as in VTL11 |
| Golds at 197 cm and silvers at 192, both form 8 (a medal told apart by height, then by Curl at its base value) | the tiers' `when`: height 197 and `swerve` 99, height 192 and `swerve` 88 |
| A goalkeeper's form 8, other non-medals' 4 | the two non-medal tiers' `form` and VTL11's goalkeeper special, for both |
| A medal playing Goal Poacher, Box-to-Box or Anchor Man has weak foot 2/2 (`weak_foot_usage_debuff`) | a special: tiers gold and silver, those three `playing_styles`, `weak_foot: #{ usage: 2, accuracy: 2 }` |
| A 185 cm player's registered position: no 180 cm player shares it, and it is not GK (`buffed_reg_positions`; "may not have an A-position at GK") | VTL11's custom check at 185 cm, without its cap of two positions, which both the page and VTLEditor dropped; a `forbid` special for a 185 cm player rated A at GK |
| Eight non-free skill cards for every player (`skills`) | each tier's `cards: 8` |
| Malicia required, GK Penalty Specialist banned | VTL11's `require_cards` and `forbid` specials |
| The captain's Captaincy card free | VTL11's special |
| Fourteen trick cards free for everyone, One-Touch Pass and Pinpoint Crossing for non-medals too (`trick_array`, `nm_trick_array`) | VTL11's two `free_cards` specials with the page's lists: Double Touch, Dipping Shots, Rising Shots and Weighted Pass leave them, Scissors Feint, Sombrero, Step On Skill and Heel Trick join |
| Fifteen skill cards in all, where the rules page allows eleven (the Friendlies page; `cardCount > 15`) | `max_skill_cards: 15` |
| At most five COM styles, Trickster free for everyone, then 3, 2 and 1 free by tier (`com_trick_array`, `free_coms`) | `max_com_styles: 5`; a `free_cards` special for `trickster`, which takes Long Ranger's place; the tiers' `free.com` |
| At least three cards, though the page does not say which ones count; VTLEditor counts the skill cards that are neither trick cards nor the captain's Captaincy, plus one for each A position past the tier's free ones (`free_a`: the registered one for a medal, two for the rest), a medal's free A positions within his colour included (`regSkillCardsMin`, `medalSkillCardsMin`, `cardsSwappedForAPositions`) | `min_cards: 3`, which counts the non-free skill cards and each A position past the tier's `a_positions`, those cards being free |
| A non-medal has one extra A position free (`free_a = 2`) | `a_positions: 2` on both non-medal tiers |
| A medal has any number of extra A positions free within his registered position's colour, blue (CB, LB, RB), green (DMF, CMF, LMF, RMF, AMF) or red (LWF, RWF, SS, CF); any other costs a card (`trickA`) | `a_positions: 1` on the medal tiers, and twelve specials, one per outfield position: a medal rated A there and registered at another position of the same colour gets `cards: 1`. The A costs a card and the special gives it back, so it still counts toward the minimum of three, as VTLEditor counts it; `a_positions: 1` would leave it out |
| An extra A position past the allowance costs a non-free card | the card economy, as in VTL11 |
| Injury resistance 1 for every player (`injury_resistance`) | the tiers' `injury_resistance: 1` |
| Unstated on the page: weak foot 4/4 for every other player, exactly (`weak_use + 1 != weakFoot`) | the tiers' `weak_foot` |
| How a medal is "designated", unstated on the page: his name starts with the gold or silver colour code, and no other player's does | the medal tiers' `name_color` |
| A weight within the editor's limits; an age from 15 to 50 | VTL11's `weight` and `age` |

What VTL11's ruleset checks and this one drops, since neither the page nor VTLEditor has it:

- the golds' stat bonuses by playing style (Fox in the Box, Target Man, Creative Playmaker);
- the two warnings for a playing style at CF: the cup's exe enables every playing style at every
  position (the Friendlies page);
- its tallest non-medals' B ratings at CB and their ban on an A there. They stood at 188 cm in VTL11, and
  stand at 185 here.

VTL11's team settings on PES 16 go too: VTLEditor still checks them on that version, but the cup
is played on PES 21.

On every save compared, both refuse the same players and the same teams. On a player both refuse,
one can still list a finding that the other leaves out:

- a player of no tier: the ruleset reports that alone, as for every legacy checker
  (`spec/aatf_rules.md` "Development phase and verification");
- a 185 cm player registered at goalkeeper: VTLEditor does not check his form;
- a player with a B rating: VTLEditor also counts it as an A position when it counts his cards;
- a goalkeeper rated A at three positions or more: the ruleset counts each A past his tier's two toward
  his minimum of three cards, and VTLEditor does not.

The rest of the section is how a team plays, which no check of a save reads: only registered
goalkeepers in goal, formations and tactics the game itself can make, and two teams sharing a
player.

## The interpreter

What exists of this is in `spec/aatf_rules.md` "The interpreter".

Every surface that shows results (the Save editor's Live AATF, the Team creator's) has a "Show
suggestions" toggle, off by default, and lists them apart from errors and warnings, uncounted.

**Violations in words.** A violation's kind and fields are the program's spelling
(`FieldedNotA`, `stat=attacking_prowess`); no surface shows them to a person. `team_widgets`
gives each kind a name in words (`Fielded position`, `Stat`, `Tier count`) and each violation
a sentence naming:

- every stat, card and playing style as the game names it (`Attacking Prowess`);
- every tier, bracket and height system by its ruleset label (`Gold`, `Tall`, `Red`);
- a forbidden shape as a formation (`3-4-3`), and the formation that has it by the name on its button
  (`the In-possession formation of preset 1 is a 3-4-3, which the rules forbid`);
- a list as words (`GGG, GGSS or SSSSSS`);
- a value past its bound with the bound (`Form 8, over the 4 the rules allow`), the same words for a
  maximum and for an exact target;
- a card limit below zero by its cause, since a member can do nothing with a limit of -1: `the extra A
  positions use up every card the rules allow, and 1 more`, after `2 non-free cards, where` when he
  holds any. Under rulesets whose B ratings count toward the A allowance too (`b_uses_a_allowance`),
  the sentence says `the extra A and B positions`.

Live AATF, its marks' tooltips, Multi-team AATF and its copy, and `check-aatf`'s lines all print
that name and sentence; the sentences replace the ones `spec/aatf_rules.md` "Hints at a valid
value" quotes. The wording is drafted in `docs/prototypes/tools/save_editor.js` (`RULE_NAME`,
`violationSentence`, `unusedSentence`).

The `weak_foot` suggestion reports usage and accuracy as two `Unused` rows whose `allowance` is
`weak_foot_usage` and `weak_foot_accuracy`, where both said `weak_foot` and read alike: the
logic's change lands before logic version 1 is frozen.

A height row's players are lines under its sentence (`violationDetail`):

- a bracket's by the height read, tallest first, a player whose own height differs with it
  after his name (`At 185: Stack Bros. (189), HELLOHELL`);
- the pool's draws by bracket and centimetres, most first (`6 in Tall slots, 10 cm each (60):
  …`, and for one player `1 in the Tall slots, 10 cm: …`);
- `NearestSystem` names the system and its brackets off (`fits no quota system; the nearest is
  Height, with Mid 6 of 5 and Tall 5 of 6`).

Where the lines go:

- Live AATF and Multi-team AATF draw the lines under the row, in the plain text colour and
  wrapping;
- Multi-team AATF's copy indents them under the row's line;
- `check-aatf` appends them to the line's `problem`, each after `; `.

## The host

What exists of this is in `spec/aatf_rules.md` "The host".

**The roster order, checked for every ruleset.** By 4cc rule a team's roster slot `NN` holds
player `team id × 100 + NN`: the aesthetics export names players by that id and a Team TOML by
slot, and the two meet only through this rule. PES lets a roster be reordered (a real PES 16
texport of team 804 lists 80401, 80402, 80423, 80404, …, `spec/pes_savefile/operations.md`
"Texport"), so a manager can break it by mistake.

The host checks it itself, in Rust before the script runs, so no ruleset can leave it out and
`logic.rhai` is untouched: each filled slot whose player is not `team id × 100 + slot` is an
error, `ViolationKind::RosterOrder { player }` on that slot.

The rule itself is `pes_savefile`'s (`TeamEntry::roster_order_breaks(&self) ->
Vec<(u8, u32)>`, the roster slots, 0-based as stored, and the player ids they hold; a method on
the team record rather than a function of the whole file, since every caller already holds the
team's entry and the rule reads nothing else). So the tools that guard the same thing call one
function:

- this check;
- Team TOML's export (a note per slot, since the file lands its players by slot);
- the Compiler applying a Complete export's `tactics.toml`, which refuses onto a local
  save whose team breaks the rule (`plans/aesthetics_export/player_folders.md` "Complete
  export").

## Loading and validation

What exists of this is in `spec/aatf_rules.md` "Loading and validation".

The Ruleset editor validates a file before saving it (`plans/ruleset_editor.md`). A logic
change that needs a new data shape bumps `schema`; `libs/aatf` keeps a migration from every
earlier schema, run by the update.

**Logic version 1's hash is frozen at 1.0.0**, not at the first preview: until then a logic
edit is still version 1, its hash in `LOGIC_VERSIONS` following the edit. After such an edit, a
file saved under the earlier logic reads as *modified*, so the Ruleset editor no longer offers
to update it; keeping such files recognized would be compatibility work, and none is done
before 1.0.0.

## Crate layout

What exists of this is in `spec/aatf_rules.md` "Crate layout".

`src/writer/` (Phase 20): `Ruleset` → `RULESET` map literal, deterministic. A map key that
is not an identifier (an id is any non-empty string: `gold-medal`), or is one of Rhai's
keywords or reserved words (`in`, `for`), is written as a string literal, which Rhai's map
literal takes.

## Development phase and verification

What exists of this is in `spec/aatf_rules.md` "Development phase and verification".

The writer (`writer/`) and schema migrations arrive with the Ruleset editor in Phase 20.

DBC7's fields and data block (worklog 20.0d) are verified as the others are:

- **Parity, DBC7.** The data block against the fork's `aatf_single` (built headless, as for
  5.2f) on the maintainer's PES 2017 saves (`Documents\KONAMI\Pro Evolution Soccer 2017\save`
  and `C:\Data\4cc\Cups\Autumn24Q`), every team. The saves' teams were built for other rules,
  so most fail, and what is compared is the findings, each difference one listed under "DBC7"
  or a fix.

  Run at 20.0d (2026-10-20, 220 teams each): every difference is one of those classes; the one
  fix it found is "Recognition before choices". The fork passes 29 and 36 teams, and the data
  block fails each of them on stats inside the fork's warning band alone.
- Fixtures: a legal team under each height system and each medal system; a Manlet regular and a
  Manlet silver at their raised targets, and the silver at 92 (still a silver); a goalkeeper at
  189 under Universal and under GigaHeight; GigaHeight teams at exactly 50 cm, at 51, with a
  player at 211, with one at 174, with a 185 cm player taking a 180 slot, and the page's
  two-210 variant; a medal count no system has; a stat one above its target.

  For "A team no quota system takes":
  - DBC6's /cookie☆/ (team 857 of `C:/Data/4cc/Saves/EDIT00000000_DBC6`, total 4155, its
    Manlets at +5) read as Manlet with its two bracket rows and no Stat total error;
  - 893 (total 4225, one 180 where Height wants a 185) read as Height;
  - a green GigaHeight team at 4146, 14 cm from Manlet, still GigaHeight;
  - a team 16 cm from every quota system and outside GigaHeight's span read as GigaHeight;
  - a tie on errors going to the nearer system.
- Validation: one failing file per new load-time rule.

The illegal formation check (0.0.2c) is verified by fixtures, none of them a ruleset's:

- **The game's own formations pass.** The distinct formations of PES 2017's own data (920, from
  `TacticsFormation.bin` and `TacticsFormation4.bin`) and the fifteen of the Game Plan menu's
  Change Formation list (read from saves the stock game wrote, one pick each), kept as one text
  fixture of eleven `position x y` triples a line: none has a break. PES 2019's has the same
  shape: its fifteen presets, seven sets it wrote after drops (the three repairs, the drops
  near the areas' edges and the range's, two just outside a swap box) and the 484 distinct
  formations of its own teams in the cup library's saves.
- **One formation per clause**, each the PES 17 fixture's team 701 first Kick-off set (the
  game's default 4-2-3-1, which passes) changed in one or two starters: the keeper at
  (52, 1); the LB at (2, 10), which breaks clause 2 and not 3; the CF at (52, 10); the AMF
  made a second LMF at (14, 25); the two DMFs made CBs at (64, 14) and (40, 14), a fifth and
  a sixth defender; the two DMFs made CMFs at (40, 22) and (48, 24), 8 apart across and 2
  up, and the same pair 9 apart, and 3 up, which pass.
- **Only fielded sets.** A broken In-possession set gives no warning while the preset's Fluid
  formation is off, and one when it is on.
- **The flag and the version.** Under a ruleset with `illegal_formations` no team gets the
  warning; a PES 19 save's team holding the LB at (2, 10) gets it as the PES 17 save's does;
  a PES 2021 save's team holding the same broken set gets none under any ruleset.
- **A game-made repair passes.** The three saved sets the stock game wrote after a drop repaired
  each broken starter (the LB at x 5, the CF made a CB, the second LMF a CMF) have no break.
