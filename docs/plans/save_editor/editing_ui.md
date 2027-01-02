# Unlimited Tool Works: Save editor plan: Editing UI

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Editing UI

The tool view (the panel right of the suite sidebar) is a master-detail layout after
4ccEditor's own window, without its dialog sprawl. The detail has four screens, chosen by a
sliding toggle at the left of the title's row, `Stats | Appearance | Gameplan | Squad` (the
draft's `pageToggle`): Stats and Appearance are the selected player's, Gameplan his team's view
and Squad a table of his team's players ("The Squad screen" below).

- **Stats holds everything a build depends on, together**: general info, positions, skills
  and abilities. 4ccEditor's tabs split those over pages a member flicked between, and every
  page but the one shown hid what an edit on it depended on (the skills' card budget counts
  the positions' extra A ratings). Appearance depends on none of them, so it is the one part
  that gets a screen of its own.
- **The toggle follows the selection and moves it.** A player row selected shows Stats or
  Appearance, whichever was shown last (the choice stays as the selection moves from player
  to player); a team row shows Gameplan. Pressing Gameplan with a player selected selects
  his team's row, so the list shows where the screen came from. Pressing Stats or
  Appearance with a team row selected selects the player last shown on that team since the
  save was opened, its first player when none was.
- **The title's row is the same on Stats, Appearance and Gameplan**: the toggle, then the ID
  and the name, starting at the pane's left edge, with a separator line under the row. A toggle
  that stood elsewhere on another screen would slip from under the pointer. The row has as
  much room over it, under the toolbar's line, as under it, over the separator (about 9.5
  points each); the separator stands 11 points over the screen's first frames, whose tops
  are level with the player list's frame ("The player view"). The team view
  has no second line under its fields' row: the row keeps 8 points under it instead, twice
  the rows' gap less the point the screens moved down to stand level with the player list,
  which would otherwise take the Tactics' bottom past the pane's and scroll it.

Members used to 4ccEditor asked for its tabs back. The first arrangement dropped them for the
vertical room a tab row takes; a toggle on the title's own row takes none.

```
┌──────────────────────┬────────────────────────────────────────────────────────────────┐
│ [team selector ▾]    │ 70101 QUADS ONLY                                               │
│ [filter 🔍]          │ General info         Skills  Gold: 6 of 8   Ability stats      │
│ 701 ■■ /3/           │ Name (10/61)         ☐ Heading  ☐ Man Mar…  Attacking Prowess 77│
│  ≡ 1 GK /3/ QUADS ON…│ [QUADS ONLY       ]  ☐ Flip Flap ☐ …        Ball Control     77│
│  ≡ 2 CB /3/ UNCANN… ●│ Shirt name (11/18)   ⋮                      ⋮                  │
│  ⋮ (drag to reorder) │ [PLACEHOLDER      ]  Tricks, COM playing styles                │
│ 718 ■■ /f/           │ Number [1]   Age [21]     ☐ Trickster ☐ Long Ball Expert       │
│  ⋮                   │ ⋮  Main stats, Playable positions                              │
│ [Make Gold][Make Silver]                                                              │
│ [Set stats] [77]     │ ▸ Appearance                                                    │
└──────────────────────┴────────────────────────────────────────────────────────────────┘
```

- **Team selector** with an `All teams` entry (4ccEditor's `ALL`; every team dropdown of the
  tool that has such an entry spells it so), plus a **filter box
  that searches across all teams** (name, shirt name, ID): finding a player no
  longer requires knowing their team first. Matching uses the colour-code-free
  `display_name()` (see the pes_savefile spec's "Name colour codes"), a team's own name
  included. A team whose name or ID matches lists all its players under its row: a search for a
  team shows its squad, not only the players whose own names happen to match.

  A name or shirt name matches when it holds the typed text anywhere. An ID, a team's or a
  player's, matches when it starts with the number typed: `82` lists teams 820 to 829 with
  their squads, `820` team 820 with its squad, `8200` its players 01 to 09, `82005` that one
  player, so a player's slot digits count only from the fourth digit typed. Found anywhere in
  the number, `820` also listed the players whose IDs merely hold those digits (74820, slot 20
  of team 748; all of team 782, 78201 to 78223), a row for every team ending in 8.

  A double click on a team row sets the selector to that team and clears the filter, so the
  list holds that team alone ("show me this team"). The row's tooltip says so (`Double-click to
  filter to this team`).

  Picking another team selects its team row, so the detail shows that team's view, its
  tactics with it: a manager who picks a team usually wants its tactics next. Picking All
  teams, or the team the selection is already on, keeps the selection, a selected player
  included: narrowing the list to the player's own team is a way to see his teammates, not
  to leave him (that team's row heads the list, a click away).

  The open dropdown ends, under a separator, with four radio buttons in a column that stay
  while the teams scroll, in an area as tall as any dropdown's list (300 points, `core/gui.md`
  "Dark/light theme"), the radios added under it, not taken from it: `All`, `4cc` (IDs 701 to 780, the Backup rows included), `VGL` (781
  to 850) and `Invitational` (851 to 920), the teams list's own sections. The category
  shortens the dropdown's teams and the player list alike. Its name takes the place of
  `All` in the dropdown's first entry, which reads `4cc teams`, `VGL teams` or
  `Invitational teams` (`All teams` under `All`), on the closed selector too, so a
  shortened list is not read as the whole save. `VGL teams` lists the VGL teams' rows and
  players alone, since a category that shortened the dropdown and not the list would have
  the two disagree. Picking one leaves the dropdown open, so the shorter list is seen at
  once. A team picked that the new category leaves out gives way to that first entry, and a
  selection it leaves out moves to the list's first player. A click
  elsewhere that selects a team's row or a player (a violation's row, an unsaved change's
  row, the import window's `Select the team with this file's ID`) widens a category that
  leaves his team out to `All`, since the list must show the row it selects. The category
  is remembered in the tool's settings (`team_category`: `all`, `4cc`, `vgl` or
  `invitational`; a view setting, as `scroll_names` is) and stands in the player list's
  dropdown only: the Comparator's filter, Multi-team AATF's range and the Copy/swap stats
  window list every cup team.
- **Only the cup's teams are shown** (0.0.2-cup). The teams whose id lies in the cup's range,
  701 to 920 (`teams_list`'s), and the players on their rosters are all the Save editor
  lists: the team selector, All teams, the filter's search, Live AATF, Multi-team AATF's range,
  the copy and swap dialog's team list, the roster sheet, the comparator's rows and the
  report it exports read those alone, and Fix database repairs those alone. So do the
  commands that name no team: `check-aatf` without `--teams`, `export-toml --all-teams`,
  `export-teams-list` and `diff`, which reports a player when a cup team's roster holds
  him in either save (it compares players, not teams; the comparator heads him by the first
  cup team that rosters him in the open save, `No team` when none does there). The game's own clubs and national
  teams, and every player on no cup team's roster, stay in the save and are written back
  byte for byte; nothing lists, checks or edits them, and no setting shows them. A team
  named by its id on the command line is still read, whatever its id. Hidden, not listed,
  because no member edits them, a save made from the stock game holds more of them than of
  the cup's, and they alone share players between rosters, a case every list rule would
  otherwise have to carry.
  A save holding no cup team (one made from the stock game) says so, since it would
  otherwise open to an empty list with no reason given: opening it raises a warning notice,
  `This save holds no cup team (ids 701 to 920).`, and `check-aatf` without `--teams`,
  `export-toml --all-teams` and `export-teams-list` refuse it with the same words. Their
  silence, or a merge that kept every row, would read as a clean check, an empty export or
  a list already up to date, not as a wrong file. The Savefile menu's three reports (Output
  rosters to TSV, Save formation pictures for a range of teams, Multi-team AATF) are gray for
  such a save, with the notice's words on hover.
- **Player list**, 255 points wide (its rows' frame and the scroll bar's strip; egui's panel
  margins and separator come on top) and not resizable. Under the design width the window
  scales instead of narrowing (`spec/core/gui.md` "Shell layout", the paragraph "Scaling with
  the width"), so the view always has the room the 1280-point layout gives it, and a list
  dragged wider would only take that room back.

  Its scroll bar stands outside the list's frame, egui's solid bar (4 points from the content,
  6 wide), so a selected or hovered row's fill reaches the frame's edge and the bar covers none
  of a row's marks (their hover and click), whereas egui's floating bar lies over the content.
  The strip stays while a filter leaves nothing to scroll, so the list keeps its width. The
  controls above and below it (the team combo, the filter, the quick actions) end at the
  frame's right edge, not at the bar's, so the column reads as one box; Set stats and its box
  still fit at that width.

  A **team row** heads each team's players, set apart from a player row by a fill and its
  name in the strong text colour. The fill is mid grey (127) at 48 of 255 over the list's
  own colour, one palette value for both themes: the draft's `#202020` on the dark list,
  grey 231 on the light one's white, so each theme sets the row apart by the same contrast
  (about 1.2). Not egui's faint colour, which adds a little light: on the dark list it
  came out `#0f0f0f`, nearly the list's own, and on the light list's white it adds nothing (no bold: the app installs no bold face, and
  a second font file for one row costs more than it shows). It shows the team's id, its
  colours 1-2 as swatches and its name (no `[click for gameplan]` after it: the toggle's
  Gameplan goes there and selects the row, which shows what the row is for, and the label
  cluttered the list), and a dot when the team's own fields (name, short name, colours, ids, kit
  slots, tactics) have unsaved changes.

  A click on a team row selects the team, and the detail shows the team view. A team row never
  drags and is no drop target. All teams lists every team's row and players. Under a filter a team's
  row stays while its own name or any of its players matches.

  The team row replaces the team bar above the old tabs: the team is one click away from its
  players, where a manager looks for it, rather than a strip that took a row from every
  player. A save opens on All teams with the list's first player row selected.

  **Up and Down** move the selection to the list's previous or next row as shown (team rows
  included, so the detail turns to the team view on one), the list scrolling to keep it in
  view, the first and last rows stopping it. They do so while no control holds the keyboard (a
  focused number steps with them, a text field moves its cursor), no dialog or popup is
  open, and no floating window has the keys ("The Squad screen", "The keys and the floating
  windows").

  **PgUp and PgDn**, from any field (4ccEditor's hidden shortcut, which stepped one player),
  move the selection from team row to team row while the list holds two team rows or more
  (All teams, or a filter several teams match), one per press, PgUp from a player to his own team's
  row first. With one team row (a team picked) they move it 7 rows at a time. The first and
  last rows, or team rows, stop them. The team rows counted are the list's as filtered,
  wherever it is scrolled, so a press does the same whatever the window's height. A page of
  rows, as a list box's keys move, crossed into the next team at a place that depended on the
  window's height.

  A team row they select scrolls to the list's top, so its players fill the list under it, as
  far as the list's end lets it rise. Scrolled only the least that shows it, a PgDn left the
  new team's row at the bottom with its players out of sight below. The 7-row steps and the
  arrow keys keep scrolling the least that shows the row, since they walk a team's rows rather
  than jump to the next team. Either scroll lands on the frame the key moves the selection
  (0.0.2-pgframe): scrolled a frame later, a held PgDn drew each new team's row at its old
  place for one frame before it rose, so the highlight flickered up and down.

  A player row shows his slot in the roster (`01` to `23`, the slot `NN` of his id, always
  two digits, so no column is kept for right-aligning a one-digit number), position and name,
  with no team name under All teams or a filter: the team row above its players already names it.
  The row shows the slot, not the shirt number, because the slot is the `NN` of his export's
  `NN - Name` folder and of his id, and General info shows the shirt number.

  The rows' text, as every name the views draw (the lineup lists, the popover, the view's
  title), is the body text, 12.5 as the drafts', not egui's 14-point default font, at which
  DMF and CMF overflow the position's column. The three are columns, as the draft's `.prow`:
  the place in the weak colour, the position in a 28-point column, the name after it, elided
  when too long with the dot and the mark kept after it, each 5 points from the last. A row (a
  team row too) is 18 high, its text centred in it, the rows touching with no gap between
  them, as the draft's; a selectable's height plus egui's 3-point item spacing made them 21.
  The row's drag handle `≡` stands 4 points from its edge and 4 before the place, as in the
  Tactics view's lineup lists, so the name gets the room the column's narrow width leaves.

  The list's **drag-and-drop reordering** replaces the up/down spinner, and moves what the
  spinner moves: the players' records trade places between the ids, each id staying in its
  roster slot. `base_copy_id` stays with its slot, and so do the in-game face run's face
  structure and hairstyle, since the spinner's record, the `.4ccs` one,
  holds of that run only the skin, iris and player gloves. The shirt numbers, held by the
  roster's slots, stay where they are, as does the captain mark.

  The roster's own order is never changed: by 4cc rule slot `NN` holds player
  `team id × 100 + NN` (`plans/aatf_rules.md` "The host"), and reordering the roster itself
  would break it. A drop several rows away is the spinner pressed that many times, so the
  players in between shift one slot along.

  A drop selects the moved player in his new slot, and an undo or a redo of the move, or the
  X on its row of the unsaved changes list, keeps the selection on him, in whichever slot
  the step puts him. Players selected together stay selected the same way, each in the
  slot the step puts him. The selection names a slot, so
  left where it was it would land on another player: after an undo, the panels beside the
  list would show the player who now holds the slot, not the one the member just moved.

  A drop works on a row of the dragged player's own team, in one team's list or under All teams,
  where each team's rows run unbroken under its team row. A drop on another team's row does
  nothing, and drag is off while a filter is typed, where neighbouring rows are not one team's
  neighbouring slots. While a drag is held over a row of his team other than his own, the
  slot the drop moves him to is marked by a line between two rows, 2 points thick in the
  selection colour, with a short serif at each end (the draft's `.dropabove` and
  `.dropbelow`; until it is built that row is outlined, the draft's `.dragover`). The line is
  on the row's lower edge when he comes from above, since the rows down to that one move up
  and he lands under them, and on its upper edge when he comes from below. A line, not the
  outline the lineup lists draw, because a drop here inserts the player and shifts the rows
  between, where a lineup drop swaps two rows: an outline round one row promised a swap. A
  row the drop moves nothing onto (his own, another team's) gets no line; an empty slot has
  no row. The line is drawn over the rows, after them, so the next row's background never
  covers its lower half, and a pointer on the very edge two rows share marks the upper
  row's drop alone, the one the release goes to.
  A drop has one slot to go, so the list never shows two lines, and a drag that ends
  without a drop (a release outside the list, Esc) leaves none.

  While a row is held, it floats with the pointer, the point first pressed staying under the
  pointer, and its place in the list is left blank, as for a dragged lineup row (SE-GUI-65).
  It keeps floating while the wheel scrolls the list, and Esc drops it back with no move. A
  draggable row shows the pointing hand wherever the
  pointer is on it (egui leaves the arrow over a row that can be dragged and clicked both, so
  the row sets the pointing hand itself). The lineup rows keep the move cross, which Windows
  draws for egui's grab hand.

  A dot marks players with unsaved changes. Names render with their savefile colour codes
  applied as text colours (the in-game look; 4ccEditor shows the raw control characters), and
  the name edit field keeps the raw string so codes survive a roundtrip untouched. A code's
  first six bytes are the RGB hex; its alpha is not drawn, and a code whose six are not hex
  leaves the text the normal color (the game does not check them: `spec/pes_savefile/codec.md`
  "Name colour codes, as measured"). Both themes draw every code as it is, the in-game
  look, so a white or pale code reads faintly on the light panel: a name keeps the game's
  colours, and the light theme's 4.5 rule for a text colour (`core/gui.md` "Dark/light
  theme") does not apply to it.
- **The quick actions** under the list, in two columns: on the left the medal tiers' Make
  buttons (the tiers whose ids are `gold`, `silver` and `bronze`, in the ruleset's order: Make
  Gold, Make Silver, Make Bronze under the official one), on the right the other tiers' (Make
  Goalkeeper, Make Regular), then Set stats with its number beside it ("Configurable AATF
  rules" below says what they do).

  Every button and the number's box are 20 points tall (their own height, the draft's: the
  theme's controls are 18), the Set stats row in line with the buttons above it. The grid spans
  the list's frame, from its left edge to its right, as the draft's `1fr 1fr`: two halves 8
  points apart, egui's item spacing (118.5 each in the 245-point frame), each button as wide
  as its half, rows 3 apart. A label longer than its half is elided, its tooltip naming the
  tier. Columns as wide as their widest cell instead ended 50 points short of the frame, which
  the column's controls reach ("Player list" above), and "Make Goalkeeper", the official
  ruleset's widest, fits its half (105 of 118.5).

  They act on the selected player, so a team row leaves them disabled, their tooltip "These
  buttons act on a player: pick a player row". The Player menu's entries are disabled too,
  their tooltip "The Player menu acts on a player: pick a player row".
- **Select all similar players** (0.0.2-similar), a button right under the player list,
  above the quick actions' Make buttons and as wide as their grid, selects with the
  selected player every player who shares what its window asks, so a member edits a tier's
  players as one; its tooltip "Select the players like this one, to edit their stats
  together". A team row, or several players already
  selected, leaves it disabled, its tooltip "Select one player first". The window, titled
  `Select all similar players`, holds:
  - `Match <name> on:` above three checkboxes, all ticked when it opens, each with what it
    compares in brackets in the weak colour: `Position (registered)`, the registered
    position; `Cards (skills, COM playing styles)`, both sets; `Stats (ability stats)`, every
    ability stat, the ones Set stats writes. An unticked box leaves its fields out of the
    match. Height, weight, the weak foot, form, injury resistance, the playable positions,
    the playing style and the stronger foot and hand are never compared: a tier's players
    share their abilities and cards while their heights and feet differ;
  - `Look in`, two radio buttons: the player's team, by its name (the default), and `Every
    team`, since a cup save holds about 4,600 players, most of them on other teams;
  - `Select N players`, N counting him, and Cancel. When he alone matches, the button is
    disabled and reads `No other player matches`; with no box ticked, every player in the
    chosen teams matches.

  The window remembers nothing: each opening starts with the three boxes ticked and his
  team.
- **Several players selected.** Each selected row is filled as the selected row is. After
  `Every team`, the team selector moves to `All teams` and the filter is cleared, so every
  selected row is in the list; a category that leaves one of their teams out widens to
  `All`, as for a selection made elsewhere (`Every team` is every cup team, whatever the
  category). After his team alone, the filter is cleared and the category widens in the same way, and a
  selector that stands on another team moves to his. After Select the list scrolls to the player the window was opened on, as it does
  when the arrow keys move the selection, since among thousands of rows he can be far off
  screen; when he is in view already, nothing moves. Ctrl+click on a player row adds it to the selection or takes
  it out, a lone selected player included, so a selection can also be built without the
  window. Taking out all but one leaves that one selected as usual, and Ctrl+click on the
  last one does nothing. Any other way of selecting (a plain click on any row, Up or Down,
  a pick of another team in the team selector, the toggle's Gameplan, a jump from a list or
  a panel) ends the selection; picking All teams or their first player's own team keeps
  it, as it keeps a lone selected player.

  The view shows the selected players as one, titled `N players` (no id, no name), with the
  toggle's Appearance disabled, its tooltip "Appearance is one player's: select one row". It
  edits the Copy stats field set (`README.md` "Feature inventory", Player operations) and the nation,
  which a manager may set for a whole roster at once:
  - a field every selected player shares shows its value, and an edit writes it to all of
    them as one undo step;
  - a number box they do not share is empty and locked, since it has no value to offer;
  - a combo, a toggle or a position's C B A they do not share shows no choice and stays
    live: a pick writes it to every selected player as one undo step. The wheel over such
    a combo does nothing, as it holds no choice to step from. A blank Nation's list opens
    on no row, and its typed keys and picks work as for one player, each opening of the
    list one undo step; Escape keeps the last pick, since no nation was held to put back.
    When their
    registered positions differ, no position is marked registered, and a click on a
    position's label still registers it for all of them;
  - a skill or COM style only some of them hold shows its checkbox's mixed mark, a bar in
    a box of the theme's warning colour, so it stands apart from a card they all hold, and
    stays live: a click takes the card from every selected player, the next click gives it to
    every one, each one undo step;
  - the fields outside the set (the name, the shirt name, the shirt number, the age, the
    captain) are empty and locked.

  Live AATF's marks and the Cards used badge are left out of the view, since each player's
  own count may differ; the list's rows keep their marks. The quick actions, Set all stats,
  Bump all stats and Ctrl+V act on every selected player, one undo step each, and Ctrl+C
  copies nothing. A Make the rules refuse for any one of them changes nobody, and its
  dialog's message starts with that player's name and team, since a selection made under
  `Every team` can hold dozens of players; with one player selected the message stays as
  it is. The Player menu's FPC entry and its two Generate items are disabled, their
  tooltip "Acts on one player: select one row", and Copy/swap stats opens on the first
  selected player. The unsaved changes list shows an edit to several players as one row per
  player, as it lists every edit.
- **The event logo.** While a save is open and the active ruleset carries a logo
  (`plans/aatf_rules.md` "The ruleset schema", the event's logo and page), the view draws it
  at its top right. With no save open it is not drawn, because it heads an open save's view
  and there is no view to head.

  It mirrors the sidebar's clover: its box is 28 points high as the clover is, its right edge
  14 points from the window's and its top 8 from the view's, as the clover's ink is from the
  left and top. The box is as wide as the picture's shape asks, up to 84 points (3:1, so a
  wide logo still reads); a picture wider than 3:1 is scaled to the 84 points and centred in
  the box's height (a 4:1 one is 84 × 21, 3.5 below the box's top).

  The picture is resampled once with Lanczos3 to the pixels its box takes at the window's
  scale, and again when the scale changes (the window moved to a screen of another scaling),
  not shrunk by the GPU as it is drawn: egui's linear sampling, with no mipmaps, skips source
  pixels past a halving, and DBC7's 78 × 84 logo drawn 28 high read pixelated at 100% scaling.
  It is resampled with its alpha premultiplied, not straight: a transparent pixel's color is
  whatever the file stored (black in nearly all of DBC7's 1,294), and a straight resample
  blends it into the edge as a dark fringe. The Ruleset editor's logo field draws it the same
  way.

  It is drawn over the toolbar band's end and moves nothing: no row is pushed down, no
  column narrowed. Where a logo is drawn the band ends as far left of it as the logo stands
  from the window's edge ("The toolbar"), so the bar never covers it; without one the band
  runs to the edge.

  With a page it is a link: the pointing-hand cursor, a click opening the page in the browser,
  and its tooltip the event (the ruleset's name), then a blank line, then "Click to open
  the event's page:" and the address on the next line. Without one its tooltip names the event
  alone. One look on both themes: an event's logo is made for any background. The picture is
  decoded once per ruleset, not per frame; one that fails to decode is not drawn (its bytes
  passed the load check, its pixels did not).
- **The toolbar**, a top panel holding egui's `MenuBar` (0.37) with the menu bar's own
  style, its buttons unframed, the band edge to edge over the view's margin. With an event
  logo drawn at the view's right, the band ends as far left of it as the logo stands from
  the window's edge, the two margins the same; the logo is then always drawn, because the
  band cannot reach it. The bar is one row and does not wrap: its contents fit in the band
  at the design width, with Live AATF on, `Show suggestions` shown and unsaved changes,
  and under that width the shell scales the whole UI down rather than lay a view out
  narrower (`spec/core/gui.md` "Shell layout"). The bar's pieces (the bar,
  its separator, a menu's button) are
  `studio_core`'s widgets rather than this tool's, so every tool's toolbar takes them when it
  is built (this is the first tool with a finished UI). A menu item with its shortcut is
  egui's own `Button::shortcut_text`, which every tool already shares through egui, not a
  `studio_core` wrapper that would only forward to it.

  Its contents, in order:
  - the `File`, `Edit`, `Player`, `Team` and `Savefile` menus, the last three greyed and
    never opening with no save open, since nothing in them acts without one; a separator;
  - the ruleset dropdown and Live AATF (with `Show suggestions` while it is on);
  - then `• unsaved changes`, in the link blue (`Visuals::hyperlink_color`, the blue of Live
    AATF's suggestion marks), not the weak grey, which hid the one piece saying the save
    differs from its file among the toolbar's quieter text; the blue also tells it is
    clickable (the changes list).

  `File` holds, from the top:
  - `Open…` (`Ctrl+O`, the picker), `Save` (`Ctrl+S`) and `Save as…` (`Ctrl+Shift+S`), the
    two writes dead with no save open;
  - under a separator, the heading *Open from Documents* over the discovered saves by
    version (with none found, the line "No PES saves were found in Documents.");
  - when there are any, under a separator, the heading *Recent files* over the recent saves;
  - under a separator, `Close save` (`Ctrl+W`), dead with no save open, and `Exit`
    (`Ctrl+Q`).

  When the menu would run past the window's bottom (many saves found and ten recent ones,
  in a window under about 700 points high, such as the 1280 × 691 a 1366 × 768 laptop opens
  at, or one resized down to 600), the
  part from *Open from Documents* down to the last recent save scrolls, so `Open…`, the
  writes, `Close save` and `Exit` stay on screen.

  The commands used on every save stand first, and the two headings say where each save
  comes from, so a discovered save's label is its version alone. They are labels, not
  buttons, in the weak colour, their text where the entries' text starts. Ctrl+Shift+S
  works while a text field holds the keyboard, as Ctrl+S does; Ctrl+W, like the other
  shortcuts, does not. `Close save` asks first when the save has unsaved changes, as an
  open does (the unsaved changes prompt), then shows the welcome panel, as at a start.
  `Exit` closes the window as its close button does, every tool asked first (`core/gui.md`
  "Closing the window"); it is there mostly so that Ctrl+Q, which closes the window from any
  tool, has a place in a menu.

  `Edit` is `Undo` (`Ctrl+Z`) and `Redo` (`Ctrl+Y`), each dead with nothing to
  undo or redo, then under a separator `Copy` (`Ctrl+C`) and `Paste` (`Ctrl+V`), which do
  what the two keys do, on the same target ("Ctrl+C and Ctrl+V" below). `Copy` is dead when
  Ctrl+C would copy nothing. `Paste` is dead only with no target: the window cannot read the
  clipboard before it asks for it, so `Paste` asks egui (`ViewportCommand::RequestPaste`),
  which hands the clipboard's text over as Ctrl+V does, and a copy of another kind changes
  nothing, as with Ctrl+V. A member who does not know the keys finds both in the menu.
  Each one's tooltip says what it will do, in the notices' words: Copy names its copy
  (`Copies /f/'s preset 1`), and Paste the copy's kind and the target (`Pastes the copied
  stats onto Y`, `Pastes the copied preset onto /f/'s preset 1`). Paste names the one kind
  the target takes (stats, Gameplan, preset, formation), not the copy itself, since the
  window cannot read the clipboard before the paste. With several players selected, Copy's
  tooltip says why it is dead, in the Player menu's words: "Acts on one player: select one row".
  On the Squad screen the two act on cells: Copy reads `Copies X's Speed`, and Paste `Pastes into
  the selected cells` (`cell` with one). While no cell is selected both are dead (`No cell is
  selected`), and Copy is dead on an empty cell of Cards held (`The active cell is empty`).

  The picker starts in the folder the last save was opened from, by whichever of the opens,
  remembered in the tool's settings (`last_folder`) across starts: a member who keeps his
  saves in a backup folder of his own is taken back there, where a start in the game's
  Documents folder for the sidebar's version sent him away from it each time. With none
  remembered, or the folder gone, it starts in the newest discovered save's folder, of
  whatever version.

  With no save open, the view under the toolbar is a welcome panel: the File menu's opens in
  the middle of the view, in a titled frame that looks like a dialog but has no backdrop, so
  the sidebar still switches tools (the Ruleset editor's start page is drawn the same way,
  `ruleset_editor.md` "Start page"). The panel draws its entries from the same lists as the
  menu, in the menu's order, so the two never disagree:
  - *Open…*, with `Ctrl+O`: the picker, as wide as the entries under it;
  - *Open from Documents*: each discovered save, labelled by its version, the newest of each
    version with its shortcut, its path in the tooltip; with none found, the line "No PES
    saves were found in Documents.";
  - *Recent files*: the recent saves, when there are any.

  When the Compiler handed over a patch for which no save is open (`plans/team_compiler/gui.md`
  "Row actions"), a line over them all asks for it: `Open the save to apply
  aesthetics_patch.toml to`. The next save opened, whichever it is, opens with the patch panel.

  Its headings are in the strong colour, not the menu's weak one, since the panel has no
  commands above them to stand back from; their text starts where the entries' text does.

  The **recent saves** are the last 10 saves opened or saved, newest first, kept in the
  tool's settings (`recent_files`) so that a start lists the saves of earlier runs, as the
  Ruleset editor's start page does. Each entry reads its version in brackets, then its folder
  and its file name (`[PES 2021] backups\EDIT00000000 - VGL26`), its full path in the
  tooltip: a save's name alone repeats across versions and backups, and its whole path does
  not fit. The version is stored with the path when the save is opened or saved, so a start
  reads no save to label it. A save opened or saved again moves to the front, and one that
  no longer exists is left out when the menu opens or the panel appears, but kept in the
  setting. Whether each exists is asked then, with the Documents search, not on every frame:
  a frame is drawn for every mouse move, and a path on a network share that has gone can take
  seconds to answer.

  With one menu open, the pointer entering another menu's button opens that one instead, as a
  menu bar does (`MenuBar` switches on hover).

  The dropdown and the Live AATF toggle keep their frames beside the unframed menus: a flat
  combo reads as a menu named for a ruleset, and an unframed toggle off reads as a label,
  and the toggle is how a manager finds the check.

  Menus group by what an entry acts on, not by what it opens:
  - the `Savefile` menu holds the whole save's work: the Comparator and Apply aesthetics patch
    first (each reads another file against the save, a second save or the Compiler's
    patch), a separator, Output rosters to TSV, Save formation pictures for a range of teams
    and Multi-team AATF, a separator, Fix database;
  - the `Team` menu ends with the team's files, Import / export team file (the interchange
    panel) and Save a picture of the formations.

  There is no Panels menu: that the Comparator, the patch and the interchange open as floating
  panels says nothing a member looks for them by.

  A floating panel first opens where the drafts' `.panel` stands: 620 points wide (the
  Comparator 570, `README.md` "Comparator"), its top 90 below the window's and its right edge 1 inside the window's. That puts it over the views'
  right columns rather than the player list a member picks from while it is open (egui's own
  first place put the Comparator at the bottom left, over the list). After that it opens where
  the member leaves it, while the program runs. One floating panel is open at a time, as in
  the drafts: opening one closes the other, which would otherwise open on top of it.

  A menu item's shortcut is drawn right of its label in the weak colour
  (`Button::shortcut_text`): Bump all stats `Ctrl+B`, the Player menu's FPC entry `Ctrl+I`,
  Clear visual flags `Ctrl+F`.

  Set all stats and Bump all stats ask for their number on the sentence's own row, the
  field at the dialog's right edge, in line with Cancel under it, at least 12 points from
  the sentence (the draft's `.num-row`): a number field alone on the row under a sentence
  read as a second step. Their buttons say what they do, Set and Add, then Cancel. The field is the drafts' 52-point number box, as wide as the
  quick actions' and the boots and gloves dialog's, not egui's 40-point least widget width.

  **Copy/swap stats** is one Player menu entry, `Copy/swap stats…`, which opens a window of
  that name and not a dialog: non-modal, the view under it usable, dragged by its title bar,
  whose ✕ closes it as its Close button does (`core/gui.md` "Windows"), opening low in the middle, clear of the player list and of the Ability stats column (the
  draft's `drawCopyStats`). A dialog closed after one copy and covered the list; copying one
  player's stats onto several, the usual job, was a reopening per player.

  - Two rows, Source and Destination, by two columns, Team and Player: four dropdowns. Both
    rows start on the selected player, or on the selected team's first player while a team's
    page shows. A team dropdown changed takes that team's first player. A player reads as
    he does in the player list: place, registered position and name (`01 GK REINFORCE EINS`). Each
    Player dropdown is as wide as the longest player of every cup team in the open save, so
    the window keeps one width whichever team is picked.
  - Buttons Copy, Swap and Close. Copy and Swap are disabled while both rows name one
    player, their hover saying so ("The source and the destination are the same player"), and
    while a row's slot is empty, as after an undo that took its player away ("Pick a player in
    both rows").
    Neither closes the window. Each is one undo step and writes a line in the window
    ("Copied X's stats to Y.", "Swapped the stats of X and Y."), so a window that stays open
    shows what it did. Until the first, the line says what they move, more than the ratings
    a member copies for: `Copies height, weight, stats, positions, playing style, stronger
    foot and hand, skills and COM styles.`, or `… stronger foot, skills and COM styles.` on the
    versions before PES 2020, whose player records have no stronger hand. The line wraps under the grid rather than
    widening the window ("Window widths", `core/gui.md` "Other UI components"), and keeps
    the tallest height it has taken since the window opened, so a shorter result after the
    wrapped sentence does not move Copy and Swap from under the pointer.
  - While the window is open, the list's selection moving (a click, Up or Down, a team row
    giving its first player) sets the destination: the source is chosen once, the
    destination per copy. A press in the window takes the arrows, and on Squad Ctrl+V, until the
    list or the table is clicked ("The Squad screen", "The keys and the floating windows").
  - The field set is the parity table's Copy player stats row, for Copy and for Swap.
- **Every action that writes a file or the clipboard publishes a notice**, in the form
  `core/gui.md` "Status bar" gives (the thing first, then what was done to it): Save and
  Save as (`<file> saved (the replaced file is kept once as <file>.bak)`, the brackets only
  when the write replaced a file: a Save as onto a new name reads `<file> saved`; writes that first
  read the file again have a notice of their own, in "Writing a save while its game runs"), Output
  rosters to TSV, the two Generate actions and each team file export (`<file> written`, with
  its detail after: `(team 701 as a PES 2021 Texport)`), the Comparator's Export (`<file>
  written`, SE-GUI-13), an imported ruleset (`<label> imported.`; when it replaced earlier imports,
  `<label> imported, replacing <label> (<file>).`, several joined by ` and `, or `<label> imported,
  replacing the earlier import.` when the one it replaced had its own name and description), the
  Multi-team AATF and Live AATF copies, and Ctrl+C and Ctrl+V (below). The draft's
  `publishNotice` calls are the list; an action added later gets its notice with it.
- **No view draws the tool's name** (`core/gui.md` "Window title": the title bar carries it),
  **nor the open save's path**: the tool's `title_detail` gives it to the idle window title,
  in square brackets, and the toolbar keeps `• unsaved changes` alone, which never takes a
  second row.

  Each view's first line titles what it shows, `<id> <name>`: the player view's `70101 QUADS
  ONLY`, the team view's `701 /3/`, the id in the weak colour, as the list draws ids, and the
  name with its colours.

  The title's ink stands as far below the toolbar's band as the view's first row's ink is
  below its own (about 11 points each on the maintainer's screen), not close under the
  band. The upper gap is measured from the band's line, the bar's lower edge as the eye
  sees it, not from its buttons, which stand 4 points higher inside the band. The gaps are
  even in what the eye sees, not in boxes. A line box holds more room
  under the baseline than over the capitals, so equal box gaps of 7 read as 9 above and 11
  below. The gaps are evened in ink instead: the drafts set the title 2 lower, and the app,
  whose title sat low instead, takes a 6-point margin over it and room under it (11 and 11
  measured).
- **The player view** (the Stats screen): three columns side by side, every panel in them
  framed as the Appearance screen's groups are: a 1-point stroke in the frames' colour, the
  corners rounded as the widgets' are, the content 6 points inside. The frames span the pane,
  from 14 points after the player list's frame to 16 points before the window's right edge,
  so their outer edges line up with the Appearance and Gameplan screens' frames. The 14 are
  the list's 10-point bar strip and 4 more, so the list's 6-point scroll bar has 4 points on
  each side; the pane's own scroll bar stands in its right margin, 4 after the frames. With
  12 between the list's bar and the frames and 8 at the right, the left read as the much
  wider margin, and wider still (22) when the list was short enough to hide its bar. The
  columns stand 8 points apart, and the panels of one column 8 apart too. Skills and Ability
  stats take the width their content needs; General info takes the rest. The frames' top
  edges stand level with the player list's frame, as the Appearance screen's first groups'
  do, so a switch between the two screens moves no frame line. The three columns end on one
  line: each column's last frame runs down to the tallest column's bottom.

  The view's title line starts at the frames' left edge, where the Appearance screen's groups
  start. With the frame's stroke and margin and General info's 6-point inset, its labels stand
  35 points from the list's frame, room for Live AATF's marks left of them (at 36-point gaps
  centred in the pane they were clipped at its edge).

  At the 1280 × 780 window it fits the pane with no scrolling (the draft's check), and the pane
  is never narrower: a narrower window scales the whole UI down (`spec/core/gui.md` "Scaling
  with the width") and the player list keeps its 255 points, so the columns sit side by side
  at every size, each panel in its design's columns, with no wrap to keep.

  Column by column, each panel's title over its content:
  1. **General info**, its column taking the width Skills and Ability stats leave: the
     fields and their labels 6 in from the title, as the ability stats stand in from theirs
     (their cells' padding), so a panel's title heads its body, and the fields ending 12
     from the frame on the right, as the ability stats' boxes do. Main stats under it stands
     the same way.

     At the 1280 × 780 window that width is room for the longest pair label, "Injury
     resistance", 20 points from its box on each half, with the three columns on one row
     beside the 255-point list.

     The two panels split 4ccEditor's General Info by what a member looks for: General info
     says who the player is, Main stats what he plays with.

     General info:
     - Name, then Shirt name, each a row with its label on the left and its field on the right.
     - Then Shirt number and Age, a label-left pair on each of two halves at least 18 points
       apart (the first as wide as the label-left rows' label column, their 20-point gap and a
       box, so its box starts at the x those rows' fields start at; the second ending at the
       panel's right margin, the halves taking the room between). Each box is 54 points wide:
       on the first half at the half's right edge, on the second just after a label column as
       wide as the longest label any version gives the second halves of either panel (PES
       2021's "Conditioning" for Form, below), so the column keeps one width on every
       version, as the Ability stats' does; the two at the half's right edge. The labels start
       where the open save's own longest second-half label needs them (Conditioning on PES
       2021, Accuracy on every other version, 20 points further right), so they stand as near
       their boxes on every version, the room left of them empty, and every second-half label
       of both panels, Captain's included, starts at one x.
     - Then Nation, a combo of the open save's version's nations, each entry `ID - NAME`
       (`231 - SAN MARINO`, the game's own spelling, in its capitals), ordered by ID, so
       typing an ID's digits in it finds that nation, where the number box it replaces
       needed the ID looked up elsewhere. The list opens on the held nation, already in
       view rather than scrolled to from the top: there are over 200. While it is open, typed
       keys pick a nation and scroll to it, as in a browser's dropdown:
       - digits pick the first nation whose ID starts with them, so 2, 3 and 1 land on
         `231 - SAN MARINO`;
       - letters pick the first nation, by ID, whose name starts with them in any letter
         case, so S, A and N land there too (members rarely know the IDs); a space continues
         a name already begun, so `SOUTH S` passes `87 - SOUTH AFRICA` for `312 - SOUTH SUDAN`;
       - a second's pause, or a key of the other kind, starts a new run;
       - Enter, or Space with no run under way, picks the row that holds the keyboard and
         closes the list;
       - one undo takes back every pick made while the list was open, however long the
         pauses between them;
       - Escape puts back the nation held when the list opened and closes it, leaving
         nothing new to undo, however long after the last pick it is pressed.

       Picking at once, not highlighting for Enter to confirm, keeps it one gesture: one
       opening of the list is one change, as in a browser's dropdown, so neither an undo nor
       Escape stops at a pick made along the way. An ID
       the version lacks shows as `ID - ?` and stays until another is picked.

       The nations are the game's, from each version's `common/etc/pesdb/Country.bin` (in
       `dt10`): a WESYS-wrapped zlib stream of records of 1,348 bytes up to PES 2018 and
       1,420 from PES 2019, each record's ID in bits 10 to 18 of its first four bytes (a
       9-bit ID, which the save holds in a 16-bit field) and its English name in its fourth
       70-byte language slot,
       from offset 288. The IDs never change between versions; the lists do (189 nations in
       PES 2015, 191 in 2016, 220 in 2017, 214 from 2018, when six were dropped), and so do
       a few names (`UNITED STATES` until PES 2017, `USA` after). The editor carries the
       seven lists, written by a script that reads the games' files once; it does not read
       them itself, so a save is edited the same without the game installed. They are the
       base game's lists, not the 4cc patch's own table, which renames or adds a few nations
       on PES 2015 to 2017 (EQUESTRIA, OFFSIDE): the cup no longer edits nations. A test
       holds the fixture saves' nation IDs to their version's list; the one they carry that
       their version lacks (23 on PES 2015 and 2016) is the case `ID - ?` exists for.

     **Main stats**, Captain in its title's row, then:
     - Captain stands in the title's row over the second half, its label where Weight's stands
       and its radio centred over Weight's box; its 18-point box overhangs the row by 1.5
       points above and below, so the title stands where a bare title does.
     - Height and Weight, Injury resistance and Form, then "Weak Foot: Usage" and "Accuracy"
       (the two sharing one label), pairs on General info's halves so every box of both panels
       lines up; the four small stats drawn at the game's numbers.
     - Then Stronger foot and Stronger hand (20+), each a two-choice toggle, Left | Right, its
       chosen side filled in the quiet grey of the positions' C (`#5a5a5a`), not the
       selection's blue: a foot or a hand is rarely what a member looks for, and the accent
       would pull the eye to it. The chosen side's word is in the strong text colour and the
       other side's in the normal text grey, so the chosen side reads white (the maintainer,
       2026-11-03).
     - Then Registered position, a combo whose entries name each position in full after its
       abbreviation (`AMF - Attacking Midfielder`, British spelling: Centre Back; the TSV
       output and Set player names to positions keep 4ccEditor's names, Center Back, as their
       parity requires), and Playing style.

     Name, Shirt name, Nation and these four rows share one label column, as wide as their
     longest label ("Registered position"), so every one of those fields starts at one x, and
     each ends flush with the second half's boxes, at the panel's right margin. Every row stands
     6 under the one above, within a block (Name and Shirt name; the pairs; Stronger foot to
     Playing style) and between blocks alike, so with every control 18 tall (the toggles too)
     the rows stand 24 apart, as the draft's `.gen` and `.pairs` gap them.

     Under that **Playable positions**: the 13 positions with C/B/A ratings in five rows by
     line of the pitch, each left wing to right wing (LWF CF SS RWF / LMF AMF RMF / CMF DMF /
     LB CB RB / GK, the midfield in two, GK alone below the others). Each row is centred in
     the panel, and each position's label centred over its ratings (over the B).

     Some members read the grid more easily another way, so a toggle under the title, as far
     below it as the other panels' first rows stand below theirs, picks one of three layouts:
     - **Pitch**, the rows above;
     - **Left**, the same rows starting at one left edge, the block they make still centred
       in the panel;
     - **List**, one position a row, front to back (CF SS LWF RWF AMF LMF RMF CMF DMF LB RB
       CB GK), its label at the left of a fixed-width cell and its ratings at the right, the
       column centred in the panel.

     The choice is a view setting (`positions_layout`, as `scroll_names` is), Pitch by
     default. It is set once and forgotten, so the held choice is filled in the quiet grey
     of the Stronger foot toggle's, not the selection's blue. Every layout shows whole at the
     default window. The grid takes its own layout's height, List's thirteen rows being the
     tallest, so Pitch and Left leave the panel shorter. Where another column is taller, the
     panel still runs down to the columns' common bottom, and the rows stand centred in the
     room under the toggle. A grid held at List's height in every layout kept the switch
     from moving anything, but where the panel's column is the tallest (a ruleset with
     fewer cards, such as DBC7, shortens Skills) it set the whole screen's height and left
     Pitch, the default most members keep, floating in empty room under every panel: a
     bottom that moves on the rare switch costs less.

     The registered position is outlined, its corners rounded as the widgets' are (every
     frame and field in the view is rounded; the theme's own radius, not a second one). The
     chosen rating is filled, so the three tell apart at a glance and an unrated position
     still shows its C:
     - A a deep green (`#129648`) under a white letter,
     - B the selection's blue,
     - C a grey square.

     The letters not chosen are drawn in the normal text colour, darker than a button's, so
     the chosen one stands out; lighter than a disabled letter's, so they do not read as off.
     That is the dark preset's contrast: in the light one the normal text is lighter than a
     button's, as with the unheld segments of the foot and hand toggles.

     A click on a position's label makes it the registered position, the same undoable edit
     as Main stats' combo, where the eye already is when choosing among the ratings.

     A field's label in these panels and in Ability stats is drawn in the normal text colour,
     as the checkboxes' labels are, not the weak one: the weak grey read too dark beside them.
     The label of a field the save's version does not store is the exception, here and on
     every screen of the editor: an ability stat (Tight Possession and Aggression before PES
     2020, among others), Stronger hand before PES 2020, the star before PES 2019, playing
     attitude before PES 2020, Dribbling motion where the version lacks it, a PES 2015 or 2016
     team's colours and Manager ID, and every other control drawn disabled with a `PES NN+`
     tooltip (the `Kit slots…` button is not one: it opens on every version, and outside PES
     2017 its window says the version stores no kit slots). Its label is dimmed with its
     disabled control, as a version-gated card's is, and carries the same tooltip, so the row
     reads as a field this game does not have rather than as one left to fill.
     A label and its field are never closer than 20 points, on the pairs, in the label-left
     rows and in Ability stats.
  2. **Skills**, the Cards used badge in its header, the version's skills (up to 41,
     version-gated) but the active ruleset's tricks or free cards, as checkboxes in two columns
     filled column by column. The columns stand 10 points apart, in every panel of cards: at 14
     the Skills column left General info too little room for Conditioning's label column, and
     the screen ran past the view's right edge.

     Under it **Tricks**, the skills the ruleset's `tricks` card group names, in the game's
     order, two columns filled the same way: a member weighs a skill against the card limit,
     while the ruleset's free trick allowance usually covers a trick, so the two read apart. A
     ruleset with no `tricks` group (VTL's) shows **Free cards** there instead: the skills that
     are free for this player, the same ones the Cards used badge leaves out of its count.
     Skills free only for a tier, a position or the captain stand under Skills on everyone
     else, and move when the player's tier or the captain changes. We do not keep them under
     Free cards on everyone, because a skill there reads as free: a cup's organizer took a
     right count of `9 of 8` for a wrong one over a silver's One Touch Pass, which VTL frees
     for non-medals alone. Neither panel shows when no skill would stand in it.

     - A player no tier matches has under Free cards the skills free for everyone.
     - Several players selected have there the skills free for all of them.
     - The free skills come with the badge's answer, which a worker thread computes. Until
       another player's lands, the skills stay where the last player's stood, so that they do
       not move away and back at each pick.

     Under them **COM playing styles**, the 7 in two columns whose second starts at the
     skills' second's x. Every cell is one line of one height, a version-gated card's disabled
     one as tall as an enabled one, so each row of the two columns shares one y (the draft's
     disabled cells were 2 points taller, and its second column ended 24 points lower).

     A skill's, COM style's or playing style's name, here and wherever one is named (the
     playing-style combo, the AATF rows, the Comparator, the changes lists, the team file
     dialog's notes and the Ruleset editor's summary), is its id's title case read as an
     English title, from one function in `pes_savefile`:
     - GK in capitals;
     - `&` for and;
     - in, on, the and to in lower case after the first word;
     - and `No. 10`.

     So the names read `GK Long Throw`, `Cut Behind & Turn`, `Fox in the Box` and
     `Classic No. 10` (the drafts' `cardName`), where the bare title case drew
     `Gk Long Throw` and `Classic No 10`.
  3. **Ability stats**, ~25 in one column in PES 2017's Edit screen's order on every version
     (PES 2020's Tight Possession and Aggression last), each label beside its number.
     Each stat is named as the save's PES version names it, from one per-version table in
     `pes_savefile` that every surface naming a stat reads (this view, the Squad screen, the AATF
     rows, the changes lists of the Comparator, the patch preview and the `diff` command, and a team
     import's notes), so a member reads the names his game
     shows. Every version's is read off its Edit screen (the drafts' `statLabel`): the ids'
     title case, but
     - PES 2015 to 2019: Header for `heading`;
     - PES 2015: Body Balance for `body_control` and Saving for `catching`;
     - PES 2016: Body Balance for `body_control`;
     - PES 2018: Strength On the Ball for `body_control`;
     - PES 2019: Unwavering Balance for `body_control` and GK Catch for `catching`;
     - PES 2020 and 2021: Offensive Awareness, Curl, Acceleration, Balance and Defensive
       Awareness for `attacking_prowess`, `swerve`, `explosive_power`, `body_control` and
       `defensive_prowess`, and GK Awareness, GK Catching, GK Clearing, GK Reflexes and GK
       Reach for `goalkeeping`, `catching`, `clearing`, `reflexes` and `coverage`.
     PES 2021's screen also calls Form Conditioning, and so does the Save editor on a PES 2021
     save, wherever it names Form: the Main stats panel, the Squad screen's column, the AATF
     rows' rule column and sentences, and the changes lists, `stat_name` giving the name. The
     second halves' label column of General info and Main stats is as wide as Conditioning on
     every version, so the panels do not change their layout from one save to another.

     The labels are left-aligned in one column starting at one x and the numbers in another,
     as General info's are. A short label such as Jump then stands far from its number, which
     the maintainer prefers to the ragged left edge right-aligned labels make. The labels'
     column is as wide as the widest name any version gives a stat, measured once in the
     body font over `stat_name`'s names for every version, so the column, and General info
     beside it, keep one width whichever save is open ("Window widths", `core/gui.md` "Other UI
     components"): sized by the open version's names, PES 2019's Unwavering Balance made it
     wider than on other versions.

  The three columns' titles share one line: Skills' row is as tall as its Cards used badge, so
  it starts 3 points above the columns' top, and the columns start 3 points lower than a bare
  title would. Every panel title of the view stands 6 points above the first thing drawn under
  it (a field's frame, a checkbox), the badge's lower half overlapping that gap: the spacing of
  the team view's titles, so the two views read alike.

  **Appearance** is a screen of its own (its contents below), laid out to show whole in the
  default window, where the collapsing section it was, under the columns, always scrolled.
  When a screen is taller than the pane, the pane's scroll bar floats over the view's right
  margin (egui 0.37's default `ScrollStyle::floating`, which takes no room), so nothing
  shifts when it appears and the view reserves no strip for it. A scenario or a text that
  says "the Appearance section, open" means the Appearance screen shown.

  The pane is one scroll area whatever row is picked, so its offset outlives a pick: choosing
  another player leaves the view where it was (clamped where the new view is shorter), and a
  member editing one part of Appearance player after player never scrolls back to it. A scroll
  area keyed by the player would reset it on every pick.
- **The view fills its pane**: the list and the quick actions under it take the pane's whole
  height, and the detail ends at the pane's bottom, with no margin below that would give the
  pane a scroll bar of its own.
- **Name and Shirt name.** Each label carries a count in brackets, `Name (28/46)`, that follows the
  field as typed: the name's bytes against the open save's field, the shirt name's letters
  against the 18 every version shows (PES 16's 16), so a longer name a PES 20/21 save holds
  reads `(20/18)`.

  The count says how near its limit the field is, the limit being the smaller of the shown
  maximum and the portable one below:
  - in the grey of a disabled card's label (`#5a5a5a`) under it,
  - in the warning amber on it,
  - in the error red past it.

  The field and its count carry one hover: past the portable limit below, its warning; else
  what counts (on PES 21 "Up to 61 bytes: one for a plain letter, two or more for an accented
  letter, and ten for a color code (typed as \x11c and eight hex digits).", "Up to 18 letters. Western European accents (é, ü, ñ) are fine, but other letters
  and symbols are not.").

  The save is where a member writes the names a tactical export carries to a cup of any
  version, so its Name and Shirt name fields follow `pes_savefile`'s portable limits
  (`spec/pes_savefile/operations.md` "Team TOML"):
  - **Name**: the open save's own field (61 bytes on PES 20/21, 46 before), so `(10/61)` on a PES
    21 save (a colour code counts ten, an accented letter two or more). A name past 46
    bytes, which only a PES 20/21 save holds, draws its field with an amber tint, its count red,
    and the hover "In PES 2019 and older the game cuts this name to «…»", the name as
    `crop_player_text` would cut it. A tint of the theme's warning colour, not a pale yellow
    fill: the theme is dark and its text light, which a pale fill would wash out.
  - **Shirt name**: 18 letters on every version but PES 16 (its field holds 16), so `(11/18)`. A
    shirt name the save already holds past 18 (PES 20/21 allow more) is kept, drawn with the
    same tint and the hover "PES 2019 and older show 18 letters of a shirt name (PES 2016 shows
    16)"; an edit may shorten it but not lengthen it, so it can be fixed a keystroke at a time.
  - Nothing more: a warning, never a block on Save, so editing a save stays frictionless.
  - What 4ccEditor's fields do besides storing, kept:
    - a name or shirt name edit sets the player's edited-player flag;
    - a shirt name, and the team's short name, are upper-cased as typed or pasted, whatever
      Shift and Caps Lock say (the game shows both in capitals);
    - Captain is a radio that makes this player's slot the team's captain and is not unticked
      by a second click (the captain belongs to the slot).

    4ccEditor's "Edited/created player" checkbox is not kept: the name and shirt name edits set
    the flag, and so does a Make button that changes the name's colour, or whose tier has a colour
    that the name holds already: without the flag the game doesn't show it. The Team menu's Set edited
    flag covers a team, which is what a member sets it for.
- **Contents 1:1 with 4ccEditor's tabs**, which are the parity contract, but for stronger
  hand. 4ccEditor draws it on its Appearance tab; the player view draws it in Main stats,
  beside the stronger foot. Star rating and playing attitude, which affect no play,
  stand on the Appearance screen, in its Presentation group.
  - **The numbers** are the game's, in 4ccEditor's ranges: abilities 40 to 99, form 1 to 8,
    injury resistance 1 to 3, weak foot usage and accuracy 1 to 4 (these four stored one
    lower), and the Presentation group's star 0 to 7 and playing attitude 0 to 3, each inside the
    field's bit width on every version. A value the save holds outside its range shows as
    stored and changes only when the member edits it: drawing a player never edits him (an egui
    number control clamps the value it draws unless told not to, which would mark him unsaved on
    sight).
  - **The cards' labels** (the skills', the Tricks or Free cards', the COM styles') and the
    Cards used badge's words are in the normal text colour, as the field labels (`Stronger
    foot`, the stats' `Ball Winning`), not the checkboxes' light grey: a card reads as a
    player's field, not a setting. A hovered card's label still brightens.
  - **The skills' Cards used badge** is the active ruleset's, the toolbar's ruleset dropdown's
    (`aatf.md` "Configurable AATF rules"). It reads the player's own tier alone: the tier his stats,
    registered position and height match under that ruleset, as `check-aatf` recognizes it.
    It is not one badge per tier, which a member had to match to the player by eye. It reads
    `Cards used for Gold: 2 of 8`, the tier, the non-free cards and the limit in a chip (the
    draft's `.badge`: the widget fill, corners rounded 2, 4 points of margin across and none
    down), with no `cards` after the count, which the label before it already says. When no
    tier matches it reads `Cards used: No tier matches`, the reason after the colon.

    A special's choice that offers cards (VGL 27's captain: one card, or a COM style, or an A
    position) counts its cards in the limit while it is untaken or taken by a card, so a
    captain at 4 reads `of 5` before he uses it; once a COM style or an A position takes the
    choice, the limit is 4 again. The check resolves a choice only when an option is needed,
    so a limit without it showed the bonus only past the limit (a VGL 27 tester's report,
    2026-11-02).

    A tier check that fails on the player shows `Tier check failed: click to see
    why.` in the error colour in the badge's place, its click opening a dialog titled
    `The tier check failed` with the error. The AATF check never runs the two functions the
    badge asks (`player_tier`, then `card_limits`), so a member's edit that breaks only them
    would otherwise show nowhere.

    That error names a roster slot as the player list numbers it (`slot 04`). The quick
    actions' refusal `Cannot apply the tier` names a tier by its label (`Gold`), not by the
    ruleset's id. An id no tier of the ruleset carries is quoted as the id, the only name it
    has.

    The badge is computed on a worker thread, as the pitch's medal letters are, once per edit,
    player or ruleset, a new run starting only when none is in flight. Its two script calls
    each read the whole team under every candidate height system (a team no quota system
    takes runs every candidate's checks), and take 50 to 70 ms apiece on the maintainer's
    PES 2017 save in a release build. On the UI thread they made each wheel notch over a stat
    box cost over 100 ms, three times that under CPU load. Until the new badge lands the same
    player's kept one stays drawn, and another player's or ruleset's draws nothing.
  - **Appearance** (the draft's `appearanceTab`), top to bottom, each group framed and
    titled, 6 points under a title as on the Stats screen and 4 between groups. On both
    screens a group's content, its first column's labels and controls alike, stands 6 points
    in from the group's title, so the titles read as headings over it:
    - the ownership line, the "Edit aesthetics anyway" switch and its note, while the lock's
      setting is on: first, over everything they govern. While the lock holds, each group is
      dimmed whole: its frame, title and labels as well as its controls.
    - **Full Player Customization**, taking the row's room, with **Colors** (skin, iris, the
      two swatch rows' first squares in line, the squares 2 points apart) at its right.
    - **Strip style**: fifteen settings in three columns by five rows, every label one
      width and every field one width (the two ID boxes as wide as the dropdowns), thin
      lines in the frame's colour parting what belongs together:

      | | | |
      |---|---|---|
      | Boots ID | Sleeves | Inners |
      | Gloves ID (any player's, 0 = normal hands) | Socks | Undershorts |
      | Wrist taping | Wrist tape left | Wrist tape right |
      | Outfielder gloves | Gloves color | Ankle taping |
      | Spectacles | Spectacles color | Shirttail out |

      The lines: under the second row and under the third, across the three columns; under
      the fourth across the first two; between the columns on the first two rows; and at
      the third column's left on the last two. So the blocks are the IDs, sleeves and
      socks, inners and undershorts, the wrists' row, the gloves with their colour, the
      spectacles with theirs, and the two checkboxes.

      The four colours are dropdowns of the colours' names, not swatch rows: beside a
      dropdown a row of swatches read as one more choice of that dropdown. `Outfielder
      gloves` (4ccEditor's "Player gloves" checkbox) is a dropdown, `Off` or `Worn in
      winter`: a checkbox beside the colours read as one of them and did not say when the
      gloves show.
    - **Physique** at the left, its 14 sliders two a row, 82 points long (the suite's are
      110; at 110 Motion beside them wrapped two labels) on rows 34 points tall, which fill
      the group to the height of the two at its right. Its labels stand 6 points in from its
      title, as every group's content does, and the group is as wide as the draft draws it (a first
      build drew it 24 points narrower, Motion moving left with it); **Motion**
      at its right (hunching, arm movement, kick motions, gc1/gc2, two a row, Randomize
      under them; dribbling
      motion 20+), and **Edit flags** under Motion: the six flags in three columns (face,
      hair, physique over strip, motion, base copy), `Copy from ID` on a row under them.
    - **Presentation**, the pane's width, last: `Star rating` (19+, the name managers know it
      by) and `Playing attitude` (20+), one under the other, each with its note at its right:
      "How likely the player is to show up
      as the team's featured player in the pre-match screen." and "How temperamental the player is in cutscenes."
      A note beside its box needs no room of its own, which a note on the title's row took.
      Both are aesthetics, keys of the export (`plans/aesthetics_export/settings_toml.md`),
      so the group is under the lock.

    At the default window the screen shows whole, also with the lock's three lines drawn
    (38 points to spare then, measured on the draft). A second FPC finding, or a narrower
    window, scrolls it.

    Editable, as in 4ccEditor, unless the "Aesthetics from exports" setting is on; see
    `aesthetics.md` "Read-only aesthetics".

    The motion fields' ranges are the version's measured ones (`pes_savefile`'s `motion_top`:
    a 1-based motion runs from 1 to its top plus one, a goal celebration from 0, OFF, to its
    top). **Randomize** sets every motion but the dribbling motion to a value drawn from 1 to
    its shown top, as one undoable edit. 4ccEditor's button (`main.cpp`, `IDB_MOTI_RAND`)
    also draws from 1 and leaves the dribbling motion alone, but caps by two fixed sets
    (PES 15 to 19: hunching 3, arm movement 8, corner kick 6, free kick 16, penalty 4,
    celebrations 122; PES 20+: 5, 10, 10, 20, 7, 162). These give a PES 15 player arm
    movements and celebrations that game does not have (its tops are 5 and 112) and never
    reach PES 18's and 19's last celebrations (127, 140); the measured tops do neither.
- **The team view**: `<id> <name>` as its title (above), in the body text's strong weight
  rather than a heading's size. Then one row holding:
  - the team's name (`Name`, a 140-point box: the title already says it is the team's),
  - short name (`Short name`), its box taking three characters (the game shows a three-letter abbreviation;
    every version stores it in 4 bytes, so a longer one typed would not reach the game as
    typed),
  - colours 1-2 (RGB, each colour's picker and its red, green and blue from 0 to 63 as the
    game's Create Colour editor shows them, `10 20 30`, each number padded to two places
    in the monospace face so the unit keeps one width while a colour is picked, with no R, G
    and B letters, which would make the row too wide for the Kit slots button at the default
    size; labelled `Color 1` and
    `Color 2`; `pes_savefile/operations.md` "Team TOML", the paragraph "Team colours stay
    three numbers"),
  - manager ID (17+) and stadium ID,
  - and a **Kit slots…** button opening the kit slot assignments in a dialog (rarely edited,
    so not a panel that pushes the tactics down; a version that stores none says so in it).
    Each slot's row holds its Number and its Bound team ID, the two words standing once as
    column heads over their boxes (in each row they repeated ten times). The bound id is the
    team's id, as Team ID and Manager ID show one, not the stored number (the id times 64),
    which no member reads anywhere else. Every box is one width, wide enough for six digits,
    so the rows line up and a box does not change width between a 3-digit and a 6-digit
    value. The grid spreads across the dialog's width, each value column centred under its
    head: packed to the left, it left most of the dialog empty on its right. The dialog's
    one button is Close, since a box changes the team as soon as a value is typed.

  The ids share the fields' row, not one of their own, because the Tactics editor below needs
  the height: with a heading-size title and the ids on a second row its last row ended about 5
  points past the 1280 x 800 window's pane.

  The row's units stand 8 points apart, egui's item spacing, as in every row of the drafts
  (the Name and Short name labels are units of their own, 8 from their boxes). A colour's label,
  picker and numbers (the numbers in the weak grey, the picker's swatch carrying the colour), or an
  id's label and its box, stand a space apart (3 points). The ids' grid cells are padded 4
  points on each side (so 12 before Manager ID, 8 between the ids), and each id's box is 46 wide
  (the draft's `.info-grid` number box; egui's is 40).

  Then the Tactics editor (`tactics.md`), whose bench list shows the players only (12 for a 4cc
  team), not the 21 bench-order entries with 9 `(empty)`.
- Version-gated widgets render disabled with a tooltip ("PES 19+") rather than
  disappearing, so the UI stays spatially stable across versions.
- **Undo/redo** across all edits: the single biggest safety upgrade over
  4ccEditor. An undo entry holds the before and after of each model entry it changed (a
  `PlayerEntry`, a `TeamEntry`): the model is plain data, an entry is a few hundred bytes, and
  one mechanism serves every widget, since a widget edits a copy and reports only that it
  changed (`libs/team_widgets`' contract), not which field.

  One entry per gesture: changes from one widget merge into the open entry while a pointer
  button is held or a widget has keyboard focus, so a drag or a typed value is one undo step,
  not one per frame. A gesture ends when its widget loses the keyboard (a click on another
  control, a Tab), so a typed value and the click that follows are two steps even when one
  widget call reports both. Only a widget that takes typing (a text field, a number being
  typed) holds its gesture open while it keeps the keyboard. A button, checkbox, radio, rating
  cell or list row pressed with Space ends its gesture on that frame, so each press is its own
  step and Live AATF checks it without waiting for a Tab.

  A run of steps to one value (wheel notches, arrow presses, a stepper's clicks) merges into
  one entry: ten notches taking a stat from 60 to 70 undo in one press. The run ends:
  - at an edit of another value,
  - at Undo or Redo,
  - after a second with no step (a wheel spun in one go stays one entry; a value nudged again
    a while later is a new one),
  - and when the keyboard moves to another control, so a typed value and the click after it
    stay two entries.

  A run's value is what an entry's merge already keys on, the widget call that made the step,
  on one player or team. The Tactics tab's settings panel reports as one call, so a run there
  spans its sliders and toggles, which a member turning two of them within a second undoes
  together. Edits that are one step by themselves (Copy stats, an import, a dialog's Apply)
  never join a run.
- **Unsaved changes** are the difference from the file as opened or last saved, not the undo
  stack's length: undoing back to the saved state clears the dot. A player's dot covers his
  entry and his roster slot's shirt number.
- Keyboard shortcuts preserved where they earn their keep (Ctrl+S save, Ctrl+F
  clear visual flags, Ctrl+I FPC toggle). Ctrl+I acts on a player, so it does nothing on a
  team row, as the Player menu's entries are disabled there; Ctrl+F is a team operation and
  acts on the selected row's team.

  These, Ctrl+B, Undo and Redo (Ctrl+Z, Ctrl+Y and Ctrl+Shift+Z) and Open's keys (Ctrl+O,
  Ctrl+5 to Ctrl+1) are held off only while a text field holds the keyboard (a number being
  typed is one: its own undo is the field's) or a dialog is open, as Ctrl+C and Ctrl+V are.
  Ctrl+S is held off by a dialog alone. A button, checkbox or rating cell reached with Tab
  keeps the keyboard after Space, and holding the shortcuts off there too left Undo dead until
  Escape, the Space's edit already settled.
- **Ctrl+C and Ctrl+V** copy and paste what was clicked last of three kinds, while no text
  field holds the keyboard (a text field keeps its own copy and paste) and, for Ctrl+C, no
  text drawn on screen is selected (the selection's copy is its text):
  - a player row copies his stats and pastes onto the selected player what Copy stats
    writes, with its rules;
  - a team row copies the team's Gameplan and pastes onto the selected team what a
    Gameplan-only import of the copied team's document writes, players by roster slot;
  - on the Tactics view, the preset selector copies the shown preset and the formation
    selector the shown formation, each pasting onto the one shown.

  On the Squad screen they copy and paste a cell's value instead ("The Squad screen", "Copy
  and paste").

  A list row means the selected row, which Up and Down move without a click, so Ctrl+V after
  Down pastes onto the next row, and so does a row reached with no click since the save
  opened. A preset or formation selector stays the target only while its team's row is
  selected: once the selection leaves that row, by a click or a key, for a player or another
  team, the selected row is the target again, and coming back to the team's row does not bring
  the selector back, so a paste never writes a tactics part that is not on screen. A paste of another
  kind does nothing; each paste is one undo step.

  A copy and a paste each publish a success notice naming what was copied or pasted, since a
  keyboard action that shows nothing leaves a member pressing it twice: `X's stats copied.`,
  `/x/'s Gameplan copied.`, `/x/'s preset 2 copied.`, `/x/'s preset 2 Kick-off formation
  copied.` (a formation's notice names its preset), and `<the same> pasted onto <the
  target>.`, a row's target by its name alone (`Y`, `/y/`) and a selector's in the copy's
  words (`/y/'s preset 3`). A paste that left out or capped something, as one from a save of
  another PES version can, says so in the same notice (`X's stats pasted onto Y; 3 values PES
  2017 does not store were left out.`): the import panel lists those before Apply, and a paste
  has no panel. The tail counts the import's notes: when every one is a key the target does
  not store it reads as above (`1 value PES 2017 does not store was left out.`), and with a
  capped, cropped or unencodable value among them `; 3 values were left out or changed to
  fit PES 2017.`, every notice ending with a full stop as the copy's does.

  The words that name a copy (`X's stats`, `/x/'s preset 2 Kick-off formation`) are also its
  clipboard text's first line, after `# Unlimited Tool Works: `, so a paste in another window
  names the copy from the text alone.

  The copy is text on the system clipboard, so it pastes into another window of the suite, or
  into the same window after another save was opened. The text is a Team TOML document
  holding only what was copied, under two comment lines: the first names it for a person
  ("# Unlimited Tool Works: SURNAME's stats"), the
  second its kind for the paste ("# copied: stats", "gameplan", "preset" or "formation"). A
  player's stats are his `[players.NN]` table's stats keys, a Gameplan the `[tactics]` table,
  a preset `[tactics.preset_1]` and a formation `[tactics.preset_1.formation_1]`, whichever
  preset or formation was shown: the copy keeps no place, and the paste goes onto the one
  shown. Ctrl+V reads the text the window is handed (it hears Ctrl+V only as a paste of the
  system clipboard's text), and writes that copy onto the target as one undo step; text that
  is not such a document, or is of another kind than the target, changes nothing.

  Team TOML, not the records' bytes, because two windows may hold saves of different PES
  versions: the document names its version and its import already converts the values, where
  a record's bytes fit one version alone. It is also the one text form the editor already
  reads and writes, so the copy needs no format of its own, and a member can paste it into a
  message or a file. A Gameplan, preset or formation copy is built from the team alone,
  without its players' tables, so a player whose record the document cannot hold (a stored
  playing style outside his version's list) does not stop his team's tactics from being
  copied; a stats copy needs the players and is not made then.
- In a number field being typed, **Up and Down** step the value by one, as a wheel notch
  does: the suite's rule for every whole-number box (`plans/core/gui.md` "The wheel over a
  value", the arrow keys' paragraph).
- Closing, or opening another save, with unsaved changes prompts: save, discard or cancel,
  over a table of what would be saved or lost, columns Item, Old value and New value. The
  table spans the prompt's width, the two value columns sharing its right part. The prompt is
  as wide as its widest row, up to nine tenths of the window, each row on one line, so a
  renamed player's long name reads in full without a sideways scroll; only a row wider than
  that scrolls. A thin line in the separators' stroke parts each row from the next, so a
  long row's values stay with its item. When the write behind Save is refused, the prompt
  stays up and the save unsaved, with the refusal's dialog over it, so the member can still
  cancel or discard.

  The table has one row per changed field against the file as opened or last saved (the dots'
  baseline, so an edit undone back is not listed), the players' rows first, then the teams'
  own fields. The players run in the All teams list's order, and an edited player on no cup
  team's roster, whom that list cannot place, comes after the rest, in ID order. A row is
  worded as the Comparator panel's are, in the views' terms: the item is the player's
  display name (or the team's name) and the field's label as the view draws it,
  the values as the view shows them. The table is computed when the prompt opens, not per
  frame; players through `pes_savefile`'s `compare_players`, teams through a team twin of it
  over the team, roster and tactics schemas.

  **A player moved in the list is one row** (0.0.2-undo; until it is built a move lists every
  field of every player it shifted). A move trades whole records between player ids, so
  compared id by id every field of each player differs, and the rows say nothing a member
  can read. The session therefore remembers, for each player id, whose record from the file
  it now holds, through every move, undo and redo, and forgets it when the save is written
  or another opened. The table then has one row for each group of players that traded slots
  among themselves: the item is the team's name, the label `Player order`, and the two values
  list the group's slots with the player on each, in the file and now, one slot per line
  (`04 SMITH` over `07 JONES`, beside `04 JONES` over `07 SMITH`), so the two read side by
  side and a long move makes the row taller, not wider. The players' own rows are compared against the record each one
  came from, so a moved player lists only what was edited on him, before or after the move.
  One row per group, not per player, because the players between the two ends of a drag only
  shifted by one slot, and a row each would bury the one move the member made.
  An import of the team can give the players of a group their own
  values back, as when the file was exported before the move. The move then ends with that import, and its row
  goes: were it kept, Reload and Save would replay it, and each player would get the look that a compile has since given another.
  To tell, the values that the group's players hold after the import are compared twice: with those they held before it, and with
  those they would hold had the move been taken back. The move ends when fewer fields differ in the second
  comparison, counted over the whole group, since an import may bring edits of its own. One undo takes
  back the import and brings the move's row back. A move also ends once every one of its slots holds what
  the file has there, or a player exactly like the one it had there, both in the file and now.
  A second move can bring that about when some of the players are alike, as the
  placeholders of a team still being filled are, even after all of them were edited in the same way.
  Were the move kept, its row would show no change and its X would do nothing. Players who became alike only
  since the file was opened or saved keep their move, because Reload and Save needs it to give each slot the right look. A group
  stands under the first team that rosters any of its players, which is its own team: the
  cup's teams share no player, and no other team is shown ("Only the cup's teams are
  shown" above).
- **An X on each row of the toolbar's list and of the close prompt's table** undoes that
  change alone (0.0.2-undo; the draft's `changesTable`). It ends the row, in the theme's error red, centred under the
  head `Undo`, which the header row adds after `New value`: the head tells it apart from an
  error mark. Its column stays at the list's right edge while a wide row scrolls sideways
  under it, so it never leaves the view: the X's and their head are drawn right of the
  sideways scroll area, inside the one that scrolls up and down, each on its row's line. At
  the row's start it would never leave the view either, but there it reads as an error mark.
  Its tooltip is "Undoes this change alone"; hovered, it is highlighted as a frameless button
  is (the draft's `button.frame0:hover`), so it reads as a button. It writes the row's old value back into its
  field as one undo step, so Undo brings the change back, and the list stays open, a row
  shorter. It is no step taken out of the undo stack: later
  steps may build on an earlier one, while a row is a field's difference from the file and
  already holds the value to write. On a `Player order` row the X puts the whole group back on
  their slots in the file, each player keeping the edits made on him.

  In the close prompt the X lets a member drop the one change they did not mean and save
  the rest, which before took a Cancel, a trip through the toolbar's list and a second close
  (0.0.2-promptx). The prompt stays open a row shorter, its answers unchanged. Its last row's
  X leaves nothing to save or lose, so the prompt goes on as it would for a save with no
  changes: the window closes, or the other save opens. Keeping it open over an empty table
  would ask a question with no stake, where Save and Discard do the same.
- The toolbar's `• unsaved changes` is a clickable label (Sense::click, the pointing-hand
  cursor, tooltip "Lists the changes since the save was opened or last saved"). A click opens
  a popup under it holding the close prompt's table (the same rows, computed when the popup
  opens, the table scrolling past 240 points) and none of the prompt's answers. The popup is
  as wide as its widest row, each row on one line as in the prompt, from 460 points up to
  the window's width less 8 points at each side, its whole box; only a row wider than that
  scrolls sideways (0.0.2-popwidth; until it is built the popup stops at 640 points and a
  long renamed player's row scrolls inside it). A click on a row's item switches to what the row
  names: its player, or its team for a team's own row or a `Player order` row (tooltip
  `Click to switch to this player` or `Click to switch to this team`). The list stays open,
  so a member can go through the changes one by one. The prompt's items take no click: the
  prompt covers the view a switch would show.

  The popup closes on a click outside it, Esc, a second click on the label, or any edit, undo
  or redo (its rows would otherwise go stale under it); the Edit menu's Undo is a click outside,
  so the label reopens the list one row shorter. A popup, not a window: the list is a glance
  at what Save would write, read and dismissed, where the panels hold results a member works
  against. Its left edge is the label's, slid left when it would pass the window's right
  edge, so a list wider than the room right of the label grows to the left, as far as 8
  points inside the window's left edge.

  In the table, the prompt's and the popup's alike, a colour's old and new values each draw a
  12-point swatch before its numbers, so the rows carry the colour typed rather than as text.
- Save to the game's own save while its PES runs asks first ("Writing a save while its game
  runs", below); any other file, and another version's game, ask nothing.
- An open save keeps its own version in everything the editor does: its codec, its
  widgets' gating, the PES folder its portraits are read from (the folder of the save's
  version, `tactics.md` "Set PES path") and the game whose running it asks about before a write. The
  editor reads the sidebar's PES selector for nothing, so the selector is not drawn while
  the editor is shown (`plans/core/gui.md` "Sidebar" item 2). A member opening a PES 2017
  save beside a selector reading PES 2019 took the editor to be treating the save as PES
  2019's, and the status bar warning that said otherwise explained a control the editor had
  no use for; with nothing read from the selector, there is nothing left to warn about.

**The Squad screen.** A screen showing a whole team in one table, one
player per row and one stat or card per column, gives a view of the team at a glance and
lets a member edit several players' stats quickly, without opening each player. Its rows
and columns scroll, so a window larger than the default shows more of its columns, with
less sideways scrolling (`plans/core/gui.md` "Shell layout", "A window larger than the
default"). Its content, the title's line included, ends where the other three screens'
frames end, so the right margin stays the same when the screen changes. It is the screen toggle's fourth screen, `Squad`, named for what it shows, the
team's players, as the other three are; `Roster` would read as the Savefile menu's roster
sheet. On it the player list is hidden, since the table shows the same players: only the
Team selector stays, on the row of the screen toggle, and picks the team the table shows; it
lists no All teams there, since the table shows one team. It shows one team, not every player
of the save: under All teams the table would need the player list's team rows between teams,
which every key, block and sort would have to step over, and what a team holds once (its
captain, Live AATF's team-wide issues) would each need its team named.

- Switching to Squad sets the Team selector to the selected row's team: the selected
  player's team, or the selected team row.
- Switching back to Stats, Appearance or Gameplan sets the selector to All teams again if
  it showed All teams before Squad was picked. Otherwise it keeps the team the table
  showed last.

The draft is `docs/prototypes/tools/save_editor.js` (`squadView`).

- **Columns.** Every value of the Stats screen, under its group's heading in the Stats
  screen's order: General info, Main stats (its small stats at the game's numbers), Playable
  positions, Ability stats, Skills, the ruleset's Tricks or Free cards, COM playing styles. A
  value the save's version does not have gets no column, rather than a disabled one, since a
  column of dashes would take the room the table exists to save. The players share the
  columns, so Free cards holds the skills the ruleset frees for everyone, and those it frees
  for some players only are columns of Skills. The slot, the name and the
  registered position stay at the left, and the two heading rows at the top, while the rest
  scrolls both ways. The name is not edited here, but on Stats.
- **Widths don't depend on the team**, so that picking another one moves no column. Names have
  the room that the player list gives them. The playing style's column fits the longest name in
  any version's list, and those of the shirt number, the nation, the height and the weight fit
  three digits. Only the columns of held cards are as wide as the team's own cards (below).
- **Headings** read upwards, so a column is only as wide as its values (a group's last one is
  wider when the group would else be narrower than its name), and give their full
  name in a tooltip that opens at once, since a member scanning for a column cannot wait for
  egui's usual delay. A position's heading is its code, read across. Their row is as tall as
  the longest heading the save's version has, shown or not, so the Show row's boxes and the
  Cards toggle never move the table up or down.
- **The cells' tooltips** (a short card's full name, Live AATF's marks) open at the pointer. egui
  would put them at the left end of what shows them, which here is the whole row. The rows of the
  AATF lists and of the Comparator do the same.
- **Showing columns.** A Show row over the table's right end has a box per group, then All
  and None, then a Cards toggle: All, Owned or Short. Owned replaces the card groups' columns
  with each player's cards in order, the n-th card of every player in the n-th column, so
  they line up and each column is as wide as its widest card; it is for reading only. Short
  is Owned with each card's short name, one word in the name's capitals (AcroClear for
  Acrobatic Clear, ManMark for Man Marking), and its full name on hover, so more of a
  player's cards fit on screen. The short names are the editor's own, since the game has
  none; the draft's `CARD_SHORT` lists them. The boxes and the toggle are a tool setting, as
  the positions' layout is.
- **Cells.** A rating is its letter: A on green, B on the selection colour, C plain and weak,
  so the playable positions stand out. A card is a checkbox, Captain a radio (a team has
  one), Stronger foot and hand L or R.
- **The medal tier.** A player the active ruleset recognizes as a medal tier has his Pos
  cell outlined inside its edge in the tier's colour, with the outline and colours of a
  starter's badge on the pitch (`tactics.md` "A starter's badge"), which also frames a position. Any other tier, a ruleset that
  does not load, or none, gets no outline (SE-GUI-113).
- **Editing, as in a spreadsheet.** Arrows and Tab move, and Page Up and Page Down by seven
  rows; Shift with an arrow, Shift+click or a drag selects a block. Typing replaces the value,
  and Enter or a move writes it into every selected cell that takes it, as one undo step: 88
  typed over abilities and positions changes the abilities. A cell takes only a value its
  control on the Stats screen can set, so 120 over an ability changes nothing. A click
  elsewhere, a save and closing the window also write what was typed, which would otherwise be
  lost. Escape drops it. Space flips the selected cards to the opposite of the active cell's.
  A click on a selected card's box, with several cells selected, as a block or apart, sets
  every selected card to the opposite of the clicked one's, as one undo step, and keeps the
  selection.
  Enter or a double-click on Registered position or Playing style opens its list under the
  cell, which keeps its look, and the pick goes into the selected cells of that column.
- **Copy and paste.** On Squad, Ctrl+C copies the active cell's value, not the player's
  stats: the text the cell shows (88, A, L, a position's code), and 1 or 0 for a card's box
  and for the captain's mark, as plain text, so it pastes into a spreadsheet too. An empty cell of
  Cards held copies nothing. Ctrl+V writes the clipboard's text into every
  selected cell that takes it, as typing it with Enter does, as one undo step, without the
  spaces and line ends around it, since a cell copied in a spreadsheet comes with a line end; a text no
  selected cell takes changes nothing, a stats copy's among them. Each publishes its notice:
  `X's Speed copied.`, `88 pasted into 3 cells.` The number counts the selected cells that take
  the text, those already holding it included: a paste that changed nothing would otherwise
  look like a key that did not work.
- **Cells selected apart.** Ctrl+click on a cell adds it to the selected cells, or takes it
  out, as in a spreadsheet, and makes it the active cell, so cells in different rows and
  columns can be selected together. Ctrl+click on a row's number or name adds that row's
  cell in the active cell's column, so a value lands on players far apart in the roster
  without touching those between them. Typing with Enter, Space on a card, a list's pick
  and a click on a selected card's box write into every selected cell that takes it, as one
  undo step. Ctrl
  with a drag adds the dragged block. Shift with an arrow and Shift+click change only the
  block the active cell is in; the cells added apart stay. Enter keeps the selection; a plain
  click or drag, an arrow, Tab and the Team selector end it. The rows that hold a selected cell are the players selected together
  ("Several players selected" above): their number and name are filled, and leaving Squad
  keeps them selected in the player list; players selected together there come to Squad as
  their cells in the active cell's column. Squad shows one team, and its edits reach only the
  rows it shows: switching to it drops the selected players of other teams from the
  selection.
- **Clearing the selection.** A click on the table's empty space, below or beside the rows,
  writes what was typed and clears the selection: no cell is selected or active, and players
  selected together go back to one, the selected player staying the one whose row held the
  active cell. While nothing is selected, typing, Space, Enter, Ctrl+C and Ctrl+V do nothing;
  a cell's click selects that cell alone, with Ctrl or Shift held too, since there is nothing to
  add to or widen; and an arrow, Tab, Page Up or Page Down brings the active cell back where it
  was. Switching to Squad, picking another team in the Team selector or selecting a player
  outside the table ("The selected player", below) shows the active cell again, on the selected
  player's row.
- **The selected player.** Without players selected together, the active cell's row is the
  selected player: switching to Squad puts the active cell on his row (with several
  selected together, on the first one's), in the column it was in, and switching back
  shows the player whose row it was on. A player selected outside the table while it shows,
  by a click on a Live AATF row, or by an undo or a redo that moves him, takes the active cell
  to his row, which scrolls into view.
- **The keys and the floating windows.** Help, Copy/swap stats, the Comparator and the popped-out
  Live AATF stand over the table without holding it still, so a press decides who has the keys.
  A window takes them when it opens, when it is pressed, and when a link to the help or the Copy/swap
  stats entry is picked again while its window is open; a press on the table, or anywhere
  else outside the windows, gives them back, and so does closing the last window. So with Help
  in front Space flips no card behind it, and Ctrl+V writes in no cell. The rule is not "no window
  open", because Live AATF and the Comparator are kept open beside the table while it is edited. A
  click on a player's Live AATF row gives the keys back too, since the member goes there to correct
  the value, and so does an undo that moves the selection. On the other screens the player list's Up and
  Down follow the same rule. Page Up and Page Down do not: they act with a window in front, and give the
  list the keys. Nor does Ctrl+V there, being the Edit menu's shortcut on the selected player, as Ctrl+Z is.
- **The wheel** scrolls the rows when some are out of view. When they all fit, as they usually do, it
  scrolls the columns instead, down to the right, with no Shift needed.
- **What scrolls away.** The wheel turned while a list is open closes the list once its cell is
  out of view: a pick would otherwise go to a cell nobody sees. Text being typed stays when its cell
  is scrolled away, so that a member can compare it with another row, and the next letter typed
  brings the cell back into view.
- **Sorting.** A click on a heading, `#` and `Name` aside, sorts the rows by its column, greatest first (▼); a second
  click sorts smallest first (▲), a third goes back to the roster's order. Cards held sorts
  by how many. Ties keep the roster's order, and the sort moves no record. The registered
  position sorts in the game's order, goalkeeper smallest, since the codes' alphabet mixes
  defenders with forwards. The sorted column is faintly lighter from its heading down, its
  triangle upright under the heading, where every heading keeps room for it: a row of
  headings that grew with the click would move the table under the pointer.
  In a sorted table an edit or an undo can move the rows too. The active cell stays on its
  player, and so does each cell selected apart. A block is only the rows between its two
  corners, so when it would now cover other players it ends at the active cell, as it does
  at a heading's click: otherwise a second paste would write over players nobody selected.
- **Live AATF.** A cell whose value breaks the ruleset carries the rule's mark (error,
  warning or suggestion) faint behind its value, so the table keeps its size, and hovering
  the cell lists the rules. A rule on a whole group marks the cells that break it: the A and
  B ratings, or the held cards the rule counts. The skill cap counts tricks and no COM playing
  style; the card budget counts both; an unused free card marks the free cards the player holds. A
  rule no shown cell carries (a stat total, a name's colours, a
  hidden group's rule, a fielded position) marks the name, at its cell's right end. A
  team-wide issue (a tier count, a height quota) has no cell: the dock lists it first, as on
  the other screens, and stays under the table on this one.

Improvements policy: each of the above exists to remove a real friction point
(finding players, reordering, fear of misclicks). No animations-for-the-sake-of-it.

---

## Writing a save while its game runs

The command line's half is built: `spec/save_editor/README.md` "CLI", the bullet "Writing a save",
and SE-CLI-03. What follows is the window's.

A save can be written while its own version's PES runs. PES can write the save it holds over
the file when the member leaves Edit mode. PES 2021 does so once a player's screens were opened, even
with nothing changed there, and leaves the file alone when only a team's roster was looked at. PES 2017
does so only after a change, even one undone again; the other versions were not measured. The rule
is one for all of them, because a member told "if you changed anything" could lose a write on PES
2021. So:
- a write made while Edit mode is open can be lost then, unless Edit mode's **Load** (Data
  Management > Load) reads it in first;
- a write made with Edit mode closed stands, and opening Edit mode reads it in without
  restarting the game (seen on PES 2017, and on PES 2021 both the first time Edit mode is opened
  and when it is opened again).

The tool therefore tells the member, before writing, how to keep the write rather than
refusing. We do not refuse, as the first rule did on the belief that the game writes its save
back when it exits: that made a member close the whole game for every edit, which Load makes
unnecessary. A PES reads and writes only its own save: `EDIT00000000` (`EDIT.bin` on PES 15) in
its folder under `Documents\KONAMI`, whichever folder Documents is
(`pes_savefile::discovery::is_game_save`). So only a write to that file is checked: a write to
any other file, or while only a PES of another version runs, asks nothing, since no game ever
writes that file.

- **The window.** Save, Save as… and the unsaved-changes prompt's Save, writing the game's own
  save while its PES runs, first show a dialog naming the game: `If the game's Edit mode is open, leave it
  first: Reload and Save reads the game's changes and adds yours.` Its
  buttons are Reload and Save, and Cancel, which writes nothing (and, under the
  unsaved-changes prompt, keeps that prompt open). The dialog stays open while the member
  leaves Edit mode.

  Reload and Save reads the file it writes, the game's own save, holding whatever the game
  wrote when Edit mode was left, writes onto it each field the member changed in this editor,
  then writes the result. Under Save that file is the one open. Under Save as… from another
  file onto the game's save, it is the game's save: what the other file held beyond the fields
  changed here does not come along. The fields are the unsaved changes, the ones the
  unsaved-changes prompt lists: each record compared field by field with the file as opened
  or last written, a move replayed as the same trade of records. Not the undo history's
  entries: an entry made before an earlier write is already in the file, and replayed it
  would put back a field the game changed since. A field changed both in game and here takes this editor's value, since the member
  is saving here. A shirt number changed here is the player's, not his roster place's: when the
  game moved him to another place on the team, the number goes with him. When the game took him
  off the team, Reload and Save writes nothing, because written by place the number would go to
  whoever holds that place now. Its `Save refused` message names the player's and the team's IDs
  and the file read again, and the two ways on: undo the number change here, or put him on that
  team in the game's Edit mode. There is no plain Save beside it: reading the file again changes nothing
  when the game wrote nothing, and keeps the game's changes when it did, those written before
  this Save included (Edit mode left while the save was open here), which a plain Save would
  write over. Nor does the dialog send the member to Data Management > Load: a step in the
  game that nobody follows, which also drops the Edit-mode changes the game holds.

  The window then shows the file as written, the game's changes included, and the notice
  reads `<file> read again and saved with your changes`, then Save's `(the replaced file is
  kept once as <file>.bak)` when the write replaced a file. When the players and the teams of the
  file read again are those that this editor last opened or wrote, the undo history stays as after
  any Save. When the game changed one of them, the history is cleared: an undo restores whole
  records, and an entry older than the game's changes would write its record back over them.
- **An open save that a compile changed.** A compile writes the players' looks into the save, which
  may be open here. So a Save that has no question to ask about a running game first checks
  whether the open file was written
  since this editor read or wrote it, by the file's write time and size. If it was, Save reads it
  again and adds the unsaved changes, as Reload and Save does and with its notice. It does not
  write the save as it was opened, because that would put the old looks back without a word. Nor
  does it ask, because every other answer loses one side's changes. Save as onto another file still
  replaces that file whole.
- **The command line**, which cannot ask, takes `--edit-mode-closed`, the member's word that
  Edit mode is closed. That is the one state that keeps the write with no step in game after
  it, a step a run from a script or a launcher cannot remind the member of
  (`spec/save_editor/README.md` "CLI", "Writing a save").
- The Compiler's savefile step follows the same rule (`spec/team_compiler/pipeline.md`
  "Savefile update").
- Scenarios: SE-GUI-21 and SE-GUI-117 (the Acceptance section).
