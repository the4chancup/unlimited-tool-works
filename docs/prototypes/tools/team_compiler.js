// The Compiler's draft (plans/team_compiler/gui.md), a view of the drafts'
// host page, index.html: the live-validating team grid (one row per export, a
// cell per player at fixed positions 01-23, 01-35 on the referee row, and a
// cell for its portraits and a cell per kit), the detail window a hovered or pinned cell opens, the toolbar (the run strip and
// the split Compile button with its output modes) and the log panel.
// An initial draft: the rows are samples built to show every cell state and
// every row action the plan names, not a recorded run. Team names and IDs are
// teams_list.txt's; /egg/ is a real team the bundled list does not hold.
// Marked "sample": wording and looks the plan does not fix, for the maintainer.
// Drawn only with what egui can draw (docs/plans/core/gui.md "Prototypes
// before implementation"). Widget mapping: a .tc-cell and a row's label =
// a rect the Painter fills, its text painted over it, Sense::click (the kit
// swatch two more rects; a blocked cell's dashed outline, dashed line
// shapes); the ID cell's <input> = a TextEdit; title="" = on_hover_text;
// .tc-detail = a Panel::right inside the tool's Ui; .tc-bar = the
// toolbar's Panel::bottom; .tc-split = two buttons with no gap, the arrow
// a menu_button; a .menu at the pointer = studio_core's context_menu;
// <input type=checkbox> = Checkbox; .log-panel = the shell's log widget.
// The wrapper keeps the view's names out of the host's scope; its body is left
// unindented, as in tools/save_editor.js.
// Names this script uses without declaring them (render, h, row, weak, strong,
// button, combo, cb, collapsing, dropZone, window_, closeWindow, closeAppWindow, publishNotice,
// shellPesVersion, switchToTool, toolActivity, mmss, EXE_FOLDER, appendLog,
// logPanel, openHelp, openOutputStub, named, registerTool, CATALOG,
// COMPILE_TEAMS, closeMenus, inWin, mdInline) are the host's, index.html.
(() => {
"use strict";

const TEAM_COMPILER_CSS = `
/* A file dragged over the view: the area it lands in, outlined. */
.tc-drop { outline: 2px dashed var(--sel-fg); outline-offset: -4px; }
  /* The view takes the central panel edge to edge (a pipeline tool's own
     panels fill the Ui it is given), so its two horizontal lines span the
     panel; what sits between them brings its own 8 points at the sides. */
  .center.tc-view { overflow: hidden; scrollbar-gutter: auto; padding: 0; }
  .tc-view .log-panel { margin: 0 8px 8px; }
  .tc-view .pipe { position: relative; }
  /* A larger window keeps the legend, the grid's area and the run bar at their default width
     (the pane's whole width with the scroll-bar strip, this view having no margins of its own),
     centred; the grid takes
     the extra height, the log panel the width (plans/core/gui.md "A window larger than the
     default"). */
  .tc-view .tc-legend-bar, .tc-view .tc-top, .tc-view .tc-bar { width: 100%; box-sizing: border-box;
    max-width: calc(var(--calib-w) + 16px + var(--sbw, 0px)); margin-left: auto; margin-right: auto; }
  /* Every margin of the grid is 8: the panel's left and top, each side of a
     vertical line, between the players, the portraits and the kits. The
     table's own 2 between cells counts in each, so the paddings and the
     spacer cells bring the other 6 or 4. */
  .tc-top { flex: 1; min-height: 0; display: flex; padding: 0 8px 0 0; }
  /* The left margin is the scroll area's own padding: as the panel's it would
     put the area's clip 2 inside the compile column's checkboxes. */
  .tc-top .pipe-grid { flex: 1; padding-left: 6px; box-sizing: border-box; }
  /* The table keeps its own width whatever room the panel has (the detail
     panel open beside it squeezes no column: the grid scrolls sideways), and
     takes the panel's height: its last row, empty, stretches over
     what the exports leave, so the two lines reach the panel's foot. */
  .tc-grid { border-collapse: separate; border-spacing: 2px; height: 100%;
    width: max-content; }
  .tc-grid tr { height: 26px; }
  .tc-grid tr.fill { height: auto; }
  /* The title row: what each group of columns holds, in the weak text, kept
     in view while the rows scroll under it. It is solid from the legend's
     line down: every cell of it sticks, the two lines' cells too, each on
     the panel's fill and spread over the 2 between cells, and the panel's
     top margin is the row's own padding, so no row shows above or through it. */
  /* It sticks 2 down, where it already stands under the table's own spacing:
     at 0 the first scroll would pull it up by those 2. */
  .tc-grid tr.head > * { position: sticky; top: 2px; background: var(--panel); z-index: 1;
    box-shadow: 0 0 0 2px var(--panel); }
  .tc-grid tr.head th { padding: 6px 0 2px; font-weight: 400; color: #6e6e6e;
    text-align: left; white-space: nowrap; }
  .tc-grid tr.head th.mid { text-align: center; }
  .tc-grid tr.head th.mid > div { width: 50px; display: flex; justify-content: center; }
  .tc-grid tr.head .tc-line { z-index: 2; }
  .tc-grid td { padding: 0; white-space: nowrap; }
  /* A row that is off (disabled, or unticked for this run) is flat grey. */
  .tc-grid tr.off .tc-id { color: #6e6e6e; }
  /* 4 at the sides and an ID cell of 36: with the compile column shown, a row and its Disable then fit
     the default window. A clashing archive's Move to unused ends past it, and the grid scrolls sideways. */
  /* The label is one width for every team; a name too long for it at the
     usual size is drawn smaller (nameSize). */
  .tc-name { width: 52px; min-width: 52px; max-width: 52px; padding: 0 4px !important; height: 26px;
    border-radius: 2px; cursor: pointer; position: relative; overflow: hidden; }
  /* A warning or an error the check found: a thick outline in its colour,
     inside the cell's edge, over the cell's own colour and a kit's swatch. */
  .tc-cell.ol::after, .tc-name.ol::after { content: ""; position: absolute; inset: 0;
    border-radius: 2px; box-shadow: inset 0 0 0 3px var(--ol); pointer-events: none; }
  .tc-name.hl, .tc-cell.hl { outline: 2px solid var(--sel-fg); outline-offset: 0; }
  .tc-id { width: 36px; text-align: center; height: 26px; border-radius: 2px;
    background: var(--widget); color: var(--strong); }
  .tc-id.bad { background: #f85149; color: #1b1b1b; }
  .tc-id input { width: 30px; box-sizing: border-box; text-align: center; }
  .tc-gap > div { width: 4px; }
  /* The compile column's checkbox, 4 from the panel's edge and 4 from the
     team's label: the panel's 6 and the table's 2 are already at its left. */
  .tc-grid td.act > input[type=checkbox] { display: block; margin: 0 2px 0 -4px; }
  /* A cell clips what it holds (the host's td rule); the box reaches 4 left of its own. */
  .tc-grid td.act { overflow: visible; }
  /* A vertical line down the whole panel (egui: one vline the Painter draws
     over the panel's height), 4 points clear of the cells on either side,
     unbroken across the 2px between two rows. */
  /* The cell's width is its div's: a bare td of 5 is squeezed to under 2. */
  .tc-line { position: relative; }
  .tc-line > div { width: 13px; }
  .tc-line::after { content: ""; position: absolute; left: 6px; top: -2px; bottom: -2px;
    width: 1px; background: var(--stroke); }
  .tc-slot.wide, .tc-cell.wide { width: 50px; }
  /* Every position is drawn, a faint square where the export has nothing: the
     full grid leads the eye along a row to its button. */
  .tc-slot { width: 26px; height: 26px; background: var(--faint); border-radius: 2px; }
  .tc-cell { width: 26px; height: 26px; border-radius: 2px; box-sizing: border-box;
    display: flex; flex-direction: column; align-items: center; justify-content: center;
    font-family: var(--font-mono); font-size: 11px; line-height: 11px; cursor: pointer;
    position: relative; overflow: hidden; }
  /* A compiling cell moves, as nothing else in the grid does: a light bar
     sweeps its bottom edge. It is painted from the clock each frame (egui:
     ctx.input(|i| i.time)), because the view is redrawn on every tick of a
     run, and above the Warning and Error rings (z-index over the ring's
     ::after; egui: painted after the ring). */
  .tc-sweep { position: absolute; bottom: 0; height: 2px; width: 40%; background: var(--strong);
    border-radius: 1px; pointer-events: none; z-index: 1; }
  /* sample look: a blocked cell (its export is skipped) keeps no fill. */
  .tc-cell.blocked { background: transparent !important; border: 1px dashed #8c2a2a;
    color: #8c2a2a !important; }
  /* A kit's two menu colours fill the cell's foot, 2 inside its edges so the
     cell's own colour frames them; the label stands over them. */
  .tc-cell.kit { justify-content: flex-start; padding-top: 3px; }
  .tc-sw { position: absolute; left: 2px; right: 2px; bottom: 2px; height: 9px; }
  .tc-acts .row { flex-wrap: nowrap; }
  /* The detail window (egui: a Window inside the tool's panel, movable by its
     title bar while pinned, where the member leaves it). Above the opened
     sidebar's 100, as every window is; below menus and modals. */
  .tc-detail { position: absolute; z-index: 110; width: 300px; background: var(--panel);
    border: 1px solid var(--stroke); border-radius: 2px; box-shadow: 0 4px 16px #000a; }
  /* Opened by a hover, it lets the pointer through (egui: an Area that senses
     nothing), so a cell under it can still be hovered; only a pinned one is
     dragged or clicked. */
  .tc-detail.hover { pointer-events: none; }
  .tc-detail.hover .bar { cursor: default; }
  /* A pinned cell's pin: a round badge over the cell's top right corner, half
     outside it, on the panel's fill so it reads over any cell colour and ring
     (egui: a circle and the glyph in the strong text colour, set here because
     the glyph would otherwise take whatever colour holds it, painted after the
     row's cells, clipped 5 above the rows' area: a first-row badge is drawn
     whole, and the title row covers the badge of a cell scrolled under it. The
     draft cannot clip there, so here such a badge shows over the titles).
     A team label holds it inside its own top right corner. */
  .tc-slot { position: relative; }
  .tc-pin { position: absolute; top: -5px; right: -5px; width: 14px; height: 14px;
    border-radius: 50%; background: var(--panel); display: flex; align-items: center;
    justify-content: center; font-size: 11px; line-height: 1; pointer-events: none; z-index: 3;
    color: var(--strong); }
  .tc-name .tc-pin { top: 1px; right: 1px; }
  .tc-detail .bar .pin { font-size: 15px; }
  /* A finding in the window: its code line, the file, then the catalog's text. */
  .tc-detail .at { word-break: break-all; }
  .tc-detail .what { margin-top: 2px; color: var(--text); }
  .tc-detail .bar { display: flex; align-items: center; padding: 2px 4px 2px 8px;
    border-bottom: 1px solid var(--stroke); cursor: move; user-select: none; }
  .tc-detail .body { padding: 8px; }
  .tc-detail .find { margin: 6px 0; }
  .tc-detail .fix { margin-top: 4px; }
  /* The window's top box: a player's 3D preview (a later feature; sample look), the
     export's logo on the other cells. */
  .tc-detail .preview { height: 180px; margin-bottom: 8px; background: var(--extreme);
    border-radius: 2px; display: flex; align-items: center; justify-content: center; }
  /* The export's logo, fitted inside the box (egui: an Image fitted to it). */
  .tc-detail .preview img { max-width: 160px; max-height: 160px; }
  .tc-bar { display: flex; align-items: center; gap: 8px; padding: 4px 8px; min-height: 24px;
    border-top: 1px solid var(--stroke); }
  .tc-bar .strip { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis;
    white-space: nowrap; }
  .tc-count { cursor: pointer; }
  .tc-count.on { color: var(--link); }
  /* Upgrade DpFileList: the remedy for what blocks Compile, in the selection blue
     with its edge, as the Export upgrader's Next. Bring in PES edits looks the same,
     since a compile without it loses them. */
  .tc-bar button.tc-upgrade { background: var(--sel-bg); color: var(--sel-fg); }
  .tc-bar button.tc-upgrade:hover { background: var(--sel-bg); color: #ffffff; filter: brightness(1.15); }
  .tc-edits { width: 100%; }
  .tc-edits th { position: sticky; top: 0; background: var(--extreme); padding-top: 4px; }
  .tc-edits .who td { padding-top: 8px; }
  .tc-edits .both { color: var(--warn); }
  .tc-edits .nobox { padding-left: 19px; }
  .tc-split { display: flex; gap: 1px; }
  .tc-split button:first-child { border-radius: 2px 0 0 2px; min-width: 150px; }
  .tc-split button:last-child { border-radius: 0 2px 2px 0; padding: 0 4px; }
  .tc-badge { color: var(--warn); }
  .tc-empty { margin-top: 8px; padding: 24px; text-align: center; border: 1px dashed var(--stroke);
    border-radius: 2px; }
  /* The Save editor's toolbar line: the host's .top (a Panel::top's stroke). */
  /* Two rows, filled column by column: each column a pair of related states. */
  .tc-legend { display: grid; grid-template-rows: auto auto; grid-auto-flow: column;
    grid-auto-columns: max-content; gap: 4px 16px; }
  /* Its title and the one state with no pair stand over both rows, centred. */
  .tc-legend .both { grid-row: 1 / span 2; align-self: center; }
  .tc-legend .name { font-size: 14px; display: inline-flex; align-items: center; gap: 2px; }
  .tc-legend.shut { display: flex; }
  .tc-legend span.k { display: inline-flex; align-items: center; gap: 4px; }
  .tc-legend .tc-cell { width: 14px; height: 14px; cursor: default; }
  .tc-legend .two { line-height: 1.25; }
  /* The legend's row: the legend, then the colouring, the unit and the sort at
     the right end. */
  .tc-legend-bar { display: flex; align-items: center; gap: 16px; }
  .tc-modes { display: inline-flex; align-items: center; gap: 2px; margin-left: auto; white-space: nowrap; }
  .tc-modes .sep-v { width: 1px; height: 14px; background: var(--stroke); margin: 0 6px; }
  .tc-modes select { margin-left: 4px; }
  .tc-unit { display: inline-flex; gap: 2px; }
  /* Disabled as the Save editor's formation picker is (.fsel.off): the chosen
     unit as a disabled button, not on the selection's blue, the other in the
     disabled grey. */
  .tc-unit.off .sel { pointer-events: none; color: #5a5a5a; }
  .tc-unit.off .sel.on { background: #2b2b2b; color: #5a5a5a; }
  /* A kit's texture or the logo, fitted in the top box. */
  .tc-detail .preview img { max-width: 180px; }
  /* The portraits: 6 x 4 tiles filling the box, the logo at the bottom right.
     Portraits and logos keep their transparency: no tile background behind them. */
  .tc-detail .preview.portraits { display: grid; grid-template-columns: repeat(6, 1fr);
    grid-template-rows: repeat(4, 1fr); gap: 2px; padding: 2px; box-sizing: border-box; }
  .tc-detail .preview.portraits .tile { display: flex; align-items: center; justify-content: center;
    min-width: 0; min-height: 0; color: var(--weak); overflow: hidden; }
  .tc-detail .preview.portraits img { width: 100%; height: 100%; object-fit: contain; max-width: none; max-height: none; }
  /* A player's box: his portrait and the logo in its bottom corners, each a
     portraits tile's size (the box's width less its padding, over six). */
  .tc-detail .preview { position: relative; }
  .tc-detail .preview .tile.corner { position: absolute; bottom: 2px; width: 44px; height: 43px;
    display: flex; align-items: center; justify-content: center; overflow: hidden; }
  .tc-detail .preview .tile.corner.left { left: 2px; }
  .tc-detail .preview .tile.corner.right { right: 2px; }
  .tc-detail .preview .tile.corner img { width: 100%; height: 100%; object-fit: contain; max-width: none; max-height: none; }
  .tc-detail .preview .logo { font-size: 9px; text-align: center; width: 100%; height: 100%;
    display: flex; align-items: center; justify-content: center; }
  /* The window's sizes, in the Sizes colouring. */
  .tc-detail .sizes { margin: 6px 0; }
  .tc-detail .sizes .file { display: flex; justify-content: space-between; gap: 8px; }
`;

// ---- Cell states (gui.md "Cell states"): the check-phase and compile-outcome colours ----
// A check's warning or error is no fill of its own: it outlines the cell's
// colour (checked, or shallow-checked) until the compile has gone through
// the cell, which then turns solid in the same colour.
// The suite's warning amber and error red (the drafts' --warn and --error).
const WARN = "#d29922", ERR = "#f85149";
const COLOURS = { unchecked: "#0a0a0a", checking: "#dcdcdc", partialOk: "#3278dc",
  fullOk: "#800080", done: "#008000", doneWarn: WARN, doneErr: ERR };
const OUTLINES = { warning: WARN, error: ERR, partialError: ERR };
const OFF = "#333333";
const STATE_NAMES = { unchecked: "Unchecked", checking: "Checking",
  partialOk: "Shallow check done (archive)", fullOk: "Checked", warning: "Warning",
  partialError: "Error", error: "Error", done: "Done",
  doneWarn: "Done with warnings", doneErr: "Done with errors", blocked: "Blocked" };
// The label's colour follows the cell's own colour, not the theme: a soft light
// grey on a dark cell, a soft dark grey on a light one.
function labelColour(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
  // 125, not the usual 140: the error red (#f85149) weighs 130 and takes the
  // dark grey, light text on it reading poorly; no other state colour lies between.
  return 0.299 * r + 0.587 * g + 0.114 * b > 125 ? "#1b1b1b" : "#dcdcdc";
}

// ---- Sample rows ----
// A cell: its check status, its folder, the codes of its findings (the
// Compiler's catalog rows), a kit's menu colours, and `dropFile` where
// the finding drops one file and the rest of the folder still compiles.
const pad = n => String(n).padStart(2, "0");
const players = (from, to, status = "fullOk", folder = n => `${pad(n)} - Player ${pad(n)}`) =>
  Object.fromEntries(Array.from({ length: to - from + 1 }, (_, i) =>
    [from + i, { status, folder: folder(from + i), codes: [] }]));
const kit = (folder, c1, c2, status = "fullOk", codes = []) =>
  ({ status, folder, codes, swatch: [c1, c2] });
const with_ = (cells, n, patch) => { Object.assign(cells[n], patch); return cells; };
// A row's portraits cell, by the row's key: how many of its players have a
// portrait, the cell's status and its findings. A referee export has none.
const PORTRAITS = {
  dbg: [23, "fullOk"],
  // An old Portraits/player_05.dds, with the one-click rename the plan gives it.
  // The rename gives player 05 his portrait, so his portrait_missing goes too.
  a: [21, "error", ["portrait_name_invalid"],
    { code: "portrait_name_invalid", label: "Rename player_05.dds to 05.dds", apply: r => {
      Object.assign(r.portraits, { folder: "Portraits", count: 22, status: "fullOk", codes: [] });
      delete r.portraits.fix;
      Object.assign(r.players[5], { status: "fullOk", codes: [] }); } }, false,
    { portrait_name_invalid: "Portraits/player_05.dds" }],
  // /adv/ 11's portrait is in the player's own folder: its finding colours
  // this cell and the player's.
  civ4xg: [23, "fullOk"], inv1: [23, "fullOk"], aco: [23, "partialOk"],
  adv: [11, "error", ["texture_not_pow2"], null, true, { texture_not_pow2: "Players/11 - Player 11/portrait.png" }],
  an: [null, "unchecked"],
  egg: [23, "fullOk"], bant: [23, "fullOk"], biz1: [20, "fullOk"], biz2: [20, "partialOk"] };
function portraitsOf(key) {
  const [count, status, codes = [], fix, dropFile, at] = PORTRAITS[key] || [];
  return status ? { count, status, codes, fix, dropFile, at, folder: key === "a" ? "Portraits" : null } : null;
}
// Every cell of a row but its label: the players, the portraits, the kits.
const cellsOf = r => [...Object.values(r.players), ...(r.portraits ? [r.portraits] : []),
  ...Object.values(r.kits)];

function sampleRows() {
  return [
    // Logos: the real /dbg/ export's logo.png, and the 4cc DLC's emblems of the
    // other teams that have one, scaled to 160. /adv/ (a Midcup export) and
    // Invitational 1 (a Full one, so an Error) stand for exports with none.
    { key: "dbg", name: "/dbg/", id: 789, display: "dbg Full Aesthetics Export Autumn26",
      logo: "assets/team_logos/dbg.png",
      label: { status: "fullOk", codes: [] }, players: players(1, 23),
      // Every kit slot, the widest a row gets.
      kits: { GK: kit("g1 - Keeper", "#f0c020", "#202020"), K1: kit("p1 - Home", "#c02020", "#f0f0f0"),
        K2: kit("p2 - Away", "#f0f0f0", "#2040a0"), K3: kit("p3 - Third", "#202020", "#c02020"),
        K4: kit("p4 - Retro", "#f0e0a0", "#803020"), K5: kit("p5 - Green", "#208040", "#f0f0f0"),
        K6: kit("p6 - Sky", "#60b0e0", "#f0f0f0"), K7: kit("p7 - Orange", "#f08020", "#202020"),
        K8: kit("p8 - Violet", "#7040b0", "#f0c020"), K9: kit("p9 - Grey", "#808080", "#202020") } },
    // A player folder named `15_Snuffy` claims no slot, so it has no cell: its
    // error is the label's, with the one-click rename that gives it slot 15.
    { key: "a", name: "/a/", id: 702, display: "a Full Aesthetics Export Autumn26", logo: "assets/team_logos/a.png",
      label: { status: "error", codes: ["shared_folder_orphaned", "player_folder_number_invalid"],
        at: { shared_folder_orphaned: "Boots/Predator", player_folder_number_invalid: "Players/15_Snuffy" },
        fix: { code: "player_folder_number_invalid", label: "Rename 15_Snuffy to 15 - Snuffy", apply: r => {
          r.players[15] = { status: "fullOk", folder: "15 - Snuffy", codes: [] };
          r.label = { status: "warning", codes: ["shared_folder_orphaned"],
            at: { shared_folder_orphaned: "Boots/Predator" } }; } } },
      // Player 05's one portrait is the misnamed Portraits/player_05.dds (on PES
      // 2017 to 2021, the draft's default, a player with none is a Warning).
      players: (({ 15: _, ...rest }) => rest)(with_(with_(players(1, 23), 7, { status: "warning",
        codes: ["fmdl_texture_not_found"], at: { fmdl_texture_not_found: "Players/07 - Player 07/face_high.fmdl" } }),
        5, { status: "warning", codes: ["portrait_missing"], at: { portrait_missing: "Players/05 - Player 05" },
          ctx: { portrait_missing: "slot=05" } })),
      kits: { GK: kit("g1", "#30a050", "#101010"), K1: kit("p1 - Pink", "#f080b0", "#f0f0f0"),
        K2: { ...kit("p2 - Black", "#101010", "#101010", "fullOk", ["kit_colors_derived"]),
          at: { kit_colors_derived: "Kits/p2 - Black" } },
        K3: kit("p3 - Third", "#6040a0", "#f0c020") } },
    { key: "aco", name: "/aco/", id: 703, display: "aco Full Aesthetics Export Autumn26.7z", archive: true,
      logo: "assets/team_logos/aco.png",
      label: { status: "partialOk", codes: [] },
      // A finding the names in the archive are enough for: its files are not read yet.
      players: with_(players(1, 23, "partialOk"), 4, { status: "partialError", codes: ["file_type_disallowed"],
        at: { file_type_disallowed: "Players/04 - Player 04" },
        ctx: { file_type_disallowed: "file=notes.docx, case=unknown" } }),
      kits: { GK: kit("g1", "#202020", "#f0f0f0", "partialOk"), K1: kit("p1", "#2060c0", "#f0f0f0", "partialOk") } },
    { key: "adv", name: "/adv/", id: 704, display: "adv Midcup Aesthetics Export Autumn26",
      label: { status: "fullOk", codes: [] },
      players: with_(with_(players(1, 11), 5, { status: "error", codes: ["texture_not_div4"], dropFile: true,
        at: { texture_not_div4: "Players/05 - Player 05/hair.dds" } }),
        // A portrait kept in the player's folder: its finding is the player's too.
        11, { status: "error", codes: ["texture_not_pow2"], dropFile: true,
          at: { texture_not_pow2: "Players/11 - Player 11/portrait.png" },
          note: "The finding is on this player's portrait, which is in his folder" }),
      kits: { K1: kit("p1 - Lakers", "#602080", "#f0c020") } },
    { key: "an", name: "/an/", id: 705, display: "an Full Aesthetics Export Autumn26", logo: "assets/team_logos/an.png",
      label: { status: "checking", codes: [] },
      players: { ...players(1, 9), ...players(10, 16, "checking"), ...players(17, 23, "unchecked") },
      kits: { GK: kit("g1", "#0a0a0a", "#0a0a0a", "unchecked"), K1: kit("p1", "#0a0a0a", "#0a0a0a", "unchecked") } },
    { key: "egg", name: "/egg/", id: null, display: "egg Full Aesthetics Export Autumn26",
      label: { status: "error", codes: ["team_name_unknown"] }, blocked: "team_name_unknown",
      players: players(1, 23), kits: { GK: kit("g1", "#f0f0f0", "#c08020"), K1: kit("p1", "#f0e080", "#f0f0f0") } },
    { key: "asp", name: "/asp/", id: 706, display: "asp Aesthetics Export Autumn26", special: "untagged",
      label: { status: "error", codes: ["export_tag_missing"],
        ctx: { export_tag_missing: "name=asp Aesthetics Export Autumn26" } }, players: {}, kits: {} },
    { key: "b", name: "/b/", id: 707, display: "b Full Aesthetics Export Summer26", special: "old",
      label: { status: "error", codes: ["export_layout_old"], ctx: { export_layout_old: "folder=Kit Configs" } },
      players: {}, kits: {} },
    { key: "bant", name: "/bant/", id: 708, display: "bant Full Aesthetics Export Autumn26", special: "disabled",
      logo: "assets/team_logos/bant.png",
      label: { status: "fullOk", codes: ["export_disabled"] }, players: players(1, 23),
      kits: { GK: kit("g1", "#101010", "#f0f0f0"), K1: kit("p1", "#208040", "#f0f0f0") } },
    { key: "biz1", name: "/biz/", id: 709, display: "biz Full Aesthetics Export Autumn26", special: "clash",
      logo: "assets/team_logos/biz.png",
      label: { status: "error", codes: ["duplicate_aesthetics_export"],
        ctx: { duplicate_aesthetics_export: "id=709, exports=biz Full Aesthetics Export Autumn26, biz Full Aesthetics Export Autumn26 v2.7z" } }, blocked: "duplicate_aesthetics_export",
      players: players(1, 23), kits: { K1: kit("p1", "#c0a020", "#101010") } },
    { key: "biz2", name: "/biz/", id: 709, display: "biz Full Aesthetics Export Autumn26 v2.7z", special: "clash",
      archive: true, logo: "assets/team_logos/biz.png", label: { status: "error", codes: ["duplicate_aesthetics_export"],
        ctx: { duplicate_aesthetics_export: "id=709, exports=biz Full Aesthetics Export Autumn26, biz Full Aesthetics Export Autumn26 v2.7z" } },
      blocked: "duplicate_aesthetics_export",
      players: players(1, 23, "partialOk"), kits: { K1: kit("p1", "#c0a020", "#101010", "partialOk") } },
    // A name too long for the label at the usual size.
    { key: "civ4xg", name: "/civ4xg/", id: 788, display: "civ4xg Full Aesthetics Export Autumn26", logo: "assets/team_logos/civ4xg.png",
      label: { status: "fullOk", codes: [] }, players: players(1, 23),
      kits: { GK: kit("g1", "#c0a020", "#202020"), K1: kit("p1", "#2050a0", "#c0a020") } },
    // A name that takes two lines of the label.
    { key: "inv1", name: "Invitational 1", id: 851, display: "Invitational 1 Full Aesthetics Export Autumn26",
      label: { status: "error", codes: ["logo_missing"] }, players: players(1, 23),
      kits: { GK: kit("g1", "#202020", "#f0f0f0"), K1: kit("p1", "#f0f0f0", "#c02020") } },
    // A referee export's window shows its marker texture (the real VGL27
    // ref_marker.dds) where a team's shows the logo.
    { key: "refs", name: "/refs/", id: null, refs: true, display: "refs Full Aesthetics Export Autumn26",
      logo: "assets/team_logos/refs.png",
      label: { status: "fullOk", codes: [] },
      players: players(1, 35, "fullOk", n => `${pad(1 + (n - 1) % 5)} - Referee ${1 + (n - 1) % 5}`),
      kits: { K1: kit("p1 - Referee", "#101010", "#f0e020") } },
  ].map(r => ({ ...r, portraits: portraitsOf(r.key) }));
}

// ---- State ----
// D: the draft controls (the scenarios' GIVENs). S: the view's own state.
// L: the log panel's state, in the host's shape.
// dpfl: what the installed DpFileList.bin is, against the cup's official list
// (TC-GUI-33): "official", "outdated", "not_official" or "cpk_missing". It is
// checked when the view opens, with the exports, and again after an upgrade.
const D = { writable: "yes", dataReadOnly: false, empty: false, closeOnSuccess: false, dpfl: "official",
  noSave: false, pesEdits: false };
// A compiling cell's bar, sliding left to right along its bottom edge,
// entering and leaving it, once every 0.9 s. The upgrader's draft draws the
// same grid from a copy of this machinery (export_upgrader.js, the same
// names): a change to the grid here is made there too.
const sweepEl = cell => h("span", { class: "tc-sweep",
  style: `left:${(-40 + 140 * busyPhase(cell, 900)).toFixed(1)}%` });
// The phase of a compiling cell's motion, 0 to 1, counted from when the cell
// started, so a short task still shows the motion's start.
const busyPhase = (cell, periodMs) => ((performance.now() - cell.busyAt) % periodMs) / periodMs;
// colour: what the cells show, "status" or "sizes"; measure: on "disk" or in
// "vram"; sort: the rows' order (SORTS); compiled: a compile has run, so VRAM
// sizes are exact.
const S = { rows: sampleRows(), mode: "normal", column: false, unticked: {}, copying: [], pin: null, hover: null,
  colour: "status", measure: "disk", sort: "name", compiled: false,
  highlight: null, run: null, last: null, finished: false, ids: {}, logScroll: 0, edits: [],
  // Where the member left the detail window (null until it first opens), and
  // the legend folded away: both kept across launches (localStorage here).
  detailPos: JSON.parse(localStorage.getItem("drafts.tc.detail_pos") || "null"),
  legendShut: localStorage.getItem("drafts.tc.legend_shut") === "1" };
const L = { log: [], logHeight: 180, logCollapsed: false, logFilter: "all",
  logStick: true, logNew: 0 };

const MODES = { normal: "Compile", sideload: "Compile for sideloading", test: "Test output" };
const rowOf = key => S.rows.find(r => r.key === key);
// Codes the plan adds that the build's catalog (the host's CATALOG) lacks yet.
const PLANNED = {};
const catalog = code => CATALOG["compiler"].find(r => r.code === code) || PLANNED[code];
const severity = code => {
  const s = (catalog(code) || {}).severity || "Error";
  return s === "W" ? "Warning" : s.startsWith("E") ? "Error" : s;
};
// What each finding leaves out, for the sample's codes that leave something out.
const LEFT_OUT = { player_folder_number_invalid: "folder left out", shared_folder_orphaned: "folder left out",
  file_type_disallowed: "folder left out", texture_not_div4: "folder left out", texture_not_pow2: "file left out", portrait_name_invalid: "file left out",
  duplicate_aesthetics_export: "export skipped", export_disabled: "export skipped", export_layout_old: "export skipped",
  export_tag_missing: "export skipped", team_name_unknown: "export skipped" };
// A finding as the log and the console print it: the code, ` at ` the file or
// folder it is about, its context fields, then what was left out.
const findingText = (cell, code) => code + ((cell.at || {})[code] ? " at " + cell.at[code] : "")
  + ((cell.ctx || {})[code] ? ` (${cell.ctx[code]})` : "") + (LEFT_OUT[code] ? ": " + LEFT_OUT[code] : "");
// Worst severity first, then by code.
const RANK = { Fatal: 0, Error: 1, Warning: 2, Info: 3 };
const sorted = codes => [...codes].sort((a, b) =>
  RANK[severity(a)] - RANK[severity(b)] || a.localeCompare(b));
// What a cell shows: the run's outcome once it has one, else its check status.
// Whether the row has a box in the compile column: not when a compile skips its export whole.
const tickable = r => !r.special && !r.blocked;
const eligible = r => tickable(r) && !S.unticked[r.key];
const rowOff = r => r.special === "disabled" || !!S.unticked[r.key];
// What a cell shows: blocked while its export is skipped whole (from the
// check on, so the grid says before Compile what will not compile), else
// the run's outcome once it has one, else its check status.
const shown = (r, cell) => cell === r.label ? labelOut(r) || cell.status
  : r.blocked ? "blocked" : cell.out || cell.status;
// A team's label after the run: the export's outcome, the worst of what its
// cells and the label itself came to (a cell the run skipped for its error
// counts as one). None while any cell of the row is still to be checked or
// processed.
function labelOut(r) {
  const cells = cellsOf(r);
  const pending = c => c.busy || ["unchecked", "checking"].includes(c.status)
    || (!c.out && (OUTCOME[c.status] || c.dropFile));
  if (!cells.some(c => c.out) || cells.some(pending)) return null;
  const states = [r.label.status, ...cells.map(c => c.out || c.status)];
  if (states.some(s => ["doneErr", "error", "partialError"].includes(s))) return "doneErr";
  return states.some(s => ["doneWarn", "warning"].includes(s)) ? "doneWarn" : "done";
}
// ---- Sizes (the Sizes colouring) ----
// The thresholds, MB, per kind: green up to the first, amber at the second,
// red from the third, blended on a log scale between. sample: provisional,
// from the 2026-11-22 census of the exports on the maintainer's PC (players:
// median 7.8, p75 12.4, p90 18.9; kits: 5.3 typical; exports: median 123, p75
// 235) and the 4cc rules page's 32 MB per model folder and 500 MB per export;
// an export's green ends near the median, since 250 MB is already large, and
// a player's thresholds stand to 32 MB as an export's to 500 MB.
const SIZE_GUIDE = { player: [10, 20, 32], kit: [6, 10, 16], portraits: [1, 2, 4], export: [150, 300, 500] };
const SIZE_KINDS = [["player", "Player"], ["portraits", "Portraits"], ["kit", "Kit"], ["export", "Export"]];
const SIZE_GREEN = "#3fb950", SIZE_AMBER = "#d29922", SIZE_RED = "#f85149";
const mix = (a, b, t) => "#" + [1, 3, 5].map(i => Math.round(parseInt(a.slice(i, i + 2), 16) * (1 - t)
  + parseInt(b.slice(i, i + 2), 16) * t).toString(16).padStart(2, "0")).join("");
function sizeFill(kind, mb) {
  const [g, a, r] = SIZE_GUIDE[kind];
  if (mb <= g) return SIZE_GREEN;
  if (mb >= r) return SIZE_RED;
  return mb < a ? mix(SIZE_GREEN, SIZE_AMBER, Math.log(mb / g) / Math.log(a / g))
    : mix(SIZE_AMBER, SIZE_RED, Math.log(mb / a) / Math.log(r / a));
}
const fmtMB = mb => mb < 0.05 ? "under 0.1 MB" : mb >= 1023.5 ? (mb / 1024).toFixed(1) + " GB"
  : (mb < 9.95 ? mb.toFixed(1) : Math.round(mb)) + " MB";
// The sample sizes, MB: a cell's on disk, in VRAM after a compile, and in VRAM
// before one (its pictures counted as DXT5), the folders a player links to, and
// its files. Seeded per row, with a few set by hand to show the scale. One
// set of thresholds serves both units: a DDS takes the same in each.
const SIZE_SET = { "dbg player 14": 38.6, "a player 07": 26.4, "adv player 05": 54.1,
  "egg player 10": 21.5, "civ4xg kit K1": 19.8, "dbg kit K4": 11.2 };
const SIZE_LINKED = { "adv player 05": [["Boots/Kaiju", 22.3]], "a player 07": [["Faces/Shared Hair", 6.1]] };
const ROOT_ONLY = { asp: 96, b: 182 };
const FILES = { player: [["face.dds", .34], ["hair.dds", .26], ["face_high.fmdl", .18], ["hair.fmdl", .12], ["portrait.dds", .04]],
  kit: [["kit.dds", .7], ["kit_nrm.dds", .27], ["config.toml", .002]], portraits: [["05.dds", .06], ["11.dds", .05]] };
function seeded(text) {
  let s = [...text].reduce((t, c) => (t * 31 + c.charCodeAt(0)) >>> 0, 7);
  return () => (s = (s * 1103515245 + 12345) >>> 0) / 2 ** 32;
}
function addSizes(rows) {
  for (const r of rows) {
    const rnd = seeded(r.key);
    const fill = (cell, kind, slot, base, spread) => {
      const id = `${r.key} ${kind} ${slot}`;
      const disk = SIZE_SET[id] ?? +(base * Math.exp((rnd() - 0.5) * spread)).toFixed(1);
      // A DDS takes in VRAM what it holds on disk (the 2026-11-22 census: VRAM
      // over disk 1.00 to 1.01 on 75 real exports, all DDS); a texture in another
      // format (a PNG here), a few samples, takes more as the DDS the compile makes of it.
      const guessed = rnd() < 0.08 ? 1 : 0, vram = +(disk * (guessed ? 1.6 : 1)).toFixed(1);
      cell.kind = kind;
      cell.size = { disk, vram, vramEst: guessed ? +(vram * 1.25).toFixed(1) : vram, guessed, linked: SIZE_LINKED[id] || [],
        files: (FILES[kind] || []).map(([name, share], i) =>
          [i === 0 && guessed ? name.replace(".dds", ".png") : name, +(disk * share).toFixed(2)]) };
    };
    for (const [n, c] of Object.entries(r.players)) fill(c, "player", pad(n), 7.8, 1.6);
    for (const [k, c] of Object.entries(r.kits)) fill(c, "kit", k, k === "GK" ? 2.7 : 5.3, 0.2);
    if (r.portraits) fill(r.portraits, "portraits", "", 0.4, 0.5);
  }
  return rows;
}
// Only a .7z is checked shallowly first (its entry table alone); a .zip gets the
// deep check at once, as a folder does (DECISIONS 2026-11-23).
const shallow = r => r.archive && /\.7z$/i.test(r.display);
// What a cell measures in the chosen unit: null while it is not measured (not
// read yet, or VRAM inside a .7z before a compile). VRAM counts a picture with
// alpha (a PNG, a WebP) as DXT5 until a compile converts it.
function sizeOf(r, cell, measure = S.measure) {
  if (cell === r.label) {
    if (ROOT_ONLY[r.key]) return measure === "disk" ? ROOT_ONLY[r.key] : null;
    const parts = cellsOf(r).map(c => sizeOf(r, c, measure));
    return parts.some(p => p === null) ? null : parts.reduce((t, p) => t + p, 1.2);
  }
  if (!cell.size || ["unchecked", "checking"].includes(cell.status)) return null;
  if (measure === "disk") return cell.size.disk;
  if (shallow(r) && !S.compiled) return null;
  return S.compiled ? cell.size.vram : cell.size.vramEst;
}
const kindOf = (r, cell) => cell === r.label ? "export" : cell.kind;
function sizeLook(r, cell) {
  const mb = sizeOf(r, cell);
  if (mb === null) return { fill: COLOURS.unchecked, text: labelColour(COLOURS.unchecked), outline: null };
  const fill = sizeFill(kindOf(r, cell), mb);
  return { fill, text: labelColour(fill), outline: null };
}
// The rows in the chosen order; the grid draws them so, the folder's order
// kept among equals.
const worst = r => { const s = [r.label, ...cellsOf(r)].map(c => shown(r, c));
  return s.some(x => ["error", "partialError", "doneErr"].includes(x)) ? 0 : s.some(x => ["warning", "doneWarn"].includes(x)) ? 1 : 2; };
const largestPlayer = r => Math.max(0, ...Object.values(r.players).map(c => sizeOf(r, c) ?? 0));
const SORTS = { name: null, errors: r => worst(r), export: r => -(sizeOf(r, r.label) ?? -1), player: r => -largestPlayer(r) };
const SORT_NAMES = [["name", "Folder order"], ["errors", "Errors first"], ["export", "Largest export"], ["player", "Largest player"]];
const orderedRows = () => SORTS[S.sort] ? S.rows.map((r, i) => [SORTS[S.sort](r), i, r])
  .sort((a, b) => a[0] - b[0] || a[1] - b[1]).map(x => x[2]) : S.rows;
addSizes(S.rows);

// The window's sizes, in the Sizes colouring: on disk and in VRAM, what a
// player's total takes from the shared folders he links to, and the largest
// files (for a label, the largest players), so the member sees what to shrink.
function sizesBlock(r, cell) {
  const disk = sizeOf(r, cell, "disk"), vram = sizeOf(r, cell, "vram");
  if (disk === null) return h("div", { class: "sizes weak" }, "Not measured yet");
  const guessed = cell === r.label ? cellsOf(r).reduce((t, c) => t + (c.size ? c.size.guessed : 0), 0) : cell.size.guessed;
  const vramText = vram === null ? "not measured"
    : fmtMB(vram) + (!S.compiled && guessed ? ` (${guessed === 1 ? "a texture" : guessed + " textures"} counted as DXT5 until a compile)` : "");
  const file = (name, mb) => h("div", { class: "file" }, h("span", { class: "mono" }, name), h("span", {}, fmtMB(mb)));
  const largest = cell === r.label
    ? Object.entries(r.players).map(([n, c]) => [`${pad(n)} - ${c.folder.replace(/^\d+ - /, "")}`, sizeOf(r, c, "disk")])
      .filter(([, mb]) => mb !== null).sort((a, b) => b[1] - a[1]).slice(0, 5)
    : cell.size.files;
  return h("div", { class: "sizes" },
    h("div", {}, "On disk: " + fmtMB(disk)), h("div", {}, "In VRAM: " + vramText),
    cell.size && cell.size.linked.length ? cell.size.linked.map(([folder, mb]) =>
      h("div", { class: "weak" }, `Includes ${folder}, ${fmtMB(mb)}, a shared folder he links to`)) : null,
    largest.length ? [h("div", { class: "weak", style: "margin-top:4px" }, cell === r.label ? "Largest players, on disk" : "Largest files, on disk"),
      ...largest.map(([name, mb]) => file(name, mb))] : null);
}

// A cell's or a label's fill and outline. An off row is flat grey.
function look(r, cell) {
  if (rowOff(r)) return { fill: OFF, text: "#6e6e6e", outline: null };
  if (S.colour === "sizes") return sizeLook(r, cell);
  const state = shown(r, cell);
  const fill = OUTLINES[state] ? COLOURS[shallow(r) ? "partialOk" : "fullOk"] : COLOURS[state] || COLOURS.unchecked;
  return { fill, text: labelColour(fill), outline: OUTLINES[state] || null };
}
const lookStyle = l => `background:${l.fill}; color:${l.text}` + (l.outline ? `; --ol:${l.outline}` : "");

// ---- The grid ----
function cellEl(r, cell, text, scope, what) {
  // The cell the window and the pin name: the portraits cell's label is its
  // count, no slot.
  const at = { row: r.key, what, slot: what === "portraits" ? undefined : text };
  const state = shown(r, cell), l = look(r, cell);
  // The kit's menu colours, once known and while the row is on (sample look:
  // two flat halves stand in for the icon's pattern, which color_tools draws).
  // They are in the kit's files, which a shallow check does not read. In Sizes
  // the size decides, since the colours of the check's states are not drawn there.
  const swatch = cell.swatch && !rowOff(r) && (S.colour === "sizes" ? sizeOf(r, cell) !== null
    : !["unchecked", "checking", "blocked", "partialOk", "partialError"].includes(state));
  return [h("div", { class: "tc-cell" + (what === "portraits" ? " wide" : "") + (cell.busy ? " busy" : "")
      + (state === "blocked" && !rowOff(r) && S.colour !== "sizes" ? " blocked" : "") + (l.outline ? " ol" : "") + (swatch ? " kit" : "")
      + (S.highlight === scope ? " hl" : ""),
    style: lookStyle(l),
    "data-scope": scope, ...detailEvents(r, at) },
    text,
    cell.busy ? sweepEl(cell) : null,
    swatch ? h("span", { class: "tc-sw", style: `background:linear-gradient(90deg, ${cell.swatch[0]} 50%, ${cell.swatch[1]} 50%)` })
      : null),
    sameCell(S.pin, at) ? h("span", { class: "tc-pin" }, "📌") : null];
}

// A vertical line's cell.
const vline = () => h("td", { class: "tc-line" }, h("div", {}));
// The room between two sections of a row.
const gap = () => h("td", { class: "tc-gap" }, h("div", {}));
const KIT_SLOTS = ["GK", "K1", "K2", "K3", "K4", "K5", "K6", "K7", "K8", "K9"];
// The player columns. sample: the referee row's positions 24 to 35 take a
// second line under 01 to 12, where the plan extends the columns to 35;
// 35 columns push every row's kit cells out of the default window.
const SLOTS = 23;

// The ID cell: the teams list's ID, or red and editable for a team the list
// does not hold. Enter confirms; an ID another team holds asks first.
function idCell(r) {
  if (r.refs) return h("td", { class: "tc-id", title: "The referee export has no team ID" }, "");
  if (r.id != null) return h("td", { class: "tc-id mono", title: "From the teams list" }, String(r.id));
  const entry = idEntry(r);
  const input = h("input", { type: "text", class: "mono", value: entry.text, placeholder: "???",
    oninput: e => { entry.text = e.target.value; },
    onkeydown: e => { if (e.key === "Enter") confirmId(r); } });
  const tip = entry.note ? entry.note.text
    : "team_name_unknown: " + r.name + " is not on the teams list. Type its ID (701-920) and press Enter to add it";
  return h("td", { class: "tc-id bad", title: tip }, input);
}
// A row's typed ID and what the last Enter answered (the cell's tooltip).
const idEntry = r => S.ids[r.key] || (S.ids[r.key] = { text: "", note: null });
function confirmId(r, reassign) {
  const entry = idEntry(r);
  const n = Number(entry.text);
  if (!/^\d+$/.test(entry.text) || n < 701 || n > 920) {
    entry.note = { text: "A team ID is a number from 701 to 920" };
  } else if (D.dataReadOnly) {
    entry.text = "";
    entry.note = { text: "teams_list_read_only: the teams list was not changed. Its folder cannot be written to, or the file is not a teams list" };
  } else if (COMPILE_TEAMS[n - 701] && !reassign) {
    entry.note = { text: `${n} is in use by ${COMPILE_TEAMS[n - 701]}`, ask: true };
  } else {
    // The write has both teams' exports checked again: the one that lost the ID turns red.
    const loser = S.rows.find(o => o.id === n);
    if (loser) { loser.id = null; loser.label = { status: "error", codes: ["team_name_unknown"] };
      loser.blocked = "team_name_unknown"; }
    r.id = n; r.label = { status: "fullOk", codes: [] }; delete r.blocked;
    delete S.ids[r.key];
  }
  render();
}

// A row's button that changes the exports folder. It is greyed while a check or
// a compile is in flight: until that ends the row still shows the export as it
// was, and a second click would act on a name or a marker already gone.
const folderButton = (text, onclick, title) => S.run || S.checkTimer
  ? button(text, onclick, { disabled: true, title: "Available once the check or compile ends" })
  : button(text, onclick, { title });

// What a row says in place of its cells: a message too long for the room
// right of the last line, with the buttons that answer it. The team's cells
// are hidden while it stands (an untagged or old export has none to show; a
// team typed an ID another team holds gets its cells back with the answer).
function rowMessage(r) {
  const acts = [];
  if (r.special === "untagged")
    acts.push(h("span", { class: "warn" }, "Full or Midcup?"),
      folderButton("Full", () => tagExport(r, "Full"), "Renames the export: " + r.display.replace(" ", " Full ")),
      folderButton("Midcup", () => tagExport(r, "Midcup"), "Renames the export: " + r.display.replace(" ", " Midcup ")));
  if (r.special === "old")
    acts.push(h("span", { class: "err" }, "Old export format"),
      folderButton("Upgrade", () => switchToTool("export-upgrader"),
        "Moves the export to the old_exports folder and opens the Export upgrader"));
  const asked = r.id == null && !r.refs && idEntry(r).note;
  if (asked && asked.ask)
    acts.push(h("span", { class: "warn" }, asked.text + "; reassign?"),
      button("Yes", () => confirmId(r, true)),
      button("No", () => { idEntry(r).note = null; render(); }));
  return acts.length ? h("td", { class: "tc-acts act", colspan: String(SLOTS + 3 + KIT_SLOTS.length) },
    row(...acts)) : null;
}
// A row's small button, right of the last line.
function rowActions(r) {
  const acts = [];
  if (r.special === "disabled")
    acts.push(folderButton("Enable", () => { delete r.special; r.label.codes = []; render(); },
      "Removes the export's NO_USE marker"));
  if (r.special === "clash")
    acts.push(r.archive
      // An archive's Disable: no NO_USE marker can be written inside it, so it
      // is moved out of the compiler's way instead.
      ? folderButton("Move to unused", () => dropClash(r), "Moves the archive into the exports folder's unused folder: no NO_USE marker can be written inside an archive")
      : folderButton("Disable", () => { r.special = "disabled"; dropClash(r, true); },
        "Writes the export's NO_USE marker, so it isn't compiled"));
  return acts.length ? h("td", { class: "tc-acts act" }, row(...acts)) : null;
}
function tagExport(r, tag) {
  r.display = r.display.replace(" ", ` ${tag} `);
  delete r.special;
  r.label = { status: "fullOk", codes: [] };
  r.players = players(1, 23);
  r.kits = { GK: kit("g1", "#101010", "#f0f0f0"), K1: kit("p1", "#40a0c0", "#f0f0f0") };
  r.portraits = { count: 23, status: "fullOk", codes: [], folder: "Portraits" };
  render();
}
// One of two clashing exports leaves (disabled, or moved away): the other compiles.
function dropClash(r, keep) {
  if (!keep) S.rows = S.rows.filter(o => o !== r);
  for (const o of S.rows) if (o !== r && o.special === "clash" && o.name === r.name) {
    delete o.special; delete o.blocked;
    o.label = { status: shallow(o) ? "partialOk" : "fullOk", codes: [] };
  }
  render();
}

// The team label's font size: the usual 12 while the name fits the 44 points
// the label's 52 leave between its paddings, else the largest half-point size at which it does (the monospace
// font's letters are 0.602 of its size wide; egui: the galley measured, the
// size stepped down until it fits).
const nameSize = name => Math.min(12, Math.floor(2 * 44 / (name.length * 0.602)) / 2);
// The label's lines and their size: one line down to 9 points (eight
// letters); a longer name is cut in two halves, one over the other, at 9 or
// at what the longer half needs. sample: the cut is at the middle letter.
function nameLines(name) {
  if (nameSize(name) >= 9) return { lines: [name], size: nameSize(name) };
  const half = Math.ceil(name.length / 2);
  return { lines: [name.slice(0, half), name.slice(half)], size: Math.min(9, nameSize(name.slice(0, half))) };
}
function gridRow(r) {
  const off = rowOff(r);
  const cells = [];
  if (S.column)
    cells.push(h("td", { class: "act" }, !tickable(r) ? null
      : h("input", { type: "checkbox", checked: !S.unticked[r.key], title: "Compile this export at the next Compile",
          onchange: e => { if (e.target.checked) delete S.unticked[r.key]; else S.unticked[r.key] = true; render(); } })));
  const l = look(r, r.label), named = nameLines(r.name);
  cells.push(h("td", { class: "tc-name mono" + (l.outline ? " ol" : "") + (S.highlight === r.name ? " hl" : ""),
    style: lookStyle(l) + `; font-size:${named.size}px; line-height:${named.lines.length > 1 ? named.size + 1 + "px" : "normal"}`,
    "data-scope": r.name,
    oncontextmenu: e => { e.preventDefault(); rowMenu(e, r); },
    ...detailEvents(r, { row: r.key, what: "label" }) },
    named.lines.map(line => h("div", {}, line)),
    sameCell(S.pin, { row: r.key, what: "label" }) ? h("span", { class: "tc-pin" }, "📌") : null));
  cells.push(idCell(r), vline());
  const message = rowMessage(r), acts = rowActions(r);
  if (message) {
    cells.push(message, vline());
  } else {
    for (let n = 1; n <= SLOTS; n++)
      cells.push(playerSlot(r, n));
    // The portraits: one cell, the count of the row's players that have one
    // over the players it has, in the colour of the worst of them.
    const po = r.portraits;
    cells.push(gap(), h("td", { class: "tc-slot wide" },
      po ? cellEl(r, po, (po.count == null ? "?" : po.count) + "/" + Object.keys(r.players).length,
        `${r.name} portraits`, "portraits") : null));
    cells.push(gap());
    for (const k of KIT_SLOTS)
      cells.push(h("td", { class: "tc-slot" },
        r.kits[k] ? cellEl(r, r.kits[k], k, `${r.name} ${k}`, "kit") : null));
    cells.push(vline());
  }
  if (acts) cells.push(acts);
  const lines = [h("tr", { class: off ? "off" : "" }, cells)];
  if (r.refs)
    lines.push(h("tr", {}, h("td", { colspan: String(S.column ? 3 : 2) }), vline(),
      Array.from({ length: SLOTS }, (_, i) => playerSlot(r, SLOTS + 1 + i)),
      gap(), h("td", { class: "tc-slot wide" }), gap(),
      KIT_SLOTS.map(() => h("td", { class: "tc-slot" })), vline()));
  return lines;
}
const playerSlot = (r, n) => h("td", { class: "tc-slot" },
  r.players[n] ? cellEl(r, r.players[n], pad(n), `${r.name} ${pad(n)}`, "player") : null);

// A row's context menu, on its label: the CLI's --export from the grid, off with the
// Compile button. The open menu ends the label's pending hover, as a log line's does.
function rowMenu(e, r) {
  closeMenus();
  clearTimeout(hoverTimer);
  const [left, top] = inWin(e.clientX, e.clientY);
  const item = (text, fn, disabled, title) => h("button", { disabled, title,
    onclick: ev => { ev.stopPropagation(); closeMenus(); fn(); } }, text);
  const off = compileOff();
  document.getElementById("win").append(h("div", { class: "menu", style: `left:${left}px; top:${top}px` },
    item("Compile only this export", () => compile([r.key]), !eligible(r) || !!S.run || !!off, off),
    item("Open folder", () => openFolder(r.display), false,
      r.archive ? "Opens the folder holding this archive" : undefined)));
}
// A log line's context menu: Open folder for the cell the line acts for, the
// folder its window's button opens. A line acting for no cell has no menu.
// The open menu is under the pointer, so the line's pending hover ends there
// (in egui the line is no longer hovered) and its window does not open.
function lineMenu(e, l) {
  closeMenus();
  const r = l.at && rowOf(l.at.row);
  if (!r) return;
  clearTimeout(hoverTimer);
  const path = folderPath(r, l.at.what, cellOf(r, l.at));
  const [left, top] = inWin(e.clientX, e.clientY);
  document.getElementById("win").append(h("div", { class: "menu", style: `left:${left}px; top:${top}px` },
    h("button", { disabled: path === null,
      title: path !== null && r.archive ? "Opens the folder holding this archive" : null,
      onclick: ev => { ev.stopPropagation(); closeMenus(); openFolder(path); } }, "Open folder")));
}
const openFolder = what => window_("Open folder",
  h("p", {}, "The file manager opens here, on ", h("span", { class: "mono" }, `${EXE_FOLDER}\\exports\\${what}`), "."),
  button("Close", closeWindow), "open-folder");

function grid() {
  if (D.empty)
    return h("div", { class: "tc-empty", "data-panel": "empty" },
      h("p", {}, strong("No exports found")),
      h("p", { class: "mono" }, EXE_FOLDER + "\\exports"),
      h("p", {}, "Drop an export here: a folder, a .zip or a .7z."),
      button("Open exports folder", () => openFolder("")));
  return h("table", { class: "tc-grid", "data-panel": "grid" }, titleRow(), orderedRows().flatMap(gridRow),
    h("tr", { class: "fill" }, h("td", { colspan: String(S.column ? 3 : 2) }), vline(),
      h("td", { colspan: String(SLOTS + 3 + KIT_SLOTS.length) }), vline()));
}
// The title row. sample: the titles' wording.
function titleRow() {
  const th = (text, props = {}) => h("th", props, text);
  return h("tr", { class: "head" },
    S.column ? th("") : null,
    th("Team"), th("ID", { class: "mid" }), vline(),
    th("Players", { colspan: String(SLOTS) }), gap(),
    th(h("div", {}, "Portraits"), { class: "mid" }), gap(),
    th("Kits", { colspan: String(KIT_SLOTS.length) }), vline(), th("Actions"));
}
// The legend, above the grid and outside its scroll area, a line under it
// as under a toolbar: what each cell colour means.
// The legend's columns: a pair of related states one over the other, or one
// state alone, centred. It folds to its title, and stays folded.
const LEGEND = [["unchecked", "checking"], ["partialOk"], ["warning", "error"],
  ["doneWarn", "doneErr"], ["fullOk", "done"], ["blocked"]];
function legend() {
  const tip = S.legendShut ? "Show the legend" : "Hide the legend";
  const toggle = () => {
    S.legendShut = !S.legendShut;
    localStorage.setItem("drafts.tc.legend_shut", S.legendShut ? "1" : "0");
    render(); };
  // The chevron points where a click sends the legend: up to fold it away,
  // down to bring it back. The title does what the chevron does.
  const title = h("span", { class: "both name", title: tip, style: "cursor:pointer", onclick: toggle },
    button(S.legendShut ? "▸" : "▾", null, { frame0: true }), "Legend");
  // At the row's right end, folded or not: what the cells show, in what unit,
  // and the rows' order (the Export upgrader's Grid | Files stands there too).
  const sizes = S.colour === "sizes";
  const modes = h("span", { class: "tc-modes", "data-panel": "colouring" },
    selectable("Status", !sizes, () => { S.colour = "status"; }, "Each cell's check and compile state"),
    selectable("Sizes", sizes, () => { S.colour = "sizes"; }, "Each cell's size against the size guide, green to red"),
    // Always there, disabled in Status, so a click on Sizes moves nothing:
    // the group is right-aligned, and a pair appearing would push the toggle
    // out from under the pointer (egui: add_enabled_ui).
    h("span", { class: "sep-v" }),
    h("span", { class: "tc-unit" + (sizes ? "" : " off"), title: sizes ? null : "The unit of the Sizes colouring" },
      selectable("Disk", S.measure === "disk", () => { S.measure = "disk"; }, "The files' size on disk"),
      selectable("VRAM", S.measure === "vram", () => { S.measure = "vram"; },
        "The textures' and models' size in the game's video memory. A PNG or other picture with alpha counts as DXT5 until a compile converts it.")),
    h("span", { class: "sep-v" }), h("span", {}, "Sort"),
    combo(SORT_NAMES, S.sort, v => { S.sort = v; }, { title: "The order of the rows" }));
  const bar = (...kids) => h("div", { class: "tc-legend-bar top weak", "data-panel": "legend" }, ...kids, modes);
  if (S.legendShut) return bar(h("div", { class: "tc-legend shut" }, title));
  if (sizes) return bar(h("div", { class: "tc-legend" }, title, sizeLegend()));
  const sample = { key: "", label: {} };
  const entry = (k, alone) => {
    const l = k === "blocked" ? { fill: "transparent", text: "", outline: null } : look(sample, { status: k });
    return h("span", { class: "k" + (alone ? " both" : "") },
      h("span", { class: "tc-cell" + (k === "blocked" ? " blocked" : "") + (l.outline ? " ol" : ""),
        style: lookStyle(l) }),
      // The one long name takes two lines; its swatch stays centred on both.
      k === "partialOk" ? h("span", { class: "two" }, h("div", {}, "Shallow check done"), h("div", {}, "(archive)"))
        : STATE_NAMES[k]);
  };
  return bar(h("div", { class: "tc-legend" }, title, LEGEND.flatMap(col => col.map(k => entry(k, col.length === 1)))));
}
// The Sizes legend: per kind, its name over its three thresholds, then the
// colour of a cell not measured yet.
function sizeLegend() {
  const sw = fill => h("span", { class: "tc-cell", style: `background:${fill}` });
  return [...SIZE_KINDS.flatMap(([kind, name]) => {
    const [g, a, r] = SIZE_GUIDE[kind];
    return [h("span", { class: "k" }, name),
      h("span", { class: "k" }, sw(SIZE_GREEN), `${g}`, sw(SIZE_AMBER), `${a}`, sw(SIZE_RED), `${r} MB`)];
  }), h("span", { class: "k both" }, sw(COLOURS.unchecked), "Not measured yet")];
}

// ---- The detail window: hover shows a cell, a click pins it ----
// S.pin is the pinned cell, S.hover the cell under the pointer while nothing
// is pinned; the window shows the pinned one, else the hovered one. A cell is
// { row, what, slot }. While a cell is pinned, hovering another opens
// nothing: the pointer crosses other cells on its way to the window.
// Longer than the sidebar's 0.1 s (sidebar/mod.rs HOVER_DELAY): a window this
// big flashing over every cell the pointer crosses is worse. Once open, the window follows the pointer from cell to
// cell at once, within TOOLTIP_GRACE of the last one closing.
const HOVER_DELAY = 150, TOOLTIP_GRACE = 200;
let hoverTimer = null, hoverEndedAt = -Infinity;
const sameCell = (a, b) => !!a && !!b && a.row === b.row && a.what === b.what && a.slot === b.slot;
// S.muted: the cell a click just unpinned, under the pointer still; it opens
// no window on hover until the pointer leaves it, or the unpin would show the
// window again at once.
// S.under: the cell under the pointer (or the cell of the log line under it),
// which Esc mutes as a click that unpins does.
function hoverEnter(cell) {
  S.under = cell;
  if (S.pin || sameCell(S.muted, cell)) return;
  clearTimeout(hoverTimer);
  const show = () => { S.hover = cell; redrawDetail(); };
  if (S.hover || performance.now() - hoverEndedAt < TOOLTIP_GRACE) show();
  else hoverTimer = setTimeout(show, HOVER_DELAY);
}
function hoverLeave() {
  clearTimeout(hoverTimer);
  S.muted = S.under = null;
  if (!S.hover) return;
  S.hover = null;
  hoverEndedAt = performance.now();
  redrawDetail();
}
// A click pins the cell, or unpins it when it is the pinned one. The second
// press of a double-click is the double-click's (egui: double_clicked() comes
// with that press's clicked()), which puts the pin back as it was.
function cellClick(e, cell) {
  if (e.detail > 1) return;
  S.pinBefore = S.pin;
  S.muted = sameCell(S.pin, cell) ? cell : null;
  S.pin = S.muted ? null : cell;
  S.hover = null;
  render();
}
function cellDoubleClick(r, cell) {
  S.pin = S.pinBefore;
  S.hover = null;
  render();
  const path = folderPath(r, cell.what, cellOf(r, cell));
  if (path) openFolder(path);
}
// What a cell's events do: the grid's cells and the team labels share them.
const detailEvents = (r, cell) => ({
  onmouseenter: () => hoverEnter(cell), onmouseleave: hoverLeave,
  onclick: e => cellClick(e, cell), ondblclick: () => cellDoubleClick(r, cell) });
// Esc closes the window, pinned or not; an open menu or dialog, or a text box
// with the keyboard (Help's search), takes it first, and the window stays.
function onKey(e) {
  if (e.key !== "Escape") return;
  if (document.querySelector(".menu")) { closeMenus(); render(); return; }
  if (document.querySelector("#overlay .modal-bg:not(.floating)")) { closeWindow(); render(); return; }
  if (!(S.pin || S.hover)) return;
  if (e.target.closest("input, textarea")) { e.target.blur(); return; }
  clearTimeout(hoverTimer);
  S.pin = S.hover = null;
  S.muted = S.under;
  render();
}
// An export's log lines as the log shows them, for the organizer to send
// to its member; "Copied" stands on the button for a moment.
function copyMessages(r) {
  lastCopied = L.log.filter(l => l.at && l.at.row === r.key).map(l => l.text).join("\n");
  navigator.clipboard?.writeText(lastCopied)?.catch(() => {});
  S.copied = r.key;
  redrawDetail();
  setTimeout(() => { S.copied = null; redrawDetail(); }, 1500);
}
// A click on the grid's empty space unpins (a faint empty position counts as
// empty; a cell, a label, the ID cell and the row buttons do not).
function gridClick(e) {
  if (!S.pin || e.target.closest(".tc-cell, .tc-name, .tc-id, button, input")) return;
  S.pin = null;
  render();
}
// The window alone, drawn again on a hover: a whole render would rebuild the
// grid under the pointer.
function redrawDetail() {
  const pipe = document.querySelector("#center .pipe");
  if (!pipe) return;
  const old = pipe.querySelector(".tc-detail");
  if (old) old.remove();
  const win = detailPanel();
  if (win) pipe.append(win);
}
function dragDetail(e, win) {
  if (e.button !== 0 || e.target.closest("button")) return;
  const scale = winScale(), x0 = e.clientX, y0 = e.clientY;
  const from = { x: win.offsetLeft, y: win.offsetTop };
  const move = ev => {
    S.detailPos = { x: Math.max(0, from.x + (ev.clientX - x0) / scale), y: Math.max(0, from.y + (ev.clientY - y0) / scale) };
    win.style.left = S.detailPos.x + "px"; win.style.top = S.detailPos.y + "px"; win.style.right = "";
  };
  const up = () => {
    document.removeEventListener("mousemove", move);
    document.removeEventListener("mouseup", up);
    if (S.detailPos) localStorage.setItem("drafts.tc.detail_pos", JSON.stringify(S.detailPos));
  };
  document.addEventListener("mousemove", move);
  document.addEventListener("mouseup", up);
  e.preventDefault();
}
const cellOf = (r, cell) => cell.what === "label" ? r.label
  : cell.what === "kit" ? r.kits[cell.slot]
  : cell.what === "portraits" ? r.portraits : r.players[Number(cell.slot)];
// A cell's folder inside its export, as messages print paths: "" for a label.
// The portraits cell's is `Portraits/` when the export has one; most exports
// keep each portrait in its player's folder, and then it is the folder of the
// cell's one finding, or none (null) with two findings or none.
function folderRel(what, c) {
  if (what === "label") return "";
  if (what === "player") return "Players/" + c.folder;
  if (what === "kit") return "Kits/" + c.folder;
  if (c.folder) return c.folder;
  const at = Object.values(c.at || {});
  return c.codes.length === 1 && at.length === 1 ? at[0].slice(0, at[0].lastIndexOf("/")) : null;
}
// The folder Open folder and a double-click open (null: none): the export's
// root for its label, an archive export's folder (the archive selected) for
// any of its cells.
function folderPath(r, what, c) {
  if (r.archive || what === "label") return r.display;
  const rel = folderRel(what, c);
  return rel === null ? null : r.display + "\\" + rel.replaceAll("/", "\\");
}
// What the window says of a cell beyond its findings.
function cellNotes(r, c, what) {
  const notes = [];
  if (what === "portraits")
    notes.push(c.count == null ? "Portraits not counted yet"
      : `${c.count} of the export's ${Object.keys(r.players).length} players have a portrait`);
  if (shown(r, c) === "blocked") notes.push("Blocked: this export is skipped (" + r.blocked + ")");
  if (c.note) notes.push(c.note);
  if (what === "kit" && c.codes.includes("kit_colors_derived"))
    notes.push("The menu colors shown are the ones derived from the texture");
  return notes;
}
// The window's top box, the 3D preview's size on every cell, so the text
// under it stays put as the window moves between cells: a player's 3D preview
// (a later feature) with his portrait (when his folder holds it) at its bottom
// left and the export's logo at its bottom right, a kit's main texture, the
// portraits as a 6 x 4 grid with the logo last (23 portraits and it make 24),
// and the export's logo for a label. sample: /dbg/'s kits and portraits are the
// real export's, scaled; the other rows have none to show.
// Each path spelled whole: the bundler inlines a quoted assets/ literal, never a built one.
const KIT_TEX = { dbg: { GK: "assets/kits/dbg_g1.png", K1: "assets/kits/dbg_p1.png",
  K2: "assets/kits/dbg_p2.png", K3: "assets/kits/dbg_p3.png" } };
const DBG_PORTRAITS = { "01": "assets/portraits/dbg/01.png", "02": "assets/portraits/dbg/02.png", "03": "assets/portraits/dbg/03.png", "04": "assets/portraits/dbg/04.png", "05": "assets/portraits/dbg/05.png", "06": "assets/portraits/dbg/06.png", "07": "assets/portraits/dbg/07.png", "08": "assets/portraits/dbg/08.png", "09": "assets/portraits/dbg/09.png", "10": "assets/portraits/dbg/10.png", "11": "assets/portraits/dbg/11.png", "12": "assets/portraits/dbg/12.png", "13": "assets/portraits/dbg/13.png", "14": "assets/portraits/dbg/14.png", "15": "assets/portraits/dbg/15.png", "16": "assets/portraits/dbg/16.png", "17": "assets/portraits/dbg/17.png", "18": "assets/portraits/dbg/18.png", "19": "assets/portraits/dbg/19.png", "20": "assets/portraits/dbg/20.png", "21": "assets/portraits/dbg/21.png", "22": "assets/portraits/dbg/22.png", "23": "assets/portraits/dbg/23.png" };
function previewBox(r, at) {
  const logo = r.logo ? h("img", { src: r.logo, alt: "" }) : "No logo";
  if (at.what === "player") {
    const own = r.key === "dbg" ? h("img", { src: DBG_PORTRAITS[at.slot], alt: "" }) : null;
    return h("div", { class: "preview weak" }, "3D preview (a later feature)",
      own ? h("div", { class: "tile corner left" }, own) : null,
      h("div", { class: "tile corner right" }, h("span", { class: "logo" }, logo)));
  }
  if (at.what === "kit") {
    const tex = (KIT_TEX[r.key] || {})[at.slot];
    return h("div", { class: "preview weak" },
      tex ? h("img", { src: tex, alt: "" }) : "Kit texture (sample: none to show)");
  }
  if (at.what === "portraits") {
    const tile = n => r.players[n]
      ? (r.key === "dbg" ? h("img", { src: DBG_PORTRAITS[pad(n)], alt: "" }) : h("span", { class: "mono" }, pad(n)))
      : null;
    const tiles = [...Array.from({ length: 23 }, (_, i) => tile(i + 1)), h("span", { class: "logo" }, logo)];
    return h("div", { class: "preview portraits" }, tiles.map(t => h("div", { class: "tile" }, t)));
  }
  return h("div", { class: "preview weak" }, logo);
}
function detailPanel() {
  const at = S.pin || S.hover;
  if (!at) return null;
  const r = rowOf(at.row);
  if (!r) return null;
  const cell = cellOf(r, at);
  if (!cell) return null;
  const pinned = !!S.pin;
  const title = at.what === "label" ? r.name
    : at.what === "portraits" ? `${r.name} portraits` : `${r.name} ${at.slot}`;
  // Where the member last left it; at first 8 points inside the window's right edge.
  const pos = S.detailPos ? `left:${S.detailPos.x}px; top:${S.detailPos.y}px` : "right:8px; top:70px";
  const win = h("div", { class: "tc-detail" + (pinned ? "" : " hover"), "data-panel": "detail", style: pos });
  const where = at.what === "label" ? r.display + (shallow(r) ? " (archive: shallow check)" : "")
    : folderRel(at.what, cell) ?? "Portraits in the player folders";
  win.append(
    h("div", { class: "bar", onmousedown: e => { if (pinned) dragDetail(e, win); } },
      strong(title), h("span", { style: "flex:1" }),
      pinned ? button(h("span", { class: "pin" }, "📌"), () => { S.pin = null; render(); },
        { frame0: true, title: "Unpin" }) : null),
    h("div", { class: "body" },
      previewBox(r, at),
      h("div", { class: "mono" }, where),
      h("div", { class: "weak" }, rowOff(r) ? "Off: not compiled" : STATE_NAMES[shown(r, cell)]),
      cellNotes(r, cell, at.what).map(n => h("div", { class: "weak" }, n)),
      S.colour === "sizes" ? sizesBlock(r, cell) : null,
      cell.codes.length ? sorted(cell.codes).map(code => {
        const row_ = catalog(code) || {};
        const sev = severity(code);
        return h("div", { class: "find " + (sev === "Warning" ? "warn" : sev === "Info" ? "" : "err") },
          sev, " ",
          h("span", { class: "msg-link", title: "Open the help at this message",
            onclick: () => openHelp({ tool: "compiler", topic: "messages", anchor: code }) }, code),
          (cell.at || {})[code] ? h("div", { class: "mono at" }, cell.at[code]) : null,
          (cell.ctx || {})[code] ? h("div", { class: "mono at" }, cell.ctx[code]) : null,
          h("div", { class: "what" }, mdInline(row_.when || "")),
          h("div", { class: "what weak" }, mdInline(row_.effect || "")),
          // A finding with one obvious fix: a rename the member asks for by a click, under
          // the finding it fixes. Nothing is renamed inside an archive.
          cell.fix && cell.fix.code === code && !r.archive
            ? h("div", { class: "fix" }, folderButton(cell.fix.label, () => { cell.fix.apply(r); render(); },
              "A rename; refused when that name exists")) : null);
      }) : h("div", { class: "find weak" }, "No findings."),
      row(folderPath(r, at.what, cell) === null ? null
          : button("Open folder", () => openFolder(folderPath(r, at.what, cell)),
            { title: r.archive ? "Opens the folder holding this archive" : null }),
        at.what === "label" && L.log.some(l => l.at && l.at.row === r.key)
          ? button(S.copied === r.key ? "Copied" : "Copy messages", () => copyMessages(r),
            { title: "Puts this export's log lines on the clipboard, to send to its member" }) : null)));
  return win;
}

// ---- The toolbar: the run strip and the split Compile button ----
const BADGES = {
  running: "PES is running: the compile cannot replace the installed CPKs. Close the game, or the run writes to the output folder only",
  elevation: "Writing to the game folder needs administrator rights. When you compile, Windows asks for them and the app restarts with them" };
// A click that writes to the game folder first asks for the rights it needs (TC-GUI-38):
// Windows' own prompt, which the window here stands for. Yes restarts the app as
// administrator and carries on with the click; No runs `declined`, when there is one.
function withRights(go, declined) {
  if (D.writable !== "elevation") return go();
  window_("Draft only: Windows' own prompt", h("p", {}, "Windows asks here whether the app may make "
    + "changes to this device. On Yes the app closes, opens again as administrator and carries on "
    + "with what was clicked."),
    [button("No", () => { closeWindow(); if (declined) declined(); }),
      button("Yes", () => { closeWindow(); D.writable = "yes"; go(); render(); })], "elevate");
}
// A compile asked for by a click. Without the rights, Compile still runs, to the output folder;
// sideloading writes nowhere but the game folder, so it does not start. Test output writes
// nothing there, so it asks nothing.
function compile(only) {
  // Asked only when this compile would write over an edit that can be kept: a test output writes no save, and one
  // export's compile leaves the others' players alone. An autorun has nobody to ask, so it
  // compiles, and the finding savefile_edits_overwritten names the players.
  const lost = S.mode === "test" || S.autorun ? [] : editsOf(only);
  if (canKeep(lost)) return bringEdits(() => compileNow(only), only);
  compileNow(only);
}
function compileNow(only) {
  const start = () => startRun(only);
  if (S.mode === "test") return start();
  withRights(start, S.mode === "normal" ? start : null);
}
// The grid summed up, what the strip says while nothing runs: can I compile?
// The error and warning counts set the log's filter on a click. They are in
// the link blue only while the log is collapsed: open, its own filter buttons
// sit right below them, and a blue pair over those is one too many.
function summary() {
  if (D.empty) return [];
  const on = S.rows.filter(eligible);
  const having = states => on.filter(r => [r.label, ...cellsOf(r)].some(c => states.includes(c.status))).length;
  const count = (n, one, many = one) => n ? `${n} ${n === 1 ? one : many}` : null;
  const filterLink = (text, filter, title) => text && h("span", {
    class: "tc-count" + (L.logCollapsed ? " on" : ""), title,
    onclick: () => { L.logFilter = filter; L.logCollapsed = false; render(); } }, text);
  const parts = [count(S.rows.length, "export", "exports"), count(S.rows.length - on.length, "skipped"),
    filterLink(count(having(["error", "partialError"]), "with errors"), "errors", "Show only the errors in the log"),
    filterLink(count(having(["warning"]), "with warnings"), "warnings", "Show only the warnings and errors in the log")]
    .filter(Boolean);
  // In the Sizes colouring, the exports' total in the chosen unit, once one is measured.
  const mbs = S.rows.filter(r => !rowOff(r)).map(r => sizeOf(r, r.label));
  if (S.colour === "sizes" && mbs.some(mb => mb !== null)) {
    parts.push((mbs.some(mb => mb === null) ? "at least " : "") + fmtMB(mbs.reduce((t, mb) => t + (mb ?? 0), 0))
      + (S.measure === "disk" ? " on disk" : " in VRAM"));
  }
  return parts.flatMap((p, i) => i ? [" · ", p] : [p]);
}
const sideloadUnserved = () => ["2015", "2016"].includes(shellPesVersion());
// Why a compile in the picked mode is not offered, with no run in flight; undefined when it is.
function compileOff() {
  if (S.run) return undefined;
  // An outdated list stops a compile that installs at its preflight, so that
  // compile is not offered until the list is upgraded; sideloading and test
  // mode install no CPK and stay usable.
  if (S.mode === "normal" && D.dpfl === "outdated")
    return "The game's DpFileList.bin does not list this compile's CPK, so the game would not load it. Upgrade DpFileList first";
  // A sideload mode picked on PES 2017-2021 stays picked when the sidebar moves to 2015 or
  // 2016, where no runtime serves it.
  if (S.mode === "sideload" && sideloadUnserved())
    return "No runtime serves sideloaded files on PES 2015 and 2016";
  // A compile given no export takes them all, the opposite of what the grid shows.
  if (S.column && S.rows.some(tickable) && !S.rows.some(eligible)) return "No export is ticked";
  return undefined;
}
function toolbar() {
  const run = S.run;
  const sum = summary();
  const strip = run
    ? `${run.stage} · ${mmss(run.elapsed)} · ${run.files} files written (${Math.round(run.mb)} MB) · ${run.memory} MB of system memory in use`
    : S.copying.length ? `Copying ${S.copying[0]}…`
    : S.last && sum.length ? [S.last, "  —  ", ...sum] : S.last || sum;
  const off = compileOff();
  const main = button(run ? "Cancel" : MODES[S.mode], run ? cancelRun : () => compile(),
    { disabled: !!off, title: off });
  main.id = "compile-btn";
  const arrow = button("⏷", e => { e.stopPropagation(); modeMenu(e.currentTarget, sideloadUnserved()); },
    { disabled: !!run, title: "Compile options" });
  return h("div", { class: "tc-bar", "data-panel": "run" },
    h("span", { class: "strip mono", id: "compile-progress" }, strip),
    S.mode === "sideload"
      ? button("Launch PES", () => window_("Launch PES",
          h("p", {}, `PES${shellPesVersion()}.exe starts from the game folder here, never through Steam.`),
          button("Close", closeWindow), "launch-pes"),
          D.writable === "running"
            ? { disabled: true, title: `PES ${shellPesVersion()} is already running` }
            : { title: "Starts the selected version's game from its install folder" })
      : null,
    D.dpfl !== "official" && !run ? upgradeButton() : null,
    canKeep(editsOf()) && !run ? editsButton() : null,
    // A running game blocks Compile alone: sideloading writes to livecpk while it runs, which
    // is the point of it. Missing rights block both, since livecpk is in the game folder too.
    // The test output stays in the output folder.
    D.writable === "running" && S.mode === "normal" || D.writable === "elevation" && S.mode !== "test"
      ? h("span", { class: "tc-badge", title: BADGES[D.writable] }, "⚠") : null,
    h("div", { class: "tc-split" }, main, arrow));
}

// ---- Edits made in PES (settings_toml.md "Edits made in PES come back to the export") ----
// The sample: /a/ 07's name, whose colors alone changed, and his motions; /adv/ 03, whose folder has
// no ingame_face.toml, so the game does not draw his in-game face; /dbg/ 10, one of whose values
// changed in his file too, and one that his fpc_on marker decides; /dbg/ 06 and 08, who share a
// folder; /aco/ 09, whose export is an archive.
// `on` is the box: a value starts unticked when bringing it may not be what the member wants. `no`
// says why there is no box, and `packed` that the export is an archive, whose other changes take none
// until it is unpacked.
const sampleEdits = () => [
  { row: "a", who: "/a/ 07 - Snuffy", keys: [
    { name: "Name", file: "Snuffy", save: "Snuffy (other colors)", on: true },
    { name: "Free kick motion", file: "2", save: "5", on: true },
    { name: "Penalty kick motion", file: "1", save: "4", on: true }] },
  { row: "adv", who: "/adv/ 03 - Jake", keys: [
    { name: "Jawline", file: "0", save: "3", no: "no ingame_face.toml" },
    { name: "Jaw height", file: "0", save: "-2", no: "no ingame_face.toml" }] },
  { row: "dbg", who: "/dbg/ 10 - Goku", keys: [
    { name: "Hunching (running) motion", file: "3", save: "2", both: true, on: false },
    { name: "Skin", file: "Fair", save: "Olive", on: true },
    { name: "Sleeves", file: "Long", save: "Short", no: "set by his fpc_on" }] },
  { row: "dbg", who: "/dbg/ 06 - Saiyan", why: "Shares his folder with 08, who gets this too", folder: "Saiyan", keys: [
    { name: "Free kick motion", file: "1", save: "7", on: false }] },
  { row: "dbg", who: "/dbg/ 08 - Saiyan", why: "Shares his folder with 06, who gets this too", folder: "Saiyan", keys: [
    { name: "Free kick motion", file: "1", save: "12", on: false }] },
  { row: "aco", who: "/aco/ 09 - Hopper", why: "In an archive: unpack it first", packed: true, keys: [
    { name: "Corner kick motion", file: "1", save: "6" }] },
];
// The edits of the players that a compile of `only`, or of every export, writes: the others are
// in no danger, so nothing lists them.
const editsOf = only => S.edits.filter(p => only ? only.includes(p.row) : eligible(rowOf(p.row)));
// Whether the member can still keep one of the edits: the button stands, and a compile asks, for nothing else.
const canKeep = edits => edits.some(p => p.keys.some(k => !k.no));
const changedPlayers = n => `${n} ${n === 1 ? "player" : "players"} changed in PES since the last compile`;
function editsButton() {
  const b = button("Bring in PES edits", () => bringEdits(), { title: changedPlayers(editsOf().length) });
  b.classList.add("tc-upgrade");
  return b;
}
// The comparison found edits: at the start, when a view opens, or when PES writes the save.
function findEdits() {
  S.edits = sampleEdits();
  publishNotice(changedPlayers(editsOf().length),
    { label: "Show", run: () => { switchToTool("compiler"); bringEdits(); } }, "info");
}
// The table of what changed, from the toolbar, the notice, or a compile that would write over
// it (`then`, the compile, of the export `only` alone when given). Ticked values go into the
// exports; the others stay in the list until a compile writes over them. `state` is what else the
// table tells: "changed", the click that would have brought them found another list than the one
// shown, and did nothing; "changed-alone", the list changed while the member read it; "waiting", a
// quick compile starts once the table closes. While a click waits for the list to be looked for
// again, every button but Cancel is greyed, Compile's tooltip saying "Looking for changes made in
// PES first" (not drawn here: it takes a moment, or some seconds with .7z exports).
function bringEdits(then, only, state) {
  const shown = editsOf(only);
  const bring = () => {
    closeWindow();
    const brought = shown.filter(p => p.keys.some(k => k.on));
    S.edits = S.edits.map(p => shown.includes(p) ? { ...p, keys: p.keys.filter(k => !k.on) } : p)
      .filter(p => p.keys.length);
    D.pesEdits = S.edits.length > 0;
    if (then) then();
    else publishNotice(`PES edits of ${brought.length} ${brought.length === 1 ? "player" : "players"} brought into the exports`, null, "success");
    render();
  };
  const go = button(then ? "Bring in and compile" : "Bring into the exports", bring);
  const setGo = () => { go.disabled = !shown.some(p => p.keys.some(k => k.on)); };
  setGo();
  // Two players of one folder can't both keep their value of a setting: ticking one unticks the other.
  const tick = (p, k, on) => {
    k.on = on;
    for (const other of on && p.folder ? shown.filter(o => o !== p && o.folder === p.folder) : [])
      for (const same of other.keys.filter(o => o.name === k.name && o.save !== k.save)) {
        same.on = false;
        same.box.checked = false;
      }
    setGo();
  };
  const cell = (p, k) => k.no || p.packed ? h("span", { class: "nobox" }, k.name)
    : h("label", { class: "cb" }, k.box = h("input", { type: "checkbox", checked: k.on,
      onchange: e => tick(p, k, e.target.checked) }), k.name);
  const rows = shown.flatMap(p => [
    h("tr", { class: "who" }, h("td", { colspan: 4 }, strong(p.who), p.why ? weak("  " + p.why) : null)),
    ...p.keys.map(k => h("tr", {},
      h("td", {}, cell(p, k)),
      h("td", { class: "mono" }, k.file), h("td", { class: "mono" }, k.save),
      k.no ? h("td", {}, weak(k.no)) : h("td", { class: "both" }, k.both ? "changed in both" : "")))]);
  const none = !shown.some(p => !p.packed && p.keys.some(k => !k.no));
  window_("Players changed in PES", h("div", { style: "width:460px" },
    CHANGED_LIST[state] ? h("p", { style: "color:var(--warn)" }, CHANGED_LIST[state]) : null,
    h("p", {}, then ? "This compile would write over these changes" + (none ? ":" : ". Tick the ones to keep:")
      : (state === "waiting" ? "A compile is waiting. It will start once you close this, and write over these changes. "
        : "The next compile will write over these changes. ")
        + (none ? "None can be brought into the exports:" : "Tick the ones to bring into the exports:")),
    h("div", { style: "max-height:280px; overflow:auto; padding:0 6px 6px; background:var(--extreme); border-radius:2px" },
      h("table", { class: "grid tc-edits" },
        h("tr", {}, h("th", {}, "Setting"), h("th", {}, "Export"), h("th", {}, "PES"), h("th", {}, "")), rows))),
    none && !then ? [button("Close", closeWindow)] : [button("Cancel", closeWindow),
     then ? button("Compile without them", () => { closeWindow(); then(); }) : null, none ? null : go].filter(Boolean),
    then ? "pes-edits-compile" : state ? "pes-edits-" + state : "pes-edits");
}
const CHANGED_LIST = {
  changed: "The list has just changed, so nothing was done. Check it again.",
  "changed-alone": "The list has just changed. Check it again.",
};

// ---- The DpFileList upgrade (TC-GUI-33) ----
// The sample is the PES 2017 test install's old faces/uniform list, as
// `upgrade-dpfl` plans it: its renames in the order they run, the official
// entries left with no file, and the CPKs the official list drops.
const DPFL_RENAMES = [["4cc_15_billboard", "4cc_11_billboard"], ["4cc_20_swipe", "4cc_12_swipe"],
  ["4cc_25_gametips", "4cc_14_gametips"], ["4cc_32_stadiums2", "4cc_22_stadiums"],
  ["4cc_31_stadiums1", "4cc_21_stadiums"], ["4cc_30_stadiums0", "4cc_20_stadiums"],
  ["4cc_35_referees", "4cc_18_referees"], ["4cc_38_balls", "4cc_16_balls"],
  ["4cc_45_uniform", "4cc_42_teams"], ["4cc_40_faces", "4cc_41_teams"],
  ["4cc_55_other_uniform", "4cc_52_teams2"], ["4cc_50_other_faces", "4cc_51_teams2"],
  ["4cc_90_test", "4cc_99_test"]];
const DPFL_PLACEHOLDERS = 19;
const DPFL_DROPPED = ["4cc_60_midcup", "4cc_76_midcup", "4cc_77_midcup", "4cc_78_midcup", "4cc_79_midcup"]
  .map(name => ({ name: name + ".cpk", size: "6.1 KiB" }));
const DPFL_PATH = "E:\\PES2017\\download\\DpFileList.bin";
const DPFL_CODES = { outdated: "dpfilelist_outdated", not_official: "dpfilelist_not_official",
  cpk_missing: "dpfilelist_cpk_missing" };
// The check's line for the installed list; the toolbar offers the upgrade
// while the list is not the official one.
function dpflFinding() {
  const code = DPFL_CODES[D.dpfl];
  if (!code) return;
  const ctx = D.dpfl === "outdated" ? "cpk=4cc_41_teams.cpk, " : "";
  appendLog([{ severity: severity(code), code, scope: null,
    text: `${severity(code)} - ${code} (${ctx}path=${DPFL_PATH})` }], L);
}
function upgradeButton() {
  const b = button("Upgrade DpFileList", () => withRights(upgradeDpfl),
    { title: "Replace the game's DpFileList.bin with the cup's official list" });
  b.classList.add("tc-upgrade");
  return b;
}
// The dialog lists every rename and every CPK no longer loaded before anything
// is written; each of those CPKs has its own delete box, unticked.
function upgradeDpfl() {
  const del = {};
  const go = () => {
    closeWindow();
    appendLog([
      ...DPFL_RENAMES.map(([from, to]) => ({ severity: "Info", code: "dpfilelist_cpk_renamed", scope: null,
        text: `Info - dpfilelist_cpk_renamed (from=${from}.cpk, to=${to}.cpk)` })),
      { severity: "Info", code: "dpfilelist_replaced", scope: null,
        text: `Info - dpfilelist_replaced (path=${DPFL_PATH}, backup=${DPFL_PATH}.bak)` },
      ...DPFL_DROPPED.map(f => del[f.name]
        ? { severity: "Info", code: "dpfilelist_cpk_deleted", scope: null,
            text: `Info - dpfilelist_cpk_deleted (cpk=${f.name}, size=${f.size})` }
        : { severity: "Warning", code: "dpfilelist_cpk_dropped", scope: null,
            text: `Warning - dpfilelist_cpk_dropped (cpk=${f.name}, size=${f.size})` })], L);
    D.dpfl = "official";
    render();
  };
  const list = (lines, cls = "mono") => h("div", { class: cls, style: "max-height:120px; overflow:auto;"
    + " margin:4px 0 8px; padding:0 6px 4px; background:var(--extreme); border-radius:2px" }, lines);
  // The header row stays at the top while the names scroll under it.
  const th = text => h("th", { style: "position:sticky; top:0; background:var(--extreme); padding-top:4px" }, text);
  window_("Upgrade DpFileList", h("div", { style: "width:460px" },
    h("p", {}, "Upgrade replaces the game's DpFileList.bin with the cup's official list, keeping "
      + "the old one beside it as DpFileList.bin.bak."),
    h("p", {}, `Renamed to their official names, so the game keeps loading them (${DPFL_RENAMES.length}):`),
    list(h("table", { class: "grid" },
      h("tr", {}, th("Current name"), th("Official name")),
      DPFL_RENAMES.map(([from, to]) => h("tr", {},
        h("td", { class: "mono" }, from + ".cpk"), h("td", { class: "mono" }, to + ".cpk")))), ""),
    h("p", {}, (DPFL_PLACEHOLDERS === 1
      ? "An empty placeholder is written for the official CPK with no file"
      : `An empty placeholder is written for each of the ${DPFL_PLACEHOLDERS} official CPKs with no file`)
      + ", because the game loads nothing from download/ while a CPK its list names is missing."),
    h("p", {}, `No longer loaded by the game (${DPFL_DROPPED.length}). `
      + (DPFL_DROPPED.length === 1 ? "Tick the box to have it deleted:" : "Tick any you want deleted:")),
    list(DPFL_DROPPED.map(f => h("label", { class: "cb", style: "margin-top:4px" },
      h("input", { type: "checkbox", onchange: e => { del[f.name] = e.target.checked; } }),
      `${f.name} (${f.size})`)))),
    [button("Cancel", closeWindow), button("Upgrade", go)], "upgrade-dpfl");
}
function modeMenu(btn, sideloadOff) {
  closeMenus();
  const r = btn.getBoundingClientRect();
  const [left, top] = inWin(r.right, r.top);
  const item = (text, fn, disabled, title) => h("button", { disabled, title,
    onclick: ev => { ev.stopPropagation(); closeMenus(); fn(); } }, text);
  const pick = m => () => { S.mode = m; render(); };
  // Laid out at the window's left first: at the arrow's right edge the window's own edge
  // would squeeze the menu, and its width measured there would leave it short of the arrow.
  const m = h("div", { class: "menu", style: `left:0px; top:${top}px` },
    item(MODES.normal, pick("normal")),
    item(MODES.sideload, pick("sideload"), sideloadOff,
      sideloadOff ? "No runtime serves sideloaded files on PES 2015 and 2016" : "Unpacked into the game folder's livecpk"),
    item(MODES.test, pick("test"), false, "The processed exports, unpacked in their own layout"),
    h("div", { class: "sep", style: "margin:5.5px 0" }),
    item(S.column ? "Hide the compile column" : "Show the compile column",
      () => { S.column = !S.column; if (!S.column) S.unticked = {}; render(); }),
    item("Open output folder", openOutputStub),
    h("div", { class: "sep", style: "margin:5.5px 0" }),
    item("Copy report", () => window_("Copy report", h("p", {},
      "The run's lines, as the log shows them, are put on the clipboard."),
      button("Close", closeWindow), "more")));
  document.getElementById("win").append(m);
  // Opens upward and right-aligned: the toolbar sits above the log.
  m.style.left = (left - m.offsetWidth) + "px";
  m.style.top = Math.max(4, top - m.offsetHeight - 2) + "px";
}

// ---- The run: a fake compile over the eligible rows' cells ----
// The app's coordinator hands the tasks to the worker pool in manifest
// order, export after export, and the pool starts them first come, first
// served: the cells change down the grid, BUSY at once as on a 16-thread
// machine. Not in lockstep: each stops moving when its own task ends, so a
// longer one stops after some started later. The files are written in manifest
// order, so a task done early keeps its check's colour, still, until those
// before it are written.
const BUSY = 16;
// A task lasts as long as its folder is large: two ticks a MB on disk (an
// average player's 7.8 MB is about 16, BUSY's worth), at least two. A cell
// with no size (an export dropped on the grid) takes a length that varies, the
// same every run.
const taskTicks = (cell, i) => cell.size ? Math.max(2, Math.round(cell.size.disk * 2)) : 8 + (i * 7919) % 17;
const OUTCOME = { fullOk: "done", partialOk: "done", warning: "doneWarn" };
function startRun(only) {
  if (S.run) return;
  // The preflight's DpFileList check, on a run that installs: the other two
  // findings let the run go on (an outdated list keeps Compile disabled).
  if (S.mode === "normal" && D.dpfl !== "official") {
    if (D.dpfl === "outdated") return;
    dpflFinding();
  }
  const rows = S.rows.filter(r => only ? only.includes(r.key) : eligible(r));
  for (const r of S.rows) for (const cell of cellsOf(r)) { delete cell.out; delete cell.busy; }
  const tasks = rows.flatMap(r => cellsOf(r)
    // A red cell is skipped and keeps its colour, unless only one file is dropped.
    .filter(cell => OUTCOME[cell.status] || cell.dropFile).map(cell => ({ r, cell })))
    .map((task, i) => ({ ...task, ticks: taskTicks(task.cell, i) }));
  const start = Date.now();
  S.finished = false;
  S.run = { stage: "Processing", elapsed: 0, files: 0, mb: 0, memory: 310, tasks, at: 0, done: 0,
    tick: 0, inFlight: [], rows: rows.length, keys: rows.map(r => r.key),
    // The teams the save step writes, as the patch has them: a team ID and a player cell the
    // run compiles (a team with kits alone gets no entry), in the exports' file-name order,
    // case folded, as the run reads them.
    ids: [...new Set(tasks.filter(task => Object.values(task.r.players).includes(task.cell))
      .map(task => task.r)
      .sort((a, b) => a.display.toLowerCase().localeCompare(b.display.toLowerCase()))
      .map(r => r.id).filter(id => id != null))] };
  L.log.push({ severity: "Info", code: null, scope: null,
    text: `Info - ${MODES[S.mode]}: ${rows.length} exports` });
  S.run.timer = setInterval(() => {
    const run = S.run;
    if (!run) return;
    run.elapsed = Math.floor((Date.now() - start) / 1000);
    run.tick++;
    run.inFlight = run.inFlight.filter(task => {
      if (task.endsAt > run.tick) return true;
      delete task.cell.busy;
      task.worked = true;
      return false;
    });
    while (run.tasks[run.done]?.worked) {
      const { cell } = run.tasks[run.done++];
      cell.out = cell.dropFile ? "doneErr" : OUTCOME[cell.status];
      run.files += 4; run.mb += cell.size ? cell.size.disk : 2.1;
    }
    while (run.inFlight.length < BUSY && run.at < run.tasks.length) {
      const next = run.tasks[run.at++];
      next.endsAt = run.tick + next.ticks;
      next.cell.busy = true; next.cell.busyAt = performance.now();
      run.inFlight.push(next);
      run.memory = 310 + (run.at * 37) % 900;
    }
    if (run.inFlight.length) { /* tasks still in hand */ }
    else if (run.stage === "Processing" && S.mode === "normal") run.stage = "Packing the CPKs";
    else if (run.stage === "Packing the CPKs") {
      // A run that gives no team a player entry (the referees' row alone, or kits alone)
      // writes no save. Neither does one whose CPK could not be installed.
      if (!run.ids.length || notInstalled()) return endRun();
      run.stage = "Updating the save";
      if (D.noSave) { stopTimer(); appendLog([saveMissing()], L); return endRun(); }
      if (D.writable === "running") { stopTimer(); return askEditMode(run); }
    }
    else return endRun();
    toolActivity("compiler", { done: run.done, total: run.tasks.length, elapsed: run.elapsed });
    render();
  }, 60);
  render();
}
function stopTimer() { clearInterval(S.run.timer); }
function stopRun() {
  stopTimer();
  toolActivity("compiler", null);
}
// A Compile that went on without the administrator rights it needs, to the output folder only
// (TC-GUI-38).
const notInstalled = () => S.mode === "normal" && D.writable === "elevation";
// The savefile step with no save to write (gui.md "Row actions", the save findings): the
// finding's log line ends in the way to apply the patch by hand.
const PATCH_PATH = "C:\\Tools\\UTW\\output\\aesthetics_patch.toml";
const saveMissing = () => ({ severity: "Warning", code: "savefile_missing", scope: null,
  text: `Warning - savefile_missing (patch=${PATCH_PATH}, command=UTW save-editor apply-patch)`,
  action: { label: "Apply in Save editor", title: "Opens the Save editor with this run's patch",
    run: () => switchToTool("save-editor", PATCH_PATH) } });
// The savefile step with the save's own PES running (gui.md "Row actions",
// the save findings): the question, in place of the command line's
// --edit-mode-closed, opening on what the step writes, since the member
// asked for a compile, not a save. Update save runs the step as the flag
// does; Skip leaves the save as it was, the run going on to its end.
// With another tool shown, a notice says the compile waits, and the
// question opens once the Compiler is shown (drawView).
function askEditMode(run) {
  toolActivity("compiler", { waiting: true });
  if (!shellShows("compiler")) {
    run.asks = publishNotice(`The Compiler asks: update PES ${shellPesVersion()}'s save?`,
      { label: "Show", run: () => switchToTool("compiler") }, "info");
    return;
  }
  render();
  const go = write => {
    closeWindow();
    run.saveSkipped = !write;
    appendLog([write
      ? { severity: "Info", code: "savefile_written", scope: null,
          text: `Info - savefile_written (path=${save}, teams=${run.ids.join(", ")})` }
      : { severity: "Warning", code: "savefile_skipped_pes_running", scope: null,
          text: `Warning - savefile_skipped_pes_running (path=${save}, `
            + `version=${pes})` }], L);
    endRun();
    render();
  };
  const pes = `PES ${shellPesVersion()}`;
  const save = savePath("C:\\Users\\Member\\Documents\\KONAMI", shellPesVersion(),
    "76561198012345678");
  window_(`Update ${pes}'s save?`, h("div", {},
    h("p", {}, "This puts the compiled teams' aesthetics settings into the save."),
    h("p", {}, "If the game's Edit mode is open, leave it first: the game reads the save when "
      + "Edit mode opens."),
    h("p", {}, "If you changed players there and left it after this compile started, click Skip, then compile again in "
      + "this window: this update may write over those changes.")),
    [button("Skip", () => go(false)), button("Update save", () => go(true))], "edit-mode");
}
function endRun() {
  const run = S.run;
  stopRun();
  // The save now holds the exports' values.
  if (S.mode !== "test" && !run.saveSkipped && !D.noSave) {
    S.edits = S.edits.filter(p => !run.keys.includes(p.row));
    D.pesEdits = S.edits.length > 0;
  }
  S.run = null;
  S.last = `${MODES[S.mode]} finished in ${mmss(run.elapsed)} · ${run.files} files written (${Math.round(run.mb)} MB)`;
  S.finished = true;
  S.compiled = true;
  appendLog([{ severity: "Info", code: null, scope: null, text: `Info - Compiled ${run.rows} exports` }], L);
  const missed = notInstalled();
  if (missed) appendLog([{ severity: "Error", code: "deploy_target_unwritable", scope: null,
    text: "Error - deploy_target_unwritable (path=E:\\PES2017\\download, error=Access is denied. "
      + "(os error 5), output=C:\\Tools\\UTW\\output)" }], L);
  publishNotice(`Compiled ${run.rows} exports${missed ? ", but not into the game: check the log" : ""}`,
    { label: "Open output", run: openOutputStub }, missed ? "error" : "success");
  // Success is a run with no export done with errors: with one, the window
  // stays open on the grid that shows it.
  const failed = S.rows.filter(eligible).some(r => cellsOf(r).some(c => c.out === "doneErr"));
  if (S.autorun && D.closeOnSuccess && !failed)
    window_("Draft only: the window closes", h("p", {}, "Started by quick_compile.bat with "
      + "quick_compile_close_on_success on, the app closes here: the run ended with no error."),
      button("Close", closeWindow), "autorun-close");
  S.autorun = false;
}

// ---- A check arriving live (gui.md "Live validation") ----
// Every cell of the rows starts as Checking and flips to its result as its
// scope's check ends: the checks run in parallel, so the cells change
// scattered over the rows, a few at once. `then` runs once the last one is in.
function liveCheck(rows, then) {
  const cells = rows.flatMap(r => [r.label, ...cellsOf(r)]);
  // Every cell starts unchecked; a few at a time start checking, scattered
  // over the rows as the parallel checks pick them up, and each turns to its
  // result a few ticks after it started.
  for (const cell of cells) { cell.real = cell.real || cell.status; cell.status = "unchecked"; }
  const order = cells.map((cell, i) => ({ cell, k: (i * 7919) % 211 })).sort((a, b) => a.k - b.k);
  const PER_TICK = 4, TICKS_CHECKING = 3;
  let tick = 0, started = 0, ended = 0;
  clearInterval(S.checkTimer);
  S.checkTimer = setInterval(() => {
    tick++;
    for (let n = 0; n < PER_TICK && started < order.length; n++) {
      const o = order[started++];
      o.cell.status = "checking"; o.at = tick;
    }
    // Cells end in the order they started, each TICKS_CHECKING ticks later.
    while (ended < started && tick - order[ended].at >= TICKS_CHECKING) {
      const { cell } = order[ended++];
      cell.status = cell.real; delete cell.real;
    }
    // Cleared before the last redraw, which draws the rows' buttons usable again.
    const over = ended >= order.length;
    if (over) { clearInterval(S.checkTimer); S.checkTimer = null; }
    render();
    if (over && then) then();
  }, 50);
  render();
}

// ---- The file drop (gui.md "Row actions", the empty grid) ----
// A folder, .zip or .7z dropped anywhere on the grid, filled or empty, is
// copied into the exports folder and checked like any new export; a name
// the folder already holds is refused, naming it, and nothing is copied, and
// so is a file that is no export. The strip names the export being copied.
// sample: every new name becomes /ck/'s export (the teams list's 712), and
// each copy takes a second and a half.
function dropNames(names) {
  for (const name of names) {
    if (S.rows.some(r => r.display === name)) {
      publishNotice(`${name} is already in the exports folder: nothing copied`, null, "warning");
      continue;
    }
    if (/\.\w{1,4}$/.test(name) && !/\.(zip|7z)$/i.test(name)) {
      publishNotice(`${name} not copied: an export is a folder, a .zip or a .7z`, null, "warning");
      continue;
    }
    S.copying.push(name);
    if (S.copying.length === 1) setTimeout(copied, 1500);
  }
  render();
}
// The first export being copied has all its files, and the next one starts.
function copied() {
  const name = S.copying.shift();
  if (S.copying.length) setTimeout(copied, 1500);
  const r = { key: "ck" + S.rows.length, name: "/ck/", id: 712, display: name,
    archive: /\.(zip|7z)$/i.test(name),
    label: { status: "fullOk", codes: [] }, players: players(1, 23),
    kits: { GK: kit("g1", "#202020", "#f0c020"), K1: kit("p1", "#f0f0f0", "#108040"),
      K2: kit("p2", "#108040", "#f0f0f0") },
    portraits: { count: 23, status: "fullOk", codes: [], folder: "Portraits" } };
  if (shallow(r)) { r.label.status = "partialOk";
    for (const cell of cellsOf(r)) cell.status = "partialOk"; }
  D.empty = false;
  S.rows.push(r);
  publishNotice(`${name} copied into the exports folder`, null, "success");
  liveCheck([r]);
  render();
}
// Cancel: every cell returns to its check colour; nothing is written or
// replaced.
function cancelRun() {
  for (const r of S.rows) for (const cell of cellsOf(r)) {
    delete cell.busy; delete cell.out;
  }
  stopRun();
  S.run = null;
  S.last = "Cancelled: nothing was written";
  appendLog([{ severity: "Warning", code: null, scope: null, text: "Warning - The run was cancelled" }], L);
}

// The check's findings as log lines, once: a click on one highlights its cell.
function seedLog() {
  for (const r of S.rows) {
    // Past its head the line is the console's: the code, the file and the
    // context. The head, `Severity - /team/ - `, is what a wrapped line's rows
    // indent past.
    // `at`: the cell the line stands for, which its hover and click act on.
    const each = (cell, scope, at) => { for (const code of cell.codes) {
      const head = `${severity(code)} - ${r.name} - `;
      L.log.push({ severity: severity(code), code, scope, head, at, text: head + findingText(cell, code) }); } };
    each(r.label, r.name, { row: r.key, what: "label" });
    for (const [n, cell] of Object.entries(r.players))
      each(cell, `${r.name} ${pad(n)}`, { row: r.key, what: "player", slot: pad(n) });
    if (r.portraits) each(r.portraits, `${r.name} portraits`, { row: r.key, what: "portraits", slot: undefined });
    for (const [k, cell] of Object.entries(r.kits)) each(cell, `${r.name} ${k}`, { row: r.key, what: "kit", slot: k });
  }
}
seedLog();
// A line acts for its cell: hovering it opens the cell's window as hovering
// the cell does; a click outlines the cell and pins its window, and a second
// click unpins it, the outline staying.
function gotoCell(scope, l) {
  S.highlight = scope;
  if (l && l.at) {
    S.muted = sameCell(S.pin, l.at) ? l.at : null;
    S.pin = S.muted ? null : l.at;
    S.hover = null;
  }
  render();
  const el = document.querySelector(`#center [data-scope="${scope}"]`);
  if (el) el.scrollIntoView({ block: "nearest", inline: "nearest" });
}

// ---- The view: the grid in what remains, the toolbar, the log at the bottom ----
function drawView(center) {
  if (S.run?.asks) {
    // The notice goes however the member came here, its Show or the sidebar.
    const { asks } = S.run;
    S.run.asks = null;
    if (noticeShown(asks)) dismissNotice();
    setTimeout(askEditMode, 0, S.run);
  }
  const oldLog = center.querySelector(".log-body");
  if (oldLog) S.logScroll = oldLog.scrollTop;
  // A redraw keeps the grid where the member scrolled it (egui keeps a
  // ScrollArea's offset), or a click's redraw moves the next click's target.
  const oldGrid = center.querySelector(".pipe-grid"), gridAt = oldGrid ? [oldGrid.scrollLeft, oldGrid.scrollTop] : [0, 0];
  center.innerHTML = "";
  center.classList.add("tc-view");
  center.append(h("div", { class: "pipe" },
    D.empty ? null : legend(),
    dropZone(h("div", { class: "tc-top", onclick: gridClick }, h("div", { class: "pipe-grid" }, grid())), dropNames),
    toolbar(),
    named(logPanel(L, { tool: "compiler", onLine: gotoCell,
      onLineEnter: l => { if (l.at) hoverEnter(l.at); }, onLineLeave: hoverLeave,
      onLineMenu: lineMenu }), "log"),
    detailPanel()));
  const lb = center.querySelector(".log-body");
  if (lb) lb.scrollTop = L.logStick ? lb.scrollHeight : S.logScroll;
  const gridArea = center.querySelector(".pipe-grid");
  if (gridArea) [gridArea.scrollLeft, gridArea.scrollTop] = gridAt;
  // The log starts collapsed when, open, it would hide some of the grid's
  // cells: decided once, at the first draw with rows; the chevron rules after.
  // Measured on the next frame, once the host has laid the window out.
  if (!S.logStartSet && !D.empty) {
    S.logStartSet = true;
    requestAnimationFrame(() => {
      const g = document.querySelector("#center .pipe-grid");
      if (g && !L.logCollapsed && g.scrollHeight > g.clientHeight) { L.logCollapsed = true; render(); }
    });
  }
}

// ---- Draft controls: the scenarios' GIVENs, visibly outside Studio ----
function draftControls() {
  return [
    h("label", { class: "cb", title: "TC-GUI-16" }, "The destination is",
      combo([["yes", "writable"], ["running", "locked: PES is running"], ["elevation", "locked: elevation needed"]],
        D.writable, v => D.writable = v)),
    h("label", { class: "cb", title: "TC-GUI-33" }, "The installed DpFileList is",
      combo([["official", "the official one"], ["outdated", "older: it lacks the run's CPKs"],
        ["not_official", "another layout"], ["cpk_missing", "naming a missing CPK"]],
        D.dpfl, v => { D.dpfl = v; dpflFinding(); })),
    h("span", { title: "gui.md \"Row actions\", the save findings" },
      cb("No save is found", D.noSave, v => D.noSave = v)),
    h("span", { title: "settings_toml.md \"Edits made in PES come back to the export\"" },
      cb("Players were changed in PES", D.pesEdits, v => { D.pesEdits = v; if (v) findEdits(); else S.edits = []; })),
    h("span", { title: "TC-GUI-07" },
      cb("The data folder is read-only", D.dataReadOnly, v => D.dataReadOnly = v)),
    h("span", { title: "gui.md \"Row actions\", the empty grid" },
      cb("The exports folder is empty", D.empty, v => D.empty = v)),
    button("Reset the sample rows", () => { S.rows = addSizes(sampleRows()); S.pin = null; S.hover = null; S.unticked = {};
      S.ids = {}; S.last = null; S.finished = false; S.compiled = false; L.log = []; seedLog(); render(); }),
    h("span", { title: "gui.md \"Live validation\"" },
      button("Check every export again", () => liveCheck(S.rows.filter(r => !r.special)))),
    h("span", { title: "gui.md \"Row actions\", the empty grid: a drop works on a filled grid too" },
      button("Drop ck Full Aesthetics Export Autumn26.zip", () => dropNames(["ck Full Aesthetics Export Autumn26.zip"])),
      button("Drop an export already there", () => dropNames(["a Full Aesthetics Export Autumn26"]))),
    h("span", { title: "gui.md \"Toolbar\": a --gui autorun presses Compile once the initial check completes" },
      button("Start as quick_compile.bat", () => { if (S.run) return; S.autorun = true; S.mode = "normal";
        liveCheck(S.rows.filter(r => !r.special), () => compile()); }),
      cb("quick_compile_close_on_success", D.closeOnSuccess, v => D.closeOnSuccess = v)),
    collapsing("compiler/walk", "How to walk the scenarios", () =>
      WALK.map(([id, how]) => h("div", {}, strong(id), " ", how)))];
}
const WALK = [
  ["TC-GUI-04", "the rows: /dbg/ fully checked, /aco/ a .7z (blue cells, one faint red), /adv/ with players 01 to 11 only (12 to 23 empty, no cell) and no keeper kit, /an/ part checked, part checking, part unchecked"],
  ["TC-GUI-07", "/egg/ is not on the teams list: its ID cell is red; type 950 and Enter (out of range), 714 and Enter (in use by /co/: the question takes the place of the row's cells until Yes or No), 850 and Enter (written); with the data folder read-only the entry is dropped"],
  ["TC-GUI-08", "/asp/ has no tag: Full or Midcup renames it and its cells appear"],
  ["TC-GUI-09", "rest the pointer on a cell or a team label: the detail window shows its folder and findings, and follows the pointer to the next cell; leaving for empty grid closes it (/a/ 07 a warning, /a/'s label a player folder named 15_Snuffy, which claims no slot, with its one-click rename, /a/'s portraits an old file name in Portraits with its rename, which colours the portraits cell alone; /adv/ 11's portrait, kept in the player's folder, colours his cell and the portraits cell)"],
  ["TC-GUI-10", "a kit cell shows its two menu colours under its label; /a/ K2's black pair is the derived one"],
  ["TC-GUI-11", "the Compile button's arrow: the three modes (sideloading disabled with the sidebar at PES 2015 or 2016), the compile column and Open output folder; picking a mode relabels the main part, and sideloading adds Launch PES"],
  ["TC-GUI-12", "Compile: the cells change down the grid, a few at once; each turns bold, then green, amber or red (/adv/ 05, one file dropped); the strip counts; the button reads Cancel"],
  ["TC-GUI-13", "Cancel during a run: every cell returns to its check colour, the log's last line says so"],
  ["TC-GUI-14", "Compile with /egg/ or the two /biz/ exports unresolved: their cells are blocked, each one's detail window naming the cause"],
  ["TC-GUI-24", "click a cell: a pin on it and in the window's title bar, the window stays and hovering other cells leaves it; drag it by its title bar; click another cell to pin that one, the pinned cell, the window's pin or empty grid to unpin; double-click a cell to open its folder"],
  ["TC-GUI-15", "click a warning or error line of the log: its cell, or the row's label, is outlined"],
  ["TC-GUI-16", "the destination control: the badge beside the button, its tooltip the reason and the remedy"],
  ["TC-GUI-38", "the destination control on elevation needed, then Compile, Compile for sideloading or Upgrade DpFileList: a window stands for Windows' own prompt; Yes carries on with the click and the badge goes; No compiles to the output folder for Compile, which ends with a red notice saying so, and does nothing for the other two; Test output asks nothing"],
  ["TC-GUI-33", "set the installed DpFileList to older: the log gets dpfilelist_outdated, the blue Upgrade DpFileList appears beside Compile, and Compile is disabled (Compile for sideloading is not); its dialog lists the renames and the CPKs no longer loaded, each with a delete box; Upgrade logs what it did, the button goes and Compile is enabled again"],
  ["live check", "Check every export again: every cell reads Checking, then flips to its result as its check ends, scattered over the rows"],
  ["drop", "drag a folder or a .zip from the desktop onto the grid (or use the two Drop controls): a new name is copied in and checked live; a name already there is refused, naming it"],
  ["Edit mode", "set the destination to \"locked: PES is running\" and Compile: once the CPKs are packed, the save's step asks whether to update the save; Update save does, Skip leaves it and logs why; switch to another tool before the CPKs are packed, and a notice says the compile waits, its Show opening the question"],
  ["PES edits", "tick Players were changed in PES: a notice says so, its Show opening the table, and Bring in PES edits stands beside Compile; each changed value has a box, unticked for a value changed in the export too and for players who share a folder, and none for a value that can't be brought; Compile opens the same table, with Compile without them; Test output doesn't"],
  ["no save", "tick No save is found and Compile: the log's savefile_missing line ends in Apply in Save editor, which opens the Save editor with the patch, over the open save or, with none, once one is opened"],
  ["autorun", "Start as quick_compile.bat: the check runs, then Compile presses itself; with quick_compile_close_on_success ticked, the window would close at the end of a run with no error (the sample run ends with /adv/ done with errors, so it stays: untick /adv/ in the compile column first to see the close)"],
  ["row actions", "/b/ (old layout) offers Upgrade; /bant/ (NO_USE) is greyed with Enable; the two /biz/ exports clash: Disable on the folder, Move to unused on the archive; a right click on a row's label offers Compile only this export"],
];

const screen = () => "main";
function linkKeys() {
  const k = {};
  if (S.mode !== "normal") k.mode = S.mode;
  if (S.column) k.column = "1";
  if (D.empty) k.empty = "1";
  if (D.writable !== "yes") k.dest = D.writable;
  if (D.noSave) k.nosave = "1";
  if (D.dpfl !== "official") k.dpfl = D.dpfl;
  if (S.edits.length) k.edits = "1";
  for (const name of ["upgrade-dpfl", "pes-edits", "pes-edits-changed", "pes-edits-changed-alone", "pes-edits-waiting",
    "pes-edits-compile", "edit-mode"]) {
    if (document.querySelector(`[data-dlg="${name}"]`)) k.dialog = name;
  }
  // A link opens the window pinned: a hover is no state a link can hold.
  if (S.pin) k.detail = S.pin.row + "." + S.pin.what + (S.pin.slot ? "." + S.pin.slot : "");
  if (S.finished && !S.run) k.run = "done";
  if (S.colour !== "status") k.colour = S.colour;
  if (S.measure !== "disk") k.measure = S.measure;
  if (S.sort !== "name") k.sort = S.sort;
  return k;
}
const linkWarn = what => console.warn("compiler link: " + what);
function linkOpen(scr, keys) {
  if (scr !== "main") linkWarn("unknown screen " + scr);
  if (keys.mode !== undefined) { if (MODES[keys.mode]) S.mode = keys.mode; else linkWarn("mode=" + keys.mode); }
  if (keys.column !== undefined) S.column = keys.column === "1";
  if (keys.empty !== undefined) D.empty = keys.empty === "1";
  if (keys.nosave !== undefined) D.noSave = keys.nosave === "1";
  if (keys.dest !== undefined) { if (BADGES[keys.dest]) D.writable = keys.dest; else linkWarn("dest=" + keys.dest); }
  // dpfl=<state>: the last run's preflight found the installed list so.
  if (keys.dpfl !== undefined) {
    if (DPFL_CODES[keys.dpfl]) { D.dpfl = keys.dpfl; dpflFinding(); } else linkWarn("dpfl=" + keys.dpfl);
  }
  if (keys.edits === "1") { D.pesEdits = true; S.edits = sampleEdits(); }
  if (keys.dialog !== undefined) {
    if (keys.dialog === "upgrade-dpfl" && D.dpfl !== "official") upgradeDpfl();
    else if (keys.dialog === "pes-edits" && editsOf().length) bringEdits();
    else if (["pes-edits-changed", "pes-edits-changed-alone", "pes-edits-waiting"].includes(keys.dialog) && editsOf().length)
      bringEdits(null, null, keys.dialog.slice("pes-edits-".length));
    else if (keys.dialog === "pes-edits-compile" && S.edits.length) compile();
    else linkWarn("dialog=" + keys.dialog);
  }
  if (keys.detail !== undefined) {
    const [key, what, slot] = keys.detail.split(".");
    if (rowOf(key) && ["label", "player", "kit", "portraits"].includes(what)) S.pin = { row: key, what, slot };
    else linkWarn("detail=" + keys.detail);
  }
  // run=done: the finished run's colours, without the timer.
  if (keys.run === "done") {
    for (const r of S.rows) for (const cell of cellsOf(r)) {
      if (eligible(r) && (OUTCOME[cell.status] || cell.dropFile))
        cell.out = cell.dropFile ? "doneErr" : OUTCOME[cell.status];
    }
    S.last = "Compile finished in 00:42 · 1184 files written (612 MB)";
    S.finished = true;
    S.compiled = true;
    if (D.noSave) L.log.push(saveMissing());
  } else if (keys.run !== undefined) linkWarn("run=" + keys.run);
  const pick = (key, field, allowed) => {
    if (keys[key] === undefined) return;
    if (allowed.includes(keys[key])) S[field] = keys[key]; else linkWarn(`${key}=${keys[key]}`);
  };
  pick("colour", "colour", ["status", "sizes"]);
  pick("measure", "measure", ["disk", "vram"]);
  pick("sort", "sort", Object.keys(SORTS));
}

// The view's closeRequest hook (the title bar's Close, the shell's draft
// control): a compile in flight holds the window's close with a prompt
// (TC-GUI-23). Cancel and close cancels the run and lets the window go once
// the run has ended; Keep compiling leaves both as they were.
function closeRequest() {
  if (!S.run) return false;
  switchToTool("compiler");
  window_("A compile is running", null,
    [button("Cancel and close", () => { closeWindow(); cancelRun(); closeAppWindow(); render(); }),
     button("Keep compiling", closeWindow)], "close-during-run");
  return true;
}

registerTool({ id: "compiler", css: TEAM_COMPILER_CSS, draw: drawView,
  controls: draftControls, screen, linkKeys, linkOpen, onKey, closeRequest,
  // The screens scripts/drafts/draft_shots.py captures, as the links this view writes.
  shots: ["compiler/main", "compiler/main?detail=a.label", "compiler/main?detail=adv.player.11",
    "compiler/main?run=done", "compiler/main?nosave=1&run=done", "compiler/main?mode=sideload&column=1",
    "compiler/main?empty=1", "compiler/main?dest=running", "compiler/main?dest=elevation",
    "compiler/main?mode=sideload&dest=running",
    "compiler/main?colour=sizes", "compiler/main?detail=adv.player.05&colour=sizes&sort=player",
    "compiler/main?detail=a.label&colour=sizes&measure=vram",
    "compiler/main?detail=dbg.kit.K1", "compiler/main?detail=dbg.portraits",
    "compiler/main?detail=dbg.player.14", "compiler/main?detail=inv1.label",
    "compiler/main?detail=a.player.05", "compiler/main?detail=refs.label",
    "compiler/main?dpfl=outdated", "compiler/main?dpfl=outdated&dialog=upgrade-dpfl",
    "compiler/main?edits=1", "compiler/main?edits=1&dialog=pes-edits", "compiler/main?edits=1&dialog=pes-edits-compile"] });
})();
