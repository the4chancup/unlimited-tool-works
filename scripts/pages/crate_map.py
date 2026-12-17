"""Writes `docs/web/crate_map.html`: the workspace's crates as an SVG of layers, every
dependency between workspace crates as an arrow (normal dependencies only, not dev or build),
read from `cargo metadata` so the picture is the manifests' truth. Hovering a crate highlights
what it uses and what uses it. The commit wrapper (`bonsai.toml`, `[commit]`) runs it for every commit that
changes a `Cargo.toml` or this script (a merge only when its conflicts are generated pages
alone, this one among them) and puts the page in that commit; `just
crate-map` runs it by hand, from the repository root."""
import html
import json
import math
import os
import random
import subprocess
import sys

meta = json.loads(subprocess.run(["cargo", "metadata", "--no-deps", "--format-version", "1"],
                                 capture_output=True, text=True, check=True).stdout)
names = {p["name"] for p in meta["packages"]}
deps = {}
folder = {}
description = {}
manifest = {}
for p in meta["packages"]:
    path = p["manifest_path"].replace("\\", "/").split("/crates/")[-1]
    if path.startswith("dev/"):
        continue
    folder[p["name"]] = path.split("/")[0]
    description[p["name"]] = p.get("description") or ""
    manifest[p["name"]] = "crates/" + path
    deps[p["name"]] = sorted({d["name"] for d in p["dependencies"]
                              if d["name"] in names and d["kind"] is None})

# What the binary links: everything reachable from `studio`.
reach, todo = set(), ["studio"]
while todo:
    name = todo.pop()
    if name not in reach:
        reach.add(name)
        todo.extend(deps[name])

WIDGET_LIBS = ["color_tools", "export_grid", "team_widgets"]
TOOLS = sorted(n for n, f in folder.items() if f == "tools")
LIBS = sorted(n for n, f in folder.items() if f == "libs" and n not in WIDGET_LIBS)


def depth_in(name, group):
    # Longest path up to a crate of `group` no other of them uses: each as high as it can go,
    # one row under the lowest of the group that uses it. As low as they go instead, the libs
    # that use nothing all sat on the bottom row, however far from the tools that use them.
    above = [n for n in group if name in deps[n]]
    return 1 + max(depth_in(n, group) for n in above) if above else 0


def depth_rows(label, group):
    # `group` in rows by `depth_in`, the first row carrying `label` and the others sharing its
    # band, so a crate never uses one beside it: an arrow along a row runs under both boxes.
    deepest = max(depth_in(n, group) for n in group)
    return [(label if depth == 0 else "", sorted(n for n in group if depth_in(n, group) == depth))
            for depth in range(deepest + 1)]


ROWS = [
    ("The binary", ["studio"]),
    ("Tools", TOOLS),
    *depth_rows("Widget libs", WIDGET_LIBS),
    ("Platform", ["studio_core"]),
    *depth_rows("Libs", LIBS),
]

BOX_W, BOX_H, GAP, ROW_H, LEFT, TOP = 104, 30, 10, 84, 130, 40
WIDTH = LEFT + max(len(r) for _, r in ROWS) * (BOX_W + GAP) + 30
HEIGHT = TOP + len(ROWS) * ROW_H + 20

# A crate's description is drawn on one line above the chart, as wide as it: a longer one
# wraps and pushes the chart down while the pointer moves. Measured in Chromium with Segoe UI
# at 15 px, the name and description drew at 6.6 to 7.3 px a character; 9 leaves room for a
# wider fallback font. The fix goes to the crate's `description` in its Cargo.toml.
PX_PER_CHAR = 9
limit = WIDTH // PX_PER_CHAR
lengths = {name: len(name) + 1 + len(text) for name, text in description.items()}
too_long = [name for name, length in lengths.items() if length > limit]
for name in too_long:
    print(f"crate_map: {name}'s description is {lengths[name]} characters with its name, over "
          f"the {limit} that fit on one line: shorten `description` in {manifest[name]}",
          file=sys.stderr)
if too_long:
    sys.exit(1)


def band_of(name):
    if name == "studio":
        return "studio"
    if name in TOOLS:
        return "tools"
    if name in WIDGET_LIBS:
        return "widget"
    if name == "studio_core":
        return "core"
    return "libs"


def place(rows):
    # Each crate's box corner: rows top to bottom, each row centred.
    pos = {}
    for index, (_, row) in enumerate(rows):
        span = len(row) * BOX_W + (len(row) - 1) * GAP
        x0 = LEFT + ((WIDTH - LEFT - 30) - span) / 2
        for column, name in enumerate(row):
            pos[name] = (x0 + column * (BOX_W + GAP), TOP + index * ROW_H)
    return pos


def implied(source, target):
    # Whether `source` also reaches `target` through another crate: its arrow repeats what a
    # longer path already shows, so the page draws it only while either end is highlighted.
    todo, seen = [d for d in deps[source] if d != target], set()
    while todo:
        name = todo.pop()
        if name == target:
            return True
        if name not in seen:
            seen.add(name)
            todo.extend(deps[name])
    return False


IMPLIED = {(source, target) for source, targets in deps.items() for target in targets
           if implied(source, target)}
SHOWN = [(source, target) for source, targets in deps.items() for target in targets
         if (source, target) not in IMPLIED]


def ends(pos, arrow):
    # An arrow drawn at rest as a straight line from its crate's bottom edge to its target's
    # top edge.
    (sx, sy), (tx, ty) = pos[arrow[0]], pos[arrow[1]]
    return sx + BOX_W / 2, sy + BOX_H, tx + BOX_W / 2, ty


def arrow_length(pos):
    return sum(math.hypot(x2 - x1, y2 - y1)
               for x1, y1, x2, y2 in (ends(pos, arrow) for arrow in SHOWN))


# The arrow pairs that can cross: no crate in common, and rows in common. A crate's row never
# changes while the rows are ordered, so the pairs are found once.
ROW_OF = {name: index for index, (_, row) in enumerate(ROWS) for name in row}
CROSSABLE = [(a, b) for i, a in enumerate(SHOWN) for b in SHOWN[i + 1:]
             if not set(a) & set(b)
             and max(ROW_OF[a[0]], ROW_OF[b[0]]) < min(ROW_OF[a[1]], ROW_OF[b[1]])]


def crossings(pos):
    # Two arrows cross when their left-to-right order flips between the top and the bottom of
    # the height they share.
    count = 0
    for a, b in CROSSABLE:
        ax1, ay1, ax2, ay2 = ends(pos, a)
        bx1, by1, bx2, by2 = ends(pos, b)
        top, bottom = max(ay1, by1), min(ay2, by2)

        def gap(y):
            ax = ax1 + (ax2 - ax1) * (y - ay1) / (ay2 - ay1)
            bx = bx1 + (bx2 - bx1) * (y - by1) / (by2 - by1)
            return ax - bx

        if gap(top) * gap(bottom) < 0:
            count += 1
    return count


# A crossing costs as much as this much more arrow length. With ten starts, 25, 50 and 100 px
# settled on the same order, shorter and with fewer crossings than length alone found.
CROSSING_WEIGHT = 50


def cost(pos):
    return arrow_length(pos) + CROSSING_WEIGHT * crossings(pos)


def arrange(rows):
    # Orders each row so the arrows come out short and cross little: the best order is
    # NP-hard to find, but rows this small take a local search. Barycentre sweeps (each crate
    # under the mean of the crates it is linked to) give the start, then single moves of a
    # crate to another place in its row are kept while one lowers the cost.
    linked = {name: set() for name in deps}
    for source, target in SHOWN:
        linked[source].add(target)
        linked[target].add(source)
    labels = [label for label, _ in rows]
    order = [list(row) for _, row in rows]

    def current():
        return list(zip(labels, order))

    for _ in range(4):
        pos = place(current())
        for row in order:
            row.sort(key=lambda name: sum(pos[other][0] for other in linked[name])
                     / max(len(linked[name]), 1))
    best = cost(place(current()))
    improved = True
    while improved:
        improved = False
        for row in order:
            for start in range(len(row)):
                for end in range(len(row)):
                    if start == end:
                        continue
                    row.insert(end, row.pop(start))
                    now = cost(place(current()))
                    if now < best - 1e-6:
                        best, improved = now, True
                    else:
                        row.insert(start, row.pop(end))
    return current()


def best_order(rows):
    # The search stops at the first order no single move improves, and with crossings in the
    # cost those orders differ widely between starts: ten starts, the rows by name and nine
    # shuffles from a fixed seed (the same map every run), keep the cheapest.
    shuffle = random.Random(0)
    starts = [rows] + [[(label, shuffle.sample(row, len(row))) for label, row in rows]
                       for _ in range(9)]
    return min((arrange(start) for start in starts), key=lambda order: cost(place(order)))


ROWS = best_order(ROWS)
pos = place(ROWS)
svg = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {WIDTH} {HEIGHT}" '
       f'width="{WIDTH}" height="{HEIGHT}" font-family="Segoe UI, sans-serif">',
       '<defs><marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="6" '
       'markerHeight="6" orient="auto-start-reverse"><path d="M0,0 L10,5 L0,10 z" '
       'fill="context-stroke"/></marker></defs>']
# One band per label, the lib rows under "Libs" sharing theirs.
bands = []
for index, (label, row) in enumerate(ROWS):
    if label:
        bands.append([label, band_of(row[0]), index, index])
    else:
        bands[-1][3] = index
for label, band, first, last in bands:
    y = TOP + first * ROW_H - 18
    height = (last - first + 1) * ROW_H - 10
    svg.append(f'<rect x="10" y="{y}" width="{WIDTH - 20}" height="{height}" rx="2" '
               f'class="band {band}"/>')
    svg.append(f'<text class="band-label" x="22" y="{y + 30}" font-size="15" '
               f'font-weight="600">{html.escape(label)}</text>')
svg.append('<g id="edges">')
for source, targets in deps.items():
    sx, sy = pos[source]
    for target in targets:
        tx, ty = pos[target]
        x1, y1 = sx + BOX_W / 2, sy + BOX_H
        x2, y2 = tx + BOX_W / 2, ty
        if ty == sy:
            # Same row (a lib using a lib beside it): arc under the row.
            y1 = y2 = sy + BOX_H
            d = f"M{x1},{y1} C{x1},{y1 + 40} {x2},{y2 + 40} {x2},{y2}"
        else:
            mid = (y1 + y2) / 2
            d = f"M{x1},{y1} C{x1},{mid} {x2},{mid} {x2},{y2}"
        kind = "edge implied" if (source, target) in IMPLIED else "edge"
        svg.append(f'<path class="{kind}" data-from="{source}" data-to="{target}" d="{d}" '
                   f'fill="none" stroke-width="1.2" marker-end="url(#arrow)"/>')
svg.append('</g><g id="nodes">')
for name, (x, y) in pos.items():
    outside = name not in reach
    dash = ' stroke-dasharray="4 3"' if outside else ""
    about = html.escape(description[name], quote=True)
    svg.append(f'<g class="node{" outside" if outside else ""}" data-name="{name}" '
               f'data-about="{about}">'
               f'<title>{name}: {about}</title>'
               f'<rect x="{x}" y="{y}" width="{BOX_W}" height="{BOX_H}" rx="2"{dash}/>'
               f'<text x="{x + BOX_W / 2}" y="{y + 20}" font-size="12" '
               f'text-anchor="middle">{name}</text></g>')
svg.append("</g></svg>")

page = f"""<!doctype html>
<!-- Generated by scripts/pages/crate_map.py from the workspace's Cargo.toml files: do not edit this
     file by hand, since the next run overwrites it: the commit wrapper redraws it in the commit
     that changes them. -->
<html lang="en"><head><meta charset="utf-8"><title>Unlimited Tool Works: crate layers</title>
<style>
/* Dark by default; the button switches to light, remembered in this browser. */
:root {{ --page: #1b1d21; --text: #e2e2e2; --soft: #a8abb0; --hint: #7d8187;
  --studio: #3b3352; --tools: #24394f; --widget: #26402c; --core: #4a3b22; --libs: #2e3034;
  --band-label: #c4c7cc; --edge: #9a9da3; --edge-rest: 0.3;
  --box: #2a2d33; --box-line: #9aa0a8; --box-text: #ececec;
  --out-box: #222428; --out-line: #5f636a; --out-text: #8a8e94;
  --uses: #4c9aff; --usedby: #f0a040; --code: #2a2d33; }}
:root[data-theme="light"] {{ --page: #fff; --text: #222; --soft: #444; --hint: #888;
  --studio: #e8e0f5; --tools: #dcecf9; --widget: #e2f3e4; --core: #fbecd6; --libs: #eeeeee;
  --band-label: #444; --edge: #7a7a7a; --edge-rest: 0.22;
  --box: #fff; --box-line: #555; --box-text: #222;
  --out-box: #f6f6f6; --out-line: #aaa; --out-text: #888;
  --uses: #1f6fd1; --usedby: #d9822b; --code: #f0f0f0; }}
body {{ font-family: "Segoe UI", sans-serif; margin: 24px; color: var(--text);
  background: var(--page); }}
h1 {{ font-size: 20px; margin: 0 0 6px; }}
p {{ margin: 4px 0; font-size: 14px; color: var(--soft); max-width: 1100px; }}
code {{ background: var(--code); padding: 0 3px; border-radius: 2px; }}
#theme {{ position: absolute; top: 24px; right: 24px; font: inherit; font-size: 13px;
  color: var(--text); background: var(--code); border: 1px solid var(--out-line);
  border-radius: 2px; padding: 3px 10px; cursor: pointer; }}
.band {{ opacity: 0.55; }}
/* The dark bands at the light ones' distance from their page (CIELAB delta E 3 to 9 in
   both themes): brighter, they outweighed the arrows. */
:root:not([data-theme="light"]) .band {{ opacity: 0.35; }}
.band.studio {{ fill: var(--studio); }} .band.tools {{ fill: var(--tools); }}
.band.widget {{ fill: var(--widget); }} .band.core {{ fill: var(--core); }}
.band.libs {{ fill: var(--libs); }}
.band-label {{ fill: var(--band-label); }}
.edge {{ stroke: var(--edge); opacity: var(--edge-rest); transition: opacity .1s; }}
.node rect {{ fill: var(--box); stroke: var(--box-line); }}
.node text {{ fill: var(--box-text); }}
.node.outside rect {{ fill: var(--out-box); stroke: var(--out-line); }}
.node.outside text {{ fill: var(--out-text); }}
svg.focus .edge, svg.focus .node {{ opacity: 0.12; }}
svg.focus .edge.uses {{ opacity: 1; stroke: var(--uses); stroke-width: 2; }}
svg.focus .edge.usedby {{ opacity: 1; stroke: var(--usedby); stroke-width: 2; }}
/* An arrow a longer path already implies: drawn only while an end is highlighted. Hidden
   by opacity, not display: display cannot transition, so it appeared at once while the
   other arrows faded in. */
.edge.implied, svg.focus .edge.implied {{ opacity: 0; }}
svg.focus .edge.implied.uses, svg.focus .edge.implied.usedby {{ opacity: 1; }}
svg.focus .node.on {{ opacity: 1; }}
.node {{ cursor: pointer; }}
.node.pinned rect {{ stroke: var(--uses); stroke-width: 2.5; }}
/* As wide as the chart, not the intro's measure: a description that wrapped pushed the chart
   down a line while the pointer moved over it. */
#about {{ min-height: 1.4em; font-size: 15px; color: var(--text); width: {WIDTH}px;
  max-width: none; }}
#about b {{ margin-right: 6px; }}
#about .hint {{ color: var(--hint); }}
.key span {{ display: inline-block; width: 22px; height: 3px; vertical-align: middle;
  margin: 0 4px 0 14px; }}
.key .uses {{ background: var(--uses); }} .key .usedby {{ background: var(--usedby); }}
</style>
<script>
// Before the body draws, so a light choice never flashes dark first.
if (localStorage.getItem("crate_map_theme") === "light")
  document.documentElement.dataset.theme = "light";
</script></head><body>
<button id="theme" type="button"></button>
<h1>Unlimited Tool Works: how the crates depend on each other</h1>
<p>Every arrow points from a crate to one it uses: normal dependencies from the manifests,
dev-dependencies left out. Rows run from the binary at the top to the libs at the bottom,
and within the libs a row uses only rows below it. Dashed crates are not linked into the
binary, <code>UTW</code>. An arrow that a longer path already implies, such as
<code>save_editor</code> to <code>studio_core</code> through <code>team_widgets</code>, is
drawn only while a crate at either end is highlighted.</p>
<p class="key">Click a crate to keep it highlighted and add it to the page address
(<code>#save_editor</code>); click it again to let go. Arrows:<span class="uses"></span>what it uses
<span class="usedby"></span>what uses it</p>
<p id="about"><span class="hint">Hover over a crate to see what it does.</span></p>
{"".join(svg)}
<script>
const themeButton = document.getElementById("theme");
function labelTheme() {{
  const light = document.documentElement.dataset.theme === "light";
  themeButton.textContent = light ? "Dark theme" : "Light theme";
}}
themeButton.addEventListener("click", () => {{
  const light = document.documentElement.dataset.theme !== "light";
  if (light) document.documentElement.dataset.theme = "light";
  else delete document.documentElement.dataset.theme;
  localStorage.setItem("crate_map_theme", light ? "light" : "dark");
  labelTheme();
}});
labelTheme();
const svg = document.querySelector("svg");
const edges = [...svg.querySelectorAll(".edge")];
const nodes = [...svg.querySelectorAll(".node")];
const about = document.getElementById("about");
const hint = about.firstElementChild;
// The crate a click or the address chose; a hover shows another only while it lasts.
let pinned = null;
// Leaving a box waits before the map falls back to the pinned one (or to none): moving
// from one box to the next crossed the gap between them, and the whole map flickered.
const HOVER_OFF_MS = 150;
let leaving = null;
function show(name) {{
  for (const edge of edges) edge.classList.remove("uses", "usedby");
  const node = nodes.find(n => n.dataset.name === name);
  if (!node) {{
    svg.classList.remove("focus");
    about.replaceChildren(hint);
    return;
  }}
  svg.classList.add("focus");
  const on = new Set([name]);
  for (const edge of edges) {{
    if (edge.dataset.from === name) {{ edge.classList.add("uses"); on.add(edge.dataset.to); }}
    if (edge.dataset.to === name) {{ edge.classList.add("usedby"); on.add(edge.dataset.from); }}
  }}
  for (const other of nodes) other.classList.toggle("on", on.has(other.dataset.name));
  about.innerHTML = "";
  const title = document.createElement("b");
  title.textContent = name;
  about.append(title, node.dataset.about);
}}
function pin(name) {{
  pinned = nodes.some(n => n.dataset.name === name) ? name : null;
  for (const node of nodes) node.classList.toggle("pinned", node.dataset.name === pinned);
  show(pinned);
  // replaceState, not location.hash: a click is no page to go back to. The address is
  // absolute: a viewer that adds a <base> (htmlpreview.github.io points it at the raw file)
  // resolves a relative one against another origin, which replaceState refuses.
  const address = location.href.split("#")[0] + (pinned ? "#" + pinned : "");
  history.replaceState(null, "", address);
}}
for (const node of nodes) {{
  node.addEventListener("mouseenter", () => {{
    clearTimeout(leaving);
    show(node.dataset.name);
  }});
  node.addEventListener("mouseleave", () => {{
    leaving = setTimeout(() => show(pinned), HOVER_OFF_MS);
  }});
  node.addEventListener("click", event => {{
    event.stopPropagation();
    pin(node.dataset.name === pinned ? null : node.dataset.name);
  }});
}}
// A click anywhere else on the page lets go, but not one on a control with a job of its own
// (the theme button, a link).
document.addEventListener("click", event => {{
  if (!event.target.closest("button, a")) pin(null);
}});
const fromAddress = () => decodeURIComponent(location.hash.slice(1));
// A crate typed after # in an open tab changes only the hash: no reload, so listen for it.
window.addEventListener("hashchange", () => pin(fromAddress()));
pin(fromAddress());
</script></body></html>
"""
OUT = "docs/web/crate_map.html"
with open(OUT + ".new", "w", encoding="utf-8", newline="\n") as f:
    f.write(page)
os.replace(OUT + ".new", OUT)
print("wrote", OUT, f"{len(pos)} crates,", sum(map(len, deps.values())), "arrows")
