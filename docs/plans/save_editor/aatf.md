# Unlimited Tool Works: Save editor plan: Configurable AATF rules

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Configurable AATF rules

What exists of this is in `spec/save_editor/aatf.md` "Configurable AATF rules".

What this editor adds on top of the lib:

- **`check-aatf --rules` takes an embedded ruleset too.** `--rules dbc7` checks against the
  embedded DBC7 ruleset, by the stem the `aatf_ruleset` setting already stores: a value naming
  an existing file is that file, else an embedded ruleset's stem is that ruleset, else the
  value is refused (exit 2) with the embedded stems listed. Without it a check against a
  built-in ruleset had to go through the settings file or a copy of the ruleset written out
  (DBC7's organizer, checking the DBC6 save, 2026-10-31).
- **Multi-team AATF's dialog is 900 points wide and its rows wrap.** At 640, the width every
  other dialog keeps, a row's sentence ran past the list and was cut off (a `BracketQuota` row
  of the GigaHeight system, and a height row's players). 900 is as wide as the window's
  960-point minimum leaves room for; the list is the dialog's content width (874), and every
  row, a sentence as a height row's players, wraps under its own column, the rule's name
  keeping its own.
- **Multi-team AATF counts the teams under each system.** One line above the list, and the
  same line first in its copied text, gives how many of the checked teams were read under
  each medal system and each height system of the ruleset, so an organizer sees a cup's mix
  without counting. The systems come in the ruleset's order, a system no team was read under
  left out, the two kinds after each other with a ` · ` between them (DBC6's 47 teams under
  DBC7: "Medal systems: GGG 4, GGSS 21, GSSSS 20, SSSSSS 1 · Height systems: Height 8,
  Manlet 14, Universal 11, GigaHeight 14"; team 868 matches no medal system and counts toward
  none).

  One line rather than one per kind: the list below is what the dialog is for, and the counts
  fit the dialog's width. The check reports the systems each team was read under (`aatf`'s
  team result), not the list's rows, which name a system only when something is off. A kind
  with one system or none is left out (the official ruleset, with no medal systems, shows
  its Green and Red counts alone), and with neither kind the line is gone. Draft:
  `save_editor.js` `multiAatfCounts`; scenario SE-GUI-51.
- **Multi-team AATF's range starts on one team, never reverses, and is checked once it
  rests**: built (`spec/save_editor/aatf.md` "Multi-team AATF"). The formation pictures' range (`tactics.md`) pairs
  its ends the same way, keeping the whole save as its default, since its run starts only on
  Save pictures.
- **The ruleset dropdown** (`spec/save_editor/aatf.md` "Configurable AATF rules" for what is
  built): the wheel over the closed combo (`core/gui.md` "The wheel over a value") steps the
  rulesets alone, never running `Import rules file…`, which is a command rather than a value.
- **Quick actions.** Under the player list, in two columns (the draft's `quickActions`):
  - one button per tier of the active ruleset, the medal tiers on the left and the others on
    the right, each in its order (`editing_ui.md` "Editing UI": Make Gold / Silver / Bronze, then Goalkeeper /
    Regular under the official one), each `aatf::apply_tier` on the selected player as one
    undoable edit;
  - then Set stats with its number, the Player menu's Set all stats in one click (40 to 99).

  An `apply_tier` that fails (`CheckError`) leaves the player as he was and shows the error in
  the refusal dialog.
- **Live AATF.** A toolbar toggle, off by default and remembered in the tool's settings
  (`live_aatf`), for a member who has built the team and is now making it legal.

  On, a panel docked at the bottom of the view lists the violations of the team the view is
  editing (the selected row's team, else the selector's), errors first:
  - the team's own first under `Team-wide issues` (a formation or a tier count is the team's
    first concern, ahead of any one player's; every list of a team's issues, Multi-team AATF's
    and its copied text included, puts them first);
  - then grouped per player under a line naming him;
  - then, while **Show suggestions** is on, under a `Suggestions` heading, the team's unused
    allowances (`Unused` rows, `4 of 5 non-free cards used`).

  A player's row tooltip is `Click to switch to this player`. A `Fielded position` row's is
  `Click to show him on the team's pitch` (its click opens his team's row on the preset it
  names, the cross on his marker: the issue is where he stands in the tactics, not his
  record). A team-wide row has none (it selects nothing, and its group's heading already says
  what it is).

  Show suggestions is a checkbox right of the toggle, drawn only while Live AATF is on, off by
  default and remembered (`live_suggestions`). On, the check asks for the suggestions, so a
  player whose list mark is blue has his reason in the dock. Off, no blue mark is drawn
  anywhere: a suggestion is no failure, and most players of a cup team have an allowance
  unused (in the PES 17 sample under the official rules, most of the two checked teams'
  players, for their free tricks), so unasked they would tint the whole list.

  In each of the two parts (the violations, then the suggestions) the players' groups stand in
  two columns, the starting eleven's on the left and the bench's on the right, each in
  roster-slot order, and the team's own rows span both columns above them: a player's rows are
  short and the dock spans the view's width, so one column left most of it empty. Multi-team
  AATF keeps one column: its report reads team by team, and its rows were just widened to read
  whole.

  A row under the pointer that a click selects a player from, here and in the comparator, is
  outlined in the hovered widget's stroke (1 point, gray 150 in the dark theme), never filled. A
  row that takes no click, as every one in Multi-team AATF, has no outline. A fill under a
  row's coloured words left an error's red rule name at 2.4:1 on egui's hover grey (1.9:1 on
  the selection blue the draft had), where the outline leaves it the 5:1 it has at rest.

  **Copy to clipboard**, Multi-team AATF's button, stands left of the dock's pop-out icon and,
  in the window, under its close button at the count line's right end. It writes the list as
  it shows, as Multi-team AATF's copy words a team: a line naming the ruleset as that copy
  does, the team and its error and warning counts, then the team's groups, then under
  `Suggestions` the suggestions while Show suggestions is on (a member who wants them out
  switches them off). A team that passes reads `All clean` there, as the list does.

  The button is never greyed out: before a list is held it copies the line the panel shows
  (`Checking <team>…`, or `No team is open.`), and after a failed check its message as the
  list words it. A notice `Live AATF list of <id> <name> copied.` says the copy was done
  (`Live AATF list copied.` with no team open).

  **Its own window**: the pop-out icon at the header's right end (the icon font's arrow out of
  a square, U+E5DE, Phosphor's arrow-square-out; tooltip
  `Open Live AATF in a window of its own`) moves the list into an `egui::Window` over the
  view, and the dock is gone until it comes back.

  Right of the icon, in the corner the window's close button holds in the window, the dock
  has a close button of its own, drawn as egui draws a window's (the same cross, size and
  stroke) and spaced from the icon as the window's is from its dock icon, with the same
  tooltip and effect: `Turn Live AATF off`, as the toolbar toggle does. It is one way to put
  the list away wherever it stands, where the dock alone had none but the toolbar's toggle, a
  long way from it. The dock's chevron only collapses it.

  The window's title is `Live AATF`, its title bar holding left of the close button the dock
  icon (the arrow into a square, U+E5DF, Phosphor's arrow-square-in; `Put Live AATF back in
  its panel`), which puts the list back, while the close button (`Turn Live AATF off`) turns
  Live AATF off as the toolbar toggle does. Under the title stand the dock's count line and
  checking mark, then the same rows in the same well, the players' groups in one column in
  roster order as Multi-team AATF lists them. The rule's column is 140 points (the longest
  rule name, `Weak Foot Accuracy`, draws about 114) where the dock's is 190: the window first
  opens 460 × 360 at the view's bottom right, where the dock stood and away from the floating
  panels' top-right spot, narrower than the dock, so two columns would wrap every sentence.

  It is moved by its title and resized from its edges, as the floating panels are, though never so
  narrow that `checking…` would run under Copy to clipboard, and it is
  remembered between sessions as in the window or in the dock (`live_window`, a tool setting
  beside `live_aatf`), so turning Live AATF on again opens it where it was. A member keeps it
  open beside the player and the tactics they are fixing. An embedded window, not one of the
  desktop's own (egui's viewports): it needs no second native window, moves with Studio's, and
  works wherever Studio does. A native window comes after 0.0.2 (worklog), without
  always-on-top, which is desktop-wide, so a member just moves it off the main window.

  The header reads `N issues · <ruleset>`, counting errors and warnings, or
  `<team> passes <ruleset> with no issues.` once neither is left, the list then reading
  `All clean` (Multi-team AATF's word) above any suggestions. Clicking a row selects that
  player (a `FieldedNotA` row selects his team's row instead, the named preset shown on the
  first of its formations that carries the cross, since the pitch its mark is on is the team
  view's).

  The team is re-checked after every edit to it, undo and redo included, and when another team
  is opened, so the list shrinks as the member fixes it. One team's check takes about 56 ms in
  a release build, nearly all of it the script's own work (`spec/aatf_rules.md` "The host"),
  more than a frame. So it runs on a worker, on the ruleset the window loaded, once the edit
  settles (a drag released, a field committed), and the list keeps the previous result, marked
  as checking, until the new one arrives. A result checked under another ruleset than the
  active one is dropped instead (the list reads as before any result), since its rows word
  findings the active ruleset never produced.

  The panel is the log panel widget's frame (its chevron collapses it to the header, its
  divider resizes it), its rows in the log's well (the extreme fill, the stroke, 6 × 2 points
  of margin), the body 150 points high when the panel first opens (the drafts'
  `LIVE.height`): lower than the log's 180, since the views above it need the height more
  than a compile's output does. At the bottom, not at a side: the player list holds the left
  and the views need their width (the player view's three columns), and a bottom strip is
  where the Compiler's log already sits.

  The toggle is drawn as a button, framed, its label a play sign (`▶`, U+25B6, from the
  suite's symbols font the marks' glyphs come from) then `Live AATF` whether on or off, filled
  in the accent colour when on: the fill says on, and a check mark beside the label read as on
  even while it was off. egui's toggle value is a selectable label, which off reads as a label
  beside the menus, and the toggle is how a manager finds the check at all.

  While it is on, its result also marks the editor itself, so a manager sees what to fix
  where they fix it:
  - **The player list** marks each listed player of the checked team, at the row's right end
    after its unsaved-changes dot:
    - a cross (`✖`, U+2716) in the error colour on a player with an Error-severity row;
    - else a check mark (`✔`, U+2714; warnings and suggestions are not failures, as
      `check-aatf`'s exit code counts them), in the warning amber when one of his rows is a
      Warning, in the link blue when his rows are suggestions alone, in the success colour
      when he has none.

    Both glyphs are the suite's symbols font's. Its tooltip is the player's rows as the dock
    counts them, a zero count left out (`2 errors, 1 warning`, `1 suggestion`), and
    `No issues` when he has none. Players of other teams, with All teams picked, carry none: they
    are not checked. The team's own rows (no slot) mark the team's row the same way.
  - **The field a row is about** gets a mark when its player is selected (the pitch's, when
    his team's row is: the pitch is the team view's), for the highest severity among its
    rows:
    - a cross (`✖`) in the error colour for an Error,
    - a warning sign (`⚠`, U+26A0) in the warning amber for a Warning,
    - a circled i (`ⓘ`, U+24D8) in the link blue for suggestions alone.

    All three are the symbols font's (`ⓘ` drawn for it in the warning sign's stroke and
    height, so the two read as one family; a plain `!` and `i` were too slight to see). Not
    the list's check marks: on a field a check would read as "this field passes", which a
    field with a row does not. Every mark is drawn in an 11-point box, the widest glyph's (the
    warning sign, 10.6 at 12.5), its glyph centred, so a column's marks line up by their
    centres.

    The mark's box stands left of the field's label, 2 points from its text, drawn outside the
    label's box over the margin before it, so no label moves or wraps (after the label, the
    Registered position and `Weak Foot: Usage` labels wrapped to a second line) and the marks
    of a column of labels line up whatever the labels' lengths:
    - General info's and Main stats' labels;
    - an ability stat's at its label cell's left edge instead (over the cell's padding), where
      the column's left-aligned labels start, so the stats' marks share one column.

    A row about a panel as a whole marks the panel's header. On Playable positions, the
    Tricks or Free cards panel and COM playing styles, the mark stands 2 points right of the
    title's text: a title stands 7 inside its frame, so a mark left of it would fall on the
    frame line, and in the first column past the pane's edge.

    On Skills, the Cards used badge has no mark of its own: its rows and the skills' share one
    mark (the highest severity of both, both in its tooltip). It stands after the header's
    last item, 8 points after it as the row's next item would stand, since right of the title
    it would overlap the badge, and before the badge it would shift the badge whenever it
    showed. The first column's label marks stand in the room the panels' inset leaves before
    the labels (`editing_ui.md` "The player view").

    The fields:
    - the Height box for `Height`;
    - the Age, Weight, Form, Injury resistance and weak foot fields for theirs;
    - the stat for `Stat`;
    - the name for `NameColor`;
    - the registered position for `RegisteredNotA` and `PositionRange`;
    - the positions grid for `BRating`, `GkSecondA` and `APositions`;
    - the player's spot on the named preset's Tactics pitch for `FieldedNotA`. It is drawn
      while the team view shows that preset, on each formation the preset fields that puts
      him at the violation's `position`: a fluid preset fields all three, and its others may
      field him legally; a preset not fluid fields its kick-off one alone, so its other two
      carry no cross. It is an X over his whole portrait, its two strokes in the severity's
      colour inside a thin black outline that keeps it seen over a red portrait, where a
      field's glyph beside the badge was barely seen, and painted after every marker, since a
      marker drawn later can cover his portrait with its own;
    - the playing style for `PlayingStyleRange`;
    - the skills for `SkillCardCap`;
    - the COM styles for `ComStyleCap`;
    - for `RequiredCard`, the panel that shows its card: COM playing styles, Skills, or the Tricks or
      Free cards panel where the ruleset has one and the card is in it;
    - the Skills header for `Cards` and `MinCards` (the Cards used badge's), which no one
      field causes: `Cards`' budget counts every card kind and the extra A positions,
      `MinCards`' count the non-free skills and the extra A positions;
    - and for a suggestion (`Unused`), the field of its allowance: the Skills header for the
      cards, the positions grid for the A positions, the `Weak Foot: Usage` box for the weak
      foot's usage and the `Accuracy` box for its accuracy (the rules file's `weak_foot` word
      reports the two as rows of their own), the Injury resistance field, the Height field for
      the height (a player below his `up_to` bracket's top could be taller), the COM styles
      for `com`, the Tricks panel for the tricks, and for the free cards the panel that shows them: the ruleset's own
      (Free cards or Tricks) when it holds every skill among them, the COM styles when no skill is
      among them, else the skills. Any other card group marks the skills.

    A field several rows are about carries one mark, its tooltip their lines as the dock shows
    them, one per line. One function maps a kind to its field, a match with an arm per kind (a
    new kind does not compile past it). The kinds about no single field (`NoTier`,
    `StatTotal`, `Special`, `Custom`, `RosterOrder`) mark the player's row alone, and the
    team-level ones the team's. A field the view does not show (the Appearance section closed,
    another preset's pitch) carries its mark when shown.
  - While a check is in flight the marks keep the previous result, as the list does, and
    like it drop a result checked under another ruleset. A check that fails (a script error
    in the rules file) clears every mark: the dock shows the failure, and a mark from an older
    result would claim a check that no longer ran.
