# Unlimited Tool Works: Core plan: GUI design

> **Plan:** work not built yet (the open phase's sections may be partly built). What the suite does now is described in `docs/spec/`.

## GUI Design

### Shell layout

What exists of this is in `spec/core/gui.md` "Shell layout".

A shell built with egui panels: a left sidebar, a tool view, and a one-row status bar under both.
The tool view belongs to each tool; pipeline tools subdivide it into grid, toolbar, and log panel
(other tools, e.g. the save editor, use it differently). The status bar belongs to the shell.

```
┌──────────┬──────────────────────────────────────────────┐
│          │                                              │
│  [logo]  │   Tool view (fills remaining space)          │
│          │                                              │
│  PES 19▾ │   ┌────────────────────────────────────────┐ │
│          │   │ Team grid (scrollable)                 │ │
│  ──────  │   │  /aa/ [714]  [01][02][03][□][□]    [GK][K1]  │ │
│ ▌ TEAM   │   │  /bb/ [???]  [01][02][03][04][05]  [GK][K1]│ │
│   SAVE   │   │  /cc/ [809]  [01][□][□][□][□]      [GK][K1]    │ │
│   UPGR   │   └────────────────────────────────────────┘ │
│  (STAD)  │   [run strip]              [Compile ▾]    │
│  (⋯)     │   ┌────────────────────────────────────────┐ │
│          │   │ Log panel (scrolling, collapsible)     │ │
│  ──────  │   │ - Warning - Nested folders ...         │ │
│ [?][gear]│   │ - /cc/ processed                       │ │
│          │   └────────────────────────────────────────┘ │
├──────────┴──────────────────────────────────────────────┤
│ ⚠ Settings could not be saved    Compiled 48 · [Open output] │
└─────────────────────────────────────────────────────────┘
```

The sidebar lists the registered tools in registry order (today the Compiler, the Save
editor, the Ruleset editor, the Export upgrader), then the planned ones in parentheses here,
grayed in the window ("Sidebar").

The window's opening size and fit, and its scaling under the design width, are built:
`spec/core/gui.md` "Shell layout", the paragraphs "The window's size" and "Scaling with the
width".

**A window larger than the default.** A tool view is calibrated for the default window (1280 ×
780 for the main tools), and a larger window changes none of its layout: no panel grows, and the
layout keeps the arrangement it has at the default size, centred across the pane at its top,
the room on either side and below it left empty.

What can scroll at the default size is the exception. A panel whose content can outgrow it in
the default window, so that it scrolls there, may take a larger window's extra width and height,
so it shows more of what it holds (more rows, more columns, more of a long name), while what it
holds keeps the layout it has at the default size. One that grows in width grows by the same
amount on each side, so the rows above and below it, which keep their size, stay centred where
they were. A panel whose content always fits at the default size takes nothing, even though it
scrolls in a window shorter than the default, since it would only show empty room: the Gameplan
screen's starter lists, which a roster never outgrows. Two panels that can scroll keep part of
their size:

- the Save editor's player list takes the extra height; its width stays;
- the log dock (Log panel) spans the window's width and keeps its 180-point height.

The Save editor's Squad screen (`plans/save_editor/editing_ui.md` "The Squad screen") and the Export upgrader's Files look, whose two columns share the extra width
equally, show more columns; the Team compiler's export grid and the Ruleset editor's section
rail show more rows. The Ruleset editor's preview, while it shows, stands at the pane's right
edge as wide as the data block's 100 columns (the writer's wrap width), at every window size,
and takes the extra height. The rail and the section keep the width they have without it and
stand centred in what is left, or from its left edge, the section narrower, where that is too
little; with the preview hidden, the editor is centred like any view. We do not let the
preview fill the extra width, because the section then keeps the default window's narrow
share beside it, narrower than without the preview. The default window keeps the 100 columns
too, though its section is then narrow: the preview there is for a quick look, and a member
who works with it open maximizes the window.

A tool's own bars (the Save editor's toolbar, the Ruleset editor's top and bottom bars, the
Compiler's legend and run bar) are part of its view: they keep their default width and stand
centred with it, the Save editor's event logo at the end of its toolbar. The Ruleset editor
with its preview shown is the exception: its bars span the pane, the preview stands at the
pane's right edge, and the rail and the form keep their default width, centred in the room
the preview leaves, or filling that room where it is narrower.

Dialogs, the help window included, open centred on the window. The Save editor's floating
windows open against the window's edges, as at the default size: the Comparator, Apply
aesthetics patch and Team file interchange at the right, Live AATF's window at the bottom
right, Copy/swap stats at the bottom centre. So in a larger window they take the room beside
the centred view rather than covering it.

While open, the help window stays above every other window whatever is clicked: the Save
editor's floating windows, the Compiler's detail window and a tool's start page included. Only
a dialog, a menu and a tooltip stand above it. Left to egui, a click on a
window it overlaps would lift that window over the text the member opened the help to read.

We do not spread a view over a wider window, because a layout drawn for one size reads worse
at another, and each size would then need a look of its own: the Save editor's Player
assignments chips grow to some 800 points for a name of 15 characters, and its Stats screen's
three columns drift apart. A panel that can scroll at the default size is the exception
because the room lets it show what it would otherwise hide, where a panel that only grows shows empty room. The help window does
not take the room either: it first opens at its own size ("Help window"), since its text
reflows, and a page as wide as a large window is hard to read. We centre the layout rather
than keep it at the pane's left, so that on a large monitor it sits in the middle of the
screen, where the dialogs and the help window open, rather than beside an empty band a third
of the window wide.

**The graphics backend.** On Windows the window draws through Direct3D 12, with OpenGL as the
fallback where it is missing; Vulkan is not asked for.

eframe's wgpu would try Vulkan first, and a driver whose Vulkan crashes takes the program down
before the window shows, beyond any fallback. Intel's HD Graphics 620 driver (31.0.101.2137)
faults in `igvk64.dll` while wgpu creates its first descriptor pool, on every start (0.0.1's
clean-machine check, 2026-11-02), where Direct3D 12 and OpenGL start on the same laptop every
time. Direct3D 12 is the interface Windows 10 and 11 graphics drivers are built and tested
against first.

The `WGPU_BACKEND` variable still picks one (`vulkan`, `dx12`, `gl`), for a member asked to try
another. Elsewhere the backends stay wgpu's defaults.

Direct3D 12 presents through a DirectComposition swap chain (wgpu's
`Dx12SwapchainKind::DxgiFromVisual`), not wgpu's default of one made on the window's handle.
While the window is resized, Windows keeps showing the last frame until the next one arrives
at the new size. A handle's swap chain stretches that frame over the whole window, so on
every step of a drag everything away from the window's middle jumps and comes back (the
sidebar's lower icons by two points; 230 of 231 captures of a scripted drag, 2026-11-17). A
composition swap chain leaves the frame at its size in the top left, so nothing moves, and
only the strip the window grew by stays unpainted until the next frame (0 of 231). Windows
fills that strip near-black (24), which the dark panel (27) hides; the light theme shows it
as a thin dark line at the growing edge on about one step in five, still less than the whole
UI jumping. Turning
vsync off instead only thinned the jumps out (6 to 22 of about 100 captures), and would let
an animation repaint as fast as the graphics card allows. A capture by `PrintWindow`, which
the built-window checks use, still sees the window. RenderDoc cannot capture a composition
swap chain: `WGPU_DX12_PRESENTATION_SYSTEM=hwnd` brings the handle's back for a debugging
session.

**Window size classes.** The main tools share one window size: switching between them never
resizes the window. A special tool, one whose use calls for another size, declares its own
(`StudioTool::window_size`, `None` for the main tools): today only the Music player, compact so
a streamer places it beside the PES window, its design size set with its view's draft. A
special tool's design width is its declared width, and its minimum its own.

The shell remembers each class's last size and position, across runs, as most desktop programs
do. Switching from a tool of one class to a tool of the other restores the other class's place
(its declared size, centered, the first time), so a streamer's compact window comes back where
they left it. The window opens in the class of the tool it opens on (the last active one,
ST-RUN-02), at that class's remembered place. A class never used opens at its design size
(1280 × 780 for the main class, a special tool's declared size), fitted and centered as a first
start is (`spec/core/gui.md` "The window's size").

**A place out of reach.** A remembered size larger than every monitor reopens at the largest
monitor's size. eframe's creation clamp (`clamp_size_to_monitor_size`, on by default) is kept,
so a window stretched over two monitors reopens no wider than the largest monitor once one is
unplugged. The window may still stand partly past that monitor's edge; the title-bar check
below keeps it within reach.

A remembered place whose title bar lies on no monitor now (a second monitor unplugged) is
dropped for the fit, so the window is never opened out of reach. The check runs on the first
frame, because `monitor_size` names only the window's own monitor, without its origin, and
eframe 0.37 reaches winit's list of monitors only once the window exists (`DECISIONS.md`,
"eframe 0.37 gives the shell the monitor list only once the window exists"), through the
frame's window (`Frame::winit_window`, then `available_monitors`). So the window is created at
the remembered place unchecked, and the first frame tests it against every monitor's
rectangle, in the screen's pixels.

A window created off every monitor is out of sight, so its move to the fit is not seen as a
jump. The exception is a desk whose scales changed with the unplugging (a place on a 200%
monitor, a 100% primary left): there winit's conversion of the creation position with the
primary's scale lands the window on a monitor for that one frame, the same one-frame correction
a mixed-scale desk sees below.

The check is one pure function, which the first frame calls with the window's list and the
tests call with a list of their own (a function pointer on the shell, the one seam, since a
test's frame has no window). It asks whether the title bar overlaps a monitor's rectangle, the
title bar being the window's width over the top 32 pixels at 100%, scaled by that monitor's own
scale (the window's size in pixels once it sits there). An empty list, a frame with no window to
ask, trusts the place.

**The record.** Both places are shell state in the settings file, `window_main` and
`window_special`, each a list of six numbers `[x, y, width, height, scale, maximized]`:

- the outer position in the screen's physical pixels, because a point is a different number of
  pixels on each monitor and Windows and X11 place windows in pixels;
- the inner size in points at zoom 1 (its pixels over the monitor's scale), the size a window
  keeps when the OS moves it to a monitor of another scale, never in the shell's zoomed points,
  which would reopen a window closed under the design width wider by the zoom;
- the monitor's scale factor when the place was recorded;
- whether the window was maximized (below).

The shell reads the place every frame, keeping the last normal one: not minimized, maximized or
fullscreen, the rects known, and not the frame where a queued zoom lands. That frame reports its
rects at the zoom before it: its inner rect and `screen_rect` differ there by a pixel or more,
against a rounding error on every other frame.

The shell writes the place when the class is left and when the window closes (`App::on_exit`),
and opens the window at it:

- the window is created there (`with_position` with the pixels over the record's scale,
  `with_inner_size`, not centered);
- the first frame, the place on a monitor, sends the outer position again in its own points,
  the pixels over the frame's pixels per point. That is a no-op where the creation landed right,
  and the correction on a mixed-scale desk, where winit converts the creation position with the
  primary monitor's scale.

Not a move from a centered creation: eframe shows the window after the first frame's paint and
applies that frame's viewport commands after the show, so the member would see the jump. Not
eframe's own window persistence either: its `persistence` feature writes a file of its own
outside the data location (a portable install keeps everything beside the exe), knows one
window size, not two, and stores the size in zoomed points.

**A maximized window.** A window closed maximized reopens maximized, as most desktop programs
do, and its restore button gives back the normal place it had before:

- the record gains a sixth number, 1 when the window was maximized on its last frame that was
  not minimized (a member who minimizes a maximized window and closes it from the taskbar closed
  it maximized), else 0, while its first five stay the last normal frame's place;
- the window is created at that place and maximized (`ViewportBuilder::with_maximized`), so the
  OS keeps the place as the size to restore to;
- the first frame, after it sends the position again (above), sends the maximize again, on
  every platform. winit moves a maximized window by restoring it first (on Windows
  `set_outer_position` clears the maximized flag, a `ShowWindow(SW_RESTORE)`), and an X11
  window manager ignores the maximize asked of the window eframe keeps hidden until its first
  paint (egui-winit's own persistence maximizes after the first show for that reason).

For a maximized place the position is sent again only when the creation can have landed wrong,
that is when the record's scale differs from the primary monitor's (the scale winit converts
the creation position with) or from the frame's pixels per point (the window sits on a monitor
of another scale than the record's). Elsewhere the resend moves nothing and only restores the
shown window and maximizes it again, a faint but visible flicker. The maximize is still sent, a
no-op on Windows for a window already maximized and the needed one on X11. The resend is not
skipped for every maximized place, because on a mixed-scale desk the restore place, and the
monitor the window maximizes on, would stay wrong; there the window may be seen restoring and
maximizing again once.

A record of five numbers, written before the sixth existed, reads as not maximized. A place the
first frame finds on no monitor ends fitted and not maximized. The window was created maximized
before that check could run, so the first frame sends `Maximized(false)` ahead of the fit, a
visible jump we accept for a case as rare as an unplugged monitor (kept maximized, its restore
button would put the window back off every monitor).

On Wayland, where winit reports no window position and ignores a set one, nothing is recorded
and the window always opens fitted.

The shell draws only what is its own. Panels claim space in call order, so the status bar is
added first to span the full width, the sidebar next, and the central panel, whatever is left,
is handed to the active tool's `view()`:

```rust
impl eframe::App for StudioApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // Status bar: full width, under the sidebar too (added first)
        egui::Panel::bottom("status_bar").exact_size(24.0)
            .show(ui, |ui| self.render_status_bar(ui));

        // Left sidebar: the icon rail; the full sidebar opens over the view on hover
        egui::Panel::left("sidebar").exact_size(RAIL_WIDTH)
            .show(ui, |ui| self.render_sidebar(ui));

        // Central panel: the active tool's view, which lays itself out inside it
        egui::CentralPanel::default().show(ui, |ui| {
            self.tools[self.active].view(ui, &self.ctx);
        });
    }
}
```

A pipeline tool subdivides the `Ui` it is given with panels of its own, in the same claim
order: the log panel at the bottom, the toolbar above it, the grid in what remains. Since 0.34 a
panel's `show` takes any `Ui`, the whole-app one or a tool's (the older `show_inside` is
deprecated, and deprecations are errors here, `spec/core/gui.md` "egui version discipline"):

```rust
// team_compiler::view, inside `view()`; the log's `BottomDock` claims its own
// `Panel::bottom` (resizable, sized so its body first opens 180 high, the drafts'
// `logHeight`), so the dock's frame is one widget
self.log_panel.show(ui, &self.run.lines);
egui::Panel::bottom("toolbar").exact_size(32.0)
    .show(ui, |ui| toolbar::show(ui, &self.run));
egui::CentralPanel::default().show(ui, |ui| grid::show(ui, &self.rows));
```

The shell never draws a tool's log or toolbar: an envelope names no tool (`spec/core/architecture.md`
"Event system"), so a shell-owned log would have to guess whose run a line belongs to, and the
Save editor has no run to show. The widgets are `studio_core`'s (the progress grid, the log panel
and the run strip under `widgets/`, `architecture.md` "Crate structure"); where they are placed
is each tool's.

### Sidebar

Top to bottom:

1. **4cc logo**: the 4cc clover (the maintainer's `4cc-cloverleaf-logo.svg`: a dark green
   ring, `#129648`, around four light green leaves, `#8cc642`, the inside left clear), 28
   points across in the 32-point square the hover fills, the same in both themes since it
   is the cup's mark. The square keeps its place when the sidebar opens, centred in the
   icon cell in the rail and in the opened layer alike, so the hover that opens the layer
   moves nothing under the pointer.

   It is two glyphs of the symbols font, the ring at U+F100 and the leaves at U+F101 (private
   use; each one em across and centred on the line, so the font size is its diameter), drawn
   on one place in the palette's two clover greens. The font draws it sharp at every scale the
   UI takes and needs no image decoder, where a picture is one resolution, and the drafts draw
   the same glyphs from the same file. It replaced the word "4cc" in the accent colour, which
   stood in for it until the file was found.

   The logo doubles as the About click target. About is a small popup holding the *detailed*
   version block:

   - `<app> v1.4.0` (the display name, "Window title");
   - build kind (release, or `debug` from `cfg!(debug_assertions)`);
   - target triple;
   - data location;
   - selected PES version.

   The popup has a **Copy** button that puts exactly that block on the clipboard for a bug
   report, and links to the release page, the repository and the help.

   No version is shown beside the logo itself: the status bar already shows it 300 px away, and
   the icon rail has no room for it, so it would be the one element that came and went with the
   hover.
2. **PES version selector**: a *global* setting, not per-tool: the Compiler targets it,
   integrated conversion uses it as the destination format, and the Export upgrader, the Kit
   config editor, the Refs arranger and the match tracker read it. One setting, not one per
   tool: a member works on one cup's game across the tools, and a control in each tool would
   let the compiler target one version while the refs arranger targets another.

   **It shows the version only while the active tool targets it** (`StudioTool::
   targets_pes_version`, false unless a tool says otherwise). The Save editor and the
   Ruleset editor do not: an open save keeps its own version and reads that version's PES
   folder (`plans/save_editor/tactics.md` "Set PES path"), and a ruleset names no game. A selector
   reading PES 2019 beside an open PES 2017 save told members the editor would treat the
   save as PES 2019's. In those tools the selector stands in its place disabled and
   empty, in the rail and in the opened sidebar alike, uncoloured whatever the exe
   check found, its hover `This tool does not use the PES version`. Disabled and not
   absent: an empty gap under the logo read as something missing, and the selector keeping
   its box means the tool list under it never moves between tools, so a member's hand
   finds each icon where it was. Empty and not the version: a disabled `PES 2019`
   beside a PES 2017 save would raise the same question. The setting itself is untouched
   by which tool is shown: its Settings row stays, and so do the running-PES switch and
   its notice below.

   It is a compact dropdown. In the rail it shows its year alone (`21`), centred under the
   logo, with no arrow, the rail's 44 points holding the number alone; in the opened sidebar
   it shows the full name (`PES 2021`) at the left with the dropdown's arrow. A press on the
   rail's selector opens the sidebar at once (the hover delay skipped) and drops the list from
   the opened selector, so the list always shows the full names; the rail's own list, with two
   digits, would differ with how soon the press came after the hover.

   Changing it is blocked with a tooltip while any tool reports a `version_change_blocker` (the
   match tracker holding live memory addresses). A running compile doesn't block it, because a run
   reads its settings once, as it starts.
   - **Live exe check**: the selector is colored against the exe actually present in the resolved
     `pes_folder_path`, **red** when the folder exists but holds a `PES20XX.exe` of a *different*
     version (wrong selection or wrong path), **amber** when the folder is missing or holds no PES
     exe at all (likely invalid path); the tooltip names what was found. Re-checked on version/path
     changes and on window focus (a cheap single directory listing). This is the GUI rendering of
     the same condition the Compiler's `pes_version_mismatch` warning reports at compile time
     (the warning remains for the CLI).
   - **Auto-switch to the running PES** (desktop, wherever the running-PES probe reads processes:
     Windows, and Linux under Wine or Proton): a lightweight background poll watches for
     running `PES20XX.exe` processes. **Once per program life**, when a running PES's version
     differs from the selection, the selector switches to it automatically, primarily so the match
     tracker attaches to the right game without ceremony, announced via a status-bar notice.

     Once-per-life means a user who then switches away is never fought. A manual version change
     also consumes the auto-switch. If a `version_change_blocker` is active at detection time
     the switch is deferred until it clears (not consumed). If several PES versions are running,
     the first detected wins. The switch writes the ordinary persisted setting: the selector
     always reflects the setting, no shadow session state.

     The poll also knows the running exe's *path*. When its folder is another one than the resolved
     `pes_folder_path` (e.g. the selector sits red/amber while the real install runs from
     elsewhere), and not the same one in other letter case or spelling, the same notice offers a
     **"Fix PES path"** action that rewrites the PES folder
     from the running process, strictly opt-in via the notice's button, never applied
     automatically. It rewrites:
     - the main row, `pes_folder_path`, with the `**` placeholder put back where the folder's
       own name holds the running version's year (Browse's rule, so the fix keeps working
       across versions);
     - or, once any version has a folder of its own, the running version's own row, the folder
       stored as it is (an override row is taken as written; "Settings menu").

     The action is offered only when the exe's folder is a folder on this system: under Wine or
     Proton the probe reports the game's Windows path, which a Linux setting cannot use.
3. **Tool list**: vertical nav, one entry per tool: its icon at **24 points**, its label in the
   body text beside it once the sidebar opens (item 4), 6 points after the icon's 24-point box
   with 6 points of the row after the longest label (the draft's `.sidebar .tool` gap and
   `.rail .sel` padding), populated from the registered `StudioTool` list.

   The rail shows the icons alone, so they are drawn at about twice the body text (12.5) for
   the rail by itself to tell the tools apart, and at the same size and place in the opened
   sidebar, so nothing moves when it opens. 24 rather than larger because the rail is 56
   points wide and every entry is in it. At 24 the fourteen entries take 459 points of the
   756-point rail at the default 1280 × 780 window (30-point rows, 3 apart), leaving the logo,
   the version dropdown, the Report entry, the help and the gear their room. At 32 they would
   take 571 (38-point rows) with 12-point side margins, and a rail that overflows loses
   entries from sight.

   In a window too short for every entry, the tool entries scroll, by the wheel, between
   the sidebar's head (the logo, the version dropdown and the separator under them) and
   its tail (the separator and the Report, Help and Settings entries below it). Head and
   tail keep their places, in the rail and in the opened sidebar alike, and the opened
   sidebar's entries stand where the rail's do, scrolled as far. No scroll bar is drawn:
   the rail has no room for one. Entries and tail are never drawn over one another, and
   nothing is drawn over the status bar (0.0.2-side; the draft's `.tools-box` and
   `.tail-box`).

   The active tool is highlighted as a held toggle side is: the selection's fill and its
   1-point edge, `#1e7a9e` (the Control edges row; the draft's `.tool.on`), with no bar at
   its left. Every entry's icon is centred in the rail's 44-point cell, and the opened
   sidebar keeps it there.

   The suite's planned tools not in this build (the registry's, `architecture.md` "Tool plugin
   interface") are listed after the registered ones, grayed and not clickable, each tooltip
   saying "Coming soon™" and nothing more: the list communicates the suite roadmap.
4. **A rail that opens on hover**: the sidebar is always an icon-only rail (~56 px) beside the
   tool's view, which takes the rest of the window.

   The pointer resting on the rail opens the full sidebar (the labels, the version dropdown)
   **over** the tool's left edge, as a floating layer edged by the rail's own 1-point line on
   its right, without a shadow, never pushing or resizing the view under it.
   - The hover delay is short, 100 ms, so a pointer crossing the rail on its way elsewhere
     opens nothing. 150 and 120 felt slow, and a pointer that enters the rail and turns back
     out opens it at 120 as at 100, so the longer delay buys nothing.
   - The opened sidebar is as wide as the longest label needs on one line, "Player aesthetics
     editor", since its width costs the view nothing.
   - The opened sidebar closes when the pointer leaves it, except while a popup it opened (the
     version dropdown, the About block) is open.

   A click on a rail entry switches tools without waiting for the hover, so the rail alone is
   enough to work with, and keyboard users get the same overlay on focus.

   The opened sidebar is opaque from its first frame, every time it opens, with no fade-in:
   the rail's widgets leave on that frame, so a fading sidebar would show dim and half empty.

   The opened sidebar stands above the view and below everything else (the draft's
   `#sb-open`):
   - **Under every window**: the help window, the Save editor's floating windows, the
     Compiler's detail window and a tool's start page. A window is what the member opened
     to read or work in, while the sidebar opens whenever the pointer rests on the rail, so
     it never covers one.
   - **Under every menu and modal.** While a modal is open (Settings, About, a tool's dialog)
     the opened sidebar is under its dimmed backdrop and takes no input, as the view does.
     Drawn over the backdrop, its entries would switch tools or open Help behind a dialog
     that asks for an answer first.

   There is no collapse button and no expanded state to persist. We overlay rather than reserve
   the expanded width, because the expanded sidebar is needed only to read a label or pick a
   version, and reserving ~104 more points cost every tool that width all the time (at the
   default window a tab's area grows from 904 to about 1008 points).
5. **Report `⚠`, help `?` and settings gear** pinned at the bottom in this order, at the tool
   icons' 24 points: open the report dialog, the help window and the settings menu. F1 opens
   the help too. The help's and the gear's labels read "Help (WIP)" and "Settings (WIP)" (the
   visible and the accessible name) until the maintainer calls the help and the settings menu
   complete, and the two windows' titles carry the same suffix.

### Settings menu

What exists of this is in `spec/core/gui.md` "Settings menu".

The settings menu is assembled from injected sections:

- **Common settings** (defined by `studio_core`): PES version, PES folder path, exports folder path,
  thread count, memory cap, theme, Invert number scrolling ("The wheel over a value"), the
  update check, and the FPC hide boots and gloves IDs (`plans/save_editor/aesthetics.md`
  "Full Player Customization (FPC)": number rows bounded to the stock band, boots 1 to 100 and
  gloves 11 to 100).

  The update check's row, `check_for_updates`, is drawn from 0.0.1, whose updater reads it
  (`core/distribution.md` "Self-update", step 1); the check's period is fixed, not a row. The
  state the shell writes itself (`last_tool`, `skipped_version`) has no row. The PES version row is the
  sidebar selector's twin: the same blocker, and a pick spends the running-PES auto-switch as
  the selector's does.
- **One collapsible section per registered tool that has settings**, provided by that tool's
  `settings_view(ui, ctx)` (each tool defines its own settings struct and UI, and writes it
  through `ctx.set_tool_settings`).

  A tool has settings when it says it draws a form (`StudioTool::has_settings_view`, false
  unless the tool overrides it), not when its `default_settings()` table is not empty: the
  table also holds state the tool writes itself (the Ruleset editor's last folder and recent
  files, its only keys), so a non-empty table can still draw nothing, and a header over nothing
  would be a dead end.
- Opening the settings menu shows the **currently selected tool's section expanded** and all other
  sections collapsed.
- The menu's body, the common rows and the sections, **scrolls inside the window**, Close always in
  view: the per-version folders and an open section can make it taller than the smallest window.
- **No Save or Apply**: a change applies as it is made and saves at the end of the frame. A text
  row (a path, a name) commits when it loses focus or Enter is pressed, not per keystroke: a
  half-typed folder path would otherwise reach every tool reading it. Escape gives the edit up,
  and the setting stays as it was.

  A path row (the common folders, a tool's file) is that text edit and a Browse button opening
  `rfd`'s native picker of its kind (a folder, or a file filtered to the type the tool reads;
  a PES save has no extension, so its picker shows every file), a pick committing at once. `studio_core` owns the row, so every section's path rows commit
  the same way.

  A path's edit is wide enough to show a usual install path whole: Steam's `C:\Program Files
  (x86)\Steam\steamapps\common\Pro Evolution Soccer 2019`, 71 characters, at the body font,
  so a member reads which folder is set without scrolling inside the box. In egui the edit is
  472 points with its 8-point margins (a test measures the path's galley inside the drawn edit
  at the body font; the draft's box is 440, its 660-point body leaving no room for 472 beside
  the label and Browse).

  The menu is 676 points: the common grid's widest row (its label column, the edit and Browse)
  needed about 674 with the update check's "Check interval (minutes)" label. That row is gone
  and the grid needs 653 now, with the width kept unless the maintainer asks. A tool section's
  row sits indented under its header with that tool's own label column, so a section whose
  labels are long widens the menu while it is open, rather than narrowing its path box below
  the path.
- **The PES folder** is one main row for every version, `pes_folder_path`, whose `**` stands
  for the selected version's two digits (the default on Windows `C:\Program Files (x86)\Pro
  Evolution Soccer 20**`, empty elsewhere).

  Its Browse stores a picked folder whose own name holds the selected version's year with that
  year written `20**` (`D:\Games\Pro Evolution Soccer 2019` becomes `D:\Games\Pro Evolution
  Soccer 20**`), so the selector keeps switching folders as it does for the default. Any other
  folder is stored as picked, and the row's tooltip says which. It is the rule the running-PES
  notice's Fix PES path already applies (the year anywhere in the folder's own name), and the
  Save editor's Set PES path button over its pitch (`plans/save_editor/tactics.md` "Tactics editor"):
  one function all three call, so every way to set the folder stores the same text. The rule is
  a pure function, tested alone: the native picker cannot be driven headlessly.

  Under it, an **A folder per version** toggle shows one path row per version (PES 2015 to
  2021), for a member whose installs do not share a pattern. A filled row is that version's
  folder, taken as written, overriding the main row, and an empty one falls back to it. The
  overrides are a `[common.pes_folders]` table keyed by the version's number as `pes_version`
  stores it (`21 = '…'`), an entry only for a filled row. `CommonSettings::pes_folder`, which
  every reader calls, resolves the selected version's override first.

  The toggle is the view's alone, not a setting. It is on while any override exists and cannot
  be switched off until the rows are emptied, since a hidden override would still apply and
  hide why a folder is used. Emptying the last row leaves the toggle on, now free to switch
  off, rather than switching it off with the rows: the rows would vanish under the edit that
  emptied them.

  Fix PES path ("Sidebar") writes the running version's own row whenever any override exists
  (a member who keeps folders per version, whose other versions a rewritten main row would
  move), the folder as it is, else the main row as before.
- Saving is **best-effort**: if the write fails (typically a portable install unpacked somewhere
  unwritable), the in-memory settings keep working for the session and the shell raises the
  `settings_save_failed` condition in the status bar (`Settings could not be saved`, its
  hover giving the save's own error and that the change is tried again at the next save). No
  elevation, no retry prompt.

  A save edits the file in place (`toml_edit`), changing only the values that changed: until
  the settings menu exists members edit the file by hand, and a tool switch saving
  `last_tool` must not drop their comments, blank lines or key order. Where the edit would
  not read back as the settings or the file is not TOML, the save writes it fresh: a file
  the next start could not open costs more than the comments.

  A save writes only what its own session changed since it read the file or last wrote it,
  not the session's whole state: with two windows open, each holds its own copy of the
  settings, and a save of the whole copy puts back every value the other window changed
  meanwhile (the last to save undid the other's PES folder, its theme, a tool's settings). So
  the session keeps the values it last read or wrote; at a save, a value that differs from
  them is the session's change and is written, and every other value stays as the file has
  it now, another window's change and a hand edit alike. Two windows changing the same value
  leave the later save's. A window does not take over what another wrote until it starts
  again: its tools hold what they read, and a value changing under an open form is worse
  than one a restart brings. A default is no change either, a tool's filled in at start
  included: a key the file lacks stays out of it until a session sets it (a save used to
  add every missing key), or one window's default would undo the value another had just
  set for a key the file did not name yet.

### Help window

What exists of this is in `spec/core/gui.md` "Help window".

The help window is the user documentation: it replaces both of Red's readmes (the 114-line
README and the 913-line `readme_advanced.md`), and the bundled readme shrinks to a pointer at it.
Like the settings menu it is **assembled from the tools**, not written centrally:

- **Chapters.** `studio_core` contributes the core chapters (setting up, first run and data
  location, updates, reporting a problem, and "What's new": the repository's `CHANGELOG.md` embedded at build time,
  see `distribution.md` "Changelog and version display"), which come first in the chapter
  tree; the tools' chapters follow in registry order, the Compiler's first. Red's `readme_advanced.md` maps onto
  this almost one-to-one: its refs, format, texture-handling and special-files headings become
  Compiler topics, its updater and first-run headings core topics.
- **The Messages topic is generated.** Each chapter ends with a "Messages" topic rendered from the
  tool's `messages.rs` catalog (ID, severity, condition, consequence) so it is always complete
  and never hand-maintained; `help()` carries prose only. This is Red's "Message Types" chapter
  done once, for every tool.

  The two text cells, *When* and *Effect*, sit in the catalog's row beside the code and its
  severity, written for members. They start as the spec's catalog table's cells, and that
  table stays the design record (dispositions, context fields, the why), so the two diverge
  only by a wording pass. Not a Markdown table in the tool's `help/` folder: the row in
  `messages.rs` is the one the tests already hold to the codes the tool emits, so a text
  beside it cannot miss a code or outlive one.

  A tool lists the shared structure pass's codes it reports (the Export upgrader's) with its
  own severity and text.
- **Search.** One text box above the chapter tree, case-insensitive substring over every topic's
  paragraphs and every catalog row; results list as *Chapter › Topic › matching line*, click to
  jump with the hit highlighted: its paragraph or catalog row filled in the drafts' highlight
  green, `#2a3a1e` on the dark panel and `#a7db80` on the light one (the same contrast with
  each panel, 1.41), not the selection blue, which marks a choice. A paragraph taller than the window (a long list
  is one paragraph) opens with the matching line near the pane's middle rather than at the paragraph's top, and is
  still marked whole. Where the line sits is estimated from where the match falls in the paragraph's text, not looked up among
  the drawn lines: being a line or two off does not matter, and finding the exact line meant reading back what egui
  had painted. The line is shown as plain text without its Markdown marks
  (`**`, backticks, a heading's `#`s, a list item's leading dash and indent), since a label draws none: a
  subheading's hit reads "Saving", not "\*\*Saving\*\*", and a table row reads as its cells, "placeholder_kit.dds:
  The texture of a kit that has none". The search, too, matches a paragraph or a catalog cell as it reads: without
  those marks and with its lines joined by a space, a code fence's own line and a table's rule line left out. So "Reload and
  Save", bold in the source and wrapped after "and", is found, and a search for `text` does not hit the
  ```` ```text ```` line above a command's synopsis, which the window never shows. A hit that crosses a line break
  is labeled with the lines it crosses, and a label reads a code block's column gap as one space: "Players/05 - Bob/ a folder
  per player".

  No index and no fuzzy matching: the whole corpus is tens of kilobytes, and a linear scan per
  keystroke costs nothing. Its first job is the one Red's users did by hand: paste a message
  ID from the log and find out what it means.
- **Opening.** The sidebar's `?` button or F1 opens the window on the **active tool's chapter**
  (as the settings menu opens on the active tool's section). The help would stand under a dialog's
  shade, so a dialog of the shell's own (Settings, About, the update's and the report's) closes for
  it, and F1 opens nothing while a tool's dialog asks for an answer, nor while the update's dialog shows
  a download, which stays up (`distribution.md` "Self-update: in-place binary swap"). A **message ID in the
  log panel is a link**: clicking it opens the help at that catalog row (`HelpTarget { tool, topic, anchor }`,
  the same target type search results and in-doc links resolve to). In-doc links use the form
  `[text](tool-id#topic-slug)` so a topic can point at another tool's topic without knowing where
  it renders.
- **Window.** An in-app egui window: non-modal and resizable, chapter tree left, rendered topic
  right, the search box above both. The tree is 220 points wide, its padding included (the
  drafts' `.help-tree`), so the longest chapter name (`First run and data location`) shows
  whole on one line, and the longest topic name (`The team view and the Team menu`) whole on two.

  It first opens at 1000 × 600 points (its whole frame, title bar included), or, each side on
  its own, at 90% of Studio's window in whole points where that is smaller, centered in it.
  1000 holds the tree and the topic's 720-point text column (below) with a scroll bar beside
  it, where 90% of the default 1280 × 780 window drew a pane far wider than the text it holds.
  The 90% cap keeps it inside whatever size Studio's window has (`spec/core/gui.md` "Shell
  layout", "The window's size"), where a small window would cut off a fixed size.

  Its position and size hold while the program runs (egui keeps a window's rectangle by its
  id, across a close and a reopen), not across restarts: a settings field written at every
  drag's end is a settings save per move for a reader opened now and then.

  Not a second OS window: egui's multi-viewport support exists, but it adds a class of
  platform bugs that a text reader does not need (re-checked 2026-10-21 at egui 0.37: about
  130 open issues mention viewports, among them child windows lost on a macOS Space switch,
  deferred ones not redrawing on Windows, and focus across windows on Wayland), and no
  headless test reaches it, since a test draws the embedded fallback.

  Rendering is `egui_commonmark` (CommonMark subset with tables, code blocks and links); a
  hand-rolled renderer was considered and rejected as a permanent maintenance item for a
  solved problem.

  A topic's paragraphs stand 8 points apart (the drafts' `.help-topic p` margin): the window
  renders each paragraph on its own, so search can highlight it, and with only egui's 3 points
  of item spacing between them a paragraph break read as a line break.

  A topic's paragraphs, lists and code blocks wrap at 720 points (the drafts' `max-width`, about
  110 characters at the body size), left in the pane, where the pane's width made a line run
  about 200 characters and the eye lose the next line's start. The Messages table keeps the
  pane's width. A topic's table gives each column its widest cell's width when they all fit in
  the pane. Otherwise its columns share the pane in proportion to those widths, each cell
  wrapping inside its column: a table drawn at its cells' full width ran past the pane and cut
  its last column off.
- **CLI equivalence.** `UTW help [tool-id] [topic]` prints the Markdown to stdout, and
  `UTW help --export <dir>` writes every chapter out as `.md` files: the wiki and the release
  page get the same text with no second source, and the `--export` output is what the release
  process publishes.

  A chapter prints as `# <title>`, then each topic as `## <title>` and its body, the Messages
  topic last as one table, so a topic file carries no title of its own and its subheadings
  start at `###`. `help` alone lists the chapters (id, title, topic slugs),
  `help <id> messages` prints the Messages topic alone, and the export writes `<id>.md` per
  chapter.

  Core chapters have ids of their own (`setting-up`, `first-run`), in the tools' namespace, so
  `help` is no tool's id. An unknown id or slug is refused with exit code 2, naming the ones
  that exist.

### Log panel

- Fixed-height region below the toolbar, monospace, colored lines (info/warning/error mapped from
  `PipelineEvent`); its chevron collapses it to its header row and back, and dragging its
  divider resizes it, the height kept across frames. A collapsed log's header shows no
  filter buttons (All, Warnings, Errors), since it shows no lines to filter.

  The divider carries a grip at its middle, a line 24 points long and 2 high, rounded, in the
  plain text grey (the noninteractive widgets' text colour, the drafts' `--text`, in
  `.log-divider::after`): egui's resize edge shows only under the pointer, so an open dock
  gave no sign it could be resized. The grip lies just inside the dock, its top on the dock's
  top edge, where the drafts centre it on their 4-point divider: a panel shown after the dock
  (the view above it) paints over anything drawn above that edge, as egui's own separator
  line stays inside its panel for the same reason.

  That frame (header row, chevron, divider and its grip) is the widget's own part, apart from
  the lines it holds: the Save editor's Live AATF list (`plans/save_editor/aatf.md` "Configurable
  AATF rules") docks in it too.
- **A line may end in a link that opens a file in another tool** (`LogLine::link`), for a message
  whose remedy is there: the Compiler's `savefile_missing` opens its patch in the Save editor.
  The link stays on one row, the next one when the line's last has no room for it, and a click on
  it is not the line's click. A copy of the log leaves it out.
- **Capped display**: only the last few hundred lines are rendered (egui text rendering is not
  optimized for thousands of lines). Full logs are written to disk (`issues.log`, `suggestions.log`)
  as before.
- **Auto-scroll with interruption**: sticks to the bottom until the user scrolls up, which pauses
  auto-scroll and shows a "↓ N new" jump-back indicator.

  While paused, the panel draws the lines it held when the pause began. The arrivals wait, and the
  indicator counts those that the chosen filter shows, until the jump back or a scroll to the
  bottom: past the cap, a window sliding with each arrival would move the text under the reader at
  an unchanged scroll offset.
- **Wrapping with a hanging indent**: a line longer than the panel wraps, and its continuation
  starts under the text that follows its `Severity - source - ` head (`Error - /aco/ - `; a
  line with no source, under the text after `Severity - `), so the left edge shows only each
  line's severity and source and one finding still reads as one line. egui draws it as the head
  in one label and the rest in a `horizontal_wrapped` beside it, whose later rows start at its
  own left. A line is never cut at the panel's edge, where the part naming the file would be lost.
- **Filter toggles**: All; Warnings (the warning, error and fatal lines); Errors (the error and
  fatal lines). A filter hides lines, never drops them: All shows every line again.
- **Cross-linking**: clicking a warning/error line highlights the corresponding grid cell (they
  share the export/folder identity from the event payload); clicking the line's **message ID**
  opens the help window at that message's catalog row (see "Help window").
- **A line's menu**: a right-click on a line opens the menu its tool gives that line, if any.
  The Compiler's lines that act for a cell offer **Open folder** (`plans/team_compiler/gui.md`
  "Row actions"); its other lines open no menu.
- **Spacing**: the lines stand one monospace row apart, with no gap between them, as in the
  drafts' log (`.log-body`, `12px/1.2`): the widget does not add egui's item spacing between
  lines.

### Status bar

What exists of this is in `spec/core/gui.md` "Status bar".

One row, 24px, full width under sidebar and tool view, present in every tool. It is the home for
everything that is *about the environment or about another tool*: the things that previously
had no home and were described as "toasts" in three places. It is not a second log: a message
about the current tool's own work (an export, a scope, a run) goes to that tool's Log panel or
run strip, never here.

Each item kind stays in the bar for its lifetime:

| Item | Lifetime |
|---|---|
| `ShellCondition` | While the condition holds; disappears by itself |
| `ToolActivity` | While the tool reports it |
| `Notice` | A few seconds; with an action, until clicked or dismissed, or until the tool the action shows is opened another way (one that shows the tool already open is not drawn, unless its button also opens something inside that tool). Older notices are not kept: an event worth keeping is also a finding in a log |

`update_available` carries a Details action, and its text `Update available: v<version>` is in
the link blue and opens Details too, as the toolbar's unsaved-changes label opens its list: an
update has to catch the eye without a dialog opening by itself (`plans/core/distribution.md`
"Self-update"). Each condition shows a tooltip and at most one action.

More rules that keep it worth the row:

- **A notice is seen, not found.** The notice sits in the middle of the bar and the
  `ToolActivity` of another tool on its right (the spec's table had them the other way round):
  the eye goes to the centre of a row, and the activity is the rarer item, shown only while
  another tool's view is up.

  Each notice carries a kind, `NoticeKind::{Success, Info, Warning, Error}`, set by its
  publisher, and is drawn in that kind's bright colour:

  - success the palette's green (`Palette::success`, a file written, a compile done);
  - information the link blue (`Switched to PES 2021, which is running`, `Updated to v1.4.0`);
  - a warning the theme's warning amber (`Teams list is read-only`, a switch whose
    `Fix PES path` action points at a wrong exe, a dropped export whose name the folder
    already holds);
  - an error the theme's error red (`#F85149`): something asked for failed (`Could not
    write <file>: <reason>` from the formation pictures' dialog). A failure never borrows
    the warning's amber, which would read as "look at this" for "this did not happen".

  One plain colour for every notice was how a member missed a "Wrote settings.toml" line at
  the bar's edge; a single green for every notice would paint a warning as a success. What
  needs a decision now is a dialog, never a notice (next rule).

  A notice's text is drawn in the label family, the suite's semibold (`theme.rs`), in every
  kind: in the body weight a notice was still easy to miss among the bar's other texts.

  A notice that reports a result names the thing first, then what was done to it, with no
  subject: `f.toml written`, `EDIT00000000 saved`, `X's stats copied.`, not `Wrote f.toml`.
  The thing is what the member looks for, so it leads. It does not say "successfully": the
  green already does. A detail follows in brackets or after the verb (`… written to
  <folder>`, `… saved (the replaced file is kept once as <file>.bak)`).
- **The middle takes what the sides leave.** The left slot (the version and any held conditions) and
  the right one (another tool's activity) are as wide as what they hold, and the notice's middle
  slot gets the rest, its text centred in it and cut with an ellipsis only past that, the whole
  text then its tooltip. Not three equal columns: a third of a 1280-point bar cut the Save
  editor's version notice (about 100 characters) while the bar had room for all of it.
- **A notice is an event's, never a state's.** No tool keeps a notice up for as long as a
  state lasts, rewording and withdrawing it: the one that did, the Save editor's warning
  that the selector named another version than the open save's, went with its cause (the
  editor no longer reads the selector, "Sidebar" item 2), and with it the `StudioTool`
  methods that polled for it and the notice action that switched the version. A state a
  member must see is drawn in the tool's own view, where it is true for as long as it shows.
- **An open save of an unofficial PES version is named beside the version number.** While a tool
  has a save open from a version that no release has promised, `(PES18 not officially
  supported)` stands to the right of the version, in the same small text and the warning's amber.
  It stays there in every tool's view until that save is closed or another takes its place. The
  official versions are PES 2017, 2019 and 2021, and its tooltip names them.

  We put it in the bar and not in the Save editor's view, though that view is where a state
  otherwise belongs, because it says how far this version of UTW can be trusted with the save. A
  screenshot sent with a report then shows both versions.
- **Never modal, never a question.** Anything needing a decision (updater consent, the teams-list
  merge review) is a dialog. The bar announces; it does not ask.
- **Empty state is static, not blank**: `v1.2.0` in small text, the one always-visible version
  number, the line a user pastes into a bug report (see `distribution.md` "Changelog and version display"),
  then a frameless **Reset window** button in the same small weak text, and nothing else.

  Reset window puts the window back to its class's design size (1280 × 780 for the main
  class, a special tool's declared size), fitted to its monitor and centered on it as a first
  start is, a maximized window restored first: one click back from a window dragged half off
  a monitor or stretched over two, where finding the edges to drag is the chore. It changes
  nothing else, and the remembered place follows as after any resize.

  The button is drawn only while the window is maximized or its size differs from the active
  tool's class's design size fitted to the monitor: at that size the click would change
  nothing a member set out to change, so the bar shows the version alone. The window's
  position does not count, as a window moved at its default size is one the member placed.
  Nor is it drawn where the click could change nothing: at the window's minimum on a
  monitor too small for it (the fit then asks for less than the window can get), and after
  a click the window did not follow, until its size next changes (a desktop can give a
  window less than the fit asks for: on a 1280 × 800 Linux desktop with a dock and a top
  bar the button stayed and did nothing).

  The data location is not shown: it is a choice made once and on purpose, its one failure
  mode already has the `settings_save_failed` condition, and the About block carries it for the
  rare report that needs it.

  The row is always present at a fixed height, so a notice never shifts the tool view.
  Auto-hiding was rejected for that reason.
- **After an update**, the first start of a new version publishes the shell notice `Updated to
  v1.4.0 · [What's new]`, whose action opens the help window at the "What's new" chapter. No
  popup: a notice can be ignored and dismissed; a what's-new dialog is read by nobody who did
  not ask for it.
- **CLI equivalence:** conditions print once at startup on stderr, notices print on stderr as
  they occur (stdout is the findings'); the same items, rendered as lines.

  The CLI writes no settings, so its `settings_save_failed` comes from a probe at startup: the
  settings file opened for writing, nothing written, which fails where the file is read-only,
  as it is in a portable copy on read-only media or in a folder the user may not write. Its
  line says what the probe found, `The settings file cannot be written: <the error>`, not the
  window's `Settings could not be saved`, which would name a save that never ran. The
  GUI does not probe: the first save that fails raises the condition, and the next save that
  succeeds drops it.

### Window title

The title bar is the one surface a user sees **while the window is not in front** (the taskbar
button, alt-tab, a second monitor) so it carries what matters then: whether the Studio is
still working, and what it just finished. Red did this with the console title (`1 - …`, `2 - …`,
`Done - …`); the Studio does the same with more detail, from the same typed items the status bar
uses, so it costs no new API:

`<app>` is the suite's display name, Unlimited Tool Works (`development_plan.md` "The
project's name"), the same here and in ST-TTL:

| State | Title |
|---|---|
| Idle | `Save editor - <app>` (the active tool's name) |
| Idle, the active tool names its open file | `Save editor [C:\…\EDIT00000000] - <app>` |
| A tool reports a `ToolActivity` | `The Compiler · 12/48 · 01:12 - <app>` |
| That tool's work waits at a question | `The Compiler · waiting for you - <app>` |
| Idle, window unfocused, a `Notice` arrived since focus was lost | `Compiled 48 exports - <app>` |

Rules:

- **The idle title names the active tool, and no view draws its own name.** A heading repeating
  the tool's name took a row from every view and told the member what the highlighted sidebar
  icon already did; the title bar is where a window says what it shows. A view still titles
  what it shows inside it (the Save editor's selected player or team).
- **The open file's path rides the idle title, in square brackets after the tool's name.** A
  tool that edits one file says which through `StudioTool::title_detail(&self) ->
  Option<String>` (default `None`); the Save editor returns its save's path while one is open.
  Not a line in the view: the path beside the toolbar's `• unsaved changes` took a second row
  once both were long, which moved the whole view down. The busy and notice titles keep their
  own text: a path there would push the progress past the taskbar's cut.

- **A plain hyphen before the name.** The title is a UI string, so it carries no em dash
  (`CONTRIBUTING.md` "Code style"); ` - ` is also what most desktop apps put before their name.

- **Progress first, name last.** Taskbar buttons truncate from the right; the part worth
  reading is the number, not the app name.
- **Every tool's activity counts, the active one included.** The status bar's middle slot hides
  the active tool's activity because its run strip already shows it; the title has no such
  duplicate, so the shell polls `activity()` for all registered tools. Several at once: the
  active tool's first, then sidebar order, joined with ` · ` (in practice one, since almost
  every activity is a compile).
- **Work that waits says so, in place of its count and time.** The Compiler asks about the save only while the game
  runs, so the game's window usually covers this one, and a title that went on counting would leave the member waiting
  for a compile that waits for them (`ToolActivity::waiting`). A notice can't say it here: an activity comes before a
  held notice, and a tool whose view is open under another program's window sends none.
- **The "Done" state is the last `Notice`, held while unfocused.** The shell keeps the latest
  notice's text in the title from the moment it arrives until the window next gains focus, then
  returns to idle. That is Red's `Done -` with the result in it, and it falls out of the notice
  the tool already publishes (`Compiled 48 exports · [Open output]`; the action is not in the
  title). While focused the notice is in the status bar and the title stays idle.
- **Never the version, never a condition.** The version lives in the status bar (see
  `distribution.md` "Changelog and version display"); a `ShellCondition` is an environment fact
  that outlasts any glance at the taskbar and would read as a stuck process.
- Set through `ViewportCommand::Title` only when the string changes, once per frame at most.
  The Windows taskbar progress bar (`ITaskbarList3`) is **not** used: neither winit nor eframe
  exposes it, and a text title covers the need without platform code.

### A new instance from the taskbar button

On Windows, a Shift+click or a middle click on a running program's taskbar button starts
another instance only when Explorer has a shortcut for the program: in the Start Menu, on the
desktop, or as a taskbar pin. A portable bundle has none, so without the properties below both
clicks do nothing, while the entry with the program's name in the button's menu, which starts
the exe itself, works.

The window therefore says how it is started again. When it is created it sets four
properties on itself (`System.AppUserModel`, through the window's property store):

- the relaunch command: the running exe's path between quotes, no arguments, so a window
  that was started with a command comes back as the plain window;
- the name and the icon the taskbar shows for that command: the program's name, and the exe's
  own icon;
- an application ID, which Windows asks for before it reads the other three:
  `UnlimitedToolWorks.` and the first sixteen hex digits of the SHA-256 of the exe's path in
  lower case. So each copy of the program is its own taskbar group, as it is when Windows
  makes the identity from the path, since nothing needs two copies grouped. The ID
  comes from the path alone, not from the version: an ID that changed with an update would
  part a pinned button from the window it starts.

The properties are set at every start, not only when the program has no shortcut. A pin
made while the window carries the ID stores that ID, so a start that skipped the step
because a pin exists would bring up a window its own pin no longer matches; and Windows has
no question for "is there a shortcut to me", so telling would mean reading the shortcut
files of the pins, the Start Menu and the desktop, more code than the step it would spare.

It does not create a shortcut, which would also make the clicks work: a portable program
writes nothing outside its folder. This is platform code where the title's progress needed
none, because no text and no setting makes the taskbar start a program. A failure to set
the properties is logged and changes nothing else. Linux has no such step.

A button pinned before this carries the identity Windows made from the path, so it is
expected to stand apart from the running window until it is pinned again; ST-WIN-06 looks
at that.

### Event wiring

What exists of this is in `spec/core/gui.md` "Event wiring".

Each tool owns the receiving end of its own runs, as the spec's shell slice built it: a run gets
its sink through `ctx.with_events(sender)`, the tool drains the receiver in `tick`, and `view()`
renders the resulting state and reports the user's intent (a Compile click starts the next
run). The block extends the spec's `logic` pass, which ticks every tool:

```rust
// Pipeline workers (on the run's thread or the rayon pool) send stable-ID events through the
// stale-result envelope, to the sender the run was started with:
ctx.emit(PipelineEventEnvelope {
    run_id,
    export_id: Some(export_id),
    export_revision: Some(export_revision),
    event: PipelineEvent::FolderStatus { export_id, path: folder_path.clone(), status },
});
// Messages are sent as separate enveloped events; the tool associates them by scope.
for msg in messages {
    ctx.emit(PipelineEventEnvelope {
        run_id,
        export_id: msg.scope.export_id(),
        export_revision: revision_for(&msg.scope),
        event: PipelineEvent::Message(msg),
    });
}

// The tool drains its receivers once per frame, in `tick`, which the shell calls for every
// registered tool before `ui` (and also while the window is hidden, when a repaint was
// requested), so a compile behind the Save editor's view keeps its grid current:
impl StudioTool for team_compiler::Tool {
    fn tick(&mut self, _ctx: &ToolContext) {
        // The compile in flight. The grid's check hands its rows over itself
        // (`plans/team_compiler/gui.md` "Live validation").
        while let Ok(envelope) = self.run.events.try_recv() {
            self.rows.apply(envelope.event);
        }
    }

    fn view(&mut self, ui: &mut egui::Ui, ctx: &ToolContext) {
        // Render: grid, toolbar and log read the tool's state (layout as in "Shell layout").
    }
}
```

egui repaints only on input, so a run's events wake the GUI themselves. The shell installs a
wake callback in the `ToolContext` it hands out, an `Arc<dyn Fn(Duration) + Send + Sync>`
calling `egui::Context::request_repaint_after`. It is GUI-neutral like the match feed's `wake`
in `architecture.md` "Tool plugin interface", but takes a delay; the feed's own stays `Fn()`,
since a publish always wants the next frame.

The shell offers the callback on every frame, and only the first installs it, rather than
installing it once where the window is created: that code runs only with a real window, which
no test opens, while a test's frames run the same frame code as the window's (ST-TTL-04).

`ToolContext::emit` calls the callback with no delay after each send, on every sink
`with_events` makes. The next frame's `tick` then drains the event whichever view is drawn, or
none while the window is hidden, so a compile behind the Save editor's view still ends its
activity and updates the window title (ST-TTL-03).

A tool's own deadlines (the music player's chant and VA timers) go through the same callback,
as `ToolContext::request_repaint_after(delay)` called from `tick`, which is what keeps them
firing while another tool is in view.

We wake from the context, not from the tool's view (`request_repaint_after` while a run is in
flight, as the Phase 3 slice does), because a view not drawn requests nothing: the run's last
events, or a hidden tool's next deadline, would wait for unrelated input.

A run's end wakes the GUI the same way: its verdict (the exit code, or a refusal that emitted
no event at all) reaches the view as the last message on the run's own channel, sent before
the wake, not read from the thread's `JoinHandle`, whose `is_finished` can still be false when
the frame the last event woke runs (TC-GUI-22).

In the CLI the callback does nothing. The match feed wakes the GUI the same way, on publish.

The grid, log panel, and run strip are all views over the same tool state, updated from the
same receivers. The stadium compiler view reuses the same grid rendering code with rows =
stadiums and cells = components.

### Other UI components

| Component | Implementation |
|-----------|---------------|
| Common and per-tool settings forms | egui widgets (`TextEdit`, `CheckBox`, `ComboBox`), saved to TOML |
| Export tree browser | `egui::CollapsingHeader` tree, shows object model |
| Menu buttons | egui's `menu_button`, its label ending in ` ⏷` (the symbols font's) as the drafts draw every menu button (`menu()` in `docs/prototypes/index.html`): egui draws no arrow on a menu button outside a menu, and the arrow is what tells a menu from a button |
| Corners | One radius, 2 points, on everything drawn with corners (0.0.2-rad): windows and dialogs, menus, combo lists, tooltips and popovers, buttons and fields in every state, and the rectangles the suite paints itself (chips, badges, marks, the changes list's frame). It reads as a rectangle whose corners are not sharp, not as a rounded shape. egui has no single setting for it but keeps every radius it draws in its `Visuals`: `window_corner_radius`, `menu_corner_radius` and the five widget states' `corner_radius`. `theme.rs` sets all seven from one constant, in the dark and the light preset alike, where it used to set the widget states alone (2, and 3 on hover, egui 0.36's) and left windows and menus on 0.37's 6. The suite's own painter and frame calls read the style's value (the menu radius for a popup, the widget radius otherwise) and name no number, so a radius cannot slip through again when a widget is added. A progress bar is one of them, track and fill alike (egui draws it as a pill unless told, so each bar passes the style's radius), and so is a slider's handle, a rectangle. Shapes that are round by nature keep their own: a radio button, and the bottom dock's grip (a line 2 points high, whose ends can only be rounded by 1). The captain's mark on the pitch keeps its own radii too (3 on its box, 2 on the mark inside): it imitates the game's |
| The rows of a menu and of a combo's list | They meet (0.0.2-gap): each row is 21 points high with nothing between it and the next, its text where it stood, in a toolbar's menus, in a right-click menu and in every combo's open list (the drafts' `.menu` and `.combo-pop`). egui lays them a control's 18 high and `item_spacing.y`, 3, apart, and a click in those 3 points lands on the popup itself, which closes with nothing picked. The rows meet, where each row could have kept its 18 and taken the gap as extra click reach (the combo rows did until this), because the reach had to be given to every kind of row one by one, and the menus never got it: with no gap there is nothing to forget. The menus get it through the style a menu takes (no row spacing, rows 21 high), `menu_style_meeting`, which `menu_button` sets through `MenuConfig::style`, and `menu_above` and `context_menu`, the right-click menu's, through `Popup::style`. Each of the three menus is also at least 160 points wide with its frame, the drafts' `.menu` `min-width`, so a menu of short entries (the Save editor's Edit menu) is 160 wide rather than as narrow as its longest entry (`ST-COMBO-03`; `clippy.toml` refuses egui's own right-click menus); a combo's rows in `combo_label` itself. A separator keeps the room it had (12 in a menu, 7 in a combo's list): egui's separator takes its room partly from the row spacing and has no style setting for it, so a menu's is `menu_separator` and a list's `combo_separator`, each naming its room. The hovered row's highlight is 21 high, so two neighbours' highlights touch |
| Modals | Every modal (the settings menu, the About, the first-run prompt, each tool's dialogs and prompts) draws through one `studio_core` helper, the drafts' `.window` (`docs/prototypes/index.html`): an `egui::Modal` whose frame has 12 points of margin across and 8 down, at least 360 wide with its margins (`min-width`), except a dialog its draft sizes to its contents (Set boots and gloves IDs for everyone, `.window:has(.boglo)`: the 360 left 42 points unused right of its groups), which is as wide as its contents; its title centred over it (`theme::window_title_text`) then 12 points before the body; its buttons in one row 10 under the body, right-aligned, in the order the drafts give them (`window_()`'s row). A sentence in the body stands 8 points from a control above or under it (`.window p`'s margin; a label leaves egui's 3), the title's 12 and the buttons' 10 holding above and below it: a sentence that ends the body takes no gap of its own (the drafts' last paragraph keeps no bottom margin). A line the body shows only once its action is done (Report a problem's "Saved to …") keeps its room while hidden, the sentence gap and one line of text, so the buttons under it do not move when it shows. A dialog's form and its stacked checkboxes leave the screens' gaps between their controls (the Form grids row). A dialog shows little, so it takes room rather than packing tight: the 12 under the title and a form's 6 above what follows are what the drafts' dialogs showed, against the 8 and 3 the build had, while the drafts' checkboxes at 19 apart read cramped and their 18 points between a closing sentence and the buttons read loose. One helper rather than each modal's own frame, because the build's modals each took egui's default (about 6 points of margin, the buttons wherever the body ended) and drifted 6 to 9 points from every draft at once |
| Windows | A window that leaves the view under it usable (the Help window, the Save editor's Comparator, Copy/swap stats and Live AATF: an `egui::Window`, not a modal) draws a title bar: its title centred, a ✕ at its right that closes it as the window's own Close button does where it has one, and the bar filled with the player list's colour (`extreme_bg_color`, `#0a0a0a` on the dark theme), not egui's grey, on the window in front; egui draws a window behind another with its bar in the window's own fill. Only the title bar takes that colour: an open dropdown keeps its grey, though egui fills both from one colour |
| Window widths | A window, a dialog or a floating panel keeps one width whatever it shows: a width that follows the state (a message shown, rows loaded, a line added) reads as an unpolished UI. The width is the one its widest state needs, so a line that would widen it wraps instead (Copy/swap stats' line under its grid), and the room a narrower state leaves goes between a row's controls, not at one side of the window, by ending the row's controls at its right edge (the Comparator's Second save dropdown, `save_editor/README.md` "Comparator") |
| Widths across versions | A column whose labels depend on the open save's PES version (a stat's name, which each game spells its own way) keeps one width on every version: as wide as the widest label any version gives it, so a panel's layout stays the same from one save to another. No label in it wraps. Labels that stand beside their boxes, not at the panel's edge, keep the distance from their boxes that the open version's own longest label gives them, the room it does not need left empty to their left. The Save editor's Ability stats column is as wide as PES 2020's Defensive Awareness, and General info's and Main stats' second halves are as wide as PES 2021's Conditioning (`save_editor/editing_ui.md` "Editing UI") |
| Form grids | Stacked controls are spaced by the gap between their boxes, not by a row pitch: a checkbox's square is 14 points tall and a field 18, so one pitch for both left checkboxes 10 points of air against a field's 6. A form's fields leave 6 points between their boxes, an 18-point control's row standing 24 below the last; checkboxes stacked one under another leave 8 between their squares, standing 22 apart. Both hold in every form, on a screen or in a dialog: the Save editor's Stats screen (General info, Main stats, the Ability stats' table, the Skills, Tricks and COM styles lists), a dialog's own form (the drafts' `formGrid`, the formation picture dialogs', which stands 6 above what follows it) and its stacked checkboxes, and every form that draws a drafts' `table.grid` (a row of checkboxes alone keeps the checkboxes' 8). A checkbox alone in a grid cell, with no label beside it, is centred in its row, as egui draws it. `studio_core` carries the two gaps as constants: an `egui::Grid`'s row spacing (its column gap stays each form's own), or the `item_spacing.y` of rows stacked in a vertical layout (General info's pairs, a list of checkboxes); egui's own `item_spacing.y`, 3, would leave each row of a long form further from its draft's with every row. A grid of text rows (the help's Messages table) keeps a row spacing of 4 over rows a line of text high, so its one-line rows stand 19 apart as the draft's: egui's `Grid` otherwise makes every row at least a control's 18. The theme's `item_spacing` stays 3: it spaces every other layout (the lists' rows, the toolbars) the drafts approved at 3 |
| File/folder pickers | `rfd` for native dialogs and supported web file picking; web directory access needs a separate File System Access API adapter (`rfd` has no WASM folder picker) |
| Dark/light theme | `studio_core`'s `theme.rs`: the curated dark `Visuals` preset, the default; light, second-class, egui's light `Visuals` with the same accent, rounding and status colors; chosen by the common `theme` setting and applied live (`Context::set_theme`, no restart; the setting, never the system's theme, decides, so a member on a light desktop still gets the dark default); icon glyphs from the suite's own icon font (`README.md` "GUI framework choice: egui"); body text in Roboto Flex, untuned and unscaled, bundled as static instances cut from its variable file (`resources/fonts/RobotoFlex-Regular.ttf`, and `RobotoFlex-Semibold.ttf` for the Tactics pitch's formation name and the status bar's notices; SIL Open Font License) at weight 400 (600) and optical size 12.5, the body text's size, every other axis at its default: the font as the trial drew it, since a browser sets the optical size to the text's size, where at the file's default of 14 it is 1.5% narrower and tighter than what was approved. One static cut per weight, not the variable file, which egui could draw at each size's own optical size: 96 KB against 1.8 MB, and the few sizes but 12.5 (the 15-point heading, 11-point small text) differ from the trial's optical size by a hair; it is the maintainer's pick, from the drafts drawn in Selawik (Segoe UI's metric twin, whose look did not please), Segoe UI and ten open fonts. It is not scaled or tuned to Segoe UI's width: the width constants the drafts were approved with are re-measured in it instead, each widened just enough that every row keeps the number of lines it had; monospace stays egui's Hack. Every glyph the UI draws comes from a bundled file, in this order: proportional Roboto Flex, the suite's symbols font, its icon font, `egui-icons`, egui's `NotoEmoji-Regular` and `emoji-icon-font`; monospace Hack, then the same six. The symbols the views draw that the body font lacks (→ ↓ ↳ ↻ ≡ ▸ ▾ ⏴ ⏵ ⏷ ● ▶ ⚠ ⓘ ✔ ✕ ✖ ⠇ − ≠ ≤ ∉), and the 4cc clover's ring and leaves at private-use U+F100 and U+F101 ("Sidebar", the logo), are the symbols font's (`resources/fonts/symbols.ttf`): each drawn as an SVG in `resources/symbols/` and built at its own Unicode codepoint by `scripts/fonts/make_symbols.py`, so a string keeps its character, the drafts load the same file, and one hand draws every symbol at the text's weight, not three fallback fonts' mismatched shapes (egui's `NotoEmoji-Regular` and `emoji-icon-font`, and Hack's arrows, were the alternative). Each keeps the advance and ink box of the glyph the drafts were reviewed with (Segoe UI's or Segoe UI Symbol's, measured), so no approved width moves; `ⓘ`, first drawn for Live AATF's suggestion mark, has no such glyph and takes the warning sign's stroke and height; `↳`, first drawn for a formation picture's instruction target, is `→` whole with a stem from its tail to the body font's cap height, since Segoe UI Symbol's, half as wide, turns too short to read at 12.5; `⏴` and `⏵`, first drawn for the Tactics popover's steppers, keep Segoe UI Symbol's advance and ink size with the ink centred in the advance, where Segoe's sit a point off-centre in opposite directions, since a stepper centres each in its own arrow button. The symbols are a file of their own, not glyphs of the icon font, because the file takes the body font's units and vertical metrics: egui places a glyph from a later font of the chain by centring that font's line height on the body font's, so a symbol in the icon font's metrics would sit 0.6 point below the text's baseline at 12.5, where the browser aligns every baseline; a body font changed later means a rebuild, not a redrawing. What a member types (a team's or a player's name) falls back past the suite's own fonts to egui's two monochrome emoji fonts, `NotoEmoji-Regular` and `emoji-icon-font` (egui's `monochrome_emoji_fonts` feature, in every build and in the drafts, the same glyphs on every machine and in Studio Web, which has no system fonts), then to eframe's system font fallback, which finds a font for a letter of another script (kana, kanji) but asks only the system's generic families for a symbol of no script, and on Windows none of them has `☆`, `！` or `Ｕ` (measured 2026-11-01 over DBC6's save: of its 45 characters past ASCII, 27 lay outside the suite's fonts; those three drew egui's missing-glyph box, a cup team's `/cookie☆/` among them, and `emoji-icon-font` has all three). The system fallback is never for the suite's own symbols: a symbol drawn from it is a different glyph per machine and a missing one in every test context, which has no system fallback (measured 2026-10-27: → ↓ ≡ ▸ ▾ ● ▶ ⚠ ✔ ✕ ✖ ⠇ all came from it, Ubuntu Regular and the icon font lacking them); every test context that draws a frame installs the same fonts and style as the window (`theme::install`), so a width or height a test measures is the one a member sees, whichever crates a build unifies. Until the preset is curated it is egui's own dark `Visuals` with 0.36's widget states (below), the colors the drafts are drawn in (the host page's stylesheet, `docs/prototypes/index.html`), so a curation pass changes the drafts' stylesheet first. The spacing, corner radii and widget colors are the drafts', which were reviewed at egui 0.36's: `theme.rs` pins 0.36's `button_padding` (4 × 1, where 0.37 has 8 × 2; the drafts' stylesheet pads a button 4 × 1 too, where it had padded 6 a side, so every button was 4 points wider in the drafts than in the app), its `interact_size` (40 × 18, where 0.37 has 40 × 20: the drafts' buttons, combos, number boxes and list rows all measure 18), a dropdown's open list scrolling past 300 points where egui's `combo_height` is 200 (the drafts' `.combo-pop > div`; a list of 220 teams was cramped at 200, and 300 is the tallest list that opens below or above any dropdown of the default 1280 × 780 window: at 400 a dropdown near the window's middle has room on neither side, and egui then opens the list beside it or over it, in the smallest window, 600 high, for a third of them) and both themes' widget states whole (corner radii 2 points, where 0.37 has 4 to 6; the dark buttons grey 60 with text at 180, the stylesheet's `--widget` and button text, where 0.37 has 50 and 215), so an egui upgrade does not move the approved look. Two text colours are set apart from egui 0.36's dark ones: the strong text colour, which egui reads from a pressed widget's text, is the drafts' `--strong` (220) where egui's is white, so every title (the drafts' `.strong`) and every collapsing header's title (`details > summary`, which egui would draw in the resting widgets' grey) stands in it, a pressed widget's text with them; a selectable or clickable label keeps egui's resting widgets' grey (180), which the drafts' `.sel` and the position grid's labels take. The light theme keeps egui's light strong colour. The quick actions keep their own 20-point height (`save_editor/editing_ui.md` "The quick actions"). The text sizes are the drafts' too: `theme.rs` pins `Small` 11, `Body` and `Button` 12.5, `Monospace` 12 and `Heading` 15 (the stylesheet's `.small`, body, `.mono` and `h2`), where egui 0.36 and 0.37 default to 9, 13, 13, 13 and 18, so every approved width and row holds: left at egui's defaults, the app's text was 4% wider than every draft's and its rows 16 points against their 15. A window's title, 14 in the drafts (`.window .title`, and the help window's and a floating panel's `.title`), has a text style of its own, proportional 14 in the strong colour: `theme::window_title_text` is a modal's first line, which `widgets::modal` centres over the modal's width, and an `egui::Window`'s title, which its title bar would otherwise draw in `Heading`, centred in the room the close button leaves (the drafts' help window and floating panels centre theirs the same way): one rule for every title, since a left-aligned window title would mean drawing egui's title bar, its drag, collapse and close, by hand (egui 0.37 shares the bar's spare room equally between the title and its own leading spacer, so no title setting puts it flush left); every modal's title takes it, the ones the drafts lack included (the Ruleset editor's unsaved prompt), since a title's place, not its draft, makes it a window's; a page's heading (the drafts' `h2`: a help topic's, a ruleset section's) stays `Heading`. A checked checkbox and a selected radio button are filled in the selection blue, the tick (2 points wide) or dot in the selection's text colour, hovered and pressed alike, so a choice made stands out (`studio_core::widgets`' `checkbox` and `radio`, every view's, painting over egui's own widget, whose look hook needs egui's `experimental` feature; `clippy.toml` disallows egui's own checkbox and radio everywhere else); egui's own draw both on the widget grey with the tick in the label's colour, where a checked box hardly stands apart from an unchecked one (the drafts' stylesheet, the CheckBox rules). A disabled widget keeps egui's fade (the whole widget at half opacity, so a resting button's box stands at `#2b2b2b` on the dark panel, and the drafts' disabled button takes that box), but its text is darker than the fade alone leaves it: in a disabled scope the resting widgets' text colour is the palette's `disabled_text`, which the fade draws at the drafts' `#5a5a5a` (dark: grey 134; egui's resting 180 faded to `#6c6c6c`, and a disabled quick action read almost as plainly as an enabled one), so a button's, a checkbox's label's, a combo's and a number box's text all dim alike, the drafts' disabled rules; a selected entry keeps the selection's colours, faded, as the drafts' locked formation picker does (`.fsel.off`), while its other entries dim like any widget's text (the drafts' disabled ratings picker, `.rate.off`, too), and a plain label or heading keeps the fade alone. `studio_core::widgets`' `add_enabled` and `add_enabled_ui` set it, every view's (`clippy.toml` disallows egui's own and `Ui::disable`); egui never hovers a disabled widget, so the resting colour is the only one it draws in. Not an overlay of the box's colour over the widget: painted inside the faded scope it is faded too and lightens the box, and painted outside it needs the box's colour as it stands on screen, which a checkbox's label or a frameless button does not have. The light theme, which no draft shows, keeps egui's fade (its `disabled_text` is the resting text colour, 60). A text box has a 1-point border in the theme's quiet line colour (the noninteractive stroke: grey 60 dark, 190 light) and corners rounded 2 at rest, the drafts' `input[type=text]` (`studio_core::widgets::text_box`, every view's): egui draws a resting text box with the resting widgets' stroke, which the buttons share and which is none, so a box showed no edge, white on white in the light theme; its hovered and focused looks are egui's. On the light theme a text box is filled `#fdfdfd`, not egui's white, and a number box is drawn as one: the same fill in every state, and the text box's border at rest (`studio_core::widgets::number_box`, every view's), so the two kinds of field read alike. A slider is egui's own (an 8-point rail, an 11 × 14 rectangle handle, its value in a drag value beside it), which the drafts copy rather than the browser's range input, with its handle and its rail up to the handle's centre in the selection blue: the rail by egui's trailing fill, the handle painted over in that blue, since egui fills it with the rail's own grey. Every colour the suite draws comes from egui's `Visuals` or from the palette, `studio_core::theme::Palette`: one named field per colour beyond the `Visuals` (the success green, the boots range's readout, a count's grey, the ratings' fills, the medals, the pitch's turf, lines and position colours...), with two instances, `Palette::DARK` and `Palette::LIGHT`, and `theme::palette(&visuals)` picking by `visuals.dark_mode`. No crate writes a colour from literals anywhere else: `scripts/gates/colour_literals.py`, in the gates, fails on a `Color32` built from literal values (or a named one such as `Color32::WHITE`) outside `theme.rs`, where a constant written beside its use was how a colour came to have no light value; a colour computed from data (a name's colour codes, the colour picker's value) is not a literal and passes. So do `Color32::PLACEHOLDER`, egui's mark for the text's own colour, and `Color32::TRANSPARENT`, which are no colour (a layout made only to measure text takes `PLACEHOLDER`, not a white nobody sees); and test code, where a literal pins an approved value and so checks the palette rather than drawing from it. The colour picker's markers (a white ring and bar edged in black, on the colour field itself) are palette fields like any other, the same in both instances: `color_tools` depends on `studio_core`, as the wheel needs it to. The two instances are one struct, so a colour added to one and forgotten in the other does not compile. A light value keeps the dark one's contrast ratio against its background (the light panel and windows are grey 240, `#f0f0f0`, darker than egui's 248 so the boxes stand off it; a text box 253) where that ratio is under 4.5, a fill or a quiet grey; a text colour whose dark ratio is above it reads at 4.5 on the light panel instead, its hue kept (darkened in linear light), since matching a bright colour's 10 turns it nearly black and it stops telling one meaning from another (the success green reads at 4.8): light being second-class means fewer looks reviewed, not text left unreadable. So the light widget states' fills are near the dark ones' contrast with the panel, not egui 0.36's light greys, whose resting 230 on egui's 248 panel (1.18) left an unchecked checkbox, a radio button and a number box all but invisible where the dark theme's 60 on 27 reads at 1.56: resting 225 (`#e1e1e1`), hovered 211, pressed 232, an open menu's button 216, the strokes and text colours egui 0.36's. Each is a step lighter than the dark contrast alone gives (194, 180, 201: 1.56, 1.83, 1.45), all three by the same 31 so the states stay as far apart, since at the matched contrast the light theme's grey boxes read too dark beside the white text boxes (1.15, 1.31 and 1.08). For the same reason a held toggle side and a chosen C rating, `#5a5a5a` on the dark panel (2.5), are `#c2c2c2` on the light one (1.56), not the matching `#999999`, which read stronger than the controls around them. The warning colour is GitHub's attention amber, `#D29922` on the dark panel (6.8) and `#956300` on the light one (4.5: GitHub's `#9A6700` darkened by the rule, reading at 4.3 on the 240 panel), not egui's orange, `#FF8F00` and `#FF6400`, which stood too close to the error red beside it, and whose light value read at 2.8 and glared on the sidebar's version badge. The success green and the link blue are GitHub's too, so the four notice kinds' colours come from one set: `#3FB950` and `#58A6FF` on the dark panel (6.8 each), `#1A7E37` (GitHub's `#1A7F37` darkened a step by the rule) and `#0969DA` on the light one (4.5 and 4.6), where our dark `#4CD964` outshone the error red beside it and egui's light link blue, `#009BFF`, read at 2.8 (egui's dark one, `#5AAAFF`, was GitHub's but for a shade). The error colour is GitHub's danger red (its Primer design system's), `#F85149` on the dark panel (5.1) and `#D1242F` on the light one (4.6), not egui's `#FF0000`, whose full saturation glared on the dark panel although it reads at only 4.3 there: a pair GitHub's designers chose for both themes, where a colour of our own darkened by the rule would be one more guess nobody reviewed. The lineup lists draw a position's text in the pitch's position colours on the dark panel, and on the light panel in the palette's list colours at 4.5: the keeper's `#7f6d00`, a defender's `#007792`, a midfielder's `#2c7d13`, a forward's `#d02260` (the pitch keeps its own on its badges in both themes). A colour drawn on a surface both themes share (the pitch's turf and badges, a fill under its own text colour as the A rating's white on green) has the same value in both. The drafts are dark only, so a new colour's plan text gives its light value beside the dark one. A scroll area keeps egui 0.37's fade (`ScrollFadeStyle`'s defaults: its edge's 20 points fading to half the colour behind it while there is more to scroll that way), the one gradient of the main UI, which is otherwise flat (no shadow but a dialog's, a floating window's and a popup's); the drafts draw it as a mask on each scroll container (`scrollFadesApply`), so the two stay alike |
| Control edges | Every live box, dropdown, toggle and button draws a 1-point edge inside its box, 30 lighter than its fill, so an empty box or an unheld toggle still reads as a control on the panel and inside a framed panel: `#5a5a5a` on the widgets' grey (60: a number box, a drag value, a dropdown, a button, an unchecked checkbox or radio button), `#1e7a9e` on the selection's blue (a checked box, a held toggle side, a lit button, a picked chip, a dropdown's or a list's picked row, the active tool: the selection blue never fills without its edge, part of the app's look as much as the blue itself, so a row that is not a control takes it too), `#787878` on the quiet grey `#5a5a5a` (a held foot or hand side, the positions layout's held choice, a chosen C rating), `#30b466` on the A rating's green. A toggle's unheld side has no fill, so its edge is 15 over the panel, `#2a2a2a`, the quietest. A text box keeps its own border (the Dark/light theme row); a frameless button (a menu's item, a window's close) stays frameless. Hover and press keep the edges they have, an open dropdown its own, and a disabled control draws none, so it still reads as off. In the light theme each edge is its fill darkened by 30 (grey 195 on the resting 225), and an unheld toggle side's the panel darkened by 15 (`#e1e1e1`); a number box keeps the text box's border (the Dark/light theme row). The drafts' stylesheet (`docs/prototypes/index.html`, the block after `.sel.on`) is the reference, the title bar's caption buttons there standing for the system's own and taking none |

### The wheel over a value

The mouse wheel over a closed combo box or a drag value steps its value, as Windows' own
controls do, which members know from 4ccEditor: wheel up takes the item above or one more,
wheel down the item below or one less, clamped at the ends (no wrap), one step per notch, by 1
in the units the box shows.

The same goes for the controls that move sideways: a slider's rail, a sliding toggle of two
or three choices (the Tactics styles, Few/Medium/Many) and a row selector (the Tactics preset
and formation selectors). On these wheel down takes the choice to the right, a slider one
more, and wheel up the one to the left. Members expect a control that moves sideways to go
right on wheel down whichever way their wheel scrolls a page, so these never follow Invert
number scrolling (below). Right is a slider's and a number's "more" (Many), and one direction
for every toggle beats a direction per meaning that no member can see.

The value box beside a slider is a number box and steps as every number box does, so with the
setting off a notch down over it moves the slider left. Either way such a box disagrees with
its rail or with every other number box, and every number box alike is the rule a member can
predict.

A toggle wraps round instead of clamping (up from the rightmost takes the leftmost, down from
the leftmost the rightmost). Clamped, a toggle at an end answers only one direction, so a
two-choice toggle ignores every notch but one way and a member who wheels the other sees
nothing happen, where a combo's long list does need its ends to stop a fast turn.

A checkbox and a row of plain buttons (the C/B/A ratings, Left and Right) are not stepped: a
checkbox has no order to step along, and a button reads as a press, not a value under the
pointer.

**The notch.** A notch is one line (or page) of a mouse wheel's events, and 50 points of a
touchpad's. A touchpad's events come as a stream of small deltas added up, so a touchpad steps
once per notch's worth. A mouse line is not counted in points, because egui's line is 40 points
on the desktop, so counted in points it would not step until the second notch. A wheel turned
with Shift held scrolls sideways and is no notch. Neither is a touchpad's scroll that goes more
sideways than up or down: the pane takes it whole, unless a control's own turn is still going,
which drifts sideways too.

The wheel steps once a frame at most, the rest of a fast turn stepping on the next frames, so
each notch is its own undo step in an editor, which seals its entry between frames.

**The keyboard first.** A notch first takes the keyboard from whatever widget holds it (a text
field being typed in, a drag value in typing mode, the stepped control itself included) and
steps two frames later, as a press on another control ends the focused one's gesture in an
editor. An editor seals only once no widget holds the keyboard, so a notch stepped while a
field kept it would join the field's undo entry, and every later notch with it.

Two frames, not one, because a field that commits its value on losing the keyboard learns of a
loss in the middle of a frame only on the next frame. (Such a field is the Ruleset editor's tier
id, whose typing would otherwise carry through another tier's id; egui's drag value commits
each keystroke.) The field's commit lands on that next frame, sealed at that frame's end, and a
step on the same frame would join it.

The step comes on that second frame whoever holds the keyboard by then. The Save editor's Squad table takes it
back at once, so that its keys go on working, and a step that waited until nobody held it would
never come.

**The step.** A disabled control ignores the wheel, and an open combo's list scrolls as a
list. The step goes through the control's own change path (a combo's selection, a drag
value's commit), so it is the edit a click or a typed value makes: the same validation, one
undo step per notch in an editor, or one per run of notches in one that merges a run of steps
to one value (`plans/save_editor/editing_ui.md`, the undo bullet). The step takes the wheel's delta, so
the scroll area around the control does not scroll too. A pointer that leaves the control ends
the turn there: the notches not stepped yet are dropped, and the rest of the last one, which egui
spreads over a quarter of a second, scrolls nothing.

**The rest rule.** A wheel that began by scrolling a pane keeps scrolling it while the pointer
sweeps over such controls, until the wheel has rested 500 ms: a control sees the wheel only by
being hovered, so without the rest rule scrolling the player view would edit every box that
passed under the pointer. A turn with Shift held, which scrolls sideways, counts as scrolling the
pane. A touchpad's sideways scroll doesn't, because its turns up or down often start with one.

One function in `studio_core`'s widgets applies these rules to a control's response, and every
combo box and drag value of the suite calls it, the shared libs' included (`team_widgets` and
`color_tools` depend on `studio_core`): a wrapper per widget kind would leave out every control
built with egui's own constructor. The drafts do the same for every
`select` and number input (`docs/prototypes/index.html`, the wheel listener), so a draft can
be tried as the app behaves (ST-WHEEL-01 to ST-WHEEL-04).

**The arrow keys.** In a whole-number box being typed in, Up and Down step the value by one,
clamped to the box's range as a notch's step is. egui steps a key press by the box's drag
speed, a quarter for a whole number, and the sum rounds back to the number it was, so a press
left to egui changes nothing. One function in `studio_core`'s widgets takes the two keys
before the drag value sees them, and every whole-number drag value of the suite is drawn
through it, the shared libs' included; the drag's own sensitivity stays egui's. A browser's
number input steps by one already, so the drafts need nothing (ST-WHEEL-07).

**Invert number scrolling**, a common setting (`invert_number_scrolling`, off by default, a
checkbox after Theme), turns the step over a number box (a drag value) the other way, in
every tool: wheel down one more, wheel up one less. Only the direction changes: the notch, the
rest rule, the clamping and the undo steps stay, and a pane scrolls as before.

A member whose wheel or touchpad scrolls the "natural" way (content follows the fingers)
reads wheel down as "more" on a number; a direction per box would split the suite, so the
setting is one switch, read by the one function that counts a number box's steps
(`number_wheel_steps`). The controls that move sideways and a closed combo box count theirs
without it (`wheel_steps`): members of either habit expect wheel down to move a sideways
control right and a list to the item below, so the setting would only turn these the wrong
way.

### No two widgets overlap

A headless test draws every screen of the Save editor at the default pane, on a PES 21 and a
PES 17 save: the player view with Appearance closed and open, the team view, and every dialog,
prompt and window the views open (each opened as its own tests open it). It fails when two
widgets' rectangles intersect.

It reads the frame's AccessKit nodes of the widget and label roles (those the pane-fit test
reads), each at egui's own rectangle for it clipped to what its scroll area shows, not at
AccessKit's bounds: those are the whole rectangle, so a list row laid out past its list's
edge, which nobody sees, would collide with the buttons under the list.

It compares every pair on one egui layer of which neither contains the other:

- a dialog, a window or a popup covers the view by design, and the view under it is still
  checked on its own layer;
- a node drawn inside another (a lineup row's labels, a marker on the pitch) is part of it,
  not a collision.

An intersection counts once it is more than one point deep in both directions, the draft
tolerance (two rows touching share an edge). An overlap a screen means (a marker's badge over
the pitch) is listed in the test by role and label, with why, never by position: a position
would excuse whatever moved there next.

Why a test and not the overlay alone: the overlay shows a mismatch where a capture of the
screen exists and someone looks at it, while a collision a later change brings (a longer
label, a widened field) shows on no capture until the next look, and egui draws a row too
wide for its room over its neighbour rather than refusing it. Another tool's views join the
test when they are built.

### Prototypes before implementation

Every tool's GUI, and every new shell element, is drafted first as an interactive web page and
refined with the maintainer (and shown to the members who asked to help shape it) before any
egui code is written: a page is quicker to change than a view, and a member can open it without
building anything.

Before a draft is refined with the maintainer, the lead reviews it for usability (a step a
member repeats, a choice the view could make for them, a dead end after a run), each idea
put to the maintainer and ruled beside the page: a flow problem shows on a page, not in a spec, and
moved after implementation it costs a view and its GUI scenarios instead of a page edit.

The draft then becomes the view's specification, so it uses only the CSS and HTML elements the
UI crates we plan to use can represent: `egui`/`eframe` and the UI crates of the dependency
table in `README.md` "External Dependencies" (today `egui_commonmark`, `egui_animation`,
`egui_extras`, `rfd`), and the shell's icon font. Anything else would promise a screen the
implementation cannot deliver. An element only an unlisted crate can draw needs that crate
added to the table first, by the rule of `CONTRIBUTING.md` "Dependencies":

- **Representable, for example:** egui's widgets (label, button, checkbox, radio button,
  selectable label, combo box, slider, drag value, single- and multi-line text edit, hyperlink,
  image, progress bar, spinner, separator, colour button), its containers (collapsing header,
  grid, scroll area, horizontal and vertical layouts, top, bottom, side and central panels,
  window, modal), tooltips, context and bar menus, drag and drop between widgets and of files
  dropped on the window from outside, native file dialogs (`rfd`), Markdown text
  (`egui_commonmark`), the icon font's single-colour glyphs, colour or position transitions with easing
  (egui's `animate_*`, `egui_animation`), cards and rows that change on hover (a `Frame` over
  a container that senses hover, `UiBuilder::sense`), mixed inline formatting in one line
  (colour, size, background highlight, underline, strikethrough: egui's `LayoutJob`), and
  tables with sortable or resizable columns and a sticky header (`egui_extras`' `TableBuilder`;
  the sorting is ours).
- **Not representable, for example:** free CSS layout (flexbox or grid placement egui's layouts
  and `egui_extras`' `StripBuilder` cannot express), CSS effects beyond fill, stroke, rounding
  and shadow (gradients, blur, filters), and per-character text effects.
- **Look:** one shared stylesheet in Studio's dark theme, so every draft looks like Studio and
  the drafts look like one another, its body text at regular weight (400), not the light weight
  of egui's default font, which reads too thin. Drafts are not reviewed in the light theme,
  which is second-class.

  A control the browser would draw itself is drawn as egui draws it, measured in the built
  window, not left to the browser, whose look is the system's:

  - the checkbox and radio button (a 14-point box or circle on the widget fill, the tick a
    polyline);
  - the slider;
  - a combo's open list (egui's popup under its button, opened by the draft's own code over
    the `select`; a click between two of its rows picks the nearer row, as a native list's
    rows meet, rather than closing the list on nothing);
  - a scroll bar where the app reserves a band for its floating one (the browser's hidden,
    the band kept clear).

  Spacing starts from the theme's the same way: a draft's margins, gaps and paddings are the
  ones egui draws with the suite's theme (a panel's margin 8, the item spacing 8 across and 3
  down, a menu's margin 6 with its entries a control's 18 high), so a view built from the
  draft needs no override. A draft that wants another value says why in the stylesheet's
  comment, and the app takes it as one theme or shared widget value, never as a margin each
  view adds by hand: the drafts first padded a view 12, spaced the toolbar 6 and drew their
  own menus, which the built views either made up for pane by pane or missed, and both looked
  equally fine.
- **Behaviour:** what a control does beyond its look (the wheel stepping a value, a drag, a
  key) is written in the plan with an acceptance scenario, not left to the draft alone: a
  comparison of the built window with the draft sees pixels, so a behaviour only the draft
  shows is lost without anyone noticing.
- **Measured against the draft:** each built screen is compared with its draft by a test in
  the suite, headless like the other view tests. The test draws the screen at the default
  window size with the app's fonts and theme, and reads each widget's box from egui's
  AccessKit tree. The draft's boxes come from a fixture a script records from the draft in
  Chromium, holding a hash of the draft it was taken from, so a test fails when the draft has
  changed since. Boxes are matched by their text, and one more than 2 points from its draft's
  fails; a difference accepted at a review is recorded in the fixture. Boxes, not pictures,
  because Chromium and egui draw text differently, so a pixel comparison would flag every
  label. In the tests, not by driving the built window, because that took the keyboard and
  pointer and a release build, and so was done one screen at a time as its slice landed: a
  later shared change (a spacing constant, a widget helper) moved screens nobody measured
  again. The built window is still looked at before a release, for what only it shows (the
  GPU path, a monitor's scaling).

  The boxes come first and need no new dependency. Rendered pixels in the tests (`egui_kittest`
  with `wgpu`, a dev-dependency, so nothing in the exe) come second, if the text colour and
  weight checks `draft_compare.py` makes from captures are still worth moving into the suite
  then: they cost longer test builds and a GPU, or a software adapter, wherever the tests
  run. The draft is recorded by a script, not opened by the tests through a webview (Tauri):
  the recording runs once per draft change, while a webview would start a browser on every
  test run, add a large tree to every test build, need a window on the main thread, and lay
  the draft out in WebKitGTK on Linux, not the Chromium it was approved in.
- **Fonts:** in a draft:

  - text is drawn only in the app's own font files, loaded by `@font-face` from
    `docs/prototypes/assets/fonts/` in the app's fallback order (the Dark/light theme row in
    "Other UI components"), naming no system font and no generic family, canvas text
    included;
  - no bold (egui has no bold face), but for two texts in a bundled heavier face: the Tactics
    pitch's formation name, which imitates a game label (`--font-label`, `FONT_LABEL`:
    `plans/save_editor/tactics.md`, "The formation's name"), and the status bar's notices, so they
    stand out among the bar's other texts ("Status bar", above);
  - every line is at egui's row height, 1.2 times the font size, set explicitly, since egui
    rounds the font's `hhea` height (1.17 times the size for Roboto Flex) to whole pixels, 15
    at 12.5 and 18 at 15, where a browser keeps the fraction (and with Selawik took the
    Windows metrics, 16 at 12.5);
  - egui's floor under a widget's height, `interact_size.y` (18: a button, combo, drag value,
    checkbox row or list row), is stated as a `min-height`, which the browser's 16-point line
    plus the padding used to supply by accident;
  - text is drawn a second time in one place at 30% strength (a `text-shadow` on the body,
    which form controls are told to inherit), because egui's dark theme turns a glyph's
    coverage c into alpha 2c − c², which a full second drawing gives: without it a draft's
    text reads thinner and dimmer than the app's. A browser's antialiasing is wider than
    egui's, so a full second drawing reads heavier than the app; 30% gives the same ink.
    Canvas text, which no shadow reaches, is drawn once.

  A font named but not installed falls back silently: the drafts named Ubuntu, which no
  machine they were opened on had, and every layout was reviewed and calibrated in Segoe UI.
  `scripts/drafts/draft_fonts.py` (Chromium's `CSS.getPlatformFontsForNode` over every text
  node of every page) lists the fonts the drafts really draw in and fails on any other; it
  runs after every draft edit.

  Two things are no glyph of the app's: a member's own text (the sample saves' names, ♂ and
  fullwidth letters), which eframe's system fallback draws in the app too and which the script
  knows by its characters, and the simulated window's title bar, the OS's in the app, which
  draws its title in the system's caption font (`--font-os`, Segoe UI) and its caption
  buttons' glyphs rather than typing them.
- **Size:** the UI is drawn inside a simulated window of the window's default size ("Shell
  layout": 1280 × 780, fitted to 90% of the browser's `screen` size as Studio fits the
  monitor), on a desktop-colored page. CSS pixels are logical pixels, as egui's points are, and
  every size is the client area's, as the app's are, the drawn title bar and border outside it.

  The draft controls stand in one column on the page's left, in sections: the window (a size
  choice: the default, the smallest default of 1264 × 648, the minimum of 960 × 600, the whole
  monitor), the shell's controls grouped by surface, then the active tool's. A column rather
  than strips above the window, so the window starts at the page's top at every tool and a
  tool with many controls does not push it down the page.

  Narrower than the tool's design width the simulated window scales its content down with the
  width, as Studio does (`spec/core/gui.md` "Shell layout", "Scaling with the width"), so a
  narrow size shows what a member sees rather than a layout Studio never draws.

  Its title bar is the app's on Windows 10 as captured (30 points tall, the title in white
  after a 30-point gap, three 46-point caption buttons with Windows' hover fills), so the
  window's top reads as the app's does. Like Studio Web's window
  ("Browser deployment: Studio Web") it resizes from its bottom-right corner and maximizes to
  the page from its title bar (a button, or a double-click on the bar). It also minimizes to
  its title bar alone at the desktop's bottom left (Windows' place for a window with no taskbar
  to go to), Restore bringing it back as it was, and its close asks the tools as the window's
  close does (the Save editor's unsaved prompt, an upgrade running), then takes the window off
  the page until a reload: an easter egg, which a draft's walkthrough never needs.

  The column's window section reads its size live, in pixels and as a share of the monitor,
  which is how the default size is tuned. A full-page draft in a maximized browser shows room
  the real window does not have. The frame is the harness, not the UI, like the draft
  controls; its CSS transform makes the fixed-position menus and dialogs place themselves
  inside it, as egui's do in the window.

The drafts are one host page and a page per tool, in `docs/prototypes/`. The host,
`index.html`, holds what every tool shares, once:

- the simulated window above (size choice, resize, maximize, the size readout);
- the shell's own elements (the sidebar listing every tool, the status bar, the settings menu,
  the help window, the first-run dialog);
- the shared stylesheet and the drawing helpers.

The host's sidebar switches the tool view, which draws the picked tool's page: `tools/<tool>.js`
(`save_editor.js`, `ruleset_editor.js`, `team_compiler.js`, `export_upgrader.js`), a script
that registers the tool with the host and draws only its view, loaded by a `<script>` tag. Its
images are files under `assets/`.

A script, not an HTML page the host fetches or frames: a page opened from disk cannot fetch
another file, and an iframe would hold a tool's menus and dialogs inside the tool area, where
egui's span the whole window.

A tool with a script is listed among the registered tools, as it will be once built; the
others keep their stub or their grayed name. The view uses the shell as the built one will: the
sidebar's PES selector is the one it reads, and what it reports in the status bar is a notice,
with a notice's lifetime. The host opens on the tool its address names
(`index.html#save_editor`, the tool script's name), so a pointer to one draft is one link.

One host is what keeps the drafts easy to change: the window's size, the sidebar or the theme
is edited once, not in every draft. Behavior is faked with sample data, never wired to the
real libs. A draft that must travel as one attachment is bundled by
`scripts/drafts/bundle_drafts.py` (the host, every tool script and its images inlined into one
HTML file); easy prototyping comes first, so the bundle is a convenience, not the format.

The help's texts are the one thing a draft takes from the build instead of sampling it.
`docs/prototypes/help.js` holds the build's help: every chapter's topics and each tool's
catalog. The host draws its help window and its log lines' texts
from that file. A test in `studio` compares the file with the help the build assembles from
the registered tools, and on a difference it fails naming `just draft-help`, which writes the
file again. The file is generated because a hand-made copy fell behind each time a catalog
row changed. Placeholder texts would not do either: the draft's windows show catalog text, so
placeholders would change their sizes and spoil the comparisons with the built window. Two
kinds of help text stay in the drafts:

- the What's new chapter, a sample changelog: the real one changes with nearly every change a
  member would notice, and a sample shows its layout as well;
- texts the plan adds before the build has them (a code the build's catalog lacks yet), kept
  in their tool's draft script until the build carries them.

Each tool page is the first step of its view's build: Phase 8's list in `development_plan.md`
names it ahead of every view, and each tool plan says where its draft sits in that tool's
build order. A draft is drawn whole, every screen the tool's plan describes with sample data,
before the first slice of the view is coded; a slice that changes what the draft shows changes
the draft first, so the draft stays the specification the view is checked against.

**Layout edit.** The host's draft controls carry a "Layout edit" toggle, so the maintainer
tunes an arrangement by hand instead of describing it. While it is on, every panel a tool
script names (`data-panel="<name>"`: group boxes, columns, sidebars, bars; never a single
control) shows an outline, a handle that moves it and a corner that resizes it, and the
panels' own controls take no input. Each panel is tuned on its own.

A moved panel is pinned where it was dropped, in window points: no later resize of another
panel moves it, and its own slot in the layout stays as it was, so the move pushes nothing
either. (Not an offset from where the layout puts it: a neighbour's resize then dragged the
moved panel along, 2026-10-26.)

A resize sets the panel's width and height, and the panels around it that are not pinned
reflow, as they do in the window. A panel laid out in columns (the stats, the positions, a
grid of fields) can be narrowed past its columns' width, and then reflows into fewer columns
rather than stopping at its widest row (a draft aid alone: the built views never narrow,
`spec/core/gui.md` "Scaling with the width").

"Copy layout" puts one line per changed panel on the clipboard (the tool, its screen or tab,
the simulated window's size and the browser zoom, and each panel's name with its rectangle in
window points before and after). The tweaks survive a reload, and "Reset" clears them.

The string is evidence for the lead, not a layout file. The views lay out by width rules (rows
picked by width, caps, fixed cells), so the lead turns a tweak into width constants and rules
in the plan and the code, and reports one no rule expresses (an overlap, a panel placed
freely) rather than placing it by coordinates. Panel names are the readable, stable half of
the string: a draft renames a panel only with its plan section.

**The host's other review aids**, each built once in the host for every tool's draft:

- **Remarks.** A "Remark" toggle beside "Layout edit": a click on a panel or a control opens a
  note field, and "Copy remarks" copies one line per note, `tool/screen › panel › control:
  text`, with its link (below). Remarks pinned to an element, not prose ("the box under the
  pitch"), which the lead maps to an element and sometimes wrongly. Notes persist like the
  layout tweaks, until "Reset".
- **Links.** The host keeps the current tool, screen and draft state (the tab, an open dialog,
  the team picked, the draft controls) in the URL's fragment
  (`index.html#save_editor/tactics?team=3&dialog=preset`), read and written through one host
  helper each tool script calls for its few keys; opening a link draws that state. Every
  remark and layout line carries its link, so the lead opens the exact state in Playwright
  rather than repeating clicks from a description.
- **Longest values.** A draft control that fills every text from the longest real values
  (player and team names from the fixture saves and `teams_list.txt`, the longest option of
  each list, the widest numbers), extracted once by a script into `assets/longest.js` (a script
  the host loads with a `<script>` tag, not a JSON file: a page opened from disk cannot fetch
  one); each tool script draws its texts through a host helper that picks the sample or the
  longest value. Short sample names hide clipping: a real 26-character name ("3DSMAX HAS
  STOPPED WORKING") overflowed the Tactics instruction combos at the default window in the
  built view, where the draft had shown no overflow.
- **The app's font.** The host loads the font files the app bundles by `@font-face`, at egui's
  sizes, so a text's width in the draft predicts the app's to within hinting; with the
  browser's own font a row that fits in the draft wraps in the app, and a width constant
  cannot be settled from the draft.
- **Overlay.** A draft control that lays a capture of the built window over the draft at half
  opacity, or beside it: captures taken at the simulated window's size by the lead's
  PrintWindow script into `assets/captures/<tool>_<screen>.png`, refreshed when a view's slice
  lands, each dated in its corner so a stale one shows. A shifted panel or a different gap
  shows at once, to the maintainer as to the lead, where two separate captures compared by eye
  miss it. A difference of one pixel between the draft and the app is accepted. Two are
  accepted only for an element that cannot be moved closer without extra code: a browser and
  egui round text and borders apart, and chasing the last pixel there costs code a maintainer
  then owns. An element the app places itself, by a margin, a gap or a size it sets, is moved
  to within one pixel, however small the offset: two pixels are never accepted on their own.
  Anything larger is a mismatch, fixed or ruled. A layout test pinning a draft measure may
  allow the same.
- **Draft measure.** `scripts/drafts/draft_compare.py SCREEN` measures a screen open in the built
  window against its draft (`--modal` one dialog, `--menu` one open toolbar menu).

  Every element named on both sides (the app's through UI Automation,
  `scripts/drafts/uia_dump.ps1`; the draft's from its DOM in Chromium) is paired by its text,
  and each pair's largest offset is sorted into the tolerance's bands:

  - over 2 px (a mismatch);
  - 1 to 2 px (each looked at: accepted only where the element cannot be moved closer
    without extra code, never for one a margin, gap or size of the app's own places);
  - within 1 px.

  A pair whose boxes differ by design (a text's ink against the widget holding it, a
  collapsing header's button with its arrow) is listed apart, and a checkbox's width is not
  compared (the draft's label spans its cell).

  Every text's ink is measured in both windows' captures too, its glyphs' colour and its
  weight against the screen's others, and a colour or weight apart is listed: a colour reads
  as weight to the eye, and a box's place says nothing of either (the titles' white against
  the drafts' grey went unseen until it was measured). A pair of two widgets (a button, an
  input, a selectable label, a checkbox) is measured for its fill and its text's colour as
  well, since a button's grey or a selected row's highlight passes every geometry and ink
  check.

  The whole table lands in `.tmp/draft_compare/`. A closed menu or a popup shows no elements,
  so it is measured open, as its own screen.
- **Draft shots.** `scripts/drafts/draft_shots.py` captures every screen of every tool (the list from
  the tool scripts' registrations, reached through their links) at the default and the
  smallest default size with Playwright, and lists those whose pixels changed since its last
  run (a gitignored baseline folder). One edit to the host changes every tool's draft at once;
  the list shows the side effects on the tools nobody was looking at before the edit lands.

### Cancellation

What exists of this is in `spec/core/gui.md` "Cancellation".

During a compile the Compile button becomes Cancel. A task still waiting for a worker at the
click never starts. A texture task also checks the flag between its textures, since it converts
them one after another and a folder of large BC7 encodes can be one
of a run's longest tasks. On a cancel the run's staging is discarded and the previous outputs
stay as they were. In the grid, every cell returns to its check-phase state (the run put
nothing in place, so nothing is "done"), and the log's last line says the run was cancelled, with
no `Run finished` line above it, so a later reader of the log does not take a short run for a finished one.

**Closing the window** asks every tool, not only the one in view, and so does every close the
shell performs itself (the Compiler's quick-compile close on success included). Ctrl+Q closes
the window from any tool, as its close button does, even while a text field holds the
keyboard: it is the shell's key, not a tool's, so a tool with no File menu closes on it too,
and a tool's `Exit` entry only shows it.

A tool holding unsaved work (the Save editor's edits) reports it through a `StudioTool` hook
beside `version_change_blocker`, `fn hold_close(&mut self) -> bool` (default `false`). The
shell calls it in sidebar order until a tool returns `true`, which also opens that tool's
prompt in its view, and the shell then cancels the close (`ViewportCommand::CancelClose`) and
makes that tool the active view. The tools after it are not asked, so only one prompt shows at
a time.

Save or discard sends a close request back to the shell (`ToolContext::request_close`, a
`ShellRequest`, as a tool switch is), which closes the window through the same path, asking
every tool again, so a second tool with unsaved work gets its own prompt in turn. Cancel sends
nothing, which keeps the window and ends the close. A close the shell decided alone would drop
the edits of a tool whose view was not drawn.

A tool with a run in flight reports it through the same hook. For a run with a Cancel (the
Compiler's compile, the Export upgrader's run), its prompt offers two choices:

- to cancel the run and close once it has ended, the close request going back then;
- or to keep the window.

The Compiler's DpFileList upgrade takes moments and has no Cancel, so it holds the close with
no prompt, and the window closes once the upgrade has ended. A run whose Cancel was already
clicked is held the same way: it has nothing left to keep.

The close is held because an exit cannot discard the run's staging as a cancel does: a run
killed while writing leaves its staging folder behind, and one killed while it puts its files
in place can leave only a part of them there (ST-RUN-05, ST-RUN-06, TC-GUI-23, EU-GUI-08).

A close no tool holds hides the window on the frame it goes through. eframe drops the window's
drawing surface before the window itself, and in between Windows shows what lies under that
surface, never painted and white on either theme; hidden first, the window shows nothing as it
goes. On Wayland winit cannot hide a window, so there the command does nothing (ST-RUN-15).

**Restarting as administrator.** A tool whose next step needs administrator rights asks the shell
to start the app again with them (`ToolContext::restart_elevated`), and names the command the new
window carries on with, one that `--gui` takes. The shell first asks whether any tool would hold
the window's close, through `fn holds_close(&self) -> bool`, which answers for `hold_close`
without opening its prompt. If one would, nothing starts. Otherwise Windows' permission prompt
opens. On Yes the new program starts, and this window closes.

In every other case the window stays, and the tool that asked is told why
(`StudioTool::restart_refused`): a tool that would hold the close, a No, or a start that failed,
with its reason. What it does then is its own to say (`team_compiler/pipeline.md` "6. Post-processing").

The prompt comes before the close, where the update's restart starts its program after it, because
a No must leave the window as it was. So for a moment two copies run, and the new one logs as a
second copy does (ST-RUN-12). The window's place is saved before the new program starts, which
opens where this one stood (ST-RUN-16).

### Browser deployment: Studio Web

What exists of this is in `spec/core/gui.md` "Browser deployment: Studio Web".

The same `studio` binary crate compiles to WebAssembly (the eframe `wasm32` target), producing
**Studio Web**: a browser-served, deliberately *lite* edition of the suite. Its purpose is
convenience, not parity: a regular user on a PC other than their usual one opens a bookmark and
compiles their own team or edits its settings, without hunting for the tool's download link. It is
never meant to compile a full cup's worth of DLC; that stays the desktop binary's job. Studio
Web is its codename; members know it as **Limited Tool Works** (LTW), a name chosen so nobody
expects the desktop feature set from it (`development_plan.md` "The browser edition's name").

The user opens the URL, the WASM application loads, and from that point it works with local files
via the browser's File System Access API (`showDirectoryPicker`).

**Tool eligibility.** Tools split into three tiers by how much of the desktop platform they lean on:

| Tier | Tools | Web cost |
|---|---|---|
| Web-eligible, cheap | Save editor, Kit config editor, Music export editor, Export upgrader checks: tools that read a few user-picked files and write results back | Only the async file-access adapter; the lib crates and the egui shell compile unchanged |
| Web-eligible, pipeline-bound | Compiler (single team), Balls compiler, Stadium compiler | The pipeline adapters below; single-export scale only |
| Desktop-only by construction | Match tracker (Win32 memory), Player aesthetics editor's Blender launch, self-update, elevation, live folder watching | Not offered; the WASM build hides them (saved-match viewing stays available; see the Match tracker plan) |

Differences from the desktop build:
- **A window on the page, not the page.** The browser is usually maximized, and the views are
  laid out for the desktop window's size ("Shell layout"), so stretched over the whole page
  they turn sparse. Studio Web draws the same shell (sidebar, tool view, status bar) inside one
  `egui::Window` titled with the edition's display name (`<app>` is Limited Tool Works here,
  "Window title") over a plain backdrop, open as the page loads, at the desktop window's default
  size, centered, movable and resizable, with the desktop window's three caption buttons in
  its title bar, as the drafts' simulated window has them:

  - minimize parks it at the page's bottom left as its title bar alone (Restore brings it
    back as it was, maximized or not);
  - maximize pins it to the whole page (`fixed_rect`) and restores the earlier rectangle;
  - close asks the tools as the desktop window's close does (`StudioTool::hold_close`: the
    unsaved prompts, a run in flight), then ends the session as closing the desktop app does
    and leaves the backdrop with one small `Reopen LTW` button at the page's centre (the only
    way the page ever shows it: a page always loads with the window open), which starts a
    fresh session, the settings kept (they live in the browser's storage, as the desktop's in
    `settings.toml`).

  Ending rather than hiding: the prompts that guard the close have already saved or discarded
  the work, so a window that came back holding it would make the prompt's Discard a lie; and a
  member who wants it back as it was minimizes instead.

  The browser tab's own close or reload asks too while a tool would hold the close (the page's
  `beforeunload`, whose prompt is the browser's generic one, since a page may not draw its
  own): without it, closing the tab would drop unsaved work with no question, where the
  window's close asks.

  One shell function draws into either host: the desktop's root `Ui`, or this window's
  (`Panel::show` takes any `Ui` since egui 0.34). Not a window manager of one window per tool:
  on the desktop the system's window manager already does that job and Studio shows one tool
  at a time, and the page keeps the same one-tool shell. The floating windows (the shell's
  help and settings, the Save editor's panels) are the egui context's, not Studio's window's,
  so they float over the whole page rather than inside it, as a second desktop window would; a
  modal dims the whole page.
- **No folder watching**: browsers don't support `notify`. The user picks their exports folder
  manually; a "Rescan" button replaces the automatic watcher.
- **File access is permission-gated**: the user must grant access to each folder (exports, output,
  PES install, savefile). This is a browser sandbox constraint, not an egui limitation.
  `showDirectoryPicker` requires a secure context (HTTPS) and is Chromium-only at the time of
  writing; Firefox/Safari users get single-file picking, which covers the cheap tier but not
  folder-based exports.
- **Pipeline adapters are the real cost**: filesystem access is asynchronous and handle-based,
  and blocking I/O, ordinary threads, and the `Condvar`-based `MemoryBudget` backpressure are
  not drop-in browser APIs. The pure format/domain logic is reused as-is, while
  `libs/pipeline`'s scheduling and I/O get browser variants. Parallel WASM
  (`wasm-bindgen-rayon`) needs `SharedArrayBuffer`, which requires the server to send COOP/COEP
  headers (`Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy:
  require-corp`). Once built, every pipeline change carries a
  dual-target tax (`#[cfg(target_arch = "wasm32")]` forks in the scaffolding), which is why this
  tier ships after the desktop pipeline has settled, not alongside it.
- **Memory ceiling**: `wasm32` addresses at most 4 GB, and browsers typically grant less. Exports
  average ~200 MB and texture conversion expands them, so a single team compiles comfortably while a
  multi-team run does not. Studio Web enforces a small in-flight limit (one or two exports) rather
  than exposing the desktop thread/memory settings.
- **Embedded resources**: the ~6 MB of templates and fallback bins embedded in the desktop exe (see
  "Resolved decisions" in the Compiler's plan) are demand-paged on desktop but fully downloaded
  and resident in a `.wasm`. The template accessor (embedded → shadowed by the `templates/` override
  directory) is the single seam: the web build may swap the embedded source for lazy fetches behind
  it if the download size matters.
- **Transfer size:** a target, not a limit. The first load should stay at a few MB as the
  browser receives it (brotli or gzip compressed), so a member on an ordinary home connection
  waits seconds, not minutes. Phase 18 measures it. Past that, the embedded resources are the
  first thing to fetch lazily (the bullet above).
- **Native-only features stay unavailable**: live process tracking, Blender/PES launch, elevation,
  and binary self-update. Confirm archive and audio support on the chosen browser target before
  promising desktop parity.

**Hosting.** The intended host is the community's own server (the `implyingrigged.info` wiki
machine: nginx on Debian, admin access available), which can set the COOP/COEP headers that
GitHub Pages cannot; the `coi-serviceworker` workaround stays as a fallback for header-less hosts.
Deployment is a static directory (`.wasm`, JS glue, `index.html`) under an HTTPS location; the
build runs `trunk`/`wasm-bindgen` in CI and the release job copies the output over. Suitability is
evaluated when the web tier is scheduled; the requirements are just static files, HTTPS, and two
response headers.

### Acceptance

Format and rules: `CONTRIBUTING.md` "Testing". `ST` is the shell's code (`studio_core`'s shell
and widgets, and the `studio` binary's launch modes); IDs are never reused; later phases append.
The shell is not a tool, so its scenarios live here, beside the sections they prove.

**Phase 8 scope.** Phase 8 completes the shell the Phase 3 slice started: the sidebar, the
settings menu, the status bar, the window title, the help window and `UTW help`, the
log panel widget, the first-run data-location dialog, the `last_tool` reopening, the
`--gui` autorun and the window's opening size.

What a scenario observes is what a frame draws (through the headless harness of
`studio_core/src/shell/mod.rs`: the frame's AccessKit nodes, a click as press and release
frames, the viewport and output commands a frame emits, a title or a clipboard copy; a color,
which no AccessKit node carries, is read back from the shell state the frame paints from), the
settings file, and what the binary prints; `manual` marks only what needs a display, a native
dialog or a running game.

The tools in a scenario are stub tools registered with the test's shell unless a real one is
named; "the settings file" is one under the test's own folder (`AppPaths` pointed there),
never the developer's. The Compiler's own toolbar, grid and cancellation are `TC-GUI`
scenarios (`plans/team_compiler/README.md` "Acceptance"), the Save editor's view `SE-GUI` and
the Export upgrader's `EU-GUI`.

**Window** (ST-WIN-01 and ST-WIN-02 are built: `spec/core/gui.md` "Acceptance")

```
ST-WIN-03   GIVEN two main stub tools and a special stub tool declaring a 480 × 640 size
            WHEN the active tool goes from the first main tool to the second
            THEN no size or position command is sent; WHEN it goes to the special tool THEN the
                 window is asked for 480 × 640, centered; WHEN the member resizes it and moves it,
                 and the active tool goes back to a main tool THEN the main class's last size and
                 position are restored; WHEN it goes to the special tool again THEN its own last
                 size and position
ST-WIN-04   GIVEN a main tool active and the window moved to (100, 50) and resized to 1100 × 700
                 on a 100% display
            WHEN the window closes and the GUI starts again
            THEN the settings file holds window_main as [100, 50, 1100, 700, 1, 0], the
                 native window's options carry the position (100, 50) and the inner size
                 1100 × 700 and are not centered or maximized, and the first frame sends the
                 outer position (100, 50) and no size, not the fit's; GIVEN the same on a 200%
                 display, the window 2200 × 1400 pixels THEN window_main is
                 [100, 50, 1100, 700, 2, 0], the options' position (50, 25) and inner size
                 1100 × 700, and the first frame's (50, 25); GIVEN the window maximized when
                 it closes, or minimized from maximized THEN window_main is the place it had
                 before the maximize with 1 last, the options carry that place and are
                 maximized, and the first frame, the primary monitor's scale and its own the
                 record's, sends the maximize alone; GIVEN the same with the primary
                 monitor's scale, or the frame's, another than the record's THEN the first
                 frame sends the outer position, then the maximize;
                 GIVEN a window_main of five numbers THEN the options are not
                 maximized; GIVEN a remembered place whose title bar
                 lies on none of the window's monitors THEN the window is created at the place
                 and its first frame sends ST-WIN-01's fit instead of the position, preceded
                 by an unmaximize when the record says maximized; GIVEN no
                 monitor list (a frame with no window) THEN the first frame sends the place's
                 position; GIVEN a last tool of the special class THEN it opens at
                 window_special's place
ST-WIN-05   GIVEN the program at `C:\Tools\UTW\UTW.exe`
            WHEN the taskbar's relaunch values are made for it
            THEN the command is `"C:\Tools\UTW\UTW.exe"`, the icon `C:\Tools\UTW\UTW.exe,0`,
                 and the application ID `UnlimitedToolWorks.` and sixteen hex digits, the
                 same for `c:\tools\utw\utw.exe`, another for `D:\Other\UTW.exe`; GIVEN a
                 window on Windows WHEN the values are set on it THEN its property store
                 gives back the ID, the command, the program's name and the icon
ST-WIN-06  manual  GIVEN the release bundle on Windows, started from its exe, no shortcut
                 to it anywhere
            WHEN its taskbar button is Shift+clicked, then middle-clicked
            THEN each opens another window; GIVEN a second copy of the bundle in another
                 folder, running THEN the two copies' buttons are two groups; GIVEN a
                 button pinned by an earlier version THEN how it stands beside the
                 running window is noted
```

**Sidebar**

```
ST-SIDE-01  GIVEN three registered tools and a settings file whose last_tool names the second
            WHEN the GUI opens
            THEN the sidebar's rail lists the three in registration order, the second is
                 active and its view is the one drawn, and the opened sidebar shows their full
                 labels; GIVEN one whose last_tool names a tool the build lacks THEN the first
                 is active
ST-SIDE-02  GIVEN the GUI open on a tool
            WHEN the pointer rests on the sidebar's rail, then leaves it
            THEN the full sidebar with its labels is drawn over the tool's left edge while the
                 pointer is on it, the tool's view keeping its position and width, and only the
                 rail is drawn once the pointer has left; a click on a rail entry switches to
                 that tool without the hover; WHEN the pointer rests on the rail a second time
                 THEN the full sidebar is opaque from its first frame, as the first time
ST-SIDE-03  GIVEN the selector at PES 21 and pes_folder_path resolving to a folder holding
                 PES2019.exe
            WHEN the sidebar is drawn
            THEN the selector is red and its tooltip names the exe found; GIVEN the folder
                 holding no PES exe, or missing, or a file in its place (the exe's own path
                 typed in), THEN the selector is amber and the tooltip says what was found;
                 GIVEN it holding PES2021.exe THEN neither
ST-SIDE-04  GIVEN a tool reporting a version_change_blocker
            WHEN the sidebar is drawn
            THEN the selector is disabled with the tool's reason as its tooltip, and the setting keeps its
                 value; GIVEN no tool blocking WHEN another version is picked THEN the settings
                 file holds it and every tool reads it at its next frame
ST-SIDE-05  manual  GIVEN the selector at PES 21 and PES2019.exe running from a folder other than
                         the resolved pes_folder_path
                    WHEN the poll next runs
                    THEN the selector switches to PES 19 once, the status bar shows the notice
                         naming the switch with a "Fix PES path" action, the action rewrites
                         pes_folder_path from the running process (the ** placeholder put back
                         where the folder's own name holds the version's year), and a later
                         manual change back to PES 21 is not switched again while the program
                         lives
ST-SIDE-06  GIVEN the GUI open
            WHEN the logo is clicked
            THEN the About popup shows the version block (version, build kind, target triple,
                 data location, selected PES version), links to the release page, the repository
                 and the help, and its Copy button puts exactly that block on the clipboard
ST-SIDE-07  GIVEN a build registering two of the suite's tools
            WHEN the sidebar is drawn
            THEN the suite's other planned tools are listed after them, grayed and not
                 clickable, each tooltip saying "Coming soon™"
ST-SIDE-08  withdrawn: no tool is marked command-line-only, since every registered one has a window
ST-SIDE-11  withdrawn: with that mark gone (ST-SIDE-08), the `vgl27` builds' sidebar is every build's
ST-SIDE-12  GIVEN a build registering two tools and a third whose window it hides, the hidden one
                  registered first and named by the settings file's last_tool
            WHEN the GUI opens
            THEN the hidden tool is listed among the planned entries, grayed and not clickable, its
                 tooltip saying "Coming soon™"; the first of the other two is active, and no request
                 to show the hidden one changes that; a file meant for the hidden one is opened in
                 no tool; the settings menu has no section for it; its chapter is in the help without
                 its topic on the window; and its commands still run
ST-SIDE-13  GIVEN the program at version 0.0.3
            WHEN the GUI opens
            THEN the Compiler and the Export upgrader are hidden as ST-SIDE-12 says, and
                 `UTW --gui compiler compile` exits 2, saying that `--gui` comes in a later version;
                 GIVEN it at a version ending in `-dev` THEN neither is hidden
```

**Settings menu**

```
ST-SIDE-09  GIVEN stub tool A, which targets the PES version, and stub tool B, which does not
            WHEN A is active
            THEN the selector shows the version, in the rail and in the opened sidebar; WHEN
                 B is made active THEN the selector is disabled and holds no text in both, takes
                 no colour from the exe check, its hover is `This tool does not use the PES
                 version`, and every tool entry's icon stands where it stood under A, in the
                 rail and in the opened sidebar; the setting is unchanged by the switch, and
                 the Settings menu's PES version row still shows and changes it
ST-SIDE-10  GIVEN a build registering fourteen stub tools, drawn in a window 420 points high
            WHEN the rail is drawn
            THEN no tool entry in view meets the tail (its separator, Report, Help and
                 Settings), the last tool entry is not in view, Settings ends inside the
                 sidebar, and the logo and the version selector stand where they do in a
                 window 780 points high; WHEN the wheel is turned over the tool entries
                 until they move no further THEN the last tool entry is in view above the
                 tail's separator, the first is not in view, and the logo, the selector,
                 Report, Help and Settings have not moved; WHEN the sidebar is then opened
                 by a hover THEN every tool entry stands at the height it has in the rail,
                 and head and tail where they were; no scroll bar is drawn in either; GIVEN the same
                 build in the window 780 points high THEN every entry is in view and a
                 wheel turn moves none
ST-SET-01   GIVEN two registered tools with settings sections and the second active
            WHEN the settings gear is clicked
            THEN the menu shows the common section and one collapsible section per tool, the
                 second tool's expanded and the first's collapsed
ST-SET-02   GIVEN the menu open
            WHEN a common setting (`thread_count`) is changed
            THEN the settings file holds the new value under [common], every tool table as it
                 was, and ctx.common() returns the new value on the next frame
ST-SET-03   GIVEN a data directory that cannot be written
            WHEN a setting is changed
            THEN the change applies for the session, the status bar's left slot shows the
                 settings_save_failed condition, and no dialog or prompt opens
ST-SET-04   GIVEN the selector at PES 2019 and the menu open
            WHEN `D:\Games\Pro Evolution Soccer 2019` is stored as a pick on the PES folder
                 row (the pick's rule called with that folder: the native picker is manual)
            THEN pes_folder_path holds `D:\Games\Pro Evolution Soccer 20**`, and with the
                 selector at PES 2021 the resolved folder is `…Soccer 2021`; GIVEN `E:\PES`
                 THEN it is stored as given; WHEN A folder per version is switched on and PES
                 2021's row typed `F:\PES2021` and committed THEN [common.pes_folders] holds
                 21 alone, PES 2021 resolves there and PES 2019 to the main row's, and the
                 toggle cannot be switched off; WHEN Fix PES path is applied for a running PES
                 2019 at `G:\PES 2019` (the notice's action applied with that folder: the
                 running process is manual) THEN [common.pes_folders] gains 19 and the main row is
                 unchanged; WHEN both rows are emptied THEN the entries are gone and the toggle
                 can be switched off
ST-SET-05   GIVEN two sessions that read the same settings file, the first having since
                 saved a new `thread_count` and a new value in a tool's table
            WHEN the second changes `theme` and saves
            THEN the file holds the first's two values and the second's theme; WHEN the
                 second then changes `thread_count` too and saves THEN the file holds the
                 second's `thread_count`; GIVEN a key the first session removed from a tool's
                 table WHEN the second saves a change elsewhere THEN the key stays removed
ST-SET-06   manual  GIVEN the built window on Windows, the selector at PES 2019 and the menu open
            WHEN `D:\Games\Pro Evolution Soccer 2019` is picked in the system's folder dialog
                 through the PES folder row's Browse
            THEN the row's edit shows `D:\Games\Pro Evolution Soccer 20**`, the value stored
ST-SET-07   GIVEN the menu open and the Exports folder row's edit holding the keyboard
            WHEN letters are typed and Escape is pressed
            THEN exports_folder_path is what it was, in the session and in the file, and the
                 row shows it
```

**Status bar and window title**

```
ST-BAR-01   GIVEN no condition, no background activity, no notice and no open save, the window maximized
            WHEN the status bar is drawn
            THEN it shows the version number in small text and the Reset window button and
                 nothing else, at its fixed height
ST-BAR-06   GIVEN a main tool active, the window at 1280 × 780 on a 1920 × 1080 monitor
            WHEN the status bar is drawn
            THEN it draws no Reset window button; GIVEN the window resized to 1100 × 780,
                 or maximized, THEN the button is drawn; GIVEN a special tool declaring
                 480 × 640 active, its window at 480 × 640 and moved, THEN no button;
                 GIVEN an 800 × 600 monitor and the main window at its minimum,
                 960 × 600, THEN no button, and resized to 1100 × 700 the button is
                 drawn; GIVEN a click on the button after which the window reports
                 the size it had THEN no button, until its size changes
ST-BAR-05   GIVEN a main tool active, the window maximized on a 1920 × 1080 monitor
            WHEN Reset window is clicked
            THEN the window is restored and asked for 1280 × 780, centered on that monitor;
                 GIVEN a special tool declaring 480 × 640 active and its window moved and
                 resized THEN it is asked for 480 × 640, centered; GIVEN a primary monitor of
                 1920 × 1080 at 100% beside one at 200%, and a window scaled for the second THEN it is
                 asked for 1280 × 780, centered on the second when the window's centre lies there, and on
                 the primary when it lies on neither
ST-BAR-02   GIVEN the first tool active and the second reporting a ToolActivity
            WHEN the status bar is drawn
            THEN its right slot shows the second tool's activity, centred in the bar's height;
                 GIVEN the second tool made
                 active THEN the slot is empty (its own run strip shows it)
ST-BAR-03   GIVEN a tool publishing a Notice with an action
            WHEN the status bar is drawn
            THEN its middle slot shows the text, the one action and the dismiss X, centred in
                 the space the left and right slots leave, as one group, until the action is clicked or the notice dismissed,
                 or the tool its action shows is opened another way; GIVEN a notice whose
                 action shows the tool already open THEN the slot stays empty; GIVEN a notice
                 without an action THEN it leaves the slot by itself after a few seconds, and a later
                 notice replaces an earlier one; GIVEN a 1280-point window, the version on the
                 left, and a notice of 100 characters with an action THEN its whole text is
                 drawn; GIVEN one longer than the bar holds THEN its text ends in an ellipsis
                 inside the middle slot and its tooltip is the whole text
ST-BAR-10   GIVEN a tool's notice whose action opens something inside that tool
            WHEN the status bar is drawn with that tool shown, or with another
            THEN the notice stands in both cases, and its action shows the tool, which opens what
                 the notice is about
ST-BAR-04   GIVEN four notices published in turn, one of each kind (Success, Info, Warning,
                 Error)
            WHEN the status bar is drawn after each
            THEN each notice's text is drawn in its kind's colour: the success green, the link blue,
                 the warning amber, the error red, and in the label family's semibold, while the version
                 and a condition's text keep the body weight
ST-BAR-07   withdrawn: no tool keeps a standing notice (0.0.2-sel)
ST-BAR-08   withdrawn: no notice action switches the PES version (0.0.2-sel)
ST-BAR-09   GIVEN a tool with a save open from PES 2015, 2016, 2018 or 2020, its own view or another
                 tool's shown
            WHEN the status bar is drawn
            THEN `(PES18 not officially supported)`, with that save's version, stands to the right
                 of the version number in the warning amber, and its tooltip names the official
                 versions; GIVEN the save closed, or one of PES 2017, 2019 or 2021 open, THEN it is
                 not drawn
ST-UPD-01   GIVEN `check_for_updates` on and a fake releases list holding `v0.0.1`, `v0.0.2`
                 (a pre-release) and `nightly`
            WHEN the shell starts
            THEN one background check runs, the first frame not waiting on it, and the status
                 bar shows `Update available: v0.0.2` in the link blue with a Details button;
                 GIVEN a shell closed right after its check THEN a shell started again at once
                 checks again; GIVEN the check off THEN no check runs; GIVEN `skipped_version = "0.0.2"` THEN no
                 offer; GIVEN the list's highest `v0.0.1` THEN no offer; GIVEN a list holding
                 `v0.0.1-rc.1` and `v0.0.1-rc.2` THEN its newest is `v0.0.1-rc.2`, and with
                 `v0.0.1` beside them `v0.0.1` (a pre-release ranks under its release); GIVEN
                 the fetch failing THEN no offer, one log line, and no other request for 5
                 minutes; GIVEN the window left open 5 minutes after its last check THEN a
                 second check runs, and a newer release it finds (`v0.0.3`) replaces the
                 offer; GIVEN a tag of another line (`side-v9.9.9`) THEN it is passed over
ST-UPD-02   GIVEN the offer shown
            WHEN its text is clicked, or Details
            THEN a dialog says "Unlimited Tool Works v0.0.2 pre-alpha is out. You have v0.0.1
                 pre-alpha.", the release's notes rendered as Markdown, and Update now, Open
                 release page, Skip this version, Remind me later; WHEN Skip this
                 version THEN
                 `skipped_version` is `0.0.2` in the settings file and the offer is gone; WHEN
                 Remind me later THEN the dialog closes and the offer stays; WHEN Open release
                 page THEN the release's page opens in the browser and the dialog stays
ST-UPD-03   GIVEN the offer, a fake release whose archive and `SHA256SUMS.txt` match, and a
                 bundle folder in a temporary directory
            WHEN Update now is clicked
            THEN the dialog shows the download's progress (`Downloading v0.0.2 pre-alpha…
                 <done> of <total> MB`, a bar, Cancel), then `Update ready`; the old exe is
                 in `old/`, the new one and every other bundle file in place, `data/`
                 untouched; GIVEN the checksum not matching THEN `Update failed` with the
                 updater's sentence, "Nothing was changed. You can download v0.0.2 from the
                 release page instead.", Retry, Open release page and Close, and every file
                 as it was; WHEN Retry THEN the download starts again; GIVEN Cancel clicked
                 while it downloads THEN the offer's dialog is back and every file as it was;
                 GIVEN a click outside the dialog, or Escape, while it downloads THEN the
                 download's line stays; GIVEN a check falling due while it downloads THEN no
                 request starts; GIVEN the window closed while it downloads THEN the worker
                 has ended and every file is as it was; GIVEN a failure that could not put
                 the old files back THEN `Update failed` leaves "Nothing was changed." out;
                 GIVEN the program's file replaced since the window started THEN `Update
                 failed` says the program was already replaced, no request is made and every
                 file is as it was; GIVEN the program's file replaced while the download
                 ran THEN the same failure, and every file is as it was but that one;
                 GIVEN Cancel clicked after the download's last byte and before the swap
                 THEN the offer's dialog is back and every file as it was;
                 GIVEN Cancel clicked THEN the Cancel button is disabled until the offer's
                 dialog is back
ST-UPD-04  manual  GIVEN the release bundle of a test version, `0.0.2-rc.1`, started with
                 `UTW_RELEASES_URL` naming a list whose one release is the bundle of
                 `0.0.2-rc.2`, on Windows and on Linux
            WHEN Update now and then Restart now are clicked
            THEN `v0.0.2-rc.2` is installed and opens on `Updated to v0.0.2-rc.2`
ST-UPD-05   GIVEN `Update ready` after an update to `v0.0.2`, the status bar reading
                 `Update ready: v0.0.2`
            WHEN Later is clicked
            THEN the bar still reads so and its Details opens `Update ready` again, not the
                 offer; a check falling due starts no request; WHEN
                 Restart now THEN the window is asked to close, and once it has closed the
                 program at the bundle's path is started, once; GIVEN a tool holding the
                 close and its prompt cancelled THEN nothing is started, then or at a later
                 close; GIVEN the install ending while a tool holding the close has the
                 dialog hidden THEN the bar reads `Update ready: v0.0.2` and the dialog stays
                 hidden
ST-UPD-06   GIVEN a settings file whose `last_run_version` is `0.0.1`, in a build of `0.0.2`
            WHEN the shell starts
            THEN the notice `Updated to v0.0.2 pre-alpha` shows and the settings file says
                 `0.0.2`; WHEN the notice's What's new is clicked THEN the help opens on its
                 What's new chapter; GIVEN it absent, or `0.0.2`, or `0.0.3`, or not a version
                 THEN no notice, and the file says `0.0.2`
ST-TTL-01   GIVEN a tool reporting a ToolActivity (label "The Compiler", 12 of 48 done, 72 s
                 elapsed)
            WHEN a frame is drawn
            THEN the viewport title command reads "The Compiler · 12/48 · 01:12 - <app>",
                 sent once and not again while the string is unchanged; GIVEN its work waiting at a
                 question THEN "The Compiler · waiting for you - <app>"; GIVEN no activity and
                 a stub tool "Stub A" active THEN "Stub A - <app>"; GIVEN "Stub A" naming its
                 open file `C:\saves\EDIT00000000` (`title_detail`) THEN
                 "Stub A [C:\saves\EDIT00000000] - <app>", and while the activity runs the
                 busy title above, no path in it
ST-TTL-02   GIVEN the window unfocused and no tool reporting an activity
            WHEN a notice "Compiled 48 exports" arrives
            THEN the title reads "Compiled 48 exports - <app>" until the window gains focus,
                 then the active tool's idle title ("<tool> - <app>"); GIVEN the window
                 focused when it arrives THEN the title stays the idle one
ST-TTL-03   GIVEN the window focused, two stub tools, the second's view active, and the first's
                 run on a thread of its own
            WHEN the run emits its last event through its ToolContext and no input follows
            THEN the emit requests a repaint, and the next frame's tick drains the event into
                 the first tool's state (its activity ended, the title the second's idle one) without its
                 view being drawn
ST-TTL-04   GIVEN the shell past its first frame, and a run's ToolContext sink made before it
            WHEN the run emits an event on its own thread, then asks for a frame in 2 s, and no
                 frame runs
            THEN egui is asked for a frame at once, then for one in 2 s: the shell installs the
                 window's wake itself, so an idle window shows a run's end
```

**Help**

```
ST-HELP-01  GIVEN the Compiler active
            WHEN F1 is pressed, or the sidebar's ? clicked
            THEN the help window opens on the Compiler's chapter, the chapter tree lists
                 one chapter per registered tool in registry order after the core chapters, and
                 the chapter's last topic, Messages, lists every code of the tool's catalog with
                 its severity; GIVEN the window open and the view under it pressed WHEN either is
                 done again THEN the keys are the window's again; GIVEN a dialog of the Compiler's
                 open, or the update's showing a
                 download, WHEN F1 is pressed THEN nothing opens and the dialog stays
ST-HELP-02  GIVEN the help window open
            WHEN a message code is typed in the search box
            THEN the results list its catalog row as "Chapter › Topic › line", and clicking the
                 result shows that topic with the line highlighted; WHEN a word of a topic's
                 body is typed, in another letter case, THEN that topic's line is listed the same
                 way; GIVEN a topic scrolled halfway down WHEN a search is typed THEN the results
                 start at their top, and WHEN the box is emptied THEN the topic stands where it was
ST-HELP-03  GIVEN a tool's log panel showing a finding line
            WHEN its message code is clicked
            THEN the help window opens at that code's catalog row; GIVEN a topic holding an
                 in-doc link `[text](tool-id#topic-slug)` to another tool's topic WHEN the link
                 is clicked THEN that topic is shown
ST-HELP-04  GIVEN the built binary
            WHEN `UTW help compiler` runs
            THEN stdout is the chapter's Markdown; WHEN `UTW help --export <dir>` runs
                 THEN <dir> holds one .md file per chapter, each tool's ending with its Messages
                 topic
ST-HELP-05  GIVEN Studio's window at 1280 × 600 points
            WHEN the help window opens for the first time
            THEN its rectangle is 1000 × 540 points (its height 90% of the window's, under
                 600), centered in the window; GIVEN the window at 1280 × 800 THEN 1000 × 600;
                 GIVEN it at 1037 × 648, which the shell lays out at 1280 × 800 with the UI
                 zoomed to 81% (under 1280 points of width) THEN 1000 × 600 layout points
```

**Report a problem** (`architecture.md` "Repro bundles")

```
ST-REP-01   GIVEN a stub tool that recorded three steps, kept one input and one output
            WHEN the sidebar's "Report a problem" is clicked, in the opened sidebar and in
                 the rail
            THEN a modal titled "Report a problem" opens with the draft's lines, a text
                 box, and one "The file holds" line for the tool naming its 3 steps, the
                 input's file name and size, and the output's name with the write's local
                 time; Save… and Cancel; GIVEN no tool has recorded anything THEN the list
                 holds the fixed lines only
ST-REP-02   GIVEN ST-REP-01's dialog with words typed
            WHEN Save… is clicked and the save dialog (a test's picker) answers a path
            THEN the zip at the path holds `journal.toml` with the three steps, the input
                 under `inputs/`, the output under `outputs/`, the stub's `repro_state`
                 under `state/`, `utw.log`,
                 `settings.toml`, `installs.txt`, `README.txt` (what each part holds, then the
                 stub's `repro_readme`) and `words.txt` with the words, the home
                 folder written `~`; the dialog says where it was saved and offers only
                 Close; WHEN it is closed and opened again THEN the words are still there
ST-REP-03   GIVEN the dialog open
            WHEN the save dialog is cancelled THEN nothing is written and the dialog is as
                 it was; WHEN it answers a path that cannot be written THEN the dialog shows
                 the error, which names that path, keeps Save…, and leaves no file at the path;
                 GIVEN the window at its minimum, five earlier sessions and 40 lines typed in the
                 box THEN Save… and Cancel are in view
ST-REP-04   GIVEN the real Save editor with a save opened and one player's field edited
            WHEN its `repro_state` is taken
            THEN it is one file named as the save, which opens as a save holding the edited
                 field; GIVEN no save open THEN it is empty; AND its `repro_readme` names
                 `save-editor diff` and `export-toml` in command lines the CLI accepts
ST-REP-05   manual  GIVEN the release build on Windows, a save opened, edited and saved
            WHEN "Report a problem", then Save…, is clicked
            THEN the system's save dialog offers `utw-report-<date>-<hhmm>.zip` in local
                 time, and the zip it writes opens in Explorer with ST-REP-02's files and
                 the save under `state/`
ST-REP-06   GIVEN the session writer given a stub tool's messages in order: a step, a kept
                 input, a kept output, a second write of the output's path, then the closing
                 message
            WHEN its folder is read
            THEN `journal.toml` holds the version, the OS, the start time, the step, the input
                 and output rows and `[end]` `closed`; `inputs/` holds the input and
                 `outputs/` the second write only; GIVEN two inputs of one file name THEN
                 both are kept, as `inputs/0-<name>` and `inputs/1-<name>`; GIVEN two output
                 paths written in turn, then the first again THEN the bundle lists them in
                 first-write order; GIVEN two tools writing one path THEN both outputs are
                 kept; GIVEN a packed input THEN it is kept compressed as
                 `inputs/0-<name>.packed`, its row holding `packed = true` and the file's own
                 size and SHA-256, and the bundle hands back the file
ST-REP-07   GIVEN ST-REP-06's messages without the closing one, then the pipe closed
            THEN `[end]` says `ended`; GIVEN a crash request instead THEN `crashed`; GIVEN a
                 `journal.toml` whose last `[[step]]` block is cut in half WHEN it is read
                 THEN the earlier steps read and the cut block is dropped
ST-REP-08   GIVEN seven session folders WHEN a new session writes its first message THEN its
                 folder and the five newest of the seven remain; GIVEN a window that records
                 nothing WHEN it closes THEN it has made no folder
ST-REP-09   GIVEN two earlier session folders and the window's own
            WHEN "Report a problem" is opened
            THEN an unticked "Include earlier sessions" box lists the two, not the window's
                 own, each with its start time, first file opened, last write's time and
                 ending on one line (`21 Nov 09:31: opened nothing; wrote nothing; stopped
                 without closing`) in the text colour, ticked or not, and the privacy line
                 under them in the weak one, spaced as the draft spaces them; WHEN it is
                 ticked and the bundle saved THEN the zip holds
                 `sessions/<folder name>.zip` for each, each read back by `read_bundle`;
                 unticked, THEN it holds none
ST-REP-10   GIVEN a monitor that reads nothing, so the window's queue fills
            WHEN steps are recorded THEN no frame waits on the pipe and the log holds one line
                 about the dropped messages; GIVEN no monitor THEN the window's own writer
                 thread writes the folder as ST-REP-06's; GIVEN the window's run ends on a
                 panic it caught THEN `[end]` reads `crashed`, with a monitor or without it;
                 GIVEN the monitor ended mid-session
                 THEN a new one is started and the next steps land in the same folder, and
                 GIVEN the new one does not start THEN the window's own writer writes them
                 there; GIVEN the new one's first message is the closing one THEN `[end]`
                 lands in that folder, and GIVEN the folder already holds `[end]` THEN it
                 stays the only one; the new one keeps the folder's outputs one per tool and
                 path, a rewritten path once; GIVEN the folder's `journal.toml` cannot be
                 read THEN the first write is an error naming it, and no fresh folder is made
                 over it
ST-REP-11   GIVEN the real monitor process and a window that sends two steps and exits without
                 its closing message
            THEN the folder holds the two steps and `[end]` `ended`
ST-REP-12   manual  GIVEN the release build on Windows, a save opened, edited and saved, and
                 the window closed
            WHEN Studio is opened again and "Report a problem" opened
            THEN the box lists that session, ended `closed`; ticked, the saved zip holds it,
                 and `save-editor replay` on its inner zip says the write matches
```

**Log panel widget**

```
ST-LOG-01   GIVEN a log holding more lines than the display cap
            WHEN the panel is drawn
            THEN only the last lines up to the cap are drawn, the newest at the bottom
ST-LOG-02   GIVEN the panel scrolled up by the user
            WHEN new lines arrive
            THEN the view does not move and a "↓ N new" indicator counts those that the chosen
                 filter shows, and does not appear while there are none; clicking it, or scrolling
                 back to the bottom, shows them, and auto-scroll resumes
ST-LOG-03   GIVEN a log holding info, warning, error and fatal lines
            WHEN the Warnings filter is chosen
            THEN the warning, error and fatal lines are drawn and the info lines are not; Errors,
                 the error and fatal lines alone; All, every line again
ST-LOG-04   GIVEN the log panel open at its default height
            WHEN its chevron is clicked
            THEN the panel collapses to its header row, without its filter buttons, and the
                 view above it takes the space, and a second click restores it at its height; WHEN its divider is dragged THEN the panel takes the dragged height, kept across
                 frames; while open, its divider draws the grip at its middle, collapsed none
ST-LOG-05   GIVEN a log line `Error - /aco/ - <code> at <a path>` longer than the panel is
                  wide, a finding about no export as long (`Warning - <code> ...`, its head
                  with no source), or a line with no code (`Info - <text>`) as long, and a
                  short line after it
            WHEN the panel is drawn
            THEN the line wraps, every row after the first starting under the text after
                 the head (under `<code>` on a finding, where `<code>` stands right after
                 the head and the rest right after `<code>`); nothing of it lies past the
                 panel's right edge, and the short line stands below its last row
```

**Launch and close**

```
ST-RUN-01   GIVEN neither settings file exists
            WHEN the GUI starts
            THEN a dialog asks for the data location (portable data/ or the user config
                 directory) before any tool view, and the chosen location's settings.toml exists
                 afterwards; GIVEN one exists THEN no dialog and that location is used
ST-RUN-02   GIVEN the GUI closed with the second tool active
            WHEN `UTW` starts again
            THEN the second tool is active
ST-RUN-03   GIVEN a tool whose gui_run does not implement the command
            WHEN `UTW --gui <tool-id> <command>` runs
            THEN it exits with a message naming the tool, and no window opens;
                 GIVEN a tool implementing it THEN the GUI opens with that tool active and the
                 command runs as if its button had been pressed
ST-RUN-04   manual  GIVEN the Windows bundle
                    WHEN the exe is double-clicked
                    THEN no console window opens beside the GUI; WHEN `UTW compiler
                         check` runs from a terminal THEN its output reaches that terminal
ST-RUN-05   GIVEN two stub tools each reporting unsaved work, a third tool's view active
            WHEN the window's close is requested (its close button, or Ctrl+Q)
            THEN the window stays and the first stub's view is active with its prompt; WHEN
                 it discards THEN the second stub's view is active with its prompt; WHEN that
                 one discards THEN the window closes; GIVEN either prompt cancelled instead
                 THEN the window stays and no further prompt shows; GIVEN a menu open over
                 the view when the close is asked THEN it is closed on that frame, so
                 nothing covers the prompt
ST-RUN-15   GIVEN two stub tools, neither reporting unsaved work or a run
            WHEN the window's close is requested
            THEN the frame sends the command that hides the window and does not cancel
                 the close; GIVEN a stub reporting unsaved work THEN the frame cancels the
                 close and sends no hide
ST-RUN-16   GIVEN three stub tools, none reporting unsaved work or a run
            WHEN the first asks for a restart as administrator
            THEN the window's place is saved, the program starts as administrator on the
                 command the stub named, and the window's close is requested; GIVEN the
                 permission prompt declined, or a start that fails THEN no close is
                 requested and the stub that asked is told which; GIVEN the second stub
                 reporting unsaved work THEN nothing starts, the stub that asked is told
                 the second's name, and the second opens no prompt
ST-RUN-06   GIVEN a stub tool reporting a run in flight, another tool's view active
            WHEN the window's close is requested
            THEN the window stays and the stub's view is active with its prompt; WHEN it
                 chooses to close THEN the window closes once the run has ended, not before;
                 WHEN it chooses to keep the window THEN the window stays and the run goes on
ST-RUN-07   GIVEN a data location holding `utw.log` and `utw.old.log` from earlier runs
            WHEN the GUI starts
            THEN `utw.old.log` holds what `utw.log` held, the new `utw.log`'s first
                 line names the version, and a line logged with the home folder in it reads
                 `~` there; GIVEN no data location yet (a first run) THEN no log is written
ST-RUN-08   manual  GIVEN a build whose window panics on a click (a test build, the panic
                    added by hand and reverted after)
                    WHEN the click is made
                    THEN a dialog names `utw.log`'s path and repeats the panic's message,
                         the process exits with 101 once it is closed, and the log ends with
                         the panic's message, its location and a backtrace
ST-RUN-09   GIVEN a data location whose `utw.log` ends without the closing line (a session
                  that crashed or was ended)
            WHEN the GUI starts
            THEN before the window opens a dialog says the last session did not close
                 normally and names `utw.old.log`'s path; GIVEN it ends with the closing
                 line of a normal close or of a crash already reported THEN no dialog; GIVEN
                 no earlier log THEN no dialog
ST-RUN-10   GIVEN the built exe started over a test data location with `--crash-test stack`
                 (handled once the monitor runs, before any window: no display needed)
            WHEN the trigger overflows the stack
            THEN `utw.dmp` is written beside `utw.log`, reads as a minidump holding a
                 thread list and the exception stream of a stack overflow (read in the test
                 by the `minidump` crate, a dev dependency), and the log's last line is the
                 monitor's naming the dump; the next start's dialog text (ST-RUN-09's, built from the old log and
                 the dump) names the dump's path beside the log's; GIVEN the monitor's start
                 given a program that is not an exe THEN it returns the failure and the log
                 holds the warning
ST-RUN-11   manual  GIVEN ST-RUN-10's dump from a release build
                    WHEN `minidump-stackwalk` reads it against that build's kept `.pdb`
                         (through `dump_syms`' symbol files)
                    THEN the crashed thread's stack names the trigger's function
ST-RUN-12   GIVEN a window running over a data location
            WHEN a second copy of the exe starts over the same location
            THEN the second copy shows no "did not close normally" dialog, logs to
                 `utw.2.log`, and the first copy's `utw.log` keeps growing; WHEN both
                 close and one starts again THEN it logs to `utw.log`, reporting the
                 earlier session closed
ST-RUN-13   GIVEN a monitor program that exits at once the first time it is started and
                 serves the second time
            WHEN the window starts
            THEN it is watched (ST-RUN-10's dump is written on a crash) and the log holds no
                 warning; GIVEN one that exits at once both times THEN the start gives up
                 after the second, logs one warning and the window opens; GIVEN one that
                 never answers THEN it is started once, and the window opens after the ten
                 seconds' wait with the warning
ST-RUN-14   GIVEN neither settings file exists, a PES 2017 save and an older PES 2021 one in
                 Documents
            WHEN the GUI starts
            THEN the first-run dialog's PES version box shows PES 2017, and the settings file the
                 location's button writes holds it; GIVEN the box changed first THEN the file
                 holds the version picked; GIVEN no save and the exes of PES 2018 and PES 2019
                 in their default folders THEN it shows PES 2019; GIVEN neither saves nor exes
                 THEN it shows the default version
ST-CLI-01   GIVEN a data directory that cannot be written
            WHEN a CLI command runs
            THEN stderr starts with the settings_save_failed condition as one line, and a notice a
                 tool publishes during the command prints as one line when it occurs
ST-CLI-02   manual  GIVEN a compile run from a terminal
                    WHEN it runs
                    THEN one progress line is drawn on stderr and redrawn in place, cleared while
                         a finding line goes to stdout, and one summary line remains when the run
                         ends; GIVEN the same command with stderr piped THEN neither is drawn and
                         stdout holds exactly the lines it holds in a terminal
ST-CLI-04   GIVEN an export whose check reports Info findings and a Warning, and a log file
                  that already holds a line
            WHEN it is checked with `--log-file <the file>`
            THEN stdout holds the Warning line and no Info line; the file keeps its line,
                 then holds `$ UTW` and the run's arguments, every finding line of both
                 severities and `exit 0`; GIVEN a command its tool refuses THEN the file's
                 run ends with the `error:` line stderr printed and `exit` with the
                 refusal's code; GIVEN a command line that does not parse (an unknown
                 flag) THEN exit 2, and the file is neither created nor, when it exists,
                 written; GIVEN a log file in a folder that does not exist THEN the
                 run is refused with exit 2, names the file on stderr and checks nothing
ST-CLI-05   GIVEN `check_for_updates` on, a releases list whose newest version is `0.0.3`
                  in a build of `0.0.2`, and the check's reply arrived
            WHEN a tool command ends
            THEN the line `Unlimited Tool Works v0.0.3 pre-alpha is out (you have v0.0.2
                 pre-alpha). Start the program and click Update available to get it.` is
                 written to stderr and to the log file, after the command's own lines;
                 GIVEN the newest version `0.0.2`, or `0.0.3` skipped, or a failed check, or
                 no reply yet THEN no line; GIVEN `check_for_updates` off THEN no check
                 starts
ST-CLI-03   GIVEN the tracer export; then a Midcup export whose player folders A and B each
                  hold a boots.fmdl that is not a model, A a face_high.fmdl too, and whose
                  folder C, a clean face, players.txt does not list
            WHEN each is compiled for PES 21
            THEN the first reports the stage Processing as its first event, progress once per
                 part, the count rising by one to the parts' total, the progress of each commit
                 of parts followed by the files and bytes written so far, which never
                 decrease, and the memory the run's budget holds, 0 after the last commit, then
                 the stage Packing the
                 CPKs, and its summary, the run's last event, counts the entries of the CPK the
                 run put in place as files written with their bytes, and 0 exports skipped,
                 folders skipped and folders with errors; the second reports model_broken three
                 times and player_unlisted for C, and its summary counts 3 folders skipped and 2
                 folders with errors: a folder counts once whatever its findings, and C's Warning
                 skips it with no error; without C, 2 and 2; GIVEN players whose boots do not
                 merge THEN one whose face is compiled counts as no folder skipped, and one with
                 nothing else to compile as one; GIVEN a team export, a refs export
                 and an override THEN the summary counts both CPKs' entries, the override's among
                 them; GIVEN the test mode THEN no Packing the CPKs, and the summary counts the
                 files under test_output; GIVEN the sideload mode THEN no Packing the CPKs
                 either, then Updating the save, and the summary counts the files
                 under livecpk; GIVEN a deploying compile with a save THEN Updating the
                 save before the savefile step's finding
```

**The wheel over a value** ("The wheel over a value")

```
ST-WHEEL-01 GIVEN a scroll area taller than its view holding a drag value at 180 (range 0 to 255)
                  and a combo box on the second of five items, the wheel at rest
            WHEN the pointer is over the drag value and the wheel turns one notch up
            THEN the value is 181 and the scroll area's offset is unchanged; WHEN two notches down
                 THEN 179; WHEN the pointer is over the combo and the wheel turns two notches up
                 THEN the first item is selected (one step, then clamped, no wrap); GIVEN the
                 value at 180 WHEN two notches down come in one frame THEN it is 179 on that
                 frame and 178 on the next, one step a frame, and stays 178, the offset
                 unchanged; GIVEN notches of such a turn not stepped yet WHEN the pointer leaves
                 the drag value and comes back THEN it steps no more, and the area has not
                 scrolled; WHEN a notch turns over it with Shift held, or a touchpad scrolls more
                 sideways than up over it THEN it steps nothing and the area scrolls sideways
ST-WHEEL-02 GIVEN ST-WHEEL-01's scroll area
            WHEN the wheel turns over the area's empty space and, under 500 ms later, again with
                 the pointer over the drag value
            THEN the value is unchanged and the area's offset moved by both turns; WHEN the
                 wheel then rests 500 ms and turns one notch up over the drag value THEN the value
                 is 181; GIVEN the first turn made over the drag value with Shift held THEN the
                 second one, without it, scrolls the area down and the value is unchanged
ST-WHEEL-03 GIVEN a disabled drag value at 180, and a combo box with its list open
            WHEN the wheel turns one notch over each
            THEN the drag value is 180 and the combo's selection is unchanged
ST-WHEEL-04 GIVEN ST-WHEEL-01's scroll area and a text field holding the keyboard, the wheel at rest
            WHEN the pointer is over the drag value and the wheel turns one notch up
            THEN on that frame the field no longer holds the keyboard and the value is 180; on the
                 next frame it is still 180, and on the one after it is 181
ST-WHEEL-05 GIVEN the Save editor's Tactics tab on the PES 17 save's team 701, preset 1, the wheel
                 at rest
            WHEN one notch down turns over Support range's rail
            THEN it is one more than it was; WHEN one notch up over its value box THEN one
                 more again; WHEN one notch down over Attacking style THEN the choice right of
                 the held one is held, or the leftmost when the held one is the rightmost; WHEN
                 one notch up over Numbers in attack THEN the choice left of the held one is
                 held, or the rightmost when the held one is the leftmost; WHEN one notch down
                 over the preset selector THEN the next preset is held, or preset 1 after
                 preset 3; each step but the preset's, taken more than a second after the one
                 before, is one undo entry, and the preset's writes nothing; GIVEN Invert number scrolling on THEN every step above is the
                 same but the value box's, which one notch down makes one more
ST-WHEEL-06 GIVEN ST-WHEEL-01's scroll area with Invert number scrolling on
            WHEN the pointer is over the drag value and the wheel turns one notch down
            THEN the value is 181; WHEN one notch up THEN 180; WHEN the pointer is over the
                 combo and the wheel turns one notch down THEN the third item is selected, as
                 with the setting off; WHEN the setting is off again and one notch down turns
                 over the drag value THEN it is 179; and a turn over the area's empty space
                 scrolls it the same way with the setting on or off
ST-WHEEL-07 GIVEN a drag value at 180 (range 0 to 255) being typed in
            WHEN Up is pressed once
            THEN the value is 181; WHEN Down is pressed twice THEN 179; GIVEN the value at 255
                 WHEN Up is pressed THEN it stays 255; the same one step per press in the
                 Tactics popover's X, a Ruleset editor number box and the colour picker's R
ST-WHEEL-08 GIVEN ST-WHEEL-01's scroll area beside a view that takes the keyboard back at once
            WHEN the pointer is over the drag value and the wheel turns two notches up in one go
            THEN the value goes to 181 two frames later, then to 182, and stays there; the same in
                 the Save editor, where one notch down over Squad's Team selector shows the next team
ST-COMBO-01 GIVEN a combo of five items open
            WHEN its list is drawn
            THEN each row is 21 points high and starts where the row above it ends; WHEN a
                 click lands on the line where the second and third rows meet THEN one of
                 the two is picked and the list closes; the same in the Save editor's team
                 dropdown over the player list; WHEN Down moves the keyboard to a row and Enter is
                 pressed THEN that row is picked and the list closes, the current row's Enter closing it
                 too
ST-CORNER-01 GIVEN the dark theme, then the light one
            WHEN a toolbar menu, a combo's list, a dialog, a tooltip, a button at rest,
                 hovered and pressed, and a text field are drawn
            THEN every corner of each has a radius of 2 points; and no source file outside
                 `theme.rs` writes a corner radius as a number in `CornerRadius::same(…)`
                 or `.corner_radius(…)` (the captain's mark names its two as constants)
ST-COMBO-02 GIVEN a toolbar menu of three entries and a separator open
            WHEN it is drawn
            THEN each entry is 21 points high, two entries with no separator between them
                 meet, and the separator stands in 12 points between its neighbours; WHEN a
                 click lands on the line where the first and second entries meet THEN one
                 of the two acts and the menu closes; no point between the first entry's
                 top and the last entry's bottom, the separator's 12 points aside, closes
                 the menu without an entry acting
ST-COMBO-03 GIVEN a right-click menu of one entry open (a Compiler log line's), then the
                 Save editor's Edit menu open from its toolbar, then the Compiler's Compile
                 arrow's menu, which opens upward
            WHEN each is drawn
            THEN its entries are 21 points high and the menu, its frame included, is 160
                 points wide; WHEN a menu's entry is wider than that THEN the menu widens
                 to hold it
```
