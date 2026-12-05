// The File explorer's draft (plans/file_explorer.md), a view of the drafts' host page,
// index.html. The first draft, for the maintainer to refine: the window the plan's
// "The first phase" builds, its first three slices' parts.
// - The arguments: what is open (the install of the sidebar's PES version, a single CPK,
//   a loose file) and the two buttons that open the others.
// - The tree (left): the install's Data/ and download/ CPKs as one tree, each path once,
//   from the CPK that wins it, with that CPK named and the hidden copies counted. Its
//   first row is download\DpFileList.bin, the load order.
// - The file's view (right): its facts (size, CPK, hidden copies, the WESYS wrap), then
//   by kind a texture's picture with its mip levels and exports, the load order's list,
//   or a hex view; Extract and Replace above.
// - The changes (bottom): the files of the member's own CPK, its name, and Pack.
// Not drawn yet: the inside-file views of the fourth slice (an FPK browsed as a folder,
// apk regions, FMDL texture paths, .mtl shaders, .str and Fox files), each drafted before
// its slice; a .fpk shows its hex view here.
// Marked "sample": wording and looks the plan does not fix. The paths, sizes, formats,
// bytes and CPK names are PES 2021's, read from an install of the cup's CPKs (cpk_list),
// the tree for every version. Where Data/'s CPKs and download/'s hold one path, the
// draft takes download/'s copy as the winner and Data/'s CPKs in their names' order:
// that order is what the first slice finds (plans/file_explorer.md "The install's tree").
// Drawn only with what egui can draw (docs/plans/core/gui.md "Prototypes before
// implementation"). Widget mapping: .fe-args = a Panel::top's row; .fe-tree = a
// resizable Panel::left (the draft's at a fixed width) holding a ScrollArea of
// CollapsingHeaders (the folders) and rows of a SelectableLabel and two weak labels (the
// files); .fe-file = the CentralPanel's ScrollArea; table.grid = a Grid; .fe-pic = an
// Image of the decoded mip level, nearest-neighbour; .fe-hex = a monospace Label per line;
// .fe-order = a Grid of rows with small buttons; .fe-changes = a Panel::bottom holding a
// CollapsingHeader and the toolbar's row (.tc-bar, the Compiler's).
// Names this script uses without declaring them (h, row, weak, strong, button, combo,
// cb, collapsing, selectable, window_, closeWindow, publishNotice, render, structural,
// toolActivity, registerTool, named, S) are the host's, index.html.
(() => {
"use strict";

const FILE_EXPLORER_CSS = `
  .center.fe-view { overflow: hidden; padding: 0; }
  .fe-args .path { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .fe-args .gap { flex: 1; }
  .fe-missing { color: var(--warn); }
  .fe-missing .text { flex: 1; min-width: 0; }
  .fe-body { flex: 1; min-height: 0; display: flex; }
  /* 400: the left panel's default width, sample; egui's panel is resizable, the draft's fixed. */
  .fe-tree { width: 400px; flex: none; overflow: auto; padding: 8px;
    border-right: 1px solid var(--stroke); }
  .fe-tree details { margin: 0; }
  .fe-tree summary { white-space: nowrap; }
  /* A folder's Extract button, shown while the pointer is on its header (egui: the header row
     senses hover and adds the small button). */
  .fe-tree .fe-dir .fx { visibility: hidden; margin-left: 8px; font-size: 12px; }
  .fe-tree summary:hover > .fe-dir .fx { visibility: visible; }
  .fe-frow { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
  .fe-frow .sel { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .fe-frow .cpk { color: #6e6e6e; font-size: 12px; }
  /* A file in the member's changes: the row on the changed fill, as the Compiler marks a
     changed row. */
  .fe-frow.changed { background: var(--changed); border-radius: 2px; }
  .fe-file { flex: 1; min-width: 0; overflow: auto; padding: 8px; }
  /* The file view's gaps are the theme's item spacing, 8 across and 3 down; a Grid's the same. */
  .fe-file .grid { margin-top: 3px; }
  .fe-file .grid td:first-child { color: #6e6e6e; padding-right: 8px; vertical-align: top; }
  .fe-file .buttons { display: flex; gap: 8px; margin: 3px 0; }
  .fe-pic { image-rendering: pixelated; display: block;
    background: var(--extreme); margin-top: 3px; }
  .fe-hex { font-family: var(--font-mono); font-size: 12px; white-space: pre; margin-top: 3px; }
  .fe-order td { padding: 0 8px 3px 0; }
  .fe-order .gone { color: var(--error); }
  .fe-changes { border-top: 1px solid var(--stroke); }
  .fe-changes .list { padding: 0 8px; max-height: 120px; overflow: auto; }
  .fe-changes .crow { display: flex; align-items: center; gap: 8px; white-space: nowrap; }
  .fe-changes .crow + .crow { margin-top: 3px; }
  .fe-changes .crow .mono { flex: none; }
  .fe-changes .crow .weak { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .fe-name input { width: 150px; }
  .fe-name.bad input { border-color: var(--error); color: var(--error); }
`;

// ---- Samples ----
// download\DpFileList.bin as it is on the install the samples come from: it names
// 4cc_90_test.cpk, which download\ lacks; the healthy list leaves it out.
const LISTED = ["4cc_01_db", "4cc_02_misc", "4cc_04_fpc", "4cc_06_gameplay", "4cc_08_bins",
  "4cc_10_seasonal", "4cc_15_billboard", "4cc_20_swipe", "4cc_25_gametips", "4cc_30_stadiums0",
  "4cc_31_stadiums1", "4cc_32_stadiums2", "4cc_35_referees", "4cc_38_balls", "4cc_40_faces",
  "4cc_45_uniform", "4cc_50_other_faces", "4cc_55_other_uniform",
  ...Array.from({ length: 34 }, (_, i) => `4cc_${56 + i}_midcup`)];
const MISSING = "4cc_90_test";
const TEX = "Asset/model/character/uniform/texture/#windx11/";
const BIN = "common/character0/model/character/";
// A file: its path, then { size, in: the CPKs holding it (Data's as "Data\\dtNN"), kind,
// and the kind's facts }. The winner is the last listed download CPK holding it.
const DBG = ["4cc_50_other_faces", "4cc_63_midcup"];
const FILES = [
  [TEX + "u0789g1.ftex", { size: 70576, in: DBG, tex: [2048, 2048, "BC1", 12], pic: "assets/kits/dbg_g1.png" }],
  [TEX + "u0789g1_back.ftex", { size: 17424, in: DBG, tex: [128, 2048, "BC3", 12] }],
  [TEX + "u0789p1.ftex", { size: 76416, in: DBG, tex: [2048, 2048, "BC1", 12], pic: "assets/kits/dbg_p1.png" }],
  [TEX + "u0789p1_back.ftex", { size: 17424, in: DBG, tex: [128, 2048, "BC3", 12] }],
  [TEX + "u0710g1.ftex", { size: 79072, in: ["4cc_45_uniform", "4cc_79_midcup"], tex: [2048, 2048, "BC3", 1] }],
  ["Asset/model/character/boots/k2952/#Win/boots.fpk", { size: 7073008,
    in: ["4cc_40_faces", "4cc_50_other_faces", "4cc_64_midcup", "4cc_65_midcup", "4cc_67_midcup"],
    hex: ["66 6f 78 66 70 6b 00 77 69 6e f0 ec 6b 00 00 00", "00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00",
      "02 00 00 00 02 00 00 00 00 00 00 00 00 00 00 00", "b0 00 00 00 00 00 00 00 5e cc 6b 00 00 00 00 00"] }],
  ["common/etc/pesdb/StadiumWeight.bin", { size: 1654, in: ["Data\\dt00_x64", "Data\\dt10_x64"], wesys: ["ff 10 81", 1638, 3760] }],
  [BIN + "glove/GloveList.bin", { size: 2520, in: ["Data\\dt00_x64", "Data\\dt33_g4", "4cc_02_misc"],
    hex: ["54 03 00 00 65 00 00 00 d7 03 00 00 37 01 00 00", "b9 09 00 00 2d 01 00 00 ca 09 00 00 65 00 00 00",
      "77 0c 00 00 37 01 00 00 96 0c 00 00 65 00 00 00", "c8 0c 00 00 85 03 00 00 59 0e 00 00 59 02 00 00"] }],
  [BIN + "uniform/team/UniformParameter.bin", { size: 346252, in: ["Data\\dt00_x64", "Data\\dt34_g4", "4cc_08_bins", "4cc_40_faces",
    "4cc_50_other_faces", ...[62, 63, 64, 65, 66, 67, 70, 71, 73, 75, 76, 77, 78, 79].map(n => `4cc_${n}_midcup`)],
    hex: ["3d 08 00 00 08 00 00 00 0c 2a 01 00 78 00 00 00", "e4 62 00 00 8c 2a 01 00 78 00 00 00 fc 62 00 00",
      "0c 2b 01 00 78 00 00 00 14 63 00 00 8c 2b 01 00", "78 00 00 00 2c 63 00 00 0c 2c 01 00 78 00 00 00"] }],
];
// Data\dt10_x64.cpk opened on its own: its database files, each WESYS-wrapped (the
// wrap's first three bytes, stored and unwrapped sizes).
const DT10 = "H:\\Games\\PES2021\\Data\\dt10_x64.cpk";
const DB = "common/etc/pesdb/";
const CPK_FILES = [
  [DB + "Ball.bin", { size: 627, wesys: ["ff 10 81", 611, 6860],
    hex: ["00 00 01 00 57 45 2d 50 45 53 20 43 6c 61 73 73", "69 63 00 00 00 00 00 00 00 00 00 00 00 00 00 00",
      "00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00", "00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00"] }],
  [DB + "Coach.bin", { size: 16230, wesys: ["ff 10 81", 16214, 66300],
    hex: ["08 00 00 00 92 3e 00 00 e3 82 a2 e3 83 ac e3 82", "af e3 82 b5 e3 83 b3 e3 83 87 e3 83 ab 20 e3 82",
      "ac e3 83 9e 00 00 00 00 00 00 00 00 00 00 00 00", "00 00 00 00 00 00 41 4c 45 58 41 4e 44 52 45 20"] }],
].map(([p, f]) => [p, { ...f, in: ["dt10_x64"] }]);
// A loose file opened from disk.
const LOOSE = "C:\\Users\\you\\Downloads\\u0789p1.ftex";
const LOOSE_FILE = { size: 76416, tex: [2048, 2048, "BC1", 12], pic: "assets/kits/dbg_p1.png" };

// ---- State ----
// D: the draft's switches. F: the view's state. changes: the member's changes folder,
// per version, each a path and where its copy came from. F.packed: what the member's CPK in
// download holds since the last Pack (its name, and each path's change as it was packed), which
// the game reads until the next Pack, whatever the changes hold meanwhile.
const D = { listMissing: false };
const F = { src: "install", sel: TEX + "u0789p1.ftex", mip: 0, pack: null, timer: null };
// Each PES version's install and changes folder: its CPK's name, what it packed, its list.
// sample: every version's starts the same.
const freshVersion = () => ({ name: "my_edits", packed: null, written: null, order: null, orderEdited: false });
const VERSIONS = {};
const VERSION_KEYS = Object.keys(freshVersion());
// F holds the shown version's; a version switch (which Pack blocks while it runs) puts them
// back in VERSIONS and takes the new version's out.
function syncVersion() {
  if (F.version === S.pesVersion) return;
  if (F.version) VERSIONS[F.version] = Object.fromEntries(VERSION_KEYS.map(k => [k, F[k]]));
  Object.assign(F, VERSIONS[S.pesVersion] || freshVersion());
  F.version = S.pesVersion;
}
const changes = {};
const PICS = "C:\\Users\\you\\Pictures\\", NEW_PIC = "assets/kits/dbg_p2.png";
function sampleChanges() {
  return [
    // sample: the picture standing for the member's new kit is another of /dbg/'s.
    { path: TEX + "u0789g1.ftex", from: PICS + "dbg_gk_2026.png", note: "converted to BC1, 12 mip levels", pic: NEW_PIC },
    { path: BIN + "glove/GloveList.bin", from: "C:\\Users\\you\\Documents\\GloveList.bin" },
  ];
}
// sample: every version's folder starts with the same two changes.
const myChanges = () => changes[S.pesVersion] || (changes[S.pesVersion] = sampleChanges());
const changeOf = path => myChanges().find(c => c.path === path);
const packedCopy = path => F.packed && F.packed.files.get(path);
// DpFileList.bin as it is on disk (written), which the game and the tree follow, and the load
// order's editor (order), a copy of it until Write the list.
function written() {
  if (!F.written) F.written = [...LISTED, ...(D.listMissing ? [MISSING] : []), ...(F.packed ? [F.packed.name] : [])];
  return F.written;
}
function order() {
  if (!F.order) F.order = [...written()];
  return F.order;
}
// The listed CPKs download\ lacks (a name in the list with no file).
const missingIn = list => list.filter(c => c === MISSING);
const missingCpks = () => missingIn(written());
const installFolder = () => S.pesFolder.replace("**", S.pesVersion.slice(2));
const bytes = n => n.toLocaleString("en-GB") + " bytes";

// The CPKs holding a path, in load order, the winner last: Data's first (by name), then
// download's in the written list's order, the member's own among them where it holds the path.
// With a listed CPK missing, none of download's.
function holders(path, f) {
  if (F.src !== "install") return f.in;
  const data = f.in.filter(c => c.startsWith("Data\\")).sort();
  if (missingCpks().length) return data;
  const mine = packedCopy(path) ? F.packed.name : null;
  return [...data, ...written().filter(c => f.in.includes(c) || c === mine)];
}
// The sample files, and in the install the paths the member added that no CPK of the install
// holds.
function files() {
  if (F.src === "cpk") return CPK_FILES;
  const known = new Set(FILES.map(([p]) => p));
  const added = [...new Set([...myChanges().map(c => c.path), ...(F.packed ? F.packed.files.keys() : [])])]
    .filter(p => !known.has(p)).map(p => [p, { in: [] }]);
  return [...FILES, ...added];
}
const fileOf = path => (files().find(([p]) => p === path) || [])[1];
// A CPK's name as the tree names it: its file name, Data's with their folder.
const cpkLabel = c => c + ".cpk";

// ---- The arguments row ----
function argsRow() {
  const what = F.src === "install" ? [weak("PES " + S.pesVersion + " install"),
      h("span", { class: "path mono", title: "The folder the settings hold for PES " + S.pesVersion }, installFolder())]
    : F.src === "cpk" ? [weak("CPK"), h("span", { class: "path mono" }, DT10),
      h("span", { class: "weak", title: "A file is changed in the install it belongs to, never in a CPK opened on its own" }, "read only")]
    : [weak("File"), h("span", { class: "path mono" }, LOOSE)];
  return h("div", { class: "fe-args top", "data-panel": "arguments" }, what, h("span", { class: "gap" }),
    F.src !== "install" ? button("Back to the install", () => openSource("install")) : null,
    button("Open a CPK…", () => openSource("cpk"), { title: "A CPK on its own: browsed and extracted" }),
    button("Open a file…", () => openSource("file"), { title: "A file from disk, shown as one found in a CPK" }));
}
// The file each source opens on.
const firstSel = src => src === "cpk" ? DB + "Coach.bin" : src === "install" ? TEX + "u0789p1.ftex" : null;
function openSource(src) {
  F.src = src; F.mip = 0;
  F.sel = firstSel(src);
  render();
}

// The banner over the tree when the list names a CPK download\ lacks.
function missingBanner() {
  const gone = missingCpks();
  if (F.src !== "install" || !gone.length) return null;
  return h("div", { class: "fe-missing top", "data-panel": "missing" }, "⚠",
    h("span", { class: "text" }, "DpFileList.bin lists ", h("span", { class: "mono" }, gone.map(c => c + ".cpk").join(", ")),
      ", which is not in download, so the game loads none of the CPKs in download. The tree shows only the files of the CPKs in Data."),
    button("Open the list", () => select("#order")));
}

// ---- The tree ----
// Folders from the paths, each a CollapsingHeader, open at the start; a file a row.
function tree() {
  const root = { dirs: new Map(), files: [] };
  for (const [path, f] of files()) {
    // A path no loaded CPK holds is not in the tree: download's, with a listed CPK missing, and
    // one the member added and has not packed (it is in the changes' list).
    if (F.src === "install" && !holders(path, f).length) continue;
    const parts = path.split("/");
    let node = root;
    for (const p of parts.slice(0, -1)) {
      if (!node.dirs.has(p)) node.dirs.set(p, { dirs: new Map(), files: [] });
      node = node.dirs.get(p);
    }
    node.files.push([parts.at(-1), path, f]);
  }
  const draw = (node, prefix) => [
    ...[...node.dirs].sort(([a], [b]) => a.localeCompare(b)).map(([name, sub]) =>
      collapsing("file-explorer/" + F.src + "/" + prefix + name, folderTitle(name, prefix + name),
        () => draw(sub, prefix + name + "/"), true)),
    ...node.files.sort(([a], [b]) => a.localeCompare(b)).map(([name, path, f]) => fileRow(name, path, f))];
  const top = F.src === "install" ? fileRowOf("DpFileList.bin", "#order",
    F.orderEdited ? "not written" : "load order", "download\\DpFileList.bin: the CPKs the game loads, in order") : null;
  return named(h("div", { class: "fe-tree" }, top, draw(root, "")), "tree");
}
// A folder's header: its name and, while the pointer is on the row, Extract… for the whole
// folder, each file from the CPK the tree names, WESYS-wrapped ones unwrapped.
function folderTitle(name, path) {
  return h("span", { class: "fe-dir" }, name, h("button", { class: "fx", title: "Every file under it, as the tree shows them",
    onclick: e => { e.preventDefault(); e.stopPropagation();
      publishNotice("Extracted " + path + " to C:\\Users\\you\\Downloads\\" + name, null, "success"); } }, "Extract…"));
}
// A path's state in the member's changes, as its row's tooltip: null when it has none.
function changeTip(path) {
  const ch = changeOf(path), copy = packedCopy(path);
  if (!ch && !copy) return null;
  const blocked = missingCpks().length
    ? " While DpFileList.bin lists a CPK that is not in download, the game loads none of the CPKs in download." : "";
  return (ch && copy === ch ? "In your changes, packed into " + F.packed.name + ".cpk."
    : ch ? "In your changes, not packed yet: the game reads it once you pack."
    : "Taken out of your changes: the game reads " + F.packed.name + ".cpk's copy until you pack again.") + blocked;
}
const neverRead = n => "the game never reads " + (n === 1 ? "that copy" : "those copies");
function fileRow(name, path, f) {
  const hs = holders(path, f), winner = hs.at(-1), hidden = hs.length - 1;
  const tip = F.src === "install" ? changeTip(path) : null;
  const row_ = fileRowOf(name, path, F.src === "install" ? cpkLabel(winner) : null, tip,
    hidden > 0 ? h("span", { class: "chip", title: "Also in " + hs.slice(0, -1).map(cpkLabel).join(", ")
      + ", loaded before " + cpkLabel(winner) + ": " + neverRead(hidden) }, "+" + hidden) : null);
  if (tip) row_.classList.add("changed");
  return row_;
}
// A file opened from the tree or the changes' list: its view starts at mip level 0.
const select = key => { F.sel = key; F.mip = 0; render(); };
function fileRowOf(name, key, cpk, title, chip) {
  return h("div", { class: "fe-frow", title },
    h("span", { class: "sel" + (F.sel === key ? " on" : ""), onclick: () => select(key) }, name),
    chip, cpk ? h("span", { class: "cpk" }, cpk) : null);
}

// ---- The file's view ----
function fileView() {
  const box = h("div", { class: "fe-file", "data-panel": "file" });
  if (F.sel === "#order") return box.append(...orderView()), box;
  const loose = F.src === "file", path = loose ? LOOSE : F.sel, f = loose ? LOOSE_FILE : fileOf(path);
  const hs = loose || !f ? [] : holders(path, f);
  const ch = F.src === "install" && changeOf(path);
  // A file the tree no longer holds (download's, with a listed CPK missing) is not shown, but
  // for one the member added, picked in the changes' list.
  if (!f || (!loose && !hs.length && !ch)) return box.append(weak("Pick a file in the tree.")), box;
  const name = path.split(/[\\/]/).at(-1);
  // The view shows the copy the game reads: the member's packed copy once their CPK wins the
  // path, the CPK's file before (a texture keeps its format, converted on import).
  const mine = F.packed && hs.at(-1) === F.packed.name ? packedCopy(path) : null;
  const shown = mine ? { ...f, size: mine.size, pic: mine.pic, hex: mine.hex } : f;
  const facts = shown.size ? [["Size", bytes(shown.size)]] : [];
  if (!loose) facts.push(["From", F.src === "cpk" ? DT10.split("\\").at(-1)
    : hs.length ? cpkLabel(hs.at(-1)) : "your changes, not packed yet"]);
  if (hs.length > 1) facts.push(["Hidden copies", h("span", { title: "Loaded before " + cpkLabel(hs.at(-1)) + ": " + neverRead(hs.length - 1) },
    hs.slice(0, -1).map(cpkLabel).join(", "))]);
  if (f.wesys) facts.push(["Wrapped", `WESYS (${f.wesys[0]}), ${bytes(f.wesys[1])} stored, ${bytes(f.wesys[2])} unwrapped`]);
  if (f.tex) facts.push(["Texture", `${f.tex[0]} × ${f.tex[1]}, ${f.tex[2]}, ${f.tex[3]} mip level${f.tex[3] === 1 ? "" : "s"}`]);
  if (ch) facts.push(["Your copy", ch.from + (ch.note ? ", " + ch.note : "")
    + (mine === ch ? "" : ": shown here once packed")]);
  box.append(...[h("h2", {}, name), loose ? null : h("div", { class: "mono weak" }, path),
    h("table", { class: "grid" }, facts.map(([k, v]) => h("tr", {}, h("td", {}, k), h("td", {}, v)))),
    h("div", { class: "buttons" },
      loose ? null : button("Extract…", () => publishNotice("Extracted " + name + (f.wesys ? ", unwrapped," : "") + " to C:\\Users\\you\\Downloads", null, "success")),
      F.src === "install" ? button("Replace…", () => { askImport(path); render(); }, { disabled: !!F.pack, title: f.tex
        ? `Pick a PNG or DDS: it is converted to ${f.tex[2]} with ${f.tex[3]} mip level${f.tex[3] === 1 ? "" : "s"}`
        : f.wesys ? `Pick the file unwrapped, as Extract writes it: it is wrapped again with this one's first three bytes`
        : "Pick a file to go into your CPK in this one's place" }) : null,
      ch ? button("Take out of your changes", () => { dropChange(path); render(); }, { disabled: !!F.pack }) : null,
      f.tex ? button("Export as PNG…", () => publishNotice("Exported " + name.replace(/\.\w+$/, ".png") + ", " + levelText(f.tex, F.mip)
        + ", to C:\\Users\\you\\Downloads", null, "success"), { title: "Writes the mip level shown, " + levelText(f.tex, F.mip) }) : null,
      f.tex ? button("Export as DDS…", () => publishNotice("Exported " + name.replace(/\.\w+$/, ".dds") + " to C:\\Users\\you\\Downloads", null, "success"),
        { title: "Writes the whole texture, every mip level" }) : null)]
    .filter(Boolean));
  if (f.tex) box.append(...textureView(shown));
  else if (shown.hex) box.append(hexView(shown));
  else if (mine) box.append(weak("sample: your copy's bytes are not drawn"));
  return box;
}
// A texture: its mip level picked in a combo, drawn nearest-neighbour in a 256-point box at the
// texture's own proportions.
const levelText = ([w, hgt], i) => `level ${i} (${Math.max(1, w >> i)} × ${Math.max(1, hgt >> i)})`;
function textureView(f) {
  const [w, hgt, , mips] = f.tex;
  const levels = Array.from({ length: mips }, (_, i) => [String(i), `Level ${i}: ${Math.max(1, w >> i)} × ${Math.max(1, hgt >> i)}`]);
  const out = [mips > 1 ? row(weak("Mip level"), combo(levels, String(F.mip), v => { F.mip = Number(v); })) : null];
  if (!f.pic) return [...out, weak("sample: no picture drawn for this texture")];
  const fit = 256 / Math.max(w, hgt);
  const canvas = h("canvas", { class: "fe-pic", width: Math.round(w * fit), height: Math.round(hgt * fit) });
  const img = new Image();
  img.onload = () => {
    // The level's own pixels: the sample picture stands for level 0, and level n is drawn at its
    // size divided by 2^n, then up to the box without smoothing.
    const lw = Math.max(1, Math.round(img.width / 2 ** F.mip)), lh = Math.max(1, Math.round(img.height / 2 ** F.mip));
    const small = document.createElement("canvas");
    small.width = lw; small.height = lh;
    small.getContext("2d").drawImage(img, 0, 0, lw, lh);
    const ctx = canvas.getContext("2d");
    ctx.imageSmoothingEnabled = false;
    ctx.drawImage(small, 0, 0, canvas.width, canvas.height);
  };
  img.src = f.pic;
  return [...out, canvas];
}
function hexView(f) {
  const ascii = line => line.split(" ").map(b => { const c = parseInt(b, 16); return c >= 32 && c < 127 ? String.fromCharCode(c) : "."; }).join("");
  return h("div", { class: "fe-hex" }, f.hex.map((l, i) => (i * 16).toString(16).padStart(8, "0") + "  " + l + "  " + ascii(l)).join("\n"),
    "\n", h("span", { class: "weak" }, "sample: the first 64 bytes"));
}

// ---- The load order (download\DpFileList.bin) ----
function orderView() {
  const list = order(), gone = new Set(missingIn(list));
  const move = (i, by) => { const j = i + by; [list[i], list[j]] = [list[j], list[i]]; F.orderEdited = true; render(); };
  const rows = list.map((c, i) => h("tr", {},
    h("td", { class: "weak" }, String(i + 1)),
    h("td", { class: "mono" + (gone.has(c) ? " gone" : "") }, c + ".cpk"),
    h("td", {}, gone.has(c) ? h("span", { class: "gone", title: "With a listed CPK missing, the game loads none of the CPKs in download" }, "not in download")
      : F.packed && c === F.packed.name ? weak("yours") : null),
    h("td", {}, button("⏶", () => move(i, -1), { disabled: i === 0, title: "Load it earlier" }), " ",
      button("⏷", () => move(i, 1), { disabled: i === list.length - 1, title: "Load it later: its files win over the ones before" }), " ",
      button("✕", () => { list.splice(i, 1); F.orderEdited = true; render(); }, { title: "Take it out of the list; the CPK stays in download" }))));
  return [h("h2", {}, "Load order"), h("div", { class: "mono weak" }, installFolder() + "\\download\\DpFileList.bin"),
    h("p", {}, "The game loads these CPKs in this order: a file in a later CPK wins over the same file in an earlier one."),
    h("div", { class: "buttons" },
      button("Add a CPK…", () => publishNotice("sample: a CPK of download picked here goes at the end", null, "info")),
      button("Write the list", () => { F.written = [...order()]; F.orderEdited = false; publishNotice("DpFileList.bin written" + BAK, null, "success"); render(); },
        { disabled: !F.orderEdited, title: F.orderEdited ? "The old list is kept beside it as DpFileList.bin.bak" : "Nothing changed" })),
    h("table", { class: "grid fe-order" }, rows)];
}

// ---- Replace, Add and the changes ----
// Every write of DpFileList.bin, by Write the list or by Pack, keeps the old file beside it.
const BAK = "; the old list kept as DpFileList.bin.bak";
// What a file picked for `target` becomes in the changes: a texture converted to the format of
// the file it replaces, to FTEX at a new .ftex path, an unwrapped file wrapped again as the
// WESYS-wrapped file it replaces was, any other file copied as it is.
function conversion(target) {
  const f = fileOf(target);
  return f && f.tex ? `converted to ${f.tex[2]}, ${f.tex[3]} mip level${f.tex[3] === 1 ? "" : "s"}`
    : f && f.wesys ? `wrapped in WESYS again, with its first three bytes ${f.wesys[0]}`
    : /\.ftex$/i.test(target) ? "converted to FTEX, its mip levels made" : null;
}
// Replace… (`path` the file replaced) and Add a file… (no path): the file picked, and the game
// path it goes to, which the member may change. The window is named for the link; the caller
// renders, since linkOpen runs inside a render.
function askImport(path) {
  const pick = path ? (/\.ftex$/i.test(path) ? PICS + "dbg_p1_new.png" : "C:\\Users\\you\\Documents\\" + path.split("/").at(-1))
    : PICS + "dbg_p6.png";
  const target = h("input", { type: "text", class: "mono", style: "width:100%; box-sizing:border-box",
    value: path || TEX + "u0789p6.ftex", oninput: () => { note.textContent = noteText(); } });
  const noteText = () => { const c = conversion(target.value.trim()); return c ? "It is " + c + "." : "It is copied as it is."; };
  const note = h("p", {}, noteText());
  window_(path ? "Replace " + path.split("/").at(-1) : "Add a file", h("div", { style: "width:520px" },
    h("p", {}, weak("sample: a native file dialog picks the file; this one stands for it.")),
    h("p", { class: "mono" }, pick),
    h("p", {}, "Goes into your changes as:"), target, note),
    [button("Cancel", () => { closeWindow(); render(); }), button(path ? "Replace" : "Add", () => {
      const to = target.value.trim();
      if (!to) return;
      dropChange(to);
      myChanges().push({ path: to, from: pick, note: conversion(to), pic: /\.ftex$/i.test(to) ? NEW_PIC : null });
      closeWindow(); select(to);
    })], path ? "replace" : "add");
}
function dropChange(path) {
  const list = myChanges(), i = list.findIndex(c => c.path === path);
  if (i >= 0) list.splice(i, 1);
}
const typedName = () => F.name.trim().replace(/\.cpk$/i, "");
// The name refused: one another CPK of the list on disk has, unless it is the one this folder
// packed last. Letter case ignored, as Windows ignores it in a file name.
function nameClash() {
  const n = typedName().toLowerCase(), mine = F.packed ? F.packed.name.toLowerCase() : null;
  return n && n !== mine ? written().find(c => c.toLowerCase() === n) || null : null;
}
function changesPanel() {
  if (F.src !== "install") return null;
  const list = myChanges(), clash = nameClash(), s = n => n === 1 ? "" : "s";
  // What the next Pack changes: a change not packed as it is, a packed path taken out, a new name.
  const taken = F.packed ? [...F.packed.files.keys()].filter(p => !changeOf(p)) : [];
  const pending = list.filter(c => packedCopy(c.path) !== c).length + taken.length;
  const renamed = F.packed && typedName() && typedName() !== F.packed.name;
  const name = h("span", { class: "fe-name" + (clash ? " bad" : ""),
    title: clash ? "DpFileList.bin already lists " + clash + ".cpk: packing would replace it" : "Your CPK's name in download" },
    h("input", { type: "text", class: "mono", value: F.name, disabled: !!F.pack,
      oninput: e => { F.name = e.target.value; },
      onchange: e => { F.name = e.target.value.trim().replace(/\.cpk$/i, ""); render(); } }));
  const strip = F.pack ? `Packing · ${F.pack.done} of ${F.pack.total} files`
    : !list.length && F.packed ? `Your changes are empty: Remove deletes ${F.packed.name}.cpk and takes it out of DpFileList.bin`
    : !list.length ? "No changes yet: pick a file in the tree and Replace it, or Add a file…"
    : pending ? `${list.length} file${s(list.length)} in your changes, ${pending} change${s(pending)} not packed yet`
    : renamed ? `${list.length} file${s(list.length)}, packed into ${F.packed.name}.cpk: Pack writes them as ${typedName()}.cpk and deletes ${F.packed.name}.cpk`
    : `${list.length} file${s(list.length)}, packed into ${F.packed.name}.cpk`;
  const remove = !list.length && F.packed;
  const can = !F.pack && (remove || ((pending || renamed) && !clash && typedName()));
  const pack = remove
    ? button("Remove " + F.packed.name + ".cpk", removePacked, { disabled: !!F.pack,
      title: "Deletes it from download and takes it out of DpFileList.bin" })
    : button("Pack", startPack, { disabled: !can, title: !list.length ? "Your changes are empty"
      : !typedName() ? "Type a name for your CPK" : clash ? "Pick another name" : !pending && !renamed ? "Nothing changed since the last Pack"
      : "Writes " + typedName() + ".cpk into download, last in DpFileList.bin unless you moved it" });
  pack.className = can ? "tc-upgrade" : "";
  const rows = [...list.map(c => h("div", { class: "crow" },
      h("span", { class: "sel mono", onclick: () => select(c.path) }, c.path),
      weak(c.from.split("\\").at(-1) + (c.note ? ", " + c.note : "") + (packedCopy(c.path) === c ? "" : ", not packed")),
      button("Take out", () => { dropChange(c.path); render(); }, { disabled: !!F.pack }))),
    ...taken.map(p => h("div", { class: "crow" }, h("span", { class: "sel mono", onclick: () => select(p) }, p),
      weak("taken out: removed from your CPK at the next Pack")))];
  return named(h("div", { class: "fe-changes" },
    rows.length ? h("div", { class: "list" }, collapsing("file-explorer/changes", "Your changes (" + list.length + ")", () => rows, true)) : null,
    h("div", { class: "tc-bar" }, weak("Your CPK"), name, weak(".cpk"), h("span", { class: "strip" }, strip),
      button("Add a file…", () => { askImport(null); render(); }, { disabled: !!F.pack, title: "A file from disk, at a game path you type" }), pack)), "changes");
}
const PACK_BLOCKER = { tool: "File explorer", reason: "Your CPK is being packed for this version" };
function startPack() {
  const list = myChanges();
  // The changes as Pack read them; nothing edits them while it runs (Replace, Add and Take out
  // are greyed).
  F.pack = { done: 0, total: list.length, start: Date.now(), files: new Map(list.map(c => [c.path, c])) };
  toolActivity("file-explorer", { done: 0, total: list.length, elapsed: 0 });
  // The PES version stays while Pack runs: its changes folder and its install are the ones packed.
  S.blocker = PACK_BLOCKER;
  render();
  F.timer = setInterval(() => {
    F.pack.done++;
    toolActivity("file-explorer", { done: F.pack.done, total: F.pack.total, elapsed: (Date.now() - F.pack.start) / 1000 });
    if (F.pack.done >= F.pack.total) {
      clearInterval(F.timer);
      const old = F.packed && F.packed.name;
      finishPack(typedName(), F.pack.files);
      publishNotice(F.packed.name + ".cpk packed into download" + (old && old !== F.packed.name ? ", " + old + ".cpk deleted" : "")
        + BAK, null, "success");
    }
    render();
  }, 700);
}
// The member's CPK rebuilt from the changes as they are: renamed in place in the list, or added
// at its end the first time; the editor's unwritten list follows the same change.
function finishPack(name, files = new Map(myChanges().map(c => [c.path, c]))) {
  F.pack = null;
  toolActivity("file-explorer", null);
  if (S.blocker === PACK_BLOCKER) S.blocker = null;
  const old = F.packed && F.packed.name;
  const place = list => {
    const i = old ? list.indexOf(old) : -1;
    if (i >= 0) list[i] = name; else if (!list.includes(name)) list.push(name);
  };
  place(written());
  if (F.order) place(F.order);
  F.packed = { name, files };
}
function removePacked() {
  const name = F.packed.name;
  F.written = written().filter(c => c !== name);
  if (F.order) F.order = F.order.filter(c => c !== name);
  F.packed = null;
  publishNotice(name + ".cpk deleted from download and taken out of DpFileList.bin" + BAK, null, "success");
  render();
}

// ---- The view ----
function drawView(center) {
  syncVersion();
  // A redraw keeps both scroll areas where the member left them, as egui's do.
  const oldTree = center.querySelector(".fe-tree"), treeTop = oldTree ? oldTree.scrollTop : 0;
  const oldFile = center.querySelector(".fe-file"), fileTop = oldFile ? oldFile.scrollTop : 0;
  center.innerHTML = "";
  center.classList.add("fe-view");
  center.append(h("div", { class: "pipe" }, argsRow(), missingBanner(),
    h("div", { class: "fe-body" }, F.src === "file" ? null : tree(), fileView()), changesPanel()));
  const t = center.querySelector(".fe-tree");
  if (t) t.scrollTop = treeTop;
  const fv = center.querySelector(".fe-file");
  if (fv) fv.scrollTop = fileTop;
}

// ---- Draft controls ----
function reset() {
  clearInterval(F.timer);
  toolActivity("file-explorer", null);
  if (S.blocker === PACK_BLOCKER) S.blocker = null;
  for (const k of Object.keys(changes)) delete changes[k];
  for (const k of Object.keys(VERSIONS)) delete VERSIONS[k];
  Object.assign(F, { src: "install", sel: TEX + "u0789p1.ftex", mip: 0, pack: null, timer: null, ...freshVersion() });
}
// Every version's list on disk made again from the draft's switch (the member's CPK kept at its
// end), and the editor's unwritten edits dropped with it.
function resetList() {
  for (const v of [F, ...Object.values(VERSIONS)]) { v.written = v.order = null; v.orderEdited = false; }
}
function draftControls() {
  return [
    h("label", { class: "cb" }, "DpFileList.bin ",
      combo([["ok", "lists only CPKs download holds"], ["missing", "lists 4cc_90_test.cpk, missing"]],
        D.listMissing ? "missing" : "ok", v => { D.listMissing = v === "missing"; resetList(); })),
    button("Reset the samples", () => { reset(); render(); }),
    collapsing("file-explorer/walk", "What to look at", () => WALK.map(([what, how]) => h("div", {}, strong(what), " ", how)))];
}
const WALK = [
  ["the tree", "each path once, from the CPK that wins it, named at the right; +N counts the hidden copies (rest on it for their CPKs): UniformParameter.bin has 18"],
  ["a texture", "u0789p1.ftex, /dbg/'s first kit: its picture by mip level, Export as PNG or DDS, Replace (a PNG converted to BC1)"],
  ["your changes", "the green rows, listed at the bottom: Pack writes your CPK into download and puts it last in the list; a name another listed CPK has is refused (try 4CC_63_midcup); Take out, then Pack, removes a file from your CPK, and with nothing left Pack becomes Remove"],
  ["Add a file…", "beside Pack: a file from disk at a game path you type (the sample, a sixth /dbg/ kit, u0789p6.ftex, no CPK of the install holds); it joins the tree once packed"],
  ["the load order", "DpFileList.bin, the tree's first row: move, remove, Write the list (the old one kept as .bak); the tree follows the list on disk, so an unwritten edit changes nothing there"],
  ["a missing CPK", "set DpFileList.bin to the missing CPK: the banner, the tree with Data's files alone, the list's red row"],
  ["a wrapped file", "StadiumWeight.bin, WESYS-wrapped: Extract writes it unwrapped, and Replace wraps the new copy again with its own first three bytes"],
  ["a CPK on its own","Open a CPK…: Data\\dt10_x64.cpk, read only, its WESYS-wrapped database files"],
  ["a loose file", "Open a file…: a texture from disk, no tree"],
];

const screen = () => "main";
function linkKeys() {
  const k = {};
  if (F.src !== "install") k.open = F.src;
  if (D.listMissing) k.list = "missing";
  if (F.sel !== firstSel(F.src)) k.sel = F.sel === "#order" ? "order" : F.sel;
  if (F.packed) k.packed = "1";
  const w = document.querySelector("#overlay .window[data-dlg]");
  if (w && DLGS.includes(w.dataset.dlg)) k.dialog = w.dataset.dlg;
  return k;
}
const DLGS = ["replace", "add"];
const linkWarn = what => console.warn("file-explorer link: " + what);
function linkOpen(scr, keys) {
  syncVersion();
  if (scr !== "main") linkWarn("unknown screen " + scr);
  if (keys.open !== undefined) { if (["cpk", "file"].includes(keys.open)) openSource(keys.open); else linkWarn("open=" + keys.open); }
  if (keys.list !== undefined) { if (keys.list === "missing") { D.listMissing = true; resetList(); } else linkWarn("list=" + keys.list); }
  if (keys.packed === "1") finishPack(typedName());
  if (keys.sel !== undefined) {
    if (keys.sel === "order") F.sel = "#order"; else if (fileOf(keys.sel)) F.sel = keys.sel; else linkWarn("sel=" + keys.sel);
  }
  // Replace is the selected file's; both dialogs belong to the install.
  if (keys.dialog !== undefined) {
    if (F.src === "install" && keys.dialog === "add") askImport(null);
    else if (F.src === "install" && keys.dialog === "replace" && fileOf(F.sel)) askImport(F.sel);
    else linkWarn("dialog=" + keys.dialog);
  }
}

registerTool({ id: "file-explorer", css: FILE_EXPLORER_CSS, draw: drawView,
  controls: draftControls, screen, linkKeys, linkOpen,
  // The screens scripts/drafts/draft_shots.py captures, as the links this view writes.
  shots: ["file_explorer/main", "file_explorer/main?sel=order", "file_explorer/main?list=missing",
    "file_explorer/main?packed=1", "file_explorer/main?open=cpk", "file_explorer/main?open=file",
    "file_explorer/main?sel=common%2Fcharacter0%2Fmodel%2Fcharacter%2Funiform%2Fteam%2FUniformParameter.bin",
    "file_explorer/main?sel=Asset%2Fmodel%2Fcharacter%2Funiform%2Ftexture%2F%23windx11%2Fu0789g1.ftex&packed=1",
    "file_explorer/main?dialog=replace", "file_explorer/main?dialog=add",
    "file_explorer/main?sel=common%2Fetc%2Fpesdb%2FStadiumWeight.bin&dialog=replace"] });
})();
