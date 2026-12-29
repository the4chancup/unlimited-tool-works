# Unlimited Tool Works: Save editor plan: Tactics editor

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## Tactics editor

Full parity with 4ccEditor's Tactics tab, drawn in the team view under the team's fields:
- preset selector (1/2/3; the wheel steps it, and the formation selector, as it steps the
  style toggles, wrapping round at their ends) with fluid checkbox;
- the three sliders (support range, defensive line, compactness) and the two numbers in
  attack and defence (stored 1 to 3, `spec/pes_savefile/operations.md`, each a three-choice
  toggle, Few | Medium | Many, rather than a three-step slider whose number a member had to
  hover to read). From PES 2017 on the game's own game plan no longer shows the two numbers
  (`spec/pes_savefile/model.md` "Player/team/tactics model"), and the cups' managers hold
  that the game reads them only while the team's automatic attack and defence levels are
  on. On a PES 17 to 21 save the toggles are therefore labelled **Auto attack level** and
  **Auto defence level** wherever the label shows (the toggle, the unsaved changes list, the
  comparator, a picture's settings column), as the unofficial 4ccEditor labels the same
  bytes there (`Auto Atk. level:`, `Auto Def. level:`); PES 15 and 16 keep Numbers in
  attack and Numbers in defence. On PES 17 to 21 the two toggles are drawn disabled, their stored choice
  drawn as a disabled button is (its box and its dimmed label) rather than on the
  selection's blue faded, which would read as a control still live:
  - with the tooltip "Not editable in the game from PES 2017 on" unless the active ruleset
    allows illegal formations ("Illegal formations" below): a member of a cup on the stock
    game cannot give his team a value the game would never let him pick, while a cup that
    already edits past the game's menus keeps them;
  - otherwise with the tooltip "Used only while Attack/defence levels is on, in Automatic
    settings" while that flag (Automatic settings below) is off, since the game would not
    read the value; switching the flag on enables them at once.

  The managers' reading is not proven: the PES 2017 study found the game plan menu still
  wiring both numbers but not the match code that reads any slider (the spec section above), so
  the labels and the second lock follow the managers until a study says otherwise. Only the
  two toggles are disabled: a pasted or imported preset (a preset pasted or copied from
  another, a Gameplan pasted from another team, an imported Team TOML) still carries its
  numbers, and the AATF check says nothing about them, since the toggles' lock is all a cup
  needs: it stops the one route a member takes on purpose;
- formation settings toggles (attacking styles, attacking area, build up, positioning,
  defensive styles, containment area, pressuring), named as the game names them;
- advanced instructions (2 attack + 2 defense, with target player where applicable);
- set-piece takers (FK long/short/2, CK L/R, PK), captain;
- auto flags (substitution, offside trap, atk/def levels, preset change);
- the three formations per preset, starting eleven and bench order.

The interaction layer is rebuilt around direct manipulation (this is where the
Win32 original hurt the most):

- **The pitch is the editor**: an egui painter canvas draws the formation;
  players are **dragged** to reposition (x/y), with position labels and snapping.
  4ccEditor's per-slot dropdown + coordinate fields remain as a detail popover on
  click, not the primary interface.

  The popover's header is the starter's name and `player <n>` (his roster slot counted from
  1). Under it stand the position dropdown, with no label (its abbreviations say what it
  holds), and Make GK beside it at its own width, the two filling the popover's width. The
  popover's top-right corner sits on the marker's bottom-left corner as it stood at the click,
  and there it stays while his X and Y change, so the fields' arrows stay under the pointer
  rather than moving off with the marker. A press outside the popover closes it, as Close
  and Escape do. An Escape that closes the position list, or ends the typing in a number's
  box, does that alone, and the number stays as typed.

  X (5 to 99) and Y (4 to 47: the game's movable range, `aatf_rules.md` "The illegal
  formation check", clause 2, which a drop's snap keeps to as well; 0 to 104 and 0 to 48, the
  whole stored grid, under a ruleset that allows illegal formations, "Illegal formations"
  below) are steppers: the number with an arrow either side, `⏴` stepping it down
  by one and `⏵` up, each click one edit, clamped into the range (a stored spot past it steps
  back in), each arrow disabled at its end of the range and both for the keeper.

  The arrows take clicks, never the keyboard's focus, as a system spinner's do: Tab goes from
  X to Y, and a focused number steps with the arrow keys, by the suite's rule. A nudge by
  one is a click there, where a drag of egui's `DragValue`, which has no arrows of its own,
  overshoots it.
  While the popover is open, the keyboard's arrow keys step X and Y as well, each key the way it
  points on the pitch: Left and Right step X, Up and Down step Y, Up being towards the opponents' goal. A key
  does nothing where the arrow button for that way is disabled, and a run of presses is one undo
  step. The keys go elsewhere while one of the popover's controls has the keyboard (a number being
  typed, a button reached with Tab), its position list is open, or a dialog or a floating window
  (Help) has the keyboard. Once the popover is closed, Up and Down walk the player list again.

  The number and its two arrows are joined into one box as wide as the number box was (52
  points: each arrow 12, the number 28, room for `104`), so the popover is no wider
  (`slotPopover`'s `num`, the draft's `.spin`).

  The position dropdown lists only the positions his spot offers, as the game's Select
  Position menu does: the two of the drop rule below ("A pitch player dropped on another"), his
  own first when the spot offers neither (an odd save's). A change of his X or Y applies the
  same rule, as one step of a drag does, so a Y typed into another band changes his position
  with it. Under a ruleset that allows illegal formations the dropdown lists every outfield
  position and an X or Y change keeps his position ("Illegal formations" below).

  The editor is **one grid** of three columns (the settings, 422 points; the pitch, 322 with
  its border; the assignments, the rest) and three rows, so every panel lines up with its
  neighbours rather than wrapping on its own. The panels stand 8 points apart, as on the
  Appearance screen, where 6 was too tight:
  1. The **preset bar** (Preset 1/2/3, Fluid formation, then its Copy/swap menu) level with
     the **formation bar** (Kick-off / In-possession / Out-of-possession and theirs), which
     spans the pitch's column and the next: the formations and their menu need more than the
     pitch's width.

     While the shown preset's Fluid formation is off (PES 2015 has no switch, so always), the
     formation selector is disabled and on Kick-off, Kick-off drawn as a disabled button
     rather than on the selection's blue, as the stored choice of a disabled numbers toggle is
     ("Tactics editor"'s second bullet), its hover `Formations 2 and 3 are used only while
     Fluid formation is on`. The game fields the other two only while it is on, so
     editing them there edits nothing a match uses, and switching Fluid formation off moves
     the view back to Kick-off. While it is enabled, its hover is `The game uses formations 2
     and 3 only while the preset's fluid formation is on`, so a member editing the other two
     learns the rule before switching it off locks them.

     It locks even when the other two differ from Kick-off: the view is the manager's and
     copies the game's, and an organizer looking for formations hidden there finds them in the
     formation pictures ("Formation pictures" below, after 0.0.1), a quicker check across
     teams than the view. Their Copy/swap menu stays, a copy into them being how a member
     prepares them before switching it on.
  2. **Formation settings**, the pitch and **Player assignments**, the two panels exactly as
     tall as the pitch (386 points with its border) and level with it. The pitch's border, the
     lineup lists' frames and the player list's rows frame round their corners by 2 points,
     as every framed panel does (egui's group frame, the drafts' `.group`), the turf clipped
     to the border's inner curve.

     Formation settings runs row by row, each offensive setting beside its defensive pair
     (Attacking styles beside Defensive styles, Build up beside Containment area, Attacking
     area beside Pressuring, Positioning beside Defensive line, Support range beside Compactness,
     Numbers in attack beside Numbers in defence: the original's arrangement). Every row is
     the same height, the panel's free height shared among them. Each label stands over its
     control, every control in a box 24 points tall, so a toggle's centre is level with a
     slider's and every label stands the same distance above its control. The settings column
     is as narrow as the widest toggle choice allows ("Frontline Press.", two such choices a
     half).

     Player assignments lists the set-piece takers, the captain and **Join the attack** as
     three rows, one per joining player, all three one picker (below). Each label stands 4
     points under the button above it, which leaves 3 of the panel's height free at its
     bottom. Player assignments and Advanced instructions start 6 points under their titles,
     as Formation settings does.
  3. **Advanced instructions** over **Automatic settings** in the settings column, beside the
     **starting eleven and bench** lists, which span the other two columns, each list half of
     them (twelve 18-point rows, padded 4 points top and bottom: the eleven with a row to spare,
     which the bench uses for its twelfth player), the two sides' bottoms level.

     A row's position (the formation's for a starter, the registered one on the bench) is
     drawn in its group's colour, the pitch badge's (below, "A marker"), so a list reads as the
     pitch does at a glance. A name is never drawn in its position's colour, but in the text
     colour, or in its own colour codes' colours (`names`, `README.md` "`libs/team_widgets`").

     Advanced instructions is one grid: the headers Attack and Defence over their columns,
     each instruction's number (1, 2) beside its two combos, each target under its combo.
     Automatic settings is one grid of two columns of 24-point rows (Substitution beside
     Preset change, Offside trap beside Attack/defence levels), its panel grown to the lists'
     bottom.

     Substitution is a combo naming the game's choices in the game's words. Measured in game:
     OFF 0, Very Late 1, Flexible 2 on PES 15, 16 and 21, Very Early 3 on PES 21. Every
     version's screen lists the same four in that order (looked at on PES 15, 16, 17, 18, 19,
     20 and 21; the words are read off PES 2017's), so each version's stored values are read
     as PES 21's and the combo offers the four. A stored value outside them is shown as its number, so the combo
     never misreports the save.

  The grid is laid out at the design width. A narrower window scales the whole UI with its
  width (`spec/core/gui.md` "Scaling with the width") rather than rearranging it, so the grid
  has no narrow fallback. A shorter window scrolls the team view to reach its last row rather
  than squeezing it in.

  After 0.0.2, a remembered view setting picks the grid's **arrangement**: this one, or
  4ccEditor's, which some members know better (the formation settings below the pitch or
  left of it, drafted from 4ccEditor's own screen). Each arrangement is a fixed grid with its
  own draft and its own layout tests. The panels are never moved or resized freely: a free
  arrangement leaves no layout to check against a draft, and each panel, drawn today for one
  width, would have to reflow at any width, the pitch included.
- **The pitch looks like the selected game's own formation screen** (Edit, Teams, a team,
  Game Plan, Team Sheet/Edit Position), each starter shown as the game shows him, by his
  portrait, read from the selected game's `download/` CPKs when that folder is found and holds
  one.

  Each version draws its own screen's pitch (the open save's version, the game the member
  checks the formation in, even where the sidebar names another), since the versions' pitches
  differ (PES 2017's has seven bands to PES 2021's eleven, darker turf, a coarser grain and
  smaller boxes and circle) and a member checks a formation against his own game. Measured so
  far: PES 2017 (0.0.1's version) and PES 2021. PES 2019's (VGL 27's version) is PES 2021's:
  on 229 captures of its Formation screen, the markers taken out by a per-pixel median of
  the turf, it has the eleven equal bands, turf within two of PES 2021's on each channel
  (dark `#2f5a1f`), the halfway line on row 192, the penalty box 159 by 66, the goal area 22
  deep and a circle of radius 37.5, so it draws PES 2021's as it is. PES 2018's is PES
  2017's: on two half-size pictures of its Formation screen the pitch is 320 by 382, seven
  bands with their edges on PES 2017's rows within a pixel, the halfway line on row 191 and
  PES 2017's two greens (`#1f4b17` exactly, `#2b5c23` to its `#2c5d24`), so it draws PES
  2017's as it is. PES 2020's is taken as PES 2021's, unmeasured. PES 2015's and PES 2016's
  are screens of their own (another shape, other lines and markers: worklog, the
  after-0.0.2 list) and come after 0.0.2; until then both draw PES 2017's, the nearer of the
  two built (PES 2016 shares its seven bands, row scale and boxes).

  The reference is each screen's own pitch texture and the screen, which draws that texture at
  two thirds of its size (mean luma difference 1.7 of 255 to a 1280 x 720 capture of PES
  2021's, 2.2 to the maintainer's screenshot of PES 2017's). The texture is the 480 x 576 pitch
  with faint lines in the atlas of `common/menu/general/gamePlan.bin`: PES 2021's in
  `Data/dt11_x64.cpk`, which the 4cc patch does not replace; PES 2017's in
  `Data/dt11_win.cpk`, whose copy in the 4cc patch's `download/4cc_01_db.cpk` has the same
  pitch pixels.

  The canvas is drawn at that scale, 320 x 384 on every version (PES 2017's screen shows 382
  rows of it, its last two being the texture's padding). It is painted from these measurements
  rather than from the texture, which is Konami's and which a member without that game does
  not have:
  - **Turf**: horizontal bands, dark at both ends, with the texture's grain (a fixed noise
    of the given luma deviation), painted at the texture's size, 480 x 576, and drawn at two
    thirds with linear sampling as the screen draws the texture: the scaling softens the
    grain as the game's is (PES 2017's on screen: 4.4 on the maintainer's screenshot, 4.3
    predicted from its texture), where the same noise painted per canvas pixel looks
    coarser:

    | | PES 2017 | PES 2021 |
    |---|---|---|
    | Bands | 7: the inner five 53.3 tall, the top one 58, the bottom one 59.3; the middle one light, centred on the halfway line | 11 equal |
    | Dark, light | `#1f4b17`, `#2c5d24` | `#2d571d`, `#35602a` |
    | Grain | 6.8 | 3.5 |

  - **Lines**: white at 20% opacity, 2 px wide (canvas y and lengths to the line's centre);
    no touchlines and no spots (the textures have none). The halfway line; the centre
    circle; each penalty box, centred; each goal area, centred; each penalty arc, about the
    penalty spot, drawn outside the box:

    | | PES 2017 | PES 2021 |
    |---|---|---|
    | Goal lines, halfway line | canvas y 0 and 382, 191 | 0 and 384, 192 |
    | Centre circle radius | 29 | 37 |
    | Penalty box, wide by deep | 130 by 52.3 | 160 by 66 |
    | Goal area, wide by deep | 62 by 15.7 | 74 by 22 |
    | Penalty arc: radius, spot from the goal line | 28.5, 38 | 36, 44 |

  - **A slot's spot** is its marker's badge centre, at (12.8 + 2.827 x, 363.8 - 6.793 y) on
    the canvas: x 0 to 104 across the width, the halfway line (canvas y 192) at y 25.3, the
    attack end up. This is the screen's own mapping, fitted on the ten outfield slots of /3/
    (the 4chan Cup save) within half a pixel, and PES 2017's (twenty badges of two
    screenshots, each within 0.06 of a whole stored y). A drop snaps through the same
    mapping.

    The keeper's marker is drawn where the screen draws him, badge centre at canvas
    (160, 358.5) on both (PES 2021's goal-area line, 7.5 above PES 2017's), not through the
    mapping, which would put his stored spot 15 px higher. That stored spot is (52, 3) in
    every one of the PES 2021 save's 1,890 formations, and the editor never moves it.

  When the PES folder is set, the game's own pitch texture replaces the painted turf and
  lines, read from the install's `gamePlan.bin` as the placeholder portrait is (a `download`
  CPK's copy winning) through the `apk` crate (`libs/apk.md`, which says where each version
  keeps it), and drawn at two thirds as the screen draws it. That is PES 2017 to 2021: PES
  2015's and PES 2016's textures come with their own screens, since under PES 2017's
  markers their other shapes would put the markers off their lines. The painted pitch stays
  for every other case, as the placeholder's drawing does. The texture is read once per PES
  folder and version, not each time the window comes back as the portraits are, since no
  export replaces it. A formation picture
  carries the game's pixels too, as the screenshots members already post of their
  formations do. A picture saved without the pitch's grain is painted in flat bands, since
  the game's texture has its grain.
  - **A marker**, top to bottom: the portrait, the whole 128 x 128 texture drawn 50 x 50
    standing on the badge (the cup's portraits carry their own padding and any ribbon); the
    badge, 50 x 14 under the 50-point portrait, `#242b2d`, corners 2, the position's
    abbreviation at its left in its group's colour (forwards `#ff2c77`, midfielders
    `#57e42b`, defenders `#00d2ff`, keeper `#ffde00`) and his overall at its right in white,
    both at 11.5 pt and 2 in from their ends as the game's ink is (measured on a 720p
    capture), a medal's outline round it (both below, "A starter's badge"). At 11.5 the
    widest pair, a three-letter position and an overall of 100 or more (`CMF 109`), measures
    44 and leaves about 2 between them; where the two come close their colours tell them
    apart. The badge is not widened for it: a wider badge stood off the portrait's edges.

    The name is drawn in its colour codes' colours (white where it has none: the screen draws
    them as its lists do), 13 px below the badge's centre, centred, or from the badge's left
    edge and cut to the badge's width when wider. A wider name scrolls as the game's does
    (measured on four names over 30 s captures): every 13.5 s it scrolls left at 40 px/s
    through one loop, its width plus a 16 px gap after which its start follows, so it ends
    where it began, and holds still the rest of the period. A name that fits never moves.

    A **Scroll** checkbox right of the formations' Copy/swap, on by default and
    remembered in the tool's settings as Live AATF is, holds every wider name still at its
    badge's left when off (a view setting, not an edit: no undo entry, no unsaved dot). Its
    hover: "Scroll long names on the pitch, as the game does. Off,
    they stand still, cut short." (the label was `Scroll names`; the bar needed the room).

    A **Portraits** checkbox stands at its right, on by default and remembered the same way.
    Off, a player is his position badge and name alone, where they stand with the portrait:
    eleven portraits hide the shape a manager is trying to read. Its hover: "Show the
    players' portraits on the pitch. Off, the formation's shape is easier to see." With the
    portraits off the captain's mark stands on the badge's top edge at the badge's left end,
    and Live AATF's cross stands on the badge too, centred, its lower ends touching it, where
    both would otherwise float over the turf. The corner brackets (a selected marker's, an
    armed role's candidates', a drop's target) frame the badge then, their upright arms
    shortened to its height, and a marker takes clicks and drops from its badge's top down:
    a portrait not drawn would take a click meant for the badge above it, and brackets
    around it would frame empty turf. The badges stay where they stand with the portraits.
    Each
    name's period starts when the pitch first shows it, still first. The game staggers names by
    a rule not established (two names 2.1 s apart); the editor's start together when the team
    view opens, until the game's delays are measured (a worklog step after 0.0.2).

    The captain's mark, a white rounded box with a black "C", 12 x 11, outlined 1 px in the
    badge's colour (`#242b2d`, as the game's: on a light portrait the white box would
    otherwise have no edge), sits 5 px above the badge over the portrait, its outline 1 px
    inside the badge's left edge (measured on a 720p capture).

    A starter whose portrait the editor cannot show, for any reason, shows a placeholder in
    its place, drawn as a portrait. The reasons are none in the CPKs, one that
    does not decode, a folder, list or CPK that cannot be read, no PES folder set, or one still
    being read, which would otherwise draw nothing and then the portrait. The placeholder looks
    like the selected game's `common/render/symbol/blank/player-dummy.png`, a 128 x 128 PNG in
    one of three versions (PES 2015; PES 2016-2018; PES 2019-2021), but it is the suite's own
    drawing of each: an SVG in `resources/portraits/`, drawn from simple shapes in the game's
    colours and proportions (not traced), rendered by a script to the 128 x 128 PNG the binary
    embeds. They are drawn, not copied, because the suite ships Konami material only to make
    files the games read.

    When the PES folder is set, the game's own `player-dummy.png` replaces the drawing, read
    from the install: a `download` CPK's copy if one holds it (a later CPK winning, as for
    portraits), else the base CPK that holds it in every version (`dt15.cpk` in PES 2015,
    `dt15_win.cpk` in 2016 and 2017, `dt15_x64.cpk` from 2018, in the install's `Data`
    folder; a census of the seven installs, 2026-11-21). It is read only when a portrait the
    pitch or a picture asks for turns out absent or undecodable, and at most once per folder
    and version, a range of pictures included. A team usually has a portrait for every
    player, so reading a base CPK's table up front would be work for nothing. The drawing
    stays for every other case: no PES folder, a PES folder that cannot be read, a file not
    found or not decoded, and the moments before the game's copy is read. A `download` list
    or CPK that cannot be read still leaves the base CPK's copy, which is what the game
    shows then.

    Markers are drawn from the top of the canvas down, a lower marker covering the one above
    as the game's do (the keeper's portrait over a centre-back's badge), the dragged one last;
    a press or a drop hits the marker drawn on top.
  - **Portraits** come from the selected game (the sidebar's PES and the "PES folder"
    setting): the CPKs its `download/DpFileList.bin` lists, a later CPK's portrait winning
    as in game, at the path the Compiler writes portraits to (`player_<id>.dds` up to
    PES 2018, `<id>.dds` from PES 2019; a WESYS-wrapped DDS unwrapped). The list and the
    CPKs' tables are read, and the shown team's portraits decoded, off the UI thread.

    They follow the game's CPKs through the session: each time UTW's window comes back into
    focus, or the Save editor is shown again after another tool, the list and the tables are
    read again, so a member who compiles a portrait (or copies in a facepack) and comes back
    sees the new one. The old one stays shown until the new one is read. Iterating on a
    portrait this way is one of the reasons the editor shows them; read once per PES folder,
    the old ones stayed until UTW restarted.

    A CPK is open only while something is read from it. Windows refuses to move a file over an
    open one, so with the CPKs held for the session, a member with a save open could not
    replace one by hand.

    A folder, list or CPK that cannot be read leaves every marker with the placeholder, the
    reason logged. A listed CPK that is missing counts as one that cannot be read: the game
    then loads none of `download/`'s CPKs (the Compiler's `dpfilelist_cpk_missing`), so
    portraits from the others would show what the game does not.

    The DpFileList reader is `cpk`'s and the portrait path `pes_savefile`'s, shared with the
    Compiler, so the editor finds a portrait wherever the compiler put it.
  - **The screen's selection marks** are reused for the editor's states: the open popover's
    marker gets the selected player's corner brackets (`#14fbff`), and every marker the armed
    assignment mode can take gets the candidates' (`#ff4e7f`), each a 50 x 50 box of corners
    around the portrait. A join member while join mode is armed has its badge filled
    `#005c80`.
  - **The formation's name** sits in the pitch's bottom-left corner as the screen writes it
    (`3-3-1-3`): the ten outfield slots counted by the row of the playable positions grid
    their position belongs to, back to front, an empty row left out: LB CB RB, then DMF CMF,
    then LMF AMF RMF, then LWF CF SS RWF. The keeper never counts and the spot plays no part.
    Read off PES 2021's screen on four teams' eight formations (an AMF given CMF at his own
    spot turns `3-3-1-3` into `3-4-3`; DMF DMF CMF LMF RMF SS CF reads `3-3-2-2`, the wide
    midfielders with the AMF, not the CMF). The grid's rows and the name are one table, so the
    two cannot disagree. It names the shown formation of the shown preset: a slot's position
    change updates it, a drop's included (the pitch-drop bullet below).

    The label is white, its digits 15 pt tall at the pitch's scale, its ink 7 pt in from the
    pitch's left edge and its bottom 6 pt up from the bottom edge (measured on the 720p
    capture), drawn after the markers so a low marker never covers it.

    The typeface need not be the game's, but the stroke must match the game's label, about 3 px
    on its 15 px digits. The label is in the body font's semibold
    (`resources/fonts/RobotoFlex-Semibold.ttf`, Roboto Flex cut at weight 600 and the
    regular's optical size, SIL OFL 1.1 as the regular). That is a font family of its own (the
    semibold, then the body chain's fallbacks), at 20.5 pt (digits 15.2 pt tall), the text
    placed 6.5 pt in for the face's 0.6 pt left bearing.

    We use Semibold, not Bold, because egui's dark-mode text alpha (`2c - c²`) thickens
    strokes: drawn so, Selawik Semibold's verticals measured 2.97 px against the game's 3.01
    and Bold's 3.41. Roboto Flex's semibold stem is 3% wider than Selawik's, so about 3.05
    drawn (inferred from the outlines, not measured on a render). It is the one text in the
    suite not in the regular weight. The formation pictures (worklog 8.33, after 0.0.1) carry
    it in every cell.
  - **Set PES path**: the portraits are read from the PES folder of the open save's
    version, whatever the sidebar's selector holds: the common settings resolve a folder
    for any version (`plans/core/gui.md` "Settings menu": the main row's `**`, or the
    version's own row), and a PES 2017 save drawn with PES 2019's portraits, or with none,
    because another tool last targeted PES 2019 was wrong. While that folder fails the exe
    check for the save's version (`plans/core/gui.md` "Live exe check", the same function
    asked about the save's version: no folder, no PES exe in it, or another version's
    exe), a `Set PES path` button stands in the pitch's bottom-right corner, in the room the bottom penalty
    box leaves: centred between the box's right line (its outer edge) and the pitch's right
    edge, its bottom as far from the pitch's bottom edge as its sides are from those two.

    It is drawn selected, in the selection blue with its label in the selection's text
    colour, as the Compiler's Upgrade DpFileList button is, so it reads as a button and not
    as a notice: a plain button's grey fill reads as a patch of the grass, and a grey outline
    around it still read as a message. Its side padding is 2 points, not a button's 4, so it
    fits PES 2018-2021's corner: their box is 160 points wide, PES 2017's
    130, which leaves 79 points beside it against 94. The margins are about 9 points on PES
    2017 and 1.5 on PES 2018-2021 (the label 72 points at the body font).

    Its tooltip reads `The players' portraits are read from the PES <year> folder`, the
    year the save's (`PES 2017`), then what the check found, as the selector's tooltip
    words it. The portraits come from the PES folder, and a member who never reads the
    readme would see only placeholders and take them for the editor's best. With the
    selector not drawn in the editor, this button is the one place the editor says the
    folder is wrong.

    The button shows for another version's exe too: that folder gives the wrong game's
    portraits or none. It asks the shell's check, never one of its own, so the selector, in
    a tool that draws it for the same version, cannot disagree with it, and it is gone as
    soon as the check passes.

    It opens `rfd`'s native folder picker and stores the pick as the running-PES notice's Fix
    PES path stores its folder (`plans/core/gui.md` "Settings menu", one function), for the
    save's version: `pes_folder_path` with the version's year written `20**` when the
    folder's own name holds it, or that version's own row once any version has one. The
    check runs again and the portraits are read from the new folder.

    It is a widget placed over the pitch after the markers, as the formation's name is drawn
    after them, not painted on the pitch, so the formation pictures never carry it.
- **Lineup by drag-and-drop**: the starting XI and bench are drag lists, and every drop
  swaps two players: a row dropped on a row of its own list exchanges the two (the bench
  as the eleven: the game's own game plan swaps two bench players picked one after the
  other, and a drop that shifted the rows between would be the one list behaving
  unlike the others), and
  **dragging a bench player onto a pitch player swaps them** (and vice versa). While a
  drag is held over a row, that row, the one the drop replaces, is outlined in the
  selection colour (the draft's `.dragover`), so a member sees whom the drop swaps out.
  The arrow-button ordering UI is gone.
- **Click-to-assign roles**: "players to join attack" (and other
  pick-N-players settings) are set by clicking players on the pitch in an
  assignment mode; the three dropdowns are gone.
  - Join the attack shows its three players as three rows (`Unassigned` where fewer join), and
    any row arms the one join mode, all three highlighted, in which pitch clicks add and
    remove up to three.
  - Set-piece takers get the same treatment with a role palette.
  - So does an advanced instruction's target: its chip under the instruction arms a mode in
    which one pitch click writes the clicked starter and disarms, the chip enabled only while
    the instruction takes one of ours.

  No note explains the armed mode: the highlighted chip and the candidates' corner brackets on
  the pitch say it. It ends when the pitch of another team or another screen is shown, and an
  instruction's target also when another preset is, because a click on a marker there would change
  what the member no longer has in mind. The mode of a target also ends when its instruction is changed
  to one that takes no player; otherwise the next click on a marker would do nothing. An undo or a save leaves the mode on, so a wrong click in the
  "Join the attack" mode is undone without arming it again.
- Copy/swap preset and copy/swap formation are two small menus, on the preset bar and the
  formation bar, each acting on the selected preset or formation: a copy to, then a swap
  with, each of the other two ("Copy to 2", "Copy to 3", "Swap with 2", "Swap with 3" from
  preset 1; "Copy to In-possession" and so on for a formation), four entries rather than the
  nine pairs of 4ccEditor's menu tree (its 18-item menu is not kept).
- **A starter's badge shows his overall and his medal tier**, as the game's shows the
  overall. The overall is his per-position overall at his slot's position (the formula the
  pitch drop's rule uses, below), so a position change on the popover or a swap redraws it;
  it equals every overall read in game, on PES 2017 and on PES 2021.

  A player the active ruleset recognizes as a medal tier (the tier ids `gold`, `silver`,
  `bronze` every ruleset shares) gets a 1.5-point outline inside the badge's edge in the
  tier's colour:
  - gold `#cc9900` (the tier's name colour),
  - silver `#c0c0c0`,
  - bronze `#8c4a20` (far darker than the metal's `#cd7f32`, which a thin outline let pass for
    gold: on an outline this thin the tiers' colours must differ plainly).

  Any other tier, a ruleset that does not load, or none, gets no outline. An outline, not the
  badge filled in the metal: on the three metals the position colours read at a contrast of
  1.0 to 2.4 and white at 1.8 to 3.1. Join mode's fill (`#005c80`) replaces the dark one under
  the outline while armed.

  The medals are read off the drawing thread (23 script calls, about 95 ms on a PES 2021
  team), so the outlines appear a moment after a team or ruleset is picked. An edit re-reads
  them too, since a tier may test where a player is fielded (`fielded_only_at`), but the
  badges keep the team's last outlines until the new reading lands: dropping them all
  meanwhile made every outline blink at each drag on the pitch.
- **Formation pictures.** Built after 0.0.1, which ships without them.

  **One team.** The Team menu's "Save a picture of the formations…" writes one PNG of the
  selected row's team through a dialog of the tool's own, not rfd's save-file dialog, since a
  native dialog cannot hold the checkbox the range dialog has too. The dialog holds:
  - the folder last used (the tool's `formation_pictures_folder` setting, which the range
    dialog shares) with Browse for rfd's folder picker; until a member picks one it is the
    setting's default, `formations`, a relative path that starts from the program's folder
    as the Compiler's folder settings do;
  - the file name `<name>.png` filled in: the team's name less the characters a file name
    cannot hold (`f.png` for /f/), or its id when nothing is left. A range writes the same
    names, so a team's picture has one name whichever dialog wrote it;
  - the checkbox "With each preset's settings beside its row", which leaves the file name as
    it is: a member needs one kind of picture, so after a change of mind the new kind replaces
    the old one in the folder. It is unticked at first and remembered as the folder is, shared by both dialogs, since a
    member who wants the settings in a picture wants them in the next one too;
  - the checkbox "Portraits", which starts as the formation bar's Portraits is each time the
    dialog opens. A change here is this picture's alone and is never written back to the
    bar's setting: a member who keeps portraits off and wants them in one picture finds them
    still off afterwards. Its hover: "Draw the players' portraits in the picture. Off, the
    formation's shape is easier to see.";
  - and the checkbox "Without the pitch's grain (smaller file)", unticked by default and
    remembered as the folder is, shared by both dialogs. The grain is noise, which PNG cannot
    compress, so a picture without it is smaller, which matters when a cup's worth is
    shared. Its hover: "Paint the pitch in flat bands, without its grain. The picture looks
    plainer and its file is smaller, which helps when sharing many." (how much smaller is
    measured when the pictures are built; the hover claims no figure).

  Labels and fields sit on one grid, every field starting at one x. A name already in the
  folder shows before Save: the File name box takes the warning fill (the visuals'
  `extreme_bg_color` drawn a quarter toward the theme's warning colour, as General info's name too long
  for its field) and the hover
  `Already in the folder: Save replaces it.`. The folder is looked in when the name or the
  folder changes, never per frame. Save then replaces the file with no question, as the range
  dialog does; the picture is written and a success notice names it
  (`<file> written to <folder>`),
  with an Open folder action.

  **The picture.** The whole picture stands on the theme's panel colour. At its top are the
  team's name in its colour codes' colours, its id and the save's version (a folder of
  pictures from several saves would otherwise not say which game each came from). Then one
  row per preset, labelled "Preset n",
  with "Fluid On" or "Fluid Off" under it in the text colour (PES 2016 on), with or without the
  settings. Each cell is the pitch as the view paints it at its own 320 x 384, the formation's
  name in its corner, with none of the view's states (no drag, corners or join fill, a wider
  name held still at the badge's left), and no Live AATF crosses: most teams of a range have
  no check held, and a team's picture reads the same whichever dialog wrote it.

  The columns are the three formations under their names. A preset with fluid formation off
  draws its Kick-off formation alone, the room beside it empty, unless one of its other two
  has a shape of its own. Then it draws all three, as a fluid preset does, since a team can
  hide formations there and switch Fluid formation on in a match, and the picture is the
  organizers' check (PES 2015, with no switch, draws Kick-off alone). A formation has
  Kick-off's shape when its stored spots pair one to one with Kick-off's, each within 3 on
  both axes, whoever stands on them and whatever position they are labelled with. We compare
  shapes, not whole formations, because some teams hide a copy of Kick-off with a few players
  traded (45 of the 1,276 hidden formations in a PES 2021 cup save), and drawing it would
  show three copies of one shape as if the team hid another. The leeway of 3 covers copies
  with a spot or two nudged (/kfg/'s VGL 27 preset 1, its forwards 2 further up and its two
  CMFs 3 apart sideways), which read as Kick-off's shape on the picture. A real second shape
  moves more: the nearest in the PES 2020 and 2021 cup saves moves five spots by up to 8.
  The other two are drawn
  at 60% opacity over the background (darker on the dark theme, paler on the light, receding
  either way), so they read as unused, perhaps left there forgotten by the manager, rather
  than as a fluid set. A team whose every row draws one formation gets one column and no
  column heads (a lone "Kick-off" would name a switch the team never makes).

  With the settings, a 240 point column at the grid's right lists each preset's settings level
  with its row, in the Tactics editor's order: the Formation settings' offensive then
  defensive half, the Advanced instructions (PES 2017 on). Each target stands on a line of its
  own under its instruction, at the value's x after `↳` (the symbols font's), where on the
  instruction's line after an arrow a name had only the room the instruction left.

  A label is in the text colour and its value strong at 120 points, values named as the
  editor's controls name them, full length. The column holds the widest fixed value
  (Attacking Full-Backs) with a few points to spare, and a target's name longer than that is
  cut with an ellipsis, rather than every picture widened for the few long names (up to 282
  points among the sample saves' players) and left with empty room on the right.

  The team's Automatic settings, which no preset owns, are one line under the grid. The pitch
  painter is one function the view and the picture share, taking the formation it paints.

  **A range of teams.** The Savefile menu's "Save formation pictures for a range of teams…"
  writes one such picture per team whose id lies between two teams picked in combo boxes on
  one row, `Teams`, the first, `to`, the last. It picks them as Multi-team AATF picks its range:
  - the save's teams, each its id and name as Multi-team AATF's pickers show them, the
    save's first and last by default, not typed ids, which a member would have to look up;
  - the right end lists only the teams from the left one on and follows the left one when it
    passes it, so the range is never reversed.

  The row ends in the count ("4 teams"), right-aligned where the folder row's Browse ends.
  Under it stand the folder row with Browse, the one-team dialog's three boxes, and after them
  the file-name line, which names the first team's file whatever the boxes say. Its labels
  and fields sit on one grid. An existing file is replaced, the file-name line saying so. Where two
  teams of the range would have the same file name, capitals aside, both files carry the team's ID
  (`<name> (<id>).png`), or one picture would be written over the other.

  The dialog then turns into the run's progress ("Writing 2 of 4: /f/ (718)", a ProgressBar,
  Stop, which keeps the pictures written so far) and then its result ("4 pictures written
  to:", or "Stopped after 2 of 4 pictures, written to:", the folder on the line
  under it, then Open folder and Close). The folder has a line of its own because the dialog
  keeps its width through the run, and a long folder would otherwise break the sentence
  wherever it wraps. A run's pictures are not kept for a problem report as the one-team dialog's
  is, since a whole cup's weigh hundreds of megabytes. The run is the tool's own, so it reports in its view, not the status bar. The teams' portraits are read
  before each picture, as the view reads them, so a cell never shows the placeholder where the
  view shows a face.

  **Drawing the picture.** egui's Painter draws to the screen only, so the picture is painted
  in an egui context of its own that is never shown, by the view's own paint functions (the
  pitch painter among them), at one pixel per point, with the portraits loaded into that
  context as textures. epaint tessellates the frame's shapes into triangles, as it does for
  the screen, and a small rasterizer of our own, the `epaint_raster` lib crate, fills them
  into an `image::RgbaImage`, sampling the textures the frame used (the font atlas and the
  portraits), which is then written as a PNG. The rasterizer is a crate, not a module of the
  tool, so that test builds compile it optimized while the tool's own code stays quick to
  rebuild for each of its mutants: unoptimized, one picture took over a second to
  rasterize, paid again by every mutant whose tests write one. egui's own font code shapes and draws the text from the view's fonts, `↳`
  included, so a picture's text is the view's. We do not draw through a target that both the
  `Painter` and an `RgbaImage` implement: that is a second painter for every shape kind, kept
  in step with the first by hand, and its text would need `ab_glyph`, which egui 0.37 no
  longer uses, so a new dependency. Nor do we crop screenshots: the view would flicker
  through every formation.
- Formation edits participate in undo/redo like everything else.

What the controls write, where the draft and 4ccEditor's tab (`tab_four_dlg_proc`) could differ:

- **An advanced instruction's list** is the version's stored table in its stored order (the
  game's own list), split by side as the game's Game Plan splits it: an Attack combo lists the
  attacking instructions, a Defence combo the defending ones (Swarm the Box, Deep Defensive
  Line, Gegenpress, Tight Marking, Counter Target, and Wing-Back from PES 2018; the Rigged
  Wiki's Tactical pages for PES 2017, 2019 and 2021, Konami's PES 2019 manual counting 9 and
  6; every version's stored table lists the attacking ones first). One list for both would
  offer a slot what the game cannot put there. The side is `pes_savefile`'s (`Instruction`,
  beside `takes_player`), the one place the rule lives.

  Each list is less Tight Marking: it marks an opponent, which a member sets in a match, and
  Edit mode does not offer it (4ccEditor's lists leave it out for that reason). A record that
  holds it, or an instruction of the other side, shows it as the current choice.

  Under a ruleset that allows illegal formations ("Illegal formations" below) the side split
  goes: every combo, Attack and Defence alike, lists every instruction of the version's table
  in stored order, less Tight Marking, since the Whack Patch's Edit mode puts any instruction
  on any slot (an attacking one in a Defence slot, one instruction in all four). The same
  instruction twice is never refused, under any ruleset.

  The target-player pick is enabled only for the instructions that take one of ours, Counter
  Target, Defensive and Anchoring (`pes_savefile`'s `Instruction::takes_player`, the one place
  the rule lives). What a change of instruction does to the target:
  - Picking one of those three from an instruction that takes none sets the target to none
    (255), so a byte the game never read as a target does not show up as one.
  - Picking between two of them keeps the target.
  - Picking an instruction that takes none puts back the target byte the file held when opened
    or last saved (the unsaved-changes baseline), not 255, if the instruction it held then had no
    target either (Tight Marking has one, an opponent); if it had one, the byte becomes 255. The game reads no target there and
    writes its own byte (0 under 2,303 of the 2,445 unassigned entries of the maintainer's PES
    2017 save, 255 under 123), so a fixed 255 left a change no row could show after a round
    trip back to the instruction as opened ("No target -> No target").

  Counter Target takes an outfield player, since PES 2019's picker lists the ten outfield
  players only and shows a keeper stored as the target as OFF (`spec/pes_savefile/model.md`
  "What PES 2019's Edit mode shows of a written team"). While its target is being picked, the
  keeper is no candidate: he gets no corner brackets, and a click on him does nothing. A Counter Target whose target is
  the keeper, written by another tool or made the keeper since, shows Unassigned, and the file
  keeps its byte. Defensive and Anchoring offer every starter: what the game offers for those
  two is not measured yet.

  Under an instruction that takes none of ours the disabled target shows no player of ours:
  "An opponent" under a held Tight Marking (its byte is the opposing formation's slot), "No
  target" under the rest (the game reads no target there).
- **Players to join the attack stay packed**: removing one moves the later ones up, as
  4ccEditor's three combos keep them (an empty first entry clears the rest), so the record
  never holds a gap.
- **The goalkeeper's slot is fixed**: its marker is not dragged and its position, X and Y are
  not edited, as 4ccEditor locks them (the game's Edit mode does not move the keeper). Make GK
  swaps the selected starter with the keeper in the starting eleven only; the formation's
  slots stay. On the keeper himself Make GK is disabled, its tooltip "He is the goalkeeper
  already".
- **A preset copy or swap moves the whole preset**, man marking included (4ccEditor's preset
  holds no man marking, so its copy leaves the target's): the game's own copy preset is how
  members bring a match's man marking into a team (DECISIONS 2026-10-12), so the copy carries
  it. A formation copy or swap moves the eleven slots' position, X and Y within the shown preset;
  the starting eleven is the team's and stays.
- **An unread target byte never changes**: however a preset comes to stand in another's place (a
  copy, a swap, a paste, an import), an instruction with no target takes the byte that the save held
  there when opened or last saved, if the instruction it held then had no target either. The game
  doesn't read that byte, and another preset's would leave a change that no row can show. An
  import does this before it is compared with the team, so the panel never announces a change that
  Apply doesn't make. An instruction put back alone in the list of unsaved changes takes that byte
  too, or its target's row would stay, reading "No target" on both sides.
- **An instruction and its target go back together in the list of unsaved changes**, whichever row's X is
  clicked, when the old or the new instruction takes none of our players. The target's byte means something
  only under its own instruction. After Unassigned is changed to Defensive, putting back the target alone would write the
  file's 0, which the game never read, and make player 01 the target. The same 0 would stay if the
  instruction alone went back to Defensive after a preset with Unassigned there was copied over it. Between
  two instructions that take one of our players, each goes back alone.
- **A pitch player dropped on another** swaps the two on the pitch: their two slots exchange
  position, X and Y in the shown formation of the shown preset alone, each player staying in
  his slot, as the game's drag does in Team Sheet/Edit Position (a save written after one
  changed only those two slots of that one formation). The keeper is never a target, his
  slot's position and spot being fixed. The game's other swap, selecting one starter and then
  the other, exchanges the two players in the starting eleven, so it reaches every formation of
  every preset; the editor's is an XI row dropped on another row or on a pitch marker, or a
  pitch marker dropped on an XI row.

  One released on the grass moves to the snapped drop point, his position set by the rule
  below, and one released off the pitch stays where he was. The snap holds an outfielder at y 4
  or above: rows 0 to 3 are the keeper's area alone (no other position's rectangle, below,
  reaches them), and the game keeps a held outfielder at y 4 however low the pointer goes (PES
  2017, checked in game; PES 2016's code tries the spot's neighbour y + 1, then leaves him
  where he was), so a marker dragged below it stands, and lands, on y 4.

  The game also changes the position of a dragged player (an AMF dragged lower becomes a DMF),
  but not by fixed areas of the pitch. The same spot gives different positions depending on
  who is dragged and where his teammates stand (a dragged LMF reads AMF at a spot where a
  dragged CMF reads LMF; the LMF turns CMF about 11.5 short of the nearest CMF, wherever that
  CMF stands), and the area the screen lights while he is held is not where his position
  changes. A rule fitted to scans would guess, and its wrong guesses would set positions
  silently, so the rule is read from the game's code: PES 2016's executable, the last one that
  is not packed, then checked in PES 2021, where it reproduces the four scans and the Select
  Position menu.

  Each position has an area of the pitch, its rectangle in each of PES 2016's two tables (the
  second widens the first to the pitch's edges, x 0 and 104 and y 48), a point inside either
  counting; CF's starts at stored y 40, confirmed in PES 2021. Below, "rectangle" means that
  area. A dropped point offers two positions:
  - the band's default (the first of CB, CMF, SS whose rectangle holds the point);
  - and the first free one of LB, RB, DMF, LMF, RMF, AMF, LWF, RWF, CF, CB, SS holding it,
    where a central position is always free and a wide one (LB, RB, LMF, RMF, LWF, RWF) only
    while no other slot of the formation holds it.

  He keeps his current position when it is one of the two (or the point offers neither);
  otherwise he takes the one his own per-position overall rates higher, the default on a tie.
  So a point inside his position's rectangle does not always keep it: a second LMF dragged
  within LMF's rectangle is offered CMF alone, the other LMF holding the wide one. His
  teammates' spots never enter it. A slot whose roster row has no overalls (an empty slot)
  keeps his position: no overall, no pick.

  The overall is the game's own formula, read from the executables. There are two: PES 2016
  to 2019 hold the same tables, and PES 2020 and 2021 hold others, the same in both. PES
  2015's is not read, and takes PES 2016's.

  The formula is `pes_savefile`'s, on its player model (a player's abilities and positions and
  a position in, the overall out): the abilities weighted per position, the position's bonus
  (registered, A, B; C none), and at the registered position, unless it is GK, a blend with
  the abilities' mean through a lookup table, clamped to 40-109. The two keeper terms are each
  the mean of a few keeper abilities. The two formulas differ in this:

  | | PES 2016 to 2019 | PES 2020 and 2021 |
  |---|---|---|
  | Tight possession and aggression | not stored | each has its weights |
  | Body control and physical contact | one term, their mean | a term each |
  | The weak foot | adds the same for every player | its accuracy counts, more for a player who kicks better with it |

  PES 2015 stores no clearing, reflexes or coverage, and neither PES 2015 nor PES 2016 stores
  physical contact, so their means take the ones they store rather than counting the missing
  ones as 0, which would sink every PES 2015 keeper (one keeper ability at 0 takes a 70 keeper
  to the floor of 40).

  Its weights, bonuses and lookup are the executables' tables, copied by the lead. The
  executables read the abilities unnamed, so which one each weight reads is inferred from its
  profile, and in-game readings settled those that the profile left open (below). One function
  serves the drop's rule and the badge's number; the host hands `team_widgets` each starter's
  thirteen per-position overalls in his `RosterRow`, since the widgets read no player record.

  PES 2017, the game DBC7 plays, follows both exactly: ten rectangle edges crossed by six
  players dragged in its Lineup/Edit Position (CF's y 40 among them) fall where PES 2016's
  tables put them, and the formula gives every one of 162 overalls read there (27 players,
  nine positions; registered, A, B and C), so its drag is the rule as it stands. The first
  150 could not tell apart which abilities three rows read, so four players were set up
  three times with those abilities far apart and read in game (2026-11-17). Of the readings
  tried (each row reading any of the four abilities, or either pair's mean), one alone gives
  all twelve overalls:
  - the row weighing DMF 12 reads swerve, not kicking power;
  - the row weighing SS 6 reads kicking power, not swerve;
  - the row weighing DMF 13 reads the mean of body control and physical contact, rounded
    down, not body control alone.

  The profile's first reading missed those twelve by up to 7.

  On PES 2021 the formula gives every one of 224 overalls read there. One of them, a VTL12
  Friendlies keeper with physical contact 72 and body control 77, says which of the two the
  keepers' term reads: physical contact gives the 66 that the game shows, body control 67.
  Three left backs, each read with the four pairs of a weak foot's usage and accuracy at 1 or 4,
  say that the weak foot's term reads the accuracy: raising the usage alone changes none of
  them. Ten players of ten positions, their abilities set far apart, have the overalls that the
  table gives, and with the abilities of any two of its rows exchanged at least one would not.

  A dragged lineup row is drawn with the point first pressed under the pointer, as the browser
  draws the draft's (egui alone would centre it on the pointer; SE-GUI-65). A lineup row
  released on the grass does nothing, as in the draft: a row moves players between the lists,
  never on the pitch.

  While a dragged starter is held over another, that one carries the selected player's corner
  brackets (`#14fbff`), drawn over everything, and the dragged marker goes to 35% opacity over
  him, so a drag meant only to move a player shows the swap before the release and can be
  steered off it onto the grass. The dragged marker's own spot is never the target: the drop
  hits the marker drawn on top among the others, so the mark and the release always agree.
  With the pointer on the grass or over the keeper, the target is the outfield teammate he would stand on: one
  within 8 units across and 2 up or down of the spot the held marker shows (the illegal
  formation check's distance), the top one of several. With the pointer off the pitch there is
  none, since a release there is no drop on the pitch. We do not ask the pointer alone, because
  a player held by the edge of his portrait then lands almost on a teammate, with no swap and no
  mark, in a formation the check warns about.
  A row of the starting eleven or the bench held over a pitch player marks him with the same
  brackets, so the swap shows before the release there too. Where markers overlap, the
  marked one is the top one, which the drop lands on. Unlike a pitch drag's, this mark also
  falls on the keeper, and under a ruleset that allows illegal formations, since a row's
  drop swaps whoever it lands on. A starter's row held over
  his own marker marks no one, since its drop changes nothing.
- **A held starter** moves a whole stored unit at a time (2.8 points across, 6.8 down),
  standing where a release would put him, and the point of his marker first pressed stays
  under the pointer: the press's offset from his badge centre is kept for the whole drag, so
  a press on his portrait or name does not jump his badge onto the pointer.

  At each step his badge shows the position a release there gives him and his overall at it:
  the drop rule above at his spot, from the position he had when picked up, never from the one
  shown a step earlier. So moving him back restores it (a CF dragged down to AMF and back up is
  a CF again, as in PES 2017; ruled from the step before, he passed SS's rows on the way back
  and stayed an SS). Over a teammate the badge shows the teammate's position, which a release
  there gives him (the game's badge does the same). The release writes the spot and that
  position, one undoable edit, and only a release commits one: a CF released as an AMF and
  dragged back up is a CF again where his overall rates CF over SS, while one released in
  SS's rows stays an SS in CF's area, SS being offered there.

  While he is held, the pitch outside the areas of the positions he is rated A or B at is
  darkened to 40% (the turf and its lines; the markers are drawn over it), as the game lights
  it. Each lit area is its position's rectangle in the first table, its edges half a unit out
  from its rows through the spot mapping, a row at the table's edge (x 5 or 99, y 47) reaching
  the canvas' edge. The darkening is painted as the cells the lit edges cut the canvas into,
  each filled once when no lit rectangle holds it, so overlapping rectangles (a band's and a
  smaller area inside it) never darken twice.

  A player rated A or B nowhere (a blank team's placeholder, whose list is all C, his
  registered position included) lights nothing, so the whole pitch is darkened, as PES 2019's
  Edit Position screen shows him. Only a held marker with no ratings at all (an empty roster
  slot, or a host that reads none) darkens nothing.

  These are the PES 2021 screen's edges within 1.5 points but for CF's lower one, which the
  screen draws at y 40.7 where the table's row starts at 40. The editor draws the table's, y
  39.5, where a CF stops being offered, since the screen's own geometry for that edge is not
  read. The lit area says where he is rated, not where his position changes: the rule decides
  that, from every position's area and his overalls.
- **Illegal formations**: a cup that plays a PES 2017 exe patched to keep any formation (the
  Whack Patch; 4cc Autumn 26, TTC7 and DBC7) lets its members field what the game's own drag cannot
  make, a CB outside his position's area or an LMF up among the forwards. Its ruleset says so
  (`universal.illegal_formations`, `plans/aatf_rules.md`). Under the active ruleset's flag the
  pitch sets a starter's spot and his position apart, as 4ccEditor-1's Tactics tab does (a
  drag sets X and Y alone, `scale_static_proc`'s `WM_MOUSEMOVE` and `WM_LBUTTONUP`; its
  dropdown, `tab_four_dlg_proc`'s `IDC_TACT_PLPOS`, the position alone):
  - A held starter's badge shows his own position and his overall at it at every step on the
    grass, over a teammate too.
  - A release on the grass writes his spot alone, over a teammate as anywhere else: the
    patched game keeps two starters on one spot or a unit apart (worklog cv14g), so a drop on
    a teammate lands beside or on him, with no corner brackets or fading while held there.
    Only that marker-on-marker swap goes: two starters are still exchanged by dropping one XI
    row on the other, or a marker on an XI row, and a bench row dropped on a marker still
    swaps him in, as with the flag off.
  - The snap holds an outfielder anywhere in the stored rows, 0 to 48, the keeper's rows
    included, as 4ccEditor-1's fields allow.
  - The popover's dropdown lists every outfield position, whatever his spot, and its X and Y
    keep his position.

  The keeper's slot stays fixed and Make GK unchanged. The darkening while he is held stays,
  since where he is rated is still worth seeing when his position no longer follows it.

  With the flag off (every other ruleset) the pitch keeps the game's rule above: a member of a
  cup on the stock exe cannot make an illegal formation by accident, which is why the flag is
  the cup's, in its ruleset, and not a setting each member would have to find. Switching the
  ruleset changes nothing stored, only how the next edit behaves; the host hands
  `team_widgets` the flag with the tactics' other inputs, the widgets reading no ruleset.

  The patched game keeps an outfielder below y 4: a save holding CBs at y 0 and y 2, two CMFs
  on one spot and two SSs a unit apart showed them so in Edit mode's Team Sheet, and the save
  the game wrote afterwards held the same values.
- **A starter swapped with a bench player** hands the bench player every set-piece role, the
  joining of the attack and every preset's instruction targets the starter held; the captain
  stays who he was, as in 4ccEditor.

Version quirks (advanced-instruction ranges differ 17 vs 18+) are enforced by the
`pes_savefile` model, not the UI. A `.4cct` imports into any version `TeamToml::apply`'s
version rule admits (`spec/pes_savefile/operations.md` "Team TOML"), not only into 16-18 as
4ccEditor's did.
