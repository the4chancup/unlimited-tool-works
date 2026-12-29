// The Export upgrader's draft (plans/export_upgrader.md "GUI"), a view of the
// drafts' host page, index.html. A second draft, for the maintainer to refine:
// the view reads the old_exports folder beside the app and writes each upgraded
// export into exports, in one of two looks by how many old exports it finds.
// - Five or more: the Compiler's grid, three lines an export (each
//   player's face folder, and under it the boots and the gloves folder the save
//   has him wear), then the portraits, the kits and the team's files.
// - Four or fewer: each export as the explanatory page's map (docs/web/
//   upgrade_explained.html), a box per folder of the old export on the left, a
//   box per folder of the upgraded one on the right and a line from each to
//   where it goes, lighting up as the run writes it.
// Both draw the same cells: a click on either opens the cell's detail. A toggle
// picks either look whatever the count.
// The first draft (two drop targets, one input, the left-behind list; kept in
// git history) is replaced.
// Model-folder mode is removed (plans/export_upgrader.md "Model-folder mode").
// Marked "sample": wording and looks the plan does not fix. The rows are
// samples built to show every state, not recorded runs; team names are
// teams_list.txt's, /egg/ a real team the bundled list does not hold.
// Drawn only with what egui can draw (docs/plans/core/gui.md "Prototypes
// before implementation"). Widget mapping: the grid, its cells, the legend, the
// toolbar and the detail window are the Compiler's widgets (its draft's
// .tc- rules, one shared widget in the app); .eu-args = a Panel::top's row of
// a TextEdit, two buttons and a Checkbox; .eu-box = a rect the Painter fills
// and strokes with its text painted over it, Sense::click and hover; an
// .edge = a CubicBezierShape the Painter draws under the boxes; .eu-sq = a
// rect the Painter fills; <select> = a ComboBox.
// The wrapper keeps the view's names out of the host's scope; its body is left
// unindented, as in tools/save_editor.js.
// Names this script uses without declaring them (render, h, row, weak, strong,
// button, combo, cb, collapsing, dropZone, window_, closeWindow, closeAppWindow, publishNotice,
// selectable, shellPesVersion, switchToTool, toolActivity, mmss, EXE_FOLDER, appendLog,
// logPanel, named, registerTool, CATALOG, closeMenus, inWin) are the host's,
// index.html.
(() => {
"use strict";

const EXPORT_UPGRADER_CSS = `
  /* The arguments: one row under the title bar, a line under it. */
  .eu-args { display: flex; align-items: center; gap: 8px; padding: 4px 8px; }
  .eu-args .fld { flex: 1; min-width: 120px; }
  /* The exports path: cut before the look toggle when it is too long, then whole in its tooltip. */
  .eu-args { white-space: nowrap; }
  .eu-args > .mono { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  /* A larger window keeps the arguments and either look's legend at their default width,
     centred, as the Compiler's rule keeps the grid and the toolbar; the Files look's two columns
     share the extra width (plans/core/gui.md "A window larger than the default"). */
  .tc-view .eu-args, .tc-view .eu-flow-legend, .tc-view .tc-legend.top { width: 100%; box-sizing: border-box;
    max-width: calc(var(--calib-w) + 16px + var(--sbw, 0px)); margin-left: auto; margin-right: auto; }
  .eu-args .fld input { width: 100%; box-sizing: border-box; }
  .eu-args .fld.bad input { border-color: var(--error); color: var(--error); }
  .eu-look { display: inline-flex; gap: 2px; margin-left: 8px; }
  button.eu-next { background: var(--sel-bg); color: var(--sel-fg); }
  .eu-msg .row { flex-wrap: nowrap; }
  /* A line's name, between the team's label and the first line. */
  .eu-line { width: 44px; padding: 0 4px !important; color: #6e6e6e; }
  .eu-grid tr.space { height: 6px; }
  .eu-grid .tc-cell.id4 { font-size: 9px; }
  .eu-grid .tc-cell.word { font-size: 10px; }
  .eu-msg { padding: 0 6px !important; }
  /* The files look. Each export is a block: its two names, then its map.
     The two columns' labels are one row that stays at the top while the
     exports scroll under it (egui: a row drawn above the scroll area). */
  .eu-pairs { flex: 1; min-height: 0; overflow: auto; padding: 0 8px 8px; }
  .eu-export { margin-bottom: 20px; }
  .eu-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 6px; }
  .eu-head .side { width: 38%; min-width: 0; display: flex; align-items: center; gap: 8px; }
  .eu-head .path { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .eu-cols { display: flex; justify-content: space-between; position: sticky; top: 0; z-index: 2;
    background: var(--panel); padding: 8px 0 4px; }
  .eu-cols span { width: 38%; }
  .eu-flow { position: relative; --players: #3987e5; --boots: #d95926; --kits: #199e70;
    --plain: #8a8a8a; --out: #8c2a2a; }
  .eu-flow svg { position: absolute; left: 0; top: 0; width: 100%; height: 100%; }
  /* A line rests dim, lights once its destination is written, and is thick
     while it is being written. */
  .eu-flow .edge { fill: none; stroke-width: 1.5; opacity: 0.4; vector-effect: non-scaling-stroke; }
  .eu-flow .edge.players { stroke: var(--players); } .eu-flow .edge.boots { stroke: var(--boots); }
  .eu-flow .edge.kits { stroke: var(--kits); } .eu-flow .edge.plain { stroke: var(--plain); }
  .eu-flow .edge.out { stroke: var(--out); stroke-dasharray: 5 4; }
  .eu-flow .edge.info { stroke-dasharray: 6 5; }
  .eu-flow .edge.lit { opacity: 1; } .eu-flow .edge.busy { opacity: 1; stroke-width: 3; }
  /* A box: the panel's fill, a stroke, a stripe in its lines' colour. */
  .eu-box { position: absolute; width: 38%; height: 22px; box-sizing: border-box; display: flex;
    align-items: center; gap: 6px; padding: 0 6px 0 10px; background: var(--faint);
    border: 1px solid var(--stroke); border-radius: 2px; cursor: pointer; overflow: hidden;
    white-space: nowrap; }
  .eu-box.left { left: 0; } .eu-box.right { right: 0; }
  .eu-box::before { content: ""; position: absolute; left: 0; top: 0; bottom: 0; width: 4px;
    background: var(--plain); }
  .eu-box.players::before { background: var(--players); } .eu-box.boots::before { background: var(--boots); }
  .eu-box.kits::before { background: var(--kits); }
  .eu-box.out::before { background: var(--out); }
  .eu-box.out { border-style: dashed; }
  .eu-box .text { overflow: hidden; text-overflow: ellipsis; }
  .eu-box .sub { color: #6e6e6e; overflow: hidden; text-overflow: ellipsis; flex: 1; text-align: right; }
  /* A destination not written yet is weak; written, it takes the text colour. */
  .eu-box.right .text { color: #6e6e6e; } .eu-box.right.lit .text { color: var(--text); }
  .eu-box.busy { border-color: var(--strong); } .eu-box.busy .text { font-weight: 700; color: var(--strong); }
  .eu-box:hover { border-color: var(--sel-fg); }
  .eu-box.hl { outline: 2px solid var(--sel-fg); }
  .eu-flow.focus .eu-box:not(.on), .eu-flow.focus .edge:not(.on) { opacity: 0.15; }
  .eu-flow.focus .edge.on { opacity: 1; stroke-width: 2.5; }
  .eu-flow-legend { display: flex; gap: 16px; padding: 4px 8px; }
  .eu-flow-legend .k { display: inline-flex; align-items: center; gap: 4px; }
  .eu-ln { display: inline-block; width: 22px; height: 0; border-top: 2px solid #8a8a8a; }
  .eu-ln.players { border-color: #3987e5; } .eu-ln.boots { border-color: #d95926; }
  .eu-ln.kits { border-color: #199e70; } .eu-ln.out { border-color: #8c2a2a; border-top-style: dashed; }
  .eu-ln.info { border-top-style: dashed; }
  .eu-sq { display: inline-block; width: 14px; height: 14px; border-radius: 2px;
    box-sizing: border-box; vertical-align: middle; position: relative; }
  .eu-sq.blocked { background: transparent !important; border: 1px dashed #8c2a2a; }
  .eu-sq.ol::after { content: ""; position: absolute; inset: 0; border-radius: 2px;
    box-shadow: inset 0 0 0 3px var(--ol); }
  /* At first the Compiler's place: 8 points inside the window's right edge, just under the title row. */
  .eu-detail { right: 8px; top: 98px; }
  .eu-detail .path { margin: 2px 0; white-space: normal; word-break: break-all; }
`;

// ---- Cell states: the Compiler's colours, the upgrader's words ----
const WARN = "#d29922", ERR = "#f85149";
const COLOURS = { unchecked: "#0a0a0a", checking: "#dcdcdc", fullOk: "#800080",
  done: "#008000", doneWarn: WARN, doneErr: ERR };
const OUTLINES = { warning: WARN, error: ERR };
// sample: the states' names.
const STATE_NAMES = { unchecked: "Not read yet", checking: "Reading", fullOk: "Ready",
  warning: "Warning", error: "Error", done: "Upgraded", doneWarn: "Upgraded with warnings",
  doneErr: "Not written", blocked: "Not written" };
const OUTCOME = { fullOk: "done", warning: "doneWarn" };
function labelColour(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(hex.slice(i, i + 2), 16));
  // 125, not the usual 140: the error red (#f85149) weighs 130 and takes the
  // dark grey, light text on it reading poorly; no other state colour lies between.
  return 0.299 * r + 0.587 * g + 0.114 * b > 125 ? "#1b1b1b" : "#dcdcdc";
}

// ---- Sample exports ----
// A cell: its status, the codes of its findings (the Export upgrader's catalog
// rows), the old paths it is read from and the path it is written to.
const pad = n => String(n).padStart(2, "0");
const KIT_SLOTS = ["GK", "K1", "K2", "K3", "K4", "K5", "K6", "K7", "K8", "K9"];
const SLOTS = 23;
const cell = (src, dst, more = {}) => ({ status: "fullOk", codes: [], src: [].concat(src), dst, ...more });
const mark = (c, status, code, note) => Object.assign(c, { status, codes: code ? [code] : [], note });

// What follows the path of a face folder with no file in it, and of a texture every kit shares.
const EMPTY = ": empty", SHARED = ": shared";
// An old export, as the upgrader reads it. `items` are its boots and gloves
// folders, each with the players the save has wearing it: one wearer and the
// folder moves into his own, two or more and it stays shared with a link in
// each. A fourth entry, `kept`, keeps one wearer's folder shared too, as a
// pre-Fox export or a file clash does. `left` is what the upgrade leaves out,
// a Warning each. `emptyFaces` are the players whose face folder is empty,
// which leaves a player with a full-body model no placeholder face.
function oldExport(key, name, o = {}) {
  const count = o.players || SLOTS;
  const player = n => `${pad(n)} - Player ${pad(n)}`;
  const old = o.old || `${key} Aesthetics Export VGL26`;
  // Full or Midcup, as the upgrade takes it from the name: a second word that is one of them holds
  // it (`held`), "midcup" or "additions" anywhere makes it Midcup, and any other name is Full.
  const [held] = (old.split(" ")[1] || "").match(/^(Full|Midcup)$/) || [];
  const [hint] = old.match(/midcup|additions/i) || [];
  const x = { key, name, old, archive: !!o.archive, held: !!held, hint, tag: held || (hint ? "Midcup" : "Full"),
    label: { status: "fullOk", codes: [] }, special: o.special || null,
    faces: {}, boots: {}, gloves: {}, kits: {}, files: {}, left: o.left || [], shared: [] };
  for (let n = 1; n <= count; n++)
    x.faces[n] = cell(`Faces/XXX${pad(n)} - Player ${pad(n)}${(o.emptyFaces || []).includes(n) ? EMPTY : ""}`,
      `Players/${player(n)}`);
  for (const [kind, folder, list] of [["boots", "Boots", o.boots || []], ["gloves", "Gloves", o.gloves || []]])
    for (const [id, title, wearers, kept, paired] of list) {
      const src = `${folder}/${kind[0] === "b" ? "k" : "g"}${id} - ${title}`;
      const own = wearers.length === 1 && !kept;
      if (!own) x.shared.push({ kind, id, title, wearers,
        cell: cell(src, `${folder}/${title}`, { id, title, wearers }) });
      for (const n of wearers)
        x[kind][n] = cell(src, own ? `Players/${player(n)}` : `Players/${player(n)}/${title}.${kind}`,
          { id, title, wearers, link: !own, paired });
    }
  for (const [slot, a, b] of o.kits || [["GK", "#202020", "#f0f0f0"], ["K1", "#c02020", "#f0f0f0"], ["K2", "#f0f0f0", "#2040a0"]]) {
    const stem = slot === "GK" ? "g1" : "p" + slot[1];
    const n = +slot[1] || 1, nth = n + (n === 1 ? "st" : n === 2 ? "nd" : n === 3 ? "rd" : "th");
    // A back texture that is the same file for every kit is written once, for all of them. `noFront`
    // are the kits with no other texture.
    const back = o.sameBack ? [`Kit Textures/u0XXX${stem}_back.dds${SHARED}`] : [];
    const front = (o.noFront || []).includes(slot) ? [] : [`Kit Textures/u0XXX${stem}.dds`];
    x.kits[slot] = cell([`Kit Configs/XXX_DEF_${slot === "GK" ? "GK" : ""}${nth}_realUni.bin`,
      ...front, ...back, `${key} Note.txt: the kit's colors`],
      `Kits/${stem}` + (o.sameBack ? ", Kits/all" : ""), { swatch: [a, b] });
  }
  x.portraits = cell("Portraits/player_XXXNN.dds", "Portraits/NN.dds", { count: o.portraits ?? count });
  x.files.Note = cell(`${key} Note.txt`, "colors.txt, notes.txt");
  x.files.Logo = cell("Logo/emblem_XXX_r_ll.png", "logo.png");
  x.files.Common = cell("Common", "Common");
  if (o.collars !== false) x.files.Collar = cell("Collars", "Collars");
  return x;
}
// An old referee export: a list that gives each of the game's 35 referee
// slots a folder, the folders, the marker texture and the Common folder. It
// has no save, no tag, no portraits and no kits. A folder several slots name
// is one folder, and each of its slots has a cell.
const REFEREES = ["arbiter", "whistle", "offside", "linesman", "advantage"];
function refereeExport() {
  const x = { key: "refs", name: "/refs/", old: "refs Autumn26", archive: false, refs: true, tag: null, special: null,
    label: { status: "fullOk", codes: [] }, faces: {}, boots: {}, gloves: {}, kits: {}, portraits: null, shared: [],
    files: { List: cell("refs.txt", "players.txt"), Marker: cell("ref_marker.dds", "ref_marker.dds"),
      Common: cell("Common", "Common") },
    left: [["refs Note.txt", "a file the old compiler did not use"]] };
  for (let n = 1; n <= 35; n++) {
    const folder = `Players/${REFEREES[(n - 1) % REFEREES.length]}`;
    x.faces[n] = cell(folder, folder);
  }
  return x;
}
// The slots whose cell is read from the same folder as slot `n`'s.
const slotsOf = (x, n) => Object.keys(x.faces).filter(m => x.faces[m].src[0] === x.faces[n].src[0]);
const everyCell = x => [...Object.values(x.faces), ...Object.values(x.boots), ...Object.values(x.gloves),
  ...x.shared.map(s => s.cell), ...Object.values(x.kits), x.portraits, ...Object.values(x.files)].filter(Boolean);

const EGG_BOOTS = [["0915", "Crocs", [5]], ["0916", "Sandals", [7, 9]], ["0917", "Clogs", [11], true],
  ["0918", "Skates", [14]], ["0920", "Wellies", [2, 3, 4]]];
const EGG_GLOVES = [["2635", "Mitts", [1]], ["2636", "Oven", [12, 23]]];
function sampleExports() {
  const egg = oldExport("EGG", "/egg/", { boots: EGG_BOOTS, gloves: EGG_GLOVES, emptyFaces: [14],
    left: [["Boots/k0919 - Spare", "no player of the save wears boots 0919"],
      ["Faces/XXX05 - Snuffy old", "a second face folder for player 05"],
      ["Other/readme.txt", "a file the old compiler did not use"]] });
  mark(egg.faces[9], "warning", "roster_slot_empty", "The save's roster has no player on slot 09: the folder gets no settings.toml");
  const co = oldExport("co", "/co/", { old: "co Spring.zip", archive: true,
    boots: [["1265", "Studs", [10]]], gloves: [["2985", "Latex", [1]]], collars: false,
    kits: [["GK", "#30a050", "#101010"], ["K1", "#f0f0f0", "#c02020"]], sameBack: true, noFront: ["K1"] });
  const at = oldExport("@", "/@/", { old: "@  Aesthetics Export VGL26", special: "noTeam" });
  const a = oldExport("a", "/a/", { boots: [["0140", "Geta", [8, 9]]], players: 11, old: "a additions VGL26" });
  mark(a.files.Note, "error", "unmigrated_content", "Line 14, \"Kit 2 colours: #GG0000\", does not read as colors");
  const an = oldExport("an", "/an/", { boots: [["0240", "Paws", [3], false, true]] });
  for (const [n, c] of Object.entries(an.faces)) c.status = n <= 9 ? "fullOk" : n <= 16 ? "checking" : "unchecked";
  for (const c of everyCell(an)) if (!Object.values(an.faces).includes(c)) c.status = "unchecked";
  an.label.status = "checking";
  const b = oldExport("b", "/b/", { old: "b Full Aesthetics Export Autumn26", special: "newFormat" });
  const adv = oldExport("adv", "/adv/", { old: "adv Midcup Aesthetics Export VGL26", gloves: [["0740", "Gauntlets", [1]]] });
  adv.kits.K2.src.shift();
  mark(adv.kits.K2, "warning", "kit_without_config", "The Note gives this kit and Kit Configs holds no config for it: a placeholder the compiler fills");
  const biz = oldExport("biz", "/biz/", { boots: [["0890", "Loafers", [9, 10, 11]]], special: "exists" });
  const more = ["3", "aco", "bant", "d", "diy"].map((key, i) => oldExport(key, `/${key}/`, {
    boots: i % 2 ? [[`${pad(i)}40`, "Boots " + key, [4 + i]]] : [],
    gloves: i === 2 ? [[`${pad(i)}90`, "Gloves " + key, [1]]] : [] }));
  mark(more[3].portraits, "error", "portrait_conflict", "Portraits/player_XXX04.dds and the face folder's own portrait differ");
  // The archive that /diy/'s folder was extracted from, left beside it.
  const zip = oldExport("diyzip", "/diy/", { old: more[4].old + ".zip", archive: true, special: "twin" });
  zip.twin = more[4];
  return { many: [more[0], a, more[1], adv, an, at, b, more[2], biz, co, more[3], more[4], zip, egg, refereeExport()], few: [egg, co, at, refereeExport()], none: [] };
}

// ---- State ----
// D: the draft controls. S: the view's own state. L: the log panel's.
const D = { size: "many" };
const SETS = sampleExports();
// `view`: the look the member picked with the toggle, or null while the count
// of exports chooses (the grid from five on).
// The detail window's cells (`pin`, `hover`, `muted`, `under`), each
// { key, what, slot }: the Compiler's rules, gui.md there.
const S = { view: null, loose: false, savefile: "", savefileEdited: false, highlight: null,
  pin: null, hover: null, muted: null, under: null, pinBefore: null, copied: null, logStartSet: false,
  detailPos: JSON.parse(localStorage.getItem("drafts.eu.detail_pos") || "null"),
  run: null, last: null, finished: false, logScroll: 0, copying: [],
  legendShut: localStorage.getItem("drafts.eu.legend_shut") === "1" };
const L = { log: [], logHeight: 160, logCollapsed: false, logFilter: "all", logStick: true, logNew: 0 };
const rows = () => SETS[D.size];
const DOCS = "C:\\Users\\you\\Documents\\KONAMI";
const savefile = () => S.savefileEdited ? S.savefile
  : savePath(DOCS, shellPesVersion(), "76561198012345678");
const catalog = code => CATALOG["export-upgrader"].find(r => r.code === code);
const severity = code => (catalog(code) || {}).severity || "Error";
const messageOf = code => (catalog(code) ? catalog(code).when.replaceAll("`", "") : code);

// What keeps an export from being read at all, by its `special`. sample wording.
const BLOCKS = {
  noTeam: x => `The save holds no team named ${x.name}`,
  newFormat: () => "The export is already in the UTW format.",
  exists: x => `exports/${outName(x)} already exists`,
  twin: x => `Skipped: ${x.twin.old} upgrades to the same folder` };
// A team missing from the save needs no save under loose, and the other tag's folder has another name.
// sample: the folder already in exports is the Full one.
const passes = x => (x.special === "noTeam" && S.loose) || (x.special === "exists" && x.tag !== "Full")
  || (x.special === "twin" && x.tag !== x.twin.tag);
// The rows whose message the other tag resolves, which keep the combo beside it.
const keepsTag = x => x.special === "exists" || x.special === "twin";
const blocked = x => x.special && !passes(x) ? BLOCKS[x.special](x) : null;
const hasError = x => everyCell(x).some(c => c.status === "error");
const eligible = x => !blocked(x) && !hasError(x) && !x.reading && !everyCell(x).some(c => ["unchecked", "checking"].includes(c.status));
const outName = x => {
  const old = x.old.replace(/\.(zip|7z)$/, "");
  const [team, ...rest] = old.split(" ").filter(Boolean);
  const name = [team, x.held ? null : x.tag, ...rest].filter(Boolean).join(" ");
  return name === old ? name + " upgraded" : name;
};
// What a cell shows: not written while its export cannot be (an error cell
// keeps its outline, so the eye finds what to fix), else the run's outcome,
// else what the reading found.
const shown = (x, c) => x.reading ? "checking" : c === x.label ? labelOut(x) || c.status
  : blocked(x) || x.failed ? (c.status === "error" ? "error" : "blocked") : c.out || c.status;
function labelOut(x) {
  if (blocked(x)) return "error";
  if (x.failed) return "doneErr";
  const cells = everyCell(x);
  if (!cells.some(c => c.out) || cells.some(c => c.busy || !c.out)) return hasError(x) ? "error" : null;
  return cells.some(c => c.out === "doneWarn") || x.left.length ? "doneWarn" : "done";
}
function look(x, c) {
  const state = shown(x, c);
  const fill = OUTLINES[state] ? COLOURS.fullOk : COLOURS[state] || COLOURS.unchecked;
  return { state, fill, text: labelColour(fill), outline: OUTLINES[state] || null };
}
const lookStyle = l => `background:${l.fill}; color:${l.text}` + (l.outline ? `; --ol:${l.outline}` : "");
const scopeOf = (x, what, slot) => `${x.name} ${what}${slot ? " " + slot : ""}`;
// A cell being written moves: the Compiler's light bar sweeps its bottom
// edge, phased from the cell's own start (team_compiler.js, the same names).
const busyPhase = (c, periodMs) => ((performance.now() - c.busyAt) % periodMs) / periodMs;
const sweepEl = c => h("span", { class: "tc-sweep",
  style: `left:${(-40 + 140 * busyPhase(c, 900)).toFixed(1)}%` });

// ---- The detail window's cell: hover opens it, a click pins it ----
// The Compiler's machinery (team_compiler.js, the same names), one shared
// widget in egui: a cell is { key, what, slot }, slot absent for the label,
// the portraits, the IDs and the left-out count.
const HOVER_DELAY = 150, TOOLTIP_GRACE = 200;
const cellAt = (key, what, slot) => ({ key, what, slot: slot || undefined });
const sameCell = (a, b) => !!a && !!b && a.key === b.key && a.what === b.what && a.slot === b.slot;
const pinEl = at => sameCell(S.pin, at) ? h("span", { class: "tc-pin" }, "📌") : null;
let hoverTimer = null, hoverEndedAt = -Infinity;
function hoverEnter(at) {
  S.under = at;
  if (S.pin || sameCell(S.muted, at)) return;
  clearTimeout(hoverTimer);
  const show = () => { S.hover = at; redrawDetail(); };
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
function cellClick(e, at) {
  if (e.detail > 1) return;
  S.pinBefore = S.pin;
  S.muted = sameCell(S.pin, at) ? at : null;
  S.pin = S.muted ? null : at;
  S.hover = null;
  render();
}
function cellDoubleClick(x, at) {
  S.pin = S.pinBefore;
  S.hover = null;
  render();
  const path = oldPath(x, at);
  if (path) openOld(path);
}
const detailEvents = (x, at) => ({
  onmouseenter: () => hoverEnter(at), onmouseleave: hoverLeave,
  onclick: e => cellClick(e, at), ondblclick: () => cellDoubleClick(x, at) });
// A click on the grid's or the files' empty space unpins.
function emptyClick(e) {
  if (!S.pin || e.target.closest(".tc-cell, .tc-name, .eu-box, button, input, select")) return;
  S.pin = null;
  render();
}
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
// What a double-click opens: the old path the cell is read from first (a
// file's folder, the file selected), the export's own folder for its label;
// an archive's folder with the archive selected. The left-out count stands
// for no one path.
function oldPath(x, at) {
  if (at.what === "left") return null;
  if (x.archive || at.what === "label") return x.old;
  if (at.what === "portraits") return `${x.old}\\Portraits`;
  const c = cellOfAt(x, at);
  return c ? `${x.old}\\${c.src[0].replace(EMPTY, "").replaceAll("/", "\\")}` : null;
}
const openOld = path => window_("Open folder",
  h("p", {}, "The file manager opens here, on ", h("span", { class: "mono" }, `${EXE_FOLDER}\\old_exports\\${path}`), "."),
  button("Close", closeWindow), "open-folder");
function cellOfAt(x, at) {
  const w = at.what;
  return w === "label" ? x.label : w === "face" || w === "referee" ? x.faces[+at.slot]
    : w === "boots" || w === "gloves" ? x[w][+at.slot]
    : w === "kit" ? x.kits[at.slot] : w === "file" ? x.files[at.slot]
    : w === "portraits" ? x.portraits : w === "left" ? leftCell(x) : null;
}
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
    if (S.detailPos) localStorage.setItem("drafts.eu.detail_pos", JSON.stringify(S.detailPos));
  };
  document.addEventListener("mousemove", move);
  document.addEventListener("mouseup", up);
  e.preventDefault();
}
// An export's log lines as the log shows them; "Copied" for a moment.
function copyMessages(x) {
  lastCopied = L.log.filter(l => l.at && l.at.key === x.key).map(l => l.text).join("\n");
  navigator.clipboard?.writeText(lastCopied)?.catch(() => {});
  S.copied = x.key;
  redrawDetail();
  setTimeout(() => { S.copied = null; redrawDetail(); }, 1500);
}

// ---- The grid (five exports or more) ----
function cellEl(x, c, text, what, slot, cls = "") {
  const l = look(x, c), scope = scopeOf(x, what, slot), at = cellAt(x.key, what, slot);
  const swatch = c.swatch && !["unchecked", "checking", "blocked"].includes(l.state);
  return [h("div", { class: `tc-cell ${cls}` + (c.busy ? " busy" : "") + (l.state === "blocked" ? " blocked" : "")
      + (l.outline ? " ol" : "") + (swatch ? " kit" : "") + (S.highlight === scope ? " hl" : ""),
    style: lookStyle(l), "data-scope": scope, ...detailEvents(x, at) },
    text,
    c.busy ? sweepEl(c) : null,
    swatch ? h("span", { class: "tc-sw", style: `background:linear-gradient(90deg, ${c.swatch[0]} 50%, ${c.swatch[1]} 50%)` }) : null),
    pinEl(at)];
}
const vline = () => h("td", { class: "tc-line" }, h("div", {}));
const gap = () => h("td", { class: "tc-gap" }, h("div", {}));
const slot = (kid, wide) => h("td", { class: "tc-slot" + (wide ? " wide" : "") }, kid || null);
// A wide cell over two kit columns.
const wideOver = kid => h("td", { colspan: "2" }, h("div", { class: "tc-slot wide" }, kid || null));
const RIGHT = 3 + KIT_SLOTS.length;

function labelCell(x, span) {
  const l = look(x, x.label);
  const at = cellAt(x.key, "label");
  return h("td", { class: "tc-name mono" + (l.outline ? " ol" : "") + (S.highlight === x.name ? " hl" : ""),
    rowspan: String(span), style: lookStyle(l) + "; position:relative", "data-scope": x.name,
    ...detailEvents(x, at) }, x.name, pinEl(at));
}
// The row's own choice, right of the last line: Full or Midcup, prefilled from
// the old name. sample: a combo; the first draft had a pair of buttons.
const tagCell = (x, span) => h("td", { class: "tc-acts act", rowspan: String(span) }, tagCombo(x, ["Full", "Midcup"]));
// Greyed when the old name holds the choice, while its export is read and during a run.
function tagCombo(x, [full, midcup]) {
  const busy = x.reading || x.label.status === "checking" || S.run;
  const title = x.held ? `The old name already says ${x.tag}. To change it, rename the old export.`
    : busy ? "Available once the read or the upgrade ends"
    : "Full is everything the team has. Midcup only adds to what is installed.\n"
      + (x.hint ? `The old name says "${x.hint}", so it starts as Midcup.` : "The old name does not say Midcup or Additions, so it starts as Full.");
  return combo([["Full", full], ["Midcup", midcup]], x.tag, v => pickTag(x, v), { title, disabled: x.held || !!busy });
}
// The choice decides kits and settings too, not the name alone, so its export is read again, by
// itself. As any read's, its end takes the last run's outcomes off the view.
// sample: how long the read takes.
function pickTag(x, tag) {
  x.tag = tag; x.reading = true;
  setTimeout(() => {
    x.reading = false; clearOutcomes(); S.finished = false; S.last = null; render();
  }, 900);
}
function clearOutcomes() {
  for (const x of rows()) { delete x.failed; for (const c of everyCell(x)) { delete c.out; delete c.busy; } }
}
function rowAct(x) {
  if (x.special === "newFormat")
    return button("Move to exports", () => { SETS[D.size] = rows().filter(o => o !== x); render(); },
      { title: "It needs no upgrade: the Compiler reads it as it is" });
  // A team the save lacks: another save resolves it, so the save's own
  // Browse… is repeated where the eye already is.
  if (x.special === "noTeam") return browseButton();
  if (x.special === "exists")
    return button("Open the existing folder", () => window_("Open folder",
      h("p", {}, "The file manager opens here, on ", h("span", { class: "mono" }, `${EXE_FOLDER}\\exports\\${outName(x)}`), "."),
      button("Close", closeWindow), "open-folder"));
  return null;
}
function gridRows(x) {
  const why = blocked(x);
  if (why)
    return [h("tr", {}, labelCell(x, 1), h("td", { class: "eu-line" }), vline(),
      h("td", { class: "eu-msg", colspan: String(SLOTS + RIGHT) },
        row(h("span", { style: `color:${ERR}` }, why), rowAct(x))), vline(),
      keepsTag(x) ? tagCell(x, 1) : h("td", {})),
      h("tr", { class: "space" })];
  const line = (name, kids) => [h("td", { class: "eu-line" }, name), vline(), ...kids, vline()];
  const item = kind => n => slot(x[kind][n]
    ? cellEl(x, x[kind][n], x[kind][n].id, kind, pad(n), "id4") : null);
  const each = fn => Array.from({ length: SLOTS }, (_, i) => fn(i + 1));
  const blank = n => Array.from({ length: n }, () => slot());
  const file = name => wideOver(x.files[name] ? cellEl(x, x.files[name], name, "file", name, "wide word") : null);
  // What the upgrade leaves out: one cell with the count, its list a click away.
  const out = slot(x.left.length ? cellEl(x, leftCell(x), `${x.left.length} out`, "left", "", "wide word") : null, true);
  if (x.refs) {
    const referee = n => slot(x.faces[n] ? cellEl(x, x.faces[n], pad(n), "referee", pad(n)) : null);
    return [
      h("tr", {}, labelCell(x, 2), ...line("Refs", [...each(referee), gap(),
        slot(cellEl(x, x.files.List, "List", "file", "List", "wide word"), true), gap(),
        file("Marker"), file("Common"), ...blank(KIT_SLOTS.length - 4)]), h("td", { rowspan: "2" })),
      h("tr", {}, ...line("", [...each(n => referee(SLOTS + n)), gap(), out, gap(), ...blank(KIT_SLOTS.length)])),
      h("tr", { class: "space" })];
  }
  const po = x.portraits;
  return [
    h("tr", {}, labelCell(x, 3), ...line("Face", [
      ...each(n => slot(x.faces[n] ? cellEl(x, x.faces[n], pad(n), "face", pad(n)) : null)), gap(),
      slot(cellEl(x, po, `${po.count}/${Object.keys(x.faces).length}`, "portraits", "", "wide"), true), gap(),
      ...KIT_SLOTS.map(k => slot(x.kits[k] ? cellEl(x, x.kits[k], k, "kit", k) : null))]), tagCell(x, 3)),
    h("tr", {}, ...line("Boots", [...each(item("boots")), gap(),
      slot(cellEl(x, x.files.Note, "Note", "file", "Note", "wide word"), true), gap(),
      file("Logo"), file("Common"), file("Collar"), ...blank(KIT_SLOTS.length - 6)])),
    h("tr", {}, ...line("Gloves", [...each(item("gloves")), gap(), out, gap(), ...blank(KIT_SLOTS.length)])),
    h("tr", { class: "space" })];
}
// The left-out entries as one cell: a Warning that drops nothing a player wore.
const leftCell = x => x.leftCell || (x.leftCell = { status: "warning", codes: ["leftover_dropped"],
  src: x.left.map(([path]) => path), dst: "not carried: listed here and in the log" });
function grid() {
  const th = (text, props = {}) => h("th", props, text);
  return h("table", { class: "tc-grid eu-grid", "data-panel": "grid" },
    h("tr", { class: "head" }, th("Team"), th(""), vline(), th("Players", { colspan: String(SLOTS) }), gap(),
      th(h("div", {}, "Portraits"), { class: "mid" }), gap(), th("Kits", { colspan: String(KIT_SLOTS.length) }),
      vline(), th("Export type")),
    rows().flatMap(gridRows),
    h("tr", { class: "fill" }, h("td", { colspan: "2" }), vline(), h("td", { colspan: String(SLOTS + RIGHT) }), vline()));
}

// The legend: the compiler's, with this tool's states.
const LEGEND = [["unchecked", "checking"], ["warning", "error"], ["fullOk", "done"], ["doneWarn", "blocked"]];
const sq = (state, cls = "tc-cell") => {
  const fill = OUTLINES[state] ? COLOURS.fullOk : COLOURS[state] || "transparent";
  return h("span", { class: cls + (state === "blocked" ? " blocked" : "") + (OUTLINES[state] ? " ol" : ""),
    style: `background:${fill}` + (OUTLINES[state] ? `; --ol:${OUTLINES[state]}` : "") });
};
function legend() {
  const toggle = () => { S.legendShut = !S.legendShut;
    localStorage.setItem("drafts.eu.legend_shut", S.legendShut ? "1" : "0"); render(); };
  const title = h("span", { class: "both name", style: "cursor:pointer", onclick: toggle,
    title: S.legendShut ? "Show the legend" : "Hide the legend" },
    button(S.legendShut ? "▸" : "▾", null, { frame0: true }), "Legend");
  if (S.legendShut) return h("div", { class: "tc-legend shut top weak", "data-panel": "legend" }, title);
  return h("div", { class: "tc-legend top weak", "data-panel": "legend" }, title,
    LEGEND.flatMap(col => col.map(k => h("span", { class: "k" }, sq(k), STATE_NAMES[k]))));
}

// ---- The files look (four exports or fewer): boxes and lines ----
// The explanatory page's map, drawn for the export at hand: a box per folder
// or file of the old export on the left, a box per folder or file of the
// upgraded one on the right, and a line from each box to where it goes, in
// the colour of what it carries. A box under the pointer keeps its own lines
// and dims the rest. During a run a destination and its lines light up as it
// is written.
const BOX_H = 22, BOX_GAP = 3, SEC_GAP = 12;
// One export's boxes and lines. A node: its side, text, kind (the line's
// colour), the cells it stands for (its state), and what a click opens.
function flowOf(x) {
  const L = [], R = [], edges = [];
  const node = (side, id, text, kind, cells, open, more = {}) => {
    const n = { id: `${x.key}:${side === L ? "L" : "R"}:${id}`, text, kind, cells, open, ...more };
    side.push(n);
    return n;
  };
  const edge = (from, to, kind, info) => edges.push({ a: from, b: to, kind, info });
  const gapAfter = side => { if (side.length) side[side.length - 1].gap = true; };
  const file = name => { if (x.files[name])
    edge(node(L, name, x.files[name].src[0], "plain", [x.files[name]], { what: "file", slot: name }),
      node(R, name, x.files[name].dst, "plain", [x.files[name]], { what: "file", slot: name }), "plain"); };
  // What is left out: dashed boxes, to one dashed box.
  const leftOut = () => {
    if (!x.left.length) return;
    gapAfter(L); gapAfter(R);
    const out = node(R, "left", "Not carried", "out", [leftCell(x)], { what: "left", slot: "" }, { sub: "left out, listed in the log" });
    for (const [path] of x.left) edge(node(L, "x" + path, path, "out", [leftCell(x)], { what: "left", slot: "" }), out, "out");
  };
  // Each box under the last, a section's end leaving more room.
  const placed = () => {
    for (const side of [L, R]) { let y = 0; for (const n of side) { n.y = y; y += BOX_H + BOX_GAP + (n.gap ? SEC_GAP : 0); } side.height = y; }
    return { L, R, edges, height: Math.max(L.height, R.height) };
  };
  if (x.refs) {
    for (const n of Object.keys(x.faces)) {
      const slots = slotsOf(x, n), cells = slots.map(m => x.faces[m]), at = { what: "referee", slot: pad(n) };
      if (slots[0] === n) edge(node(L, "r" + n, cells[0].src[0], "players", cells, at),
        node(R, "r" + n, cells[0].dst, "players", cells, at, { sub: (slots.length > 1 ? "slots " : "slot ") + slots.map(pad).join(", ") }), "players");
    }
    gapAfter(L); gapAfter(R);
    for (const name of ["List", "Marker", "Common"]) file(name);
    leftOut();
    return placed();
  }
  // The players: a face folder each, to his own folder. An empty one gives him no face, so
  // its line is information.
  const P = {};
  for (const [n, face] of Object.entries(x.faces)) {
    const own = ["boots", "gloves"].map(k => x[k][n]).filter(Boolean);
    const links = own.filter(c => c.link).map(c => `${c.title}.${c.dst.split(".").pop()}`);
    const moved = own.filter(c => !c.link).map(c => (x.boots[n] === c ? "boots" : "gloves"));
    const path = face.src[0].replace(EMPTY, ""), empty = path !== face.src[0];
    P[n] = node(R, "p" + n, face.dst, "players", [face, ...own], { what: "face", slot: pad(n) },
      { sub: [...(empty ? [] : ["face"]), ...moved, ...links].join(", ") });
    edge(node(L, "f" + n, path, "players", [face], { what: "face", slot: pad(n) }, { sub: empty ? "empty" : "" }),
      P[n], "players", empty);
  }
  gapAfter(L); gapAfter(R);
  // The boots and gloves folders: to each wearer, to the shared folder when
  // two or more wear them.
  const items = {};
  for (const kind of ["boots", "gloves"])
    for (const [n, c] of Object.entries(x[kind])) {
      const key = c.src[0];
      if (!items[key]) items[key] = node(L, key, key, "boots", [], { what: kind, slot: pad(n) });
      items[key].cells.push(c);
      edge(items[key], P[n], "boots");
    }
  for (const s of x.shared) {
    items[s.cell.src[0]].cells.push(s.cell);
    edge(items[s.cell.src[0]], node(R, "s" + s.id, s.cell.dst, "boots", [s.cell],
      { what: s.kind, slot: pad(s.wearers[0]) }, { sub: "worn by " + s.wearers.map(pad).join(", ") }), "boots");
  }
  gapAfter(L); gapAfter(R);
  // The kits: configs, textures and the Note's colours, into a folder a kit,
  // and the textures every kit shares into one more.
  const kitCells = Object.values(x.kits), anyKit = { what: "kit", slot: Object.keys(x.kits)[0] };
  const filesIn = (c, folder) => c.src.filter(path => path.startsWith(folder));
  const input = (id, folder) => node(L, id, folder, "kits", kitCells.filter(c => filesIn(c, folder).length), anyKit);
  const configs = input("kc", "Kit Configs/"), textures = input("kt", "Kit Textures/");
  const note = node(L, "note", x.files.Note.src[0], "plain", [x.files.Note], { what: "file", slot: "Note" });
  for (const [k, c] of Object.entries(x.kits)) {
    const kitBox = node(R, "k" + k, c.dst.split(", ")[0], "kits", [c], { what: "kit", slot: k }, { sub: k });
    if (filesIn(c, "Kit Configs/").length) edge(configs, kitBox, "kits");
    // A kit whose textures are all shared has none of its own to be carried there.
    if (filesIn(c, "Kit Textures/").some(path => !path.endsWith(SHARED))) edge(textures, kitBox, "kits");
    edge(note, kitBox, "plain", true);
  }
  const shared = kitCells[0].dst.split(", ")[1];
  if (shared) edge(textures, node(R, "all", shared, "kits", kitCells, anyKit, { sub: "textures every kit shares" }), "kits");
  gapAfter(R);
  edge(note, node(R, "colors", x.files.Note.dst, "plain", [x.files.Note], { what: "file", slot: "Note" }), "plain");
  edge(node(L, "po", "Portraits/", "plain", [x.portraits], { what: "portraits", slot: "" }),
    node(R, "po", "Portraits/", "plain", [x.portraits], { what: "portraits", slot: "" }), "plain");
  for (const name of ["Logo", "Common", "Collar"]) file(name);
  leftOut();
  return placed();
}
// A box's state: the worst of its cells' while any is unread or wrong, the
// run's once every one of them is through it. An Error comes before Not
// written, so the box to fix keeps its red outline.
function nodeState(x, n) {
  const states = n.cells.map(c => shown(x, c));
  for (const s of ["error", "blocked", "unchecked", "checking"]) if (states.includes(s)) return s;
  if (n.cells.some(c => c.busy)) return "busy";
  if (states.every(s => s === "done" || s === "doneWarn")) return states.includes("doneWarn") ? "doneWarn" : "done";
  return states.includes("warning") ? "warning" : "fullOk";
}
// The cell a box acts for: the first one in the box's state, so a red box opens on what is wrong.
function boxAt(x, n) {
  const state = nodeState(x, n);
  const c = n.cells.find(c => shown(x, c) === state) || n.cells[0];
  for (const [cells, what] of [[x.faces, x.refs ? "referee" : "face"], [x.boots, "boots"], [x.gloves, "gloves"],
    [x.kits, "kit"], [x.files, "file"]])
    for (const [slot, cell] of Object.entries(cells || {}))
      if (cell === c) return { what, slot: /^\d+$/.test(slot) ? pad(+slot) : slot };
  return n.open;
}
const SVG = "http://www.w3.org/2000/svg";
function flowBlock(x) {
  const why = blocked(x), l = look(x, x.label);
  const labelAt = cellAt(x.key, "label");
  // Each name under its column: the old one beside the label, the upgraded
  // one where the upgraded boxes start, with the tag at the right end. A
  // blocked export writes nothing, so its right side says why instead.
  const head = h("div", { class: "eu-head" },
    h("div", { class: "side" },
      h("span", { class: "tc-name mono" + (l.outline ? " ol" : "") + (S.highlight === x.name ? " hl" : ""),
        style: lookStyle(l) + "; display:inline-flex; align-items:center; justify-content:center; position:relative",
        "data-scope": x.name, ...detailEvents(x, labelAt) }, x.name, pinEl(labelAt)),
      h("span", { class: "mono path" }, "old_exports/" + x.old)),
    h("div", { class: "side right" },
      why ? h("span", { style: `color:${ERR}` }, why) : h("span", { class: "mono path" }, "exports/" + outName(x)),
      why ? rowAct(x) : null,
      h("span", { style: "flex:1" }),
      (why && !keepsTag(x)) || x.refs ? null : tagCombo(x, ["Full export", "Midcup export"])));
  if (why) return h("div", { class: "eu-export", "data-panel": "export-" + x.key }, head);
  const flow = flowOf(x);
  const map = h("div", { class: "eu-flow", style: `height:${flow.height}px` });
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", `0 0 1000 ${flow.height}`);
  svg.setAttribute("preserveAspectRatio", "none");
  const mid = n => n.y + BOX_H / 2;
  const written = n => ["done", "doneWarn"].includes(nodeState(x, n));
  for (const e of flow.edges) {
    const path = document.createElementNS(SVG, "path");
    path.setAttribute("d", `M380 ${mid(e.a)} C500 ${mid(e.a)} 500 ${mid(e.b)} 620 ${mid(e.b)}`);
    path.setAttribute("class", `edge ${e.kind}` + (e.info ? " info" : "") + (written(e.b) ? " lit" : "")
      + (nodeState(x, e.b) === "busy" ? " busy" : ""));
    path.dataset.a = e.a.id; path.dataset.b = e.b.id;
    svg.append(path);
  }
  map.append(svg);
  // The pointer on a box: its lines and the boxes at their other ends stay,
  // the rest dims (egui: the hovered box's id, read while painting).
  // Leaving waits a moment, as on the explanatory page, so moving from one
  // box to the next does not flicker.
  let leave = null;
  const focus = id => {
    clearTimeout(leave);
    const on = new Set([id]);
    for (const path of svg.children) {
      const mine = path.dataset.a === id || path.dataset.b === id;
      path.classList.toggle("on", mine);
      if (mine) { on.add(path.dataset.a); on.add(path.dataset.b); }
    }
    for (const box of map.querySelectorAll(".eu-box")) box.classList.toggle("on", on.has(box.dataset.node));
    map.classList.add("focus");
  };
  const box = (n, right) => {
    const state = nodeState(x, n), { what, slot } = boxAt(x, n), scope = scopeOf(x, what, slot);
    const at = cellAt(x.key, what, slot), ev = detailEvents(x, at);
    return h("div", { class: `eu-box ${n.kind} ${right ? "right" : "left"}` + (right && written(n) ? " lit" : "")
        + (state === "busy" ? " busy" : "") + (S.highlight === scope ? " hl" : ""),
      style: `top:${n.y}px`, "data-node": n.id, "data-scope": scope, ...ev,
      onmouseenter: () => { focus(n.id); ev.onmouseenter(); },
      onmouseleave: () => { leave = setTimeout(() => map.classList.remove("focus"), 120); ev.onmouseleave(); } },
      sq(state === "busy" ? "checking" : state, "eu-sq"), h("span", { class: "mono text" }, n.text),
      n.sub ? h("span", { class: "sub" }, n.sub) : null, pinEl(at));
  };
  map.append(...flow.L.map(n => box(n, false)), ...flow.R.map(n => box(n, true)));
  return h("div", { class: "eu-export", "data-panel": "export-" + x.key }, head, map);
}
// The lines' colours, under the files: what each carries.
function flowLegend() {
  const line = (kind, text, info) => h("span", { class: "k" },
    h("span", { class: `eu-ln ${kind}` + (info ? " info" : "") }), text);
  return h("div", { class: "eu-flow-legend top weak", "data-panel": "legend" },
    line("players", "players"), line("boots", "boots and gloves"), line("kits", "kits"),
    line("plain", "team files"), line("out", "not carried"), line("plain", "information read", true));
}

// ---- The detail window: what a cell is read from and written to ----
function detailPanel() {
  const d = S.pin || S.hover, x = d && rows().find(o => o.key === d.key);
  if (!x) return null;
  const pinned = !!S.pin;
  const c = d.what === "label" ? null : cellOfAt(x, d);
  const title = d.what === "label" ? x.name : `${x.name} ${d.what}${d.slot ? " " + d.slot : ""}`;
  const paths = c ? [weak("From"), ...c.src.map(p => h("div", { class: "mono path" }, p)),
      weak("To"), h("div", { class: "mono path" }, c.dst)]
    : [weak("From"), h("div", { class: "mono path" }, "old_exports/" + x.old
        + (x.archive ? " (an archive: extracted to read it)" : "")),
      weak("To"), h("div", { class: "mono path" }, "exports/" + outName(x))];
  const extra = [];
  // Without the save an ID stands for one player, whoever wore it (sample: the draft keeps the
  // wearers the save gives, and shows the first).
  if (c && c.wearers) extra.push(h("p", {}, S.loose
    ? `Without the save, the folder's ID gives them to player ${pad(c.wearers[0])}: `
      + (c.link ? "the folder stays shared, a link in his folder." : "they move into his folder.")
    : c.wearers.length > 1
    ? (c.paired ? `Paired with players ${c.wearers.map(pad).join(", ")}, who wear another ID in the save: `
        : `The save has players ${c.wearers.map(pad).join(", ")} wear them: `)
      + "the folder stays shared, a link in each player's folder."
    : (c.paired ? `Paired with player ${pad(c.wearers[0])}, who wears another ID in the save: `
        : `The save has player ${pad(c.wearers[0])} alone wear them: `)
      + (c.link ? "the folder stays shared, a link in his folder." : "they move into his folder.")));
  if (d.what === "referee" && slotsOf(x, +d.slot).length > 1)
    extra.push(h("p", {}, `refs.txt gives this folder to slots ${slotsOf(x, +d.slot).map(pad).join(", ")}.`));
  if (d.what === "left") extra.push(...x.left.map(([path, why]) => h("div", { class: "find" }, h("div", { class: "mono path" }, path), weak(why))));
  if (c && c.note) extra.push(h("p", {}, c.note));
  const state = c ? shown(x, c) : look(x, x.label).state;
  if (c && !blocked(x) && (x.failed || hasError(x)))
    extra.push(h("p", {}, "An export with an Error is not written: fix the red cell first"));
  // The Compiler's window: the notes, then each finding (its code opens the help), or "No findings.".
  const codes = c ? c.codes : x.label.codes;
  for (const code of codes) {
    const sev = severity(code);
    extra.push(h("div", { class: "find " + (sev === "Warning" ? "warn" : sev === "Info" ? "" : "err") }, sev, " ",
      h("span", { class: "msg-link", title: "Open the help at this message",
        onclick: () => openHelp({ tool: "export-upgrader", topic: "messages", anchor: code }) }, code),
      h("div", { class: "what" }, messageOf(code))));
  }
  if (!codes.length) extra.push(h("div", { class: "find weak" }, "No findings."));
  // Where the member last left it; at first in `.eu-detail`'s place.
  const pos = S.detailPos ? `left:${S.detailPos.x}px; top:${S.detailPos.y}px` : "";
  const win = h("div", { class: "tc-detail eu-detail" + (pinned ? "" : " hover"), "data-panel": "detail", style: pos });
  win.append(
    h("div", { class: "bar", onmousedown: e => { if (pinned) dragDetail(e, win); } },
      strong(title), h("span", { style: "flex:1" }),
      pinned ? button(h("span", { class: "pin" }, "📌"), () => { S.pin = null; render(); },
        { frame0: true, title: "Unpin" }) : null),
    h("div", { class: "body" }, h("div", { class: "weak" }, STATE_NAMES[state]),
      blocked(x) ? h("div", { style: `color:${ERR}` }, blocked(x)) : null, ...paths, ...extra,
      row(button("Open the old folder", () => openOld(x.old)),
        d.what === "label" && L.log.some(l => l.at && l.at.key === x.key)
          ? button(S.copied === x.key ? "Copied" : "Copy messages", () => copyMessages(x),
            { title: "Puts this export's log lines on the clipboard, to send to its member" }) : null)));
  return win;
}

// ---- The arguments: the save the players' looks are read from, or none ----
const browseButton = () => button("Browse…", () => window_("Savefile",
  h("p", {}, "The system's file picker opens here, in the selected version's save folder."),
  button("Close", closeWindow), "pick-savefile"),
  { disabled: S.loose || !!S.run, title: S.loose ? SAVE_UNREAD : undefined });
const SAVE_UNREAD = "Untick Upgrade without the save to use a save";
const LOOSE_TIP = "Each boots or gloves folder goes to the player at its ID's position in the team's old block of 25 IDs, and no player's looks are read";
function argsRow() {
  const missing = !S.loose && rows().filter(x => x.special === "noTeam").map(x => x.name);
  const input = h("input", { type: "text", class: "mono", value: savefile(), disabled: S.loose || !!S.run,
    // The path counts once Enter is pressed or the field is left: until then nothing is read with it, and
    // Upgrade is off. The toolbar alone is drawn again, so that the field keeps the keyboard.
    oninput: e => { S.savefile = e.target.value; S.savefileEdited = true; S.saveTyping = true; drawToolbar(); },
    onkeydown: e => { if (e.key === "Enter") e.target.blur(); },
    onblur: () => { S.saveTyping = false; drawToolbar(); } });
  return h("div", { class: "eu-args top", "data-panel": "arguments" },
    h("span", {}, "Save"),
    h("span", { class: "fld" + (missing && missing.length ? " bad" : ""),
      title: S.loose ? SAVE_UNREAD
        : missing && missing.length ? "It holds no team named " + missing.join(", ")
        : "The save the teams were made in: each player's skin, build and strip style, and who wears which boots and gloves, are read from it. It is never changed" }, input),
    browseButton(),
    // Greyed during a run, as the field and Browse are.
    h("label", { class: "cb", title: LOOSE_TIP }, h("input", { type: "checkbox", checked: S.loose, disabled: !!S.run,
      onchange: e => { S.loose = e.target.checked; render(); } }), "Upgrade without the save"),
    weak("into"), h("span", { class: "mono",
      title: EXE_FOLDER + "\\exports\nEach upgraded export is written beside the others the Compiler reads" },
      EXE_FOLDER + "\\exports"),
    // The look: the program's choice by the count of exports until the member
    // picks one, which then holds whatever the count (two selectable labels).
    // sample: the two names, and that the pick lasts for the session.
    h("span", { class: "eu-look", "data-panel": "look" },
      selectable("Files", !gridLook(), () => { S.view = "files"; render(); },
        "Each export's old files beside where they go: the look for a few exports"),
      selectable("Grid", gridLook(), () => { S.view = "grid"; render(); },
        "One row of cells per export: the look for many exports")));
}

// ---- The toolbar: the strip and the Upgrade button ----
// The counts that name a kind of log line set the log's filter on a click, in
// the link blue only while the log is collapsed (the Compiler's strip).
function summary() {
  const all = rows(), count = (n, one, many = one) => n ? `${n} ${n === 1 ? one : many}` : null;
  const filterLink = (text, filter, title) => text && h("span", {
    class: "tc-count" + (L.logCollapsed ? " on" : ""), title,
    onclick: () => { L.logFilter = filter; L.logCollapsed = false; render(); } }, text);
  const errors = "Show only the errors in the log";
  // After a run its line already says how many were written (the ready ones)
  // and the exports with errors are the ones not written: no count twice.
  const parts = [S.last ? null : count(all.length, "old export", "old exports"),
    S.last ? null : count(all.filter(eligible).length, "ready"),
    filterLink(count(all.filter(x => !blocked(x) && hasError(x)).length, "with errors"), "errors", errors),
    filterLink(count(all.filter(x => blocked(x)).length, "cannot be read", "cannot be read"), "errors", errors),
    filterLink(count(all.filter(x => eligible(x) && (x.left.length || everyCell(x).some(c => c.status === "warning"))).length, "with warnings"),
      "warnings", "Show only the warnings and errors in the log")]
    .filter(Boolean);
  return parts.flatMap((p, i) => i ? [" · ", p] : [p]);
}
const drawToolbar = () => document.querySelector(".tc-bar").replaceWith(toolbar());
function toolbar() {
  const run = S.run, all = rows(), sum = summary();
  // Why Upgrade is off, which its tooltip says. sample: while any export is being
  // read it is off too, saying "Waiting for the old exports to be read"; here /an/ is always
  // half read, to show that state, so Upgrade ignores it.
  const off = run ? null : all.some(x => !x.refs) && !S.loose && !savefile() ? "Fill in the Save field first"
    : all.some(x => x.reading) ? "Waiting for the old exports to be read"
    : S.saveTyping && !S.loose ? "Press Enter in the Save field first"
    : all.some(eligible) ? null : "No old export is ready to upgrade";
  const strip = run ? `Upgrading · ${mmss(run.elapsed)} · ${passed(run)} of ${run.of.length} ${run.of.length === 1 ? "export" : "exports"}`
    : S.copying.length ? `Copying ${S.copying[0]}…`
    : S.last && sum.length ? [S.last, " · ", ...sum] : S.last || sum;
  const main = button(run ? "Cancel" : "Upgrade", run ? cancelRun : askRun,
    { disabled: !!off, title: off });
  main.id = "upgrade-btn";
  const arrow = button("⏷", e => { e.stopPropagation(); moreMenu(e.currentTarget); },
    { disabled: !!run, title: "Open a folder, or copy the report" });
  return h("div", { class: "tc-bar", "data-panel": "run" },
    h("span", { class: "strip mono", id: "upgrade-progress" }, strip),
    // The step after an upgrade. Always there; once a run has finished it
    // turns the accent blue (egui: the button's fill set to the selection
    // colour), the view's one blue button, until the next run starts.
    named(Object.assign(button("Switch to the Compiler", () => switchToTool("compiler"),
      { disabled: !!run, title: "The upgraded exports are in its exports folder: it checks them like any other" }),
      { className: (S.finished || S.wrote) && !run ? "eu-next" : "" }), "next"),
    h("div", { class: "tc-split" }, main, arrow));
}
function moreMenu(btn) {
  closeMenus();
  const r = btn.getBoundingClientRect(), [left, top] = inWin(r.right, r.top);
  const item = (text, what) => h("button", { onclick: ev => { ev.stopPropagation(); closeMenus();
    window_(text, h("p", {}, what), button("Close", closeWindow), "more"); } }, text);
  // Laid out at the window's left first, so its width is measured unsqueezed (modeMenu's note).
  const m = h("div", { class: "menu", style: `left:0px; top:${top}px` },
    item("Open old_exports folder", `The file manager opens on ${EXE_FOLDER}\\old_exports.`),
    item("Open exports folder", `The file manager opens on ${EXE_FOLDER}\\exports.`),
    h("div", { class: "sep", style: "margin:5.5px 0" }),
    item("Copy report", "Every line of the log is put on the clipboard, whatever its filter is set to."));
  document.getElementById("win").append(m);
  m.style.left = left - m.offsetWidth + "px"; m.style.top = top - m.offsetHeight + "px";
}

// Upgrading without the save asks first, every time (the plan's dialog). Its Upgrade is also greyed
// while the toolbar's would be, with the same reason (an export copied in behind the dialog).
function askRun() {
  if (!S.loose) return startRun();
  let ok = false;
  const go = button("Upgrade", () => { closeWindow(); startRun(); }, { disabled: true });
  window_("Upgrade without the save",
    h("div", {}, h("p", {}, "The save is where the players' looks live: skin color, build, strip style, the in-game faces. The old exports hold none of it."),
      h("p", {}, "Without the save none is carried, and a compile of the result gives those players the default look. To keep them, cancel, untick Upgrade without the save, and pick the save the teams were made in."),
      h("label", { class: "cb" }, h("input", { type: "checkbox", onchange: e => { ok = e.target.checked; go.disabled = !ok; } }),
        "I understand the players' looks will be lost")),
    [go, button("Cancel", closeWindow)], "loose-ask");
}
// The exports are taken in the grid's order, BUSY of their folders at once,
// so the cells change down the grid; each ends when its own folder is
// written, so a longer one ends after some started later (the lengths vary,
// the same every run). An export with an Error is not written at all.
const BUSY = 6;
// How many exports the run is done with: those from the first down to the one it is at.
const passed = run => {
  const at = run.of.findIndex(x => !x.failed && !everyCell(x).every(c => c.out));
  return at < 0 ? run.of.length : at;
};
function startRun() {
  if (S.run) return;
  clearOutcomes();
  const lines = [];
  for (const x of rows()) if (!blocked(x) && hasError(x)) { x.failed = true;
    lines.push(line("Error", x, cellAt(x.key, "label"), "migration_not_clean", x.name)); }
  const ready = rows().filter(eligible);
  const tasks = ready.flatMap(x => everyCell(x).map(c => ({ x, c })))
    .map((t, i) => ({ ...t, ticks: 3 + (i * 7919) % 7 }));
  const start = Date.now();
  S.finished = false; S.wrote = false; S.last = null;
  S.run = { tasks, of: rows().filter(x => x.failed || ready.includes(x)), at: 0, tick: 0, inFlight: [], elapsed: 0,
    exports: ready.length };
  appendLog([{ severity: "Info", code: null, scope: null, text: `Info - Upgrade: ${ready.length} exports` }, ...lines], L);
  S.run.timer = setInterval(() => {
    const run = S.run;
    if (!run) return;
    run.elapsed = Math.floor((Date.now() - start) / 1000);
    run.tick++;
    run.inFlight = run.inFlight.filter(task => {
      if (task.endsAt > run.tick) return true;
      delete task.c.busy; task.c.out = OUTCOME[task.c.status];
      return false;
    });
    while (run.inFlight.length < BUSY && run.at < run.tasks.length) {
      const next = run.tasks[run.at++];
      next.endsAt = run.tick + next.ticks; next.c.busy = true; next.c.busyAt = performance.now();
      run.inFlight.push(next);
    }
    if (!run.inFlight.length) return endRun();
    toolActivity("export-upgrader", { done: passed(run), total: run.of.length, elapsed: run.elapsed });
    render();
  }, 40);
  render();
}
function stopRun() { clearInterval(S.run.timer); toolActivity("export-upgrader", null); }
function endRun() {
  const run = S.run;
  stopRun(); S.run = null; S.finished = true;
  S.last = `Upgrade finished in ${mmss(run.elapsed)} · ${run.exports} written to exports`;
  appendLog(rows().filter(x => labelOut(x) === "done" || labelOut(x) === "doneWarn").flatMap(x => [
    ...x.left.map(([path, why]) => line("Warning", x, cellAt(x.key, "left"), "leftover_dropped", scopeOf(x, "left"),
      ` at ${path} (${why}): file left out`)),
    line("Info", x, cellAt(x.key, "label"), "migration_clean", x.name, ` at exports/${outName(x)}`)]), L);
  publishNotice(`Upgraded ${run.exports} exports`, { label: "Open exports folder", run: () => {} }, "success");
  render();
}
// Cancel: an export whose every folder was written stays in exports with its
// outcome; one begun leaves nothing, by the staging, so it shows as read again,
// as do the exports the run had not reached. An Error export above the last one
// reached keeps its Not written.
function cancelRun() {
  const run = S.run;
  const reached = new Set(run.tasks.slice(0, run.at).map(task => task.x));
  const order = rows();
  const last = order.reduce((at, x, i) => reached.has(x) ? i : at, -1);
  let written = 0;
  order.forEach((x, i) => {
    const cells = everyCell(x);
    if (reached.has(x) && cells.every(c => c.out)) { written++; return; }
    if (x.failed && i < last) return;
    delete x.failed;
    for (const c of cells) { delete c.busy; delete c.out; }
  });
  stopRun(); S.run = null; S.wrote = written > 0;
  S.last = `Cancelled after ${mmss(run.elapsed)} · ${written} written to exports`;
  appendLog([{ severity: "Warning", code: null, scope: null, text: "Warning - The run was cancelled" }], L);
  render();
}

// A log line, as the log shows it: `Severity - /team/ - code`, then
// `rest`. `head` is what a wrapped line's rows indent past; `at`, the cell the
// line stands for, which its hover and click act on; `scope`, what it outlines.
function line(sev, x, at, code, scope, rest = "") {
  const head = `${sev} - ${x.name} - `;
  return { severity: sev, code, scope, head, at, text: head + code + rest };
}
// The reading's findings as log lines, once, in the grid's order: the faces,
// the portraits, the kits, the team files, then what the upgrade leaves out,
// which the run's end lists again for each export it writes.
function seedLog() {
  L.log = [];
  for (const x of rows()) {
    if (blocked(x)) {
      const head = `Error - ${x.name} - `;
      L.log.push({ severity: "Error", code: null, scope: x.name, head, at: cellAt(x.key, "label"), text: head + blocked(x) });
    }
    const each = (c, what, slot) => { for (const code of c.codes)
      L.log.push(line(severity(code), x, cellAt(x.key, what, slot), code, scopeOf(x, what, slot),
        ` at ${c.src[0]}${severity(code) === "Error" ? ": export skipped" : ""}`)); };
    for (const [n, c] of Object.entries(x.faces)) each(c, "face", pad(n));
    if (x.portraits) each(x.portraits, "portraits");
    for (const [k, c] of Object.entries(x.kits)) each(c, "kit", k);
    for (const [k, c] of Object.entries(x.files)) each(c, "file", k);
    for (const [path, why] of x.left)
      L.log.push(line("Warning", x, cellAt(x.key, "left"), "leftover_dropped", scopeOf(x, "left"), ` at ${path} (${why})`));
  }
}
seedLog();
// A line acts for its cell: hovering it opens the cell's window; a click
// outlines the cell and pins its window, a second click unpins, the outline
// staying.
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

// ---- The file drop ----
// As the Compiler's draft drops into exports: a folder, .zip or .7z dropped on the exports,
// or on the empty box, is copied into old_exports and read like any other.
// sample: every new name becomes /ck/'s export, and each copy takes a second and a half.
function dropNames(names) {
  for (const name of names) {
    if (rows().some(x => x.old === name)) {
      publishNotice(`${name} is already in the old_exports folder: nothing copied`, null, "warning");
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
  SETS[D.size].push(oldExport("ck", "/ck/", { old: name, archive: /\.(zip|7z)$/i.test(name) }));
  publishNotice(`${name} copied into the old_exports folder`, null, "success");
  seedLog();
  render();
}

// ---- The view ----
// sample: the count at which the look changes (five), and that it follows
// the folder with no switch of its own.
const GRID_FROM = 5;
const gridLook = () => S.view ? S.view === "grid" : rows().length >= GRID_FROM;
function drawView(center) {
  const oldLog = center.querySelector(".log-body");
  if (oldLog) S.logScroll = oldLog.scrollTop;
  const oldPairs = center.querySelector(".eu-pairs"), pairsTop = oldPairs ? oldPairs.scrollTop : 0;
  // A redraw keeps the grid where the member scrolled it (egui keeps a
  // ScrollArea's offset), or a click's redraw moves the next click's target.
  const oldGrid = center.querySelector(".pipe-grid"), gridAt = oldGrid ? [oldGrid.scrollLeft, oldGrid.scrollTop] : [0, 0];
  center.innerHTML = "";
  center.classList.add("tc-view");
  const all = rows(), many = gridLook();
  const body = !all.length
    ? h("div", { class: "tc-top" }, h("div", { class: "pipe-grid" }, h("div", { class: "tc-empty", "data-panel": "empty" },
        h("p", {}, strong("No old exports found")), h("p", { class: "mono" }, EXE_FOLDER + "\\old_exports"),
        h("p", {}, "Drop an old export here: a folder, a .zip or a .7z."))))
    : many ? h("div", { class: "tc-top", onclick: emptyClick }, h("div", { class: "pipe-grid" }, grid()))
    : h("div", { class: "eu-pairs", "data-panel": "pairs", onclick: emptyClick },
        h("div", { class: "eu-cols weak" }, h("span", {}, "Old export"), h("span", {}, "Upgraded export")),
        all.map(flowBlock));
  center.append(h("div", { class: "pipe" }, argsRow(), !all.length ? null : many ? legend() : flowLegend(), dropZone(body, dropNames), toolbar(),
    named(logPanel(L, { tool: "export-upgrader", onLine: gotoCell,
      onLineEnter: l => { if (l.at) hoverEnter(l.at); }, onLineLeave: hoverLeave }), "log"), detailPanel()));
  const lb = center.querySelector(".log-body");
  if (lb) lb.scrollTop = L.logStick ? lb.scrollHeight : S.logScroll;
  const pairs = center.querySelector(".eu-pairs");
  if (pairs) pairs.scrollTop = pairsTop;
  const gridArea = center.querySelector(".pipe-grid");
  if (gridArea) [gridArea.scrollLeft, gridArea.scrollTop] = gridAt;
  // The log starts collapsed when, open, it would push some cells or boxes
  // out of view (the Compiler's rule): decided once, at the first draw with
  // exports, measured once the host has laid the window out.
  if (!S.logStartSet && all.length) {
    S.logStartSet = true;
    requestAnimationFrame(() => {
      const area = document.querySelector("#center .pipe-grid, #center .eu-pairs");
      if (area && !L.logCollapsed && area.scrollHeight > area.clientHeight) { L.logCollapsed = true; render(); }
    });
  }
}

// ---- Draft controls ----
function reset() {
  Object.assign(SETS, sampleExports());
  S.pin = S.hover = null; S.highlight = null; S.last = null; S.finished = false; S.wrote = false; S.run = null;
  S.copying = [];
  seedLog();
}
function draftControls() {
  return [
    h("label", { class: "cb" }, "old_exports holds",
      combo([["many", "15 exports (the grid)"], ["few", "4 exports (two columns)"], ["none", "nothing"]],
        D.size, v => { D.size = v; S.pin = S.hover = null; seedLog(); })),
    button("Drop ck additions Autumn26.zip", () => dropNames(["ck additions Autumn26.zip"])),
    button("Drop an export already there", () => dropNames([rows().length ? rows()[0].old : "ck additions Autumn26.zip"])),
    button("Reset the samples", () => { reset(); render(); }),
    collapsing("export-upgrader/walk", "What to look at", () => WALK.map(([what, how]) => h("div", {}, strong(what), " ", how)))];
}
const WALK = [
  ["the grid", "three lines an export: a player's face folder, and under it the boots and gloves folders the save has him wear, by their four-digit ID (/egg/: 0916 under 07 and 09, shared; 0915 under 05, his alone)"],
  ["a referee export", "/refs/: a cell for each of the 35 referee slots, 24 to 35 on a second line; the slots of one folder say so in their window. It needs no save and has no Full or Midcup"],
  ["the team's files", "right of the portraits and the kits: the Note, the logo, Common, Collars, and a count of what is left out"],
  ["an Error", "/a/'s Note has a line that does not read: outlined red; Upgrade writes nothing of /a/ and its cells turn to the dashed Not written"],
  ["cannot be read", "/@/ is not in the save (tick Upgrade without the save and it is read), /b/ is already upgraded, /biz/'s output already exists: one line each, with what to do. The second /diy/ is the archive its folder was extracted from: it is skipped until Midcup is picked for one of the two"],
  ["Full or Midcup", "the combo at each row's right, prefilled from the name (/a/: Midcup, from \"additions\")"],
  ["the files look", "set old_exports to 4 exports: a box per old folder left, a box per new one right, a line where each goes; point at a box to follow its lines (/egg/'s Boots\\k0920 goes to players 02, 03 and 04 and the shared folder); Upgrade lights each destination as it is written"],
  ["the toggle", "Grid and Files at the arguments' right end: either look for any number of exports; until one is picked the count chooses"],
  ["the detail window", "rest the pointer on a cell, a box, a label or a log line: the window opens on it, with the old and new paths and the findings; a click pins it (Esc, the pin or a click on empty space unpins); a double-click opens the old folder"],
  ["a drop", "drag a folder, a .zip or a .7z from the file manager over the exports, or use the two Drop buttons: the area is outlined, the strip names the export being copied, and a notice says how it ended"],
  ["Copy messages", "in a label's window, when the export has findings: its log lines on the clipboard"],
];

const screen = () => "main";
function linkKeys() {
  const k = {};
  if (D.size !== "many") k.exports = D.size;
  if (S.view) k.look = S.view;
  if (S.loose) k.loose = "1";
  if (S.pin) k.detail = [S.pin.key, S.pin.what, S.pin.slot || ""].join(".");
  if (S.finished && !S.run) k.run = "done";
  return k;
}
const linkWarn = what => console.warn("export-upgrader link: " + what);
function linkOpen(scr, keys) {
  if (scr !== "main") linkWarn("unknown screen " + scr);
  if (keys.exports !== undefined) { if (["many", "few", "none"].includes(keys.exports)) { D.size = keys.exports; seedLog(); } else linkWarn("exports=" + keys.exports); }
  if (keys.look !== undefined) { if (["grid", "files"].includes(keys.look)) S.view = keys.look; else linkWarn("look=" + keys.look); }
  if (keys.loose !== undefined) S.loose = keys.loose === "1";
  if (keys.detail !== undefined) {
    const [key, what, slotName] = keys.detail.split(".");
    if (rows().some(x => x.key === key)) S.pin = cellAt(key, what, slotName); else linkWarn("detail=" + keys.detail);
  }
  // run=done: the finished run's colours, without the timer.
  if (keys.run === "done") {
    for (const x of rows()) {
      if (!blocked(x) && hasError(x)) x.failed = true;
      if (eligible(x)) for (const c of everyCell(x)) c.out = OUTCOME[c.status];
    }
    S.last = "Upgrade finished in 00:09 · " + rows().filter(eligible).length + " written to exports";
    S.finished = true;
  } else if (keys.run !== undefined) linkWarn("run=" + keys.run);
}

// The view's closeRequest hook (the title bar's Close, the shell's draft
// control): a run in flight holds the window's close with the Compiler's
// prompt (EU-GUI-08). Cancel and close cancels the run and lets the window go
// once it has ended; Keep upgrading leaves both as they were.
function closeRequest() {
  if (!S.run) return false;
  switchToTool("export-upgrader");
  window_("An upgrade is running", null,
    [button("Cancel and close", () => { closeWindow(); cancelRun(); closeAppWindow(); render(); }),
     button("Keep upgrading", closeWindow)], "close-during-run");
  return true;
}

registerTool({ id: "export-upgrader", css: EXPORT_UPGRADER_CSS, draw: drawView,
  controls: draftControls, screen, linkKeys, linkOpen, onKey, closeRequest,
  // The screens scripts/drafts/draft_shots.py captures, as the links this view writes.
  shots: ["export_upgrader/main", "export_upgrader/main?run=done", "export_upgrader/main?detail=EGG.boots.07",
    "export_upgrader/main?exports=few", "export_upgrader/main?exports=few&run=done",
    "export_upgrader/main?exports=none"] });
})();
