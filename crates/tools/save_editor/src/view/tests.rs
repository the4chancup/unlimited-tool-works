//! The headless-window tests of the view's scenarios: one egui context with
//! AccessKit on, run a frame at a time; what a frame draws is its AccessKit
//! nodes and painted shapes.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use egui::accesskit::{self, Role};
use pes_savefile::interchange::team_toml::labels::{PLAYABLE_POSITIONS, POSITIONS};
use pes_savefile::model::TeamEntry;
use pes_savefile::model::ingame_face::IngameFace;
use pes_savefile::model::instruction::Instruction;
use pes_savefile::model::names::{display_name, name_spans};
use pes_savefile::model::tactics::FormationSlot;
use pes_savefile::schema::fields::PlayerField;
use pes_savefile::{EditFile, fixture_save};
use pes_version::PesVersion;
use studio_core::widgets::RUN_PAUSE;

use super::*;

/// A headless window: one egui context with AccessKit on and animations off,
/// run a frame at a time over the pane the shell leaves a tool at the
/// default window (`DEFAULT_PANE`), or another size when a test asks.
struct Headless {
    ctx: egui::Context,
    /// The screen size each frame reports.
    screen: egui::Vec2,
    /// How soon the last frame asked egui for the next one: its root
    /// viewport's `repaint_delay`, `Duration::MAX` when it asked for none.
    repaint_delay: Duration,
    /// The last frame's `platform_output.commands`: a `CopyText` is queued
    /// at end-of-pass, after `contents` ran, so `frame`'s return cannot
    /// carry it.
    commands: Vec<egui::OutputCommand>,
}

impl Headless {
    fn new() -> Headless {
        Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y)
    }

    /// A window `width` by `height` instead of the default `DEFAULT_PANE`.
    fn sized(width: f32, height: f32) -> Headless {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        // The window draws with these fonts and style; the test measures
        // what a member sees, whichever crates the build unifies.
        studio_core::theme::install(&ctx);
        ctx.all_styles_mut(|style| {
            style.animation_time = 0.0;
            style.interaction.tooltip_delay = 0.0;
        });
        Headless {
            ctx,
            screen: egui::vec2(width, height),
            repaint_delay: Duration::MAX,
            commands: Vec::new(),
        }
    }

    /// Runs one frame of `contents`; returns what it returned, the frame's
    /// AccessKit nodes and its painted shapes.
    fn frame<R>(
        &mut self,
        events: Vec<egui::Event>,
        contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> (R, Vec<accesskit::Node>, Vec<egui::epaint::ClippedShape>) {
        let (result, nodes, shapes) = self.frame_ids(events, contents);
        (
            result,
            nodes.into_iter().map(|(_, node)| node).collect(),
            shapes,
        )
    }

    /// `frame` keeping the nodes' AccessKit ids (for `AccessKitActionRequest`
    /// events).
    fn frame_ids<R>(
        &mut self,
        events: Vec<egui::Event>,
        contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> (
        R,
        Vec<(accesskit::NodeId, accesskit::Node)>,
        Vec<egui::epaint::ClippedShape>,
    ) {
        self.frame_after(1.0 / 60.0, events, contents)
    }

    /// `frame_ids` for a frame `seconds` after the last on egui's clock,
    /// where `frame_ids` is 1/60 s after it.
    fn frame_after<R>(
        &mut self,
        seconds: f32,
        events: Vec<egui::Event>,
        mut contents: impl FnMut(&mut egui::Ui) -> R,
    ) -> (
        R,
        Vec<(accesskit::NodeId, accesskit::Node)>,
        Vec<egui::epaint::ClippedShape>,
    ) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, self.screen)),
            events,
            predicted_dt: seconds,
            ..Default::default()
        };
        let mut result = None;
        // The shell's `fn ui` draws every tool's view inside the window's
        // `CentralPanel`, whose margins the pane loses: a `Headless` window
        // stands for that panel's rect, so the tests see the widths the real
        // window leaves.
        let mut output = self.ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| result = Some(contents(ui)));
        });
        let update = output
            .platform_output
            .accesskit_update
            .take()
            .expect("AccessKit is enabled on the context");
        let shapes = std::mem::take(&mut output.shapes);
        self.commands = std::mem::take(&mut output.platform_output.commands);
        self.repaint_delay = output
            .viewport_output
            .get(&egui::ViewportId::ROOT)
            .expect("every frame has the root viewport's output")
            .repaint_delay;
        // Nothing renders here, so the frame's texture deltas are dropped on
        // purpose.
        output.drop_without_applying_deltas();
        (
            result.expect("run_ui calls the closure"),
            update.nodes,
            shapes,
        )
    }
}

/// Writes `version`'s fixture save under `test`'s scratch folder (fresh each
/// call, so a `.bak` an older run left cannot shadow the assertions).
fn fixture(version: PesVersion, test: &str) -> PathBuf {
    let dir = crate::test_support::scratch(test);
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, fixture_save(version)).unwrap();
    path
}

/// `fixture` for a save made from the stock game (`stock_file`), which
/// holds none of the cup's teams.
fn stock_fixture(version: PesVersion, test: &str) -> PathBuf {
    let path = crate::test_support::scratch(test).join("EDIT00000000");
    let file = crate::test_support::cup_save::stock_file(version);
    let bytes = file.to_bytes(&crate::test_support::TEST_SALT).unwrap();
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The 25 ability stats' labels as a PES 2021 save names them, in
/// `ABILITY_STATS`' order (PES 2017's Edit screen's, which the Save
/// editor keeps on every version), spelled out: a lookup names the stat
/// literally so the test fails when the drawn name drifts from the game's.
const PES21_STATS: [&str; 25] = [
    "Offensive Awareness",
    "Ball Control",
    "Dribbling",
    "Low Pass",
    "Lofted Pass",
    "Finishing",
    "Place Kicking",
    "Curl",
    "Heading",
    "Defensive Awareness",
    "Ball Winning",
    "Kicking Power",
    "Speed",
    "Acceleration",
    "Balance",
    "Physical Contact",
    "Jump",
    "GK Awareness",
    "GK Catching",
    "GK Clearing",
    "GK Reflexes",
    "GK Reach",
    "Stamina",
    "Tight Possession",
    "Aggression",
];

/// Opens `path` again over `view`'s open save: the open itself is the
/// step under test, and the new session's revision differs.
fn open_again(view: &mut SaveView, path: &Path) {
    let before = view.session.as_ref().unwrap().revision();
    view.open(path);
    assert_ne!(
        view.session.as_ref().unwrap().revision(),
        before,
        "premise: the new session's revision differs"
    );
}

/// `player_id`'s entry as the session holds it.
fn player_entry(view: &SaveView, player_id: u32) -> PlayerEntry {
    view.session
        .as_ref()
        .unwrap()
        .file()
        .player(player_id)
        .unwrap()
        .clone()
}

/// `tool_context` for the submodule tests (`use super::*`).
use crate::test_support::tool_context;

/// The centre of a node's bounds, where a click lands.
fn centre(node: &accesskit::Node) -> egui::Pos2 {
    let bounds = node.bounds().expect("a widget has bounds");
    egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    )
}

/// The primary button pressed (or released) at `pos`, the pointer moved
/// there first.
fn pointer_at(pos: egui::Pos2, pressed: bool) -> Vec<egui::Event> {
    pointer_at_with(pos, pressed, egui::Modifiers::default())
}

/// `pointer_at` with `modifiers` held at the press or release (a
/// Ctrl+click's `COMMAND`).
fn pointer_at_with(pos: egui::Pos2, pressed: bool, modifiers: egui::Modifiers) -> Vec<egui::Event> {
    vec![
        egui::Event::PointerMoved(pos),
        egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers,
        },
    ]
}

/// A press on `from`'s centre, the pointer dragged to `onto`'s and released:
/// a drag of `from`'s widget onto `onto`'s.
fn drag(window: &mut Headless, from: egui::Pos2, onto: egui::Pos2, view: &mut SaveView) {
    window.frame(pointer_at(from, true), |ui| show(ui, view, &|| Vec::new()));
    window.frame(vec![egui::Event::PointerMoved(onto)], |ui| {
        show(ui, view, &|| Vec::new())
    });
    window.frame(pointer_at(onto, false), |ui| show(ui, view, &|| Vec::new()));
}

/// The window drawn at `frame` dragged by its bottom-right corner to its
/// narrowest: far left, past where its least width puts it.
fn drag_to_narrowest(window: &mut Headless, view: &mut SaveView, frame: accesskit::Rect) {
    let nodes = draw(window, view);
    let corner = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Splitter
                && node.label() == Some("Resize window bottom-right corner")
        })
        .min_by(|a, b| {
            ((a.bounds().unwrap().x1 - frame.x1).abs())
                .total_cmp(&(b.bounds().unwrap().x1 - frame.x1).abs())
        })
        .expect("the resize corner");
    let from = centre(corner);
    drag(
        window,
        from,
        egui::pos2(frame.x0 as f32 + 20.0, from.y),
        view,
    );
}

/// `entry` without what a roster slot owns (`id`, `appearance_id`,
/// `appearance.base_copy_id`, and the in-game face run apart from the
/// exported fields): the record a drag reorder carries.
fn record(entry: &PlayerEntry) -> PlayerEntry {
    let mut record = entry.clone();
    record.id = 0;
    record.appearance_id = None;
    record.appearance.base_copy_id = 0;
    record.appearance.ingame_face = IngameFace::default();
    record
}

/// The list's player rows' labels in screen order (the AccessKit update is
/// unordered).
fn row_labels(nodes: &[accesskit::Node]) -> Vec<String> {
    let mut rows: Vec<&accesskit::Node> = nodes.iter().filter(|node| player_row(node)).collect();
    rows.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().map(|r| r.y0).unwrap_or(0.0);
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    rows.iter()
        .filter_map(|node| node.label().map(str::to_owned))
        .collect()
}

/// A press at `at`, then the release: the release frame's nodes. `draw`
/// runs the view under test on each of the two frames.
fn press_release(
    window: &mut Headless,
    at: egui::Pos2,
    mut draw: impl FnMut(&mut egui::Ui),
) -> Vec<accesskit::Node> {
    window.frame(pointer_at(at, true), &mut draw);
    let (_, nodes, _) = window.frame(pointer_at(at, false), draw);
    nodes
}

/// A click on `node`: press on one frame, release on the next.
fn click(window: &mut Headless, node: &accesskit::Node, view: &mut SaveView) {
    press_release(window, centre(node), |ui| show(ui, view, &|| Vec::new()));
}

/// A Ctrl+click on `node` (Cmd on a Mac): the platform's `command`
/// modifier down for `click`'s press and release, then back up —
/// `ModifiersChanged` is the event `input.modifiers` reads (a button
/// event's own `modifiers` land on the `Click` event, not on
/// `input.modifiers`). The release frame's nodes are returned.
fn ctrl_click(
    window: &mut Headless,
    node: &accesskit::Node,
    view: &mut SaveView,
) -> Vec<accesskit::Node> {
    ctrl_click_at(window, centre(node), view)
}

/// `ctrl_click` at `at`.
fn ctrl_click_at(
    window: &mut Headless,
    at: egui::Pos2,
    view: &mut SaveView,
) -> Vec<accesskit::Node> {
    window.frame(
        [egui::Event::ModifiersChanged(egui::Modifiers::COMMAND)]
            .into_iter()
            .chain(pointer_at_with(at, true, egui::Modifiers::COMMAND))
            .collect(),
        |ui| show(ui, view, &|| Vec::new()),
    );
    let (_, nodes, _) = window.frame(pointer_at_with(at, false, egui::Modifiers::COMMAND), |ui| {
        show(ui, view, &|| Vec::new())
    });
    window.frame(
        vec![egui::Event::ModifiersChanged(egui::Modifiers::default())],
        |ui| show(ui, view, &|| Vec::new()),
    );
    nodes
}

/// The title's toggle's segment labeled `label`.
fn segment<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    node_labeled(nodes, Role::Button, label)
}

/// Whether `label`'s segment is the toggle's held one.
fn chosen(nodes: &[accesskit::Node], label: &str) -> bool {
    segment(nodes, label).toggled() == Some(accesskit::Toggled::True)
}

/// The toggle's `label` segment pressed, through the AccessKit click (a
/// press lands whatever the pane's scroll left under the pointer).
fn press_segment(window: &mut Headless, view: &mut SaveView, label: &str) {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (id, _) = only_pair(
        &pairs,
        |node| node.role() == Role::Button && node.label() == Some(label),
        &format!("the {label} segment"),
    )
    .unwrap_or_else(|| panic!("the {label} segment"));
    action_click(window, view, id);
}

/// Whether the Appearance screen's one control shows: the `Hide default
/// body` button, which only it draws.
fn appearance_shown(nodes: &[accesskit::Node]) -> bool {
    nodes
        .iter()
        .any(|node| node.role() == Role::Button && node.label() == Some("Hide default body"))
}

/// `name` picked in the list's team selector: the combo clicked, its
/// popup's `name` item picked through the AccessKit action — a popup
/// item's bounds sit outside the window, where a pointer click lands on
/// nothing. The pick frame's nodes are returned.
fn pick_team(window: &mut Headless, view: &mut SaveView, name: &str) -> Vec<accesskit::Node> {
    // The popup can still be open on the first frame (its close lands a
    // frame after the item's action): click the combo only until the
    // item is drawn — clicking while it is open closes it. Bounded, so
    // a missing item fails rather than hangs.
    for _ in 0..10 {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        if let Some((item, _)) = only_pair(
            &pairs,
            |node| node.role() == Role::Button && node.label() == Some(name),
            &format!("the {name:?} team item"),
        ) {
            return action_click(window, view, item);
        }
        let combo = selector_combo(pairs.iter().map(|(_, node)| node));
        click(window, combo, view);
    }
    panic!("the team selector never showed {name:?}");
}

/// An AccessKit `Click` action on `id`: a click delivered as the
/// accessibility event, for widgets a pointer click does not reach (a
/// combo's popup items). The click frame's nodes are returned.
fn action_click(
    window: &mut Headless,
    view: &mut SaveView,
    id: accesskit::NodeId,
) -> Vec<accesskit::Node> {
    let (_, nodes, _) = window.frame(
        vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target_tree: accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            },
        )],
        |ui| show(ui, view, &|| Vec::new()),
    );
    nodes
}

/// An AccessKit `Focus` action on `id`: keyboard focus without a click.
fn action_focus(window: &mut Headless, view: &mut SaveView, id: accesskit::NodeId) {
    window.frame(
        vec![egui::Event::AccessKitActionRequest(
            accesskit::ActionRequest {
                action: accesskit::Action::Focus,
                target_tree: accesskit::TreeId::ROOT,
                target_node: id,
                data: None,
            },
        )],
        |ui| show(ui, view, &|| Vec::new()),
    );
}

/// A key pressed (or released) with `modifiers` held.
fn key(key: egui::Key, modifiers: egui::Modifiers, pressed: bool) -> egui::Event {
    egui::Event::Key {
        key,
        physical_key: None,
        pressed,
        modifiers,
        repeat: false,
    }
}

/// A Ctrl+Z frame: the undo's keypress, one undo step taken back.
fn ctrl_z(window: &mut Headless, view: &mut SaveView) {
    window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, view, &|| Vec::new())
    });
}

/// A Ctrl+S frame: the save's keypress.
fn ctrl_s(window: &mut Headless, view: &mut SaveView) {
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, view, &|| Vec::new())
    });
}

/// The Button whose label starts with `label` (a menu item's label carries
/// its shortcut text after the name). The welcome panel draws the same
/// opens under the menu, so the leftmost match answers: a menu popup
/// anchors at the toolbar's left, the panel is centred.
fn menu_item<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button && node.label().is_some_and(|item| item.starts_with(label))
        })
        .min_by(|a, b| {
            let x = |node: &&accesskit::Node| node.bounds().map(|b| b.x0).unwrap_or(f64::MAX);
            x(a).partial_cmp(&x(b)).expect("ordered bounds")
        })
        .unwrap_or_else(|| panic!("no menu item {label:?}"))
}

/// /gd/'s places 10, 12 and 17 selected together, place 10 first, on the
/// PES 2021 fixture `view` holds open: the list on /gd/, each place's
/// player asserted (72210, 72212, 72217), the group asserted on.
fn select_gd_group(view: &mut SaveView) {
    view.team = TeamChoice::Team(722);
    view.selected = Some(Selection::Player(722, 9));
    for (slot, id) in [(9, 72210), (11, 72212), (16, 72217)] {
        assert_eq!(
            view.session.as_ref().unwrap().slot_player(722, slot),
            Some(id),
            "premise: place {} is player {id}",
            slot + 1
        );
    }
    view.group = vec![(722, 9), (722, 11), (722, 16)];
    assert!(
        group_on(view.selected, &view.group),
        "premise: the group is on"
    );
}

/// The label of the menu button named `menu`, as
/// `studio_core::widgets::menu_button` draws it: the name, then the arrow.
fn menu_label(menu: &str) -> String {
    format!("{menu} \u{23f7}")
}

/// The toolbar menu button named `label` (the topmost button with it).
fn menu_button<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    let label = menu_label(label);
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some(label.as_str()))
        .min_by(|a, b| {
            let y = |node: &&accesskit::Node| node.bounds().map(|r| r.y0).unwrap_or(f64::MAX);
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .unwrap_or_else(|| panic!("the {label:?} menu button"))
}

/// `menu`'s popup open for one frame: the pointer moved onto its button,
/// which opens it while another of the toolbar's menus is open (a click
/// then would close it again), else a click on it; either skipped when
/// `item` is visible already. Then the frame's nodes.
fn open_menu(
    window: &mut Headless,
    view: &mut SaveView,
    menu: &str,
    item: &str,
) -> Vec<accesskit::Node> {
    // The welcome panel draws the File menu's opens too: only a real
    // popup's showing counts as the menu open.
    let ctx = window.ctx.clone();
    let shows_item = |nodes: &[accesskit::Node]| {
        egui::Popup::is_any_open(&ctx)
            && nodes.iter().any(|node| {
                node.role() == Role::Button && node.label().is_some_and(|l| l.starts_with(item))
            })
    };
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    if shows_item(&nodes) {
        return nodes;
    }
    let button = centre(menu_button(&nodes, menu));
    window.frame(vec![egui::Event::PointerMoved(button)], |ui| {
        show(ui, view, &|| Vec::new())
    });
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    if shows_item(&nodes) {
        return nodes;
    }
    click(window, menu_button(&nodes, menu), view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    nodes
}

/// The File menu opened and its `Open…` clicked, discovery stubbed
/// to find no save, so the menu holds the recent files and the picker.
fn choose_file(window: &mut Headless, view: &mut SaveView) {
    view.discover = Box::new(|_| Vec::new());
    choose(window, view, "File", "Open\u{2026}");
}

/// `menu`'s entry `item` chosen: the menu opened (`open_menu`), then a
/// click on the entry.
fn choose(window: &mut Headless, view: &mut SaveView, menu: &str, item: &str) {
    let nodes = open_menu(window, view, menu, item);
    click(window, menu_item(&nodes, item), view);
}

/// Replaces the focused text control's contents with `text`: End moves the
/// caret past the text, the backspaces clear it, then the characters land.
fn type_text(window: &mut Headless, view: &mut SaveView, text: &str) {
    let mut events = vec![key(egui::Key::End, egui::Modifiers::NONE, true)];
    for _ in 0..16 {
        events.push(key(egui::Key::Backspace, egui::Modifiers::NONE, true));
    }
    events.push(egui::Event::Text(text.to_owned()));
    window.frame(events, |ui| show(ui, view, &|| Vec::new()));
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, view, &|| Vec::new()),
    );
}

/// `text` typed into `field`: a click to focus it, select all, the
/// characters, then Enter to commit — the crate's number-typing gesture.
fn type_number(window: &mut Headless, view: &mut SaveView, field: &accesskit::Node, text: &str) {
    click(window, field, view);
    window.frame(
        vec![
            key(egui::Key::A, egui::Modifiers::COMMAND, true),
            egui::Event::Text(text.to_owned()),
        ],
        |ui| show(ui, view, &|| Vec::new()),
    );
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, view, &|| Vec::new()),
    );
}

/// The row labeled `label` of the team whose row stands at `y` — the
/// first same-labeled Button under it (`update.nodes` is unordered and
/// rows of different teams can share the label).
fn row_under<'a>(nodes: &'a [accesskit::Node], label: &str, y: f64) -> &'a accesskit::Node {
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some(label))
        .filter(|node| node.bounds().is_some_and(|bounds| bounds.y0 > y))
        .min_by(|a, b| {
            let y = |node: &&accesskit::Node| node.bounds().expect("bounds").y0;
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .unwrap_or_else(|| panic!("no row {label:?} under y {y}"))
}

/// The AccessKit node of the row labeled `label`, which must be the
/// only one: under All teams rows of different teams share labels, so a
/// caller that can meet that uses `row_under`.
fn row<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    let matches: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some(label))
        .collect();
    only(matches, &format!("row {label:?}"))
}

/// Whether `node` is a player row of the list (`{number} {position} …`): a
/// Button whose label's second word is a position. A team row's label
/// (`{id} {name}`) starts with a digit too, but its second word is the
/// team's name.
fn player_row(node: &accesskit::Node) -> bool {
    node.role() == Role::Button
        && node
            .label()
            .and_then(|label| label.split_whitespace().nth(1))
            .is_some_and(|word| word == "?" || POSITIONS.contains(&word))
}

/// The team row's node (`{id} {display name}`): `team_id`'s own row in the
/// list.
fn team_row<'a>(
    nodes: &'a [accesskit::Node],
    view: &SaveView,
    team_id: u32,
) -> &'a accesskit::Node {
    let name = view
        .session
        .as_ref()
        .and_then(|session| session.file().team(team_id))
        .map(|team| display_name(&team.name))
        .unwrap_or_else(|| panic!("no team {team_id}"));
    let label = format!("{team_id} {name}");
    only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Button && node.label() == Some(label.as_str()))
            .collect(),
        &format!("team row {label:?}"),
    )
}

/// A click on `team_id`'s row in the list: the team view's selection.
fn open_team_view(window: &mut Headless, view: &mut SaveView, team_id: u32) {
    // The player view's worker runs land only while it is drawn: let
    // every reply in flight land before the click leaves it, or a later
    // wait for quiet workers would wait on a reply nobody polls. The one
    // such run is the Skills panel's, drawn on the Stats screen alone.
    if matches!(view.selected, Some(Selection::Player(..))) && view.page == PlayerScreen::Stats {
        workers_replied(window, view);
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    click(window, team_row(&nodes, view, team_id), view);
    assert_eq!(
        view.selected,
        Some(Selection::Team(team_id)),
        "the click selected team {team_id}'s row"
    );
}

/// The Appearance screen chosen with the title row's toggle (already
/// chosen: no press). The press goes through the AccessKit action: the
/// toggle stands above the fold only while the pane is unscrolled, and a
/// test reaching for a deep control scrolls after.
fn open_appearance(window: &mut Headless, view: &mut SaveView) {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (id, chosen) = only_pair(
        &pairs,
        |node| node.role() == Role::Button && node.label() == Some("Appearance"),
        "the title row's Appearance segment",
    )
    .map(|(id, node)| (id, node.toggled() == Some(accesskit::Toggled::True)))
    .expect("the title row's Appearance segment");
    if !chosen {
        action_click(window, view, id);
    }
}

/// Frames scrolling the detail pane until `target`'s node is drawn inside
/// the scroll's clip, bounded: a control below or above the fold takes
/// pointer clicks and hovers only once the clip covers it. `target` names
/// the node the caller then clicks, hovers or types into (its `bounds`
/// change as the pane scrolls, so it is found again on the returned frame).
fn scroll_into_view(
    window: &mut Headless,
    view: &mut SaveView,
    target: impl Fn(&accesskit::Node) -> bool,
) -> Vec<accesskit::Node> {
    // egui spreads a wheel delta of 8 points or more over the next frames
    // (`WheelState::after_events`, not configurable), so the target found
    // inside the clip may still be moving: it is returned only once its
    // bounds held for a frame, else a hover or click lands where it was.
    let mut last = None;
    for _ in 0..48 {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        // The clip the detail's ScrollArea leaves the rows: its bar's
        // span when it exists (the list's own bar is left of it and is
        // never its clip), the window's own otherwise.
        let clip = nodes
            .iter()
            .filter(|node| node.role() == Role::ScrollBar)
            .filter_map(|node| node.bounds())
            .filter(|bounds| bounds.x0 > 300.0)
            .max_by(|a, b| a.x0.partial_cmp(&b.x0).expect("ordered bounds"))
            .map(|bounds| (bounds.y0, bounds.y1))
            .unwrap_or((0.0, f64::from(window.screen.y)));
        let matches = nodes.iter().filter(|node| target(node)).collect();
        let found = at_most_one(matches, "the scrolled-to node")
            .and_then(|node| node.bounds().map(|bounds| (node, bounds)));
        // The widget's centre inside the clip is what a click, a hover or
        // a typed edit needs — the half above may clip and it still lands.
        let settled = found.is_some_and(|(_, bounds)| last == Some(bounds));
        last = found.map(|(_, bounds)| bounds);
        if let Some((_, bounds)) = found
            && (bounds.y0 + bounds.y1) / 2.0 >= clip.0
            && bounds.y1 <= clip.1
        {
            if settled {
                return nodes;
            }
            // Inside but still moving: a plain frame lets the wheel's rest
            // apply before the target is looked at again.
            continue;
        }
        // Below the fold: scroll down; above it (scrolled past): back up.
        let delta = match found {
            Some((_, bounds)) if (bounds.y0 + bounds.y1) / 2.0 < clip.0 => 400.0,
            _ => -400.0,
        };
        // The pointer rests at a point inside the clip no widget covers:
        // the MouseWheel goes to what is under it, and a combo or a
        // number box under it would step its own value instead of
        // scrolling the pane.
        let at = {
            let y = (clip.0 + clip.1) / 2.0;
            [280.0, 340.0, 400.0, 700.0, 900.0, 1050.0, 1150.0]
                .into_iter()
                .find(|&x| {
                    !nodes.iter().any(|node| {
                        node.bounds()
                            .is_some_and(|b| b.contains(accesskit::Point::new(x, y)))
                    })
                })
                .map(|x| egui::pos2(x as f32, y as f32))
                .expect("a point inside the clip that no widget covers")
        };
        window.frame(
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, delta),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, view, &|| Vec::new()),
        );
    }
    panic!("the target never scrolled into view")
}

/// The toolbar's row: the File menu button's vertical span.
fn toolbar_band(nodes: &[accesskit::Node]) -> (f64, f64) {
    let file = menu_button(nodes, "File")
        .bounds()
        .expect("the File menu button's bounds");
    (file.y0, file.y1)
}

/// The bottom of the toolbar band's line: the horizontal line in the
/// panel's stroke that starts at the view's left edge, the first under the
/// toolbar's buttons. It is the band's lower edge as the eye sees it.
fn band_bottom(
    window: &Headless,
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
) -> f64 {
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let buttons = toolbar_band(nodes).1 as f32;
    let line = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].y == points[1].y
                    && points[0].x.min(points[1].x) == 0.0
                    && points[0].y >= buttons =>
            {
                Some(points[0].y)
            }
            _ => None,
        })
        .min_by(|a, b| a.partial_cmp(b).expect("ordered lines"))
        .expect("the band's line under the toolbar's buttons");
    f64::from(line + 0.5 * stroke.width)
}

/// The painted text shape whose galley text starts with `starts_with`.
fn text_shape<'a>(
    shapes: &'a [egui::epaint::ClippedShape],
    starts_with: &str,
) -> &'a egui::epaint::TextShape {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text.starts_with(starts_with) => {
                Some(shape)
            }
            _ => None,
        })
        .next()
        .unwrap_or_else(|| panic!("no painted text starting {starts_with:?}"))
}

/// The ink of `shape`'s painted glyphs: each glyph's bitmap where the
/// tessellator places it (`galley`'s row, the glyph's baseline position
/// and its bitmap's offset), spaces skipped.
fn ink(shape: &egui::epaint::TextShape) -> egui::Rect {
    let mut rect = egui::Rect::NOTHING;
    for row in &shape.galley.rows {
        for glyph in &row.row.glyphs {
            if glyph.uv_rect.is_nothing() {
                continue;
            }
            let min = shape.pos + row.pos.to_vec2() + glyph.pos.to_vec2() + glyph.uv_rect.offset;
            rect = rect.union(egui::Rect::from_min_size(min, glyph.uv_rect.size));
        }
    }
    rect
}

/// The colour `shape`'s text paints in: a section's own colour when one
/// was set, else the shape's fallback (the widget's).
fn galley_color(shape: &egui::epaint::TextShape) -> egui::Color32 {
    if let Some(color) = shape.override_text_color {
        return color;
    }
    shape
        .galley
        .job
        .sections
        .iter()
        .map(|section| section.format.color)
        .find(|&color| color != egui::Color32::PLACEHOLDER)
        .unwrap_or(shape.fallback_color)
}

/// The colour `value`'s label painted in: the `TextShape` with the
/// label's own text inside the Label node's bounds (a Button's painted
/// label can share the text, so the bounds pick the view's own).
fn painted_label_color(
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    value: &str,
) -> egui::Color32 {
    painted_text_color(shapes, value, label_bounds(nodes, value))
}

/// The colour a disabled scope's words paint in: the palette's
/// `disabled_text`, faded by the visuals' disabled alpha.
fn dimmed_text_color(visuals: &egui::Visuals) -> egui::Color32 {
    studio_core::theme::palette(visuals)
        .disabled_text
        .gamma_multiply(visuals.disabled_alpha())
}

/// The colour the checkbox labeled `label` painted its text in: a card's
/// name is the checkbox's own text, not a Label node.
fn painted_checkbox_color(
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    label: &str,
) -> egui::Color32 {
    let bounds = node_labeled(nodes, Role::CheckBox, label)
        .bounds()
        .expect("bounds");
    painted_text_color(shapes, label, bounds)
}

/// The colour of the `TextShape` reading `text` whose position lies inside
/// `bounds`, a node's.
fn painted_text_color(
    shapes: &[egui::epaint::ClippedShape],
    text: &str,
    bounds: accesskit::Rect,
) -> egui::Color32 {
    let shape = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.job.text == text
                    && f64::from(shape.pos.x) >= bounds.x0 - 1.0
                    && f64::from(shape.pos.x) <= bounds.x1 + 1.0
                    && f64::from(shape.pos.y) >= bounds.y0 - 1.0
                    && f64::from(shape.pos.y) <= bounds.y1 + 1.0 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .next()
        .unwrap_or_else(|| panic!("no painted {text:?} inside {bounds:?}"));
    galley_color(shape)
}

/// The painted text shapes whose galley text is exactly `text` (a mark's
/// `✖` or `✔`).
fn mark_shapes<'a>(
    shapes: &'a [egui::epaint::ClippedShape],
    text: &str,
) -> Vec<&'a egui::epaint::TextShape> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == text => Some(shape),
            _ => None,
        })
        .collect()
}

/// The view's field marks (`✖`, `⚠`, `ⓘ`) painted right of x 250 (the
/// player list's own marks stand left of it).
fn field_marks(shapes: &[egui::epaint::ClippedShape]) -> Vec<&egui::epaint::TextShape> {
    ["\u{2716}", "\u{26a0}", "\u{24d8}"]
        .into_iter()
        .flat_map(|text| mark_shapes(shapes, text))
        .filter(|shape| shape.pos.x > 250.0)
        .collect()
}

/// The Live AATF mark text shapes (`✖` or `✔`) painted inside `bounds`
/// (a list row's marks).
fn marks_in_row(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> Vec<&egui::epaint::TextShape> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if (shape.galley.job.text == "\u{2716}" || shape.galley.job.text == "\u{2714}")
                    && f64::from(shape.pos.y) >= bounds.y0
                    && f64::from(shape.pos.y) <= bounds.y1
                    && f64::from(shape.pos.x) >= bounds.x0
                    && f64::from(shape.pos.x) <= bounds.x1 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .collect()
}

/// The `●` text shape painted inside `bounds` (a dirty row's dot).
fn dot_in_row(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> &egui::epaint::TextShape {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text)
                if text.galley.job.text == "\u{25cf}"
                    && f64::from(text.pos.y) >= bounds.y0
                    && f64::from(text.pos.y) <= bounds.y1
                    && f64::from(text.pos.x) >= bounds.x0
                    && f64::from(text.pos.x) <= bounds.x1 =>
            {
                Some(text)
            }
            _ => None,
        })
        .next()
        .expect("a `●` painted on the row")
}

/// The fill under `bounds`' centre: the smallest `Shape::Rect` covering
/// it (the field's own frame; the panel's background would win an
/// `intersects` match instead).
fn fill_at(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> Option<egui::Color32> {
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.rect.contains(centre) => {
                Some((shape.fill, shape.rect.area()))
            }
            _ => None,
        })
        .min_by(|a, b| a.1.partial_cmp(&b.1).expect("areas"))
        .map(|(fill, _)| fill)
}

/// The `Shape::Rect` of `fill` painted over the centre of `bounds`: a
/// selected row's or a picked chip's blue frame.
fn rect_of_fill_at(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
    fill: egui::Color32,
) -> &egui::epaint::RectShape {
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == fill && shape.rect.contains(centre) => {
                Some(shape)
            }
            _ => None,
        })
        .expect("the fill's frame over the bounds")
}

/// The non-empty strokes of the rect shapes painted exactly over
/// `bounds` (within half a point), in paint order: a widget's frame and
/// any edge painted over it.
fn strokes_over(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> Vec<egui::Stroke> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if !shape.stroke.is_empty()
                    && (f64::from(shape.rect.min.x) - bounds.x0).abs() <= 0.5
                    && (f64::from(shape.rect.min.y) - bounds.y0).abs() <= 0.5
                    && (f64::from(shape.rect.max.x) - bounds.x1).abs() <= 0.5
                    && (f64::from(shape.rect.max.y) - bounds.y1).abs() <= 0.5 =>
            {
                Some(shape.stroke)
            }
            _ => None,
        })
        .collect()
}

/// The Shirt name field's `TextInput` node (the text edit right of the
/// "Shirt name (n/max)" label).
fn shirt_field(nodes: &[accesskit::Node]) -> &accesskit::Node {
    field_right_of_label(nodes, "Shirt name (", Role::TextInput)
}

/// Asserts drawing the open save edited nothing: no unsaved change, no
/// undo entry (a stored value out of its range draws as stored).
fn assert_drawing_edited_nothing(view: &SaveView) {
    let session = view.session.as_ref().unwrap();
    assert!(!session.is_dirty(), "drawing left no unsaved changes");
    assert!(!session.can_undo(), "drawing pushed no undo entry");
}

/// The undo stack's depth, counted by Ctrl+Z until it is empty (bounded, so
/// a stuck stack fails rather than hangs). An empty frame first, the one
/// egui repaints after every input frame: a dialog closed on the frame
/// before still holds the shortcuts on the next, its modal layer being
/// the last frame's.
fn undo_entries(window: &mut Headless, view: &mut SaveView) -> usize {
    window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    for count in 0..64 {
        if !view.session.as_ref().is_some_and(|s| s.can_undo()) {
            return count;
        }
        window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
            show(ui, view, &|| Vec::new())
        });
    }
    panic!("Ctrl+Z did not empty the undo stack in 64 presses")
}

/// The detail pane's frame: the widest full-height rect past the list's
/// own (its left edge is the player list's right edge).
fn pane_frame(shapes: &[egui::epaint::ClippedShape], screen: egui::Vec2) -> egui::Rect {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.rect.min.x > 200.0
                    && shape.rect.width() > screen.x * 0.5
                    && shape.rect.height() > screen.y * 0.75 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.min.x.partial_cmp(&b.min.x).expect("ordered bounds"))
        .expect("the detail pane's frame rect")
}

/// The player list's frame: the rect filled in `extreme_bg_color` under
/// the rows, left of the pane and taller than half the screen (the list's
/// scroll bar's track and the filter box share the fill, but neither is
/// that wide and tall).
fn list_frame(window: &Headless, shapes: &[egui::epaint::ClippedShape]) -> egui::Rect {
    let extreme = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .extreme_bg_color;
    let screen = window.screen;
    shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == extreme
                    && shape.rect.max.x < 300.0
                    && shape.rect.width() > 100.0
                    && shape.rect.height() > screen.y * 0.5 =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .expect("the player list's frame rect")
}

/// The `Frame::group` rect holding `point`: the smallest rect among
/// `shapes` carrying `stroke` (the group frame's own) and covering it —
/// a titled group's painted frame.
fn frame_around(
    shapes: &[egui::epaint::ClippedShape],
    stroke: egui::Stroke,
    point: egui::Pos2,
) -> egui::Rect {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect) if rect.rect.contains(point) && rect.stroke == stroke => {
                Some(rect.rect)
            }
            _ => None,
        })
        .min_by(|a, b| a.area().partial_cmp(&b.area()).expect("ordered areas"))
        .expect("a group frame around the point")
}

/// The `Frame::group` rect around the group or panel titled `title` on
/// the drawn frame (`frame_around` on the title label's point): the
/// Appearance screen's groups and the Stats screen's panels share the
/// frame.
fn group_frame(
    window: &Headless,
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    title: &str,
) -> egui::Rect {
    let bounds = label_bounds(nodes, title);
    frame_around(
        shapes,
        window
            .ctx
            .global_style()
            .visuals
            .widgets
            .noninteractive
            .bg_stroke,
        egui::pos2(bounds.x0 as f32 + 2.0, bounds.y0 as f32 + 2.0),
    )
}

/// Whether `node` is one of the list's rows: a player row
/// (`player_row`), or a team row, whose label is `{id} {name}`. The
/// bounds keep the detail pane's numeric buttons out: the Tactics
/// screen's Preset toggles are Buttons labeled `1`, `2` and `3` right of
/// the list, which a bare digit label would otherwise match.
fn list_row(node: &accesskit::Node) -> bool {
    node.bounds().is_some_and(|bounds| bounds.x0 < 300.0)
        && (player_row(node)
            || (node.role() == Role::Button
                && node.label().is_some_and(|label| {
                    let mut words = label.split_whitespace();
                    words.next().is_some_and(|word| word.parse::<u32>().is_ok())
                        && words.next().is_some()
                })))
}

/// The list's scroll area's clip rect, read off the selected row's
/// fill: it is the painted shape containing `bounds`' centre.
fn list_clip(
    window: &Headless,
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> egui::Rect {
    let selection = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .selection
        .bg_fill;
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    shapes
        .iter()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if shape.fill == selection && shape.rect.contains(centre) => {
                Some(clipped.clip_rect)
            }
            _ => None,
        })
        .expect("the selected row's fill")
}

/// Asserts the closed `combo`'s width is `labels`' widest galley at the
/// Button text size plus the closed combo's chrome (the button padding
/// twice, the icon's gap and the icon) — the width the view's combos
/// carry so a pick never resizes them.
#[track_caller]
fn assert_combo_width(window: &Headless, combo: &accesskit::Node, labels: &[String]) {
    let style = window.ctx.style_of(window.ctx.theme());
    let font = egui::TextStyle::Button.resolve(&style);
    let widest = labels
        .iter()
        .map(|label| {
            window.ctx.fonts_mut(|fonts| {
                fonts
                    .layout_no_wrap(label.clone(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
            })
        })
        .fold(0.0_f32, f32::max);
    let spacing = &style.spacing;
    let expected = f64::from(
        widest + 2.0 * spacing.button_padding.x + spacing.icon_spacing + spacing.icon_width,
    );
    let bounds = combo.bounds().expect("the combo's bounds");
    assert!(
        (bounds.width() - expected).abs() <= 0.5,
        "the closed combo is the widest label plus the chrome ({expected}): {bounds:?}"
    );
}

/// The team selector's combo: the list panel's leftmost.
fn selector_combo<'a>(nodes: impl IntoIterator<Item = &'a accesskit::Node>) -> &'a accesskit::Node {
    nodes
        .into_iter()
        .filter(|node| node.role() == Role::ComboBox)
        .min_by(|a, b| {
            let x = |node: &&accesskit::Node| node.bounds().map(|r| r.x0).unwrap_or(f64::MAX);
            x(a).partial_cmp(&x(b)).expect("ordered bounds")
        })
        .expect("the team selector")
}

/// The player list's scroll bar: the leftmost `ScrollBar` node (the
/// detail pane scrolls too).
fn list_scroll_bar(nodes: &[accesskit::Node]) -> accesskit::Rect {
    nodes
        .iter()
        .filter(|node| node.role() == Role::ScrollBar)
        .filter_map(accesskit::Node::bounds)
        .min_by(|a, b| a.x0.total_cmp(&b.x0))
        .expect("the list's scroll bar")
}

/// How far apart, in seconds, the frames are that wait for a wheel's delta
/// to be applied: egui's wheel smoothing reads a frame's step capped at
/// 0.1 s, so a longer frame applies no more of the delta.
const WHEEL_DRAIN_STEP: f32 = 0.1;

/// Wheels the player list to its end, each wheel its row count times a
/// drawn row's height (bounded: a list that never stops scrolling fails rather than
/// hangs), the pointer over a drawn row so the wheel goes to the list.
/// The end is held once two frames draw the same top row, but the return
/// also waits on egui's wheel action to be over: the wheel's spread-out
/// delta would otherwise still apply on the caller's next input frame and
/// race a reveal back down.
fn scroll_player_list_to_bottom(window: &mut Headless, view: &mut SaveView) {
    let session = view.session.as_ref().expect("a save is open");
    let rows = selection::list(session.file(), &view.team, &view.filter, view.team_category).len();
    let mut top = None;
    for _ in 0..900 {
        let nodes = drain_frame(window, view);
        let drawn: Vec<accesskit::Rect> = nodes
            .iter()
            .filter(|node| list_row(node))
            .filter_map(accesskit::Node::bounds)
            .collect();
        let top_row = drawn
            .iter()
            .map(|bounds| bounds.y0)
            .fold(f64::MAX, f64::min);
        if top == Some(top_row) && !window.ctx.input(|input| input.is_scrolling()) {
            return;
        }
        if top == Some(top_row) {
            // Settled or held at the end while the wheel's delta drains:
            // another wheel would only re-arm it.
            continue;
        }
        top = Some(top_row);
        let row_height = drawn[0].y1 - drawn[0].y0;
        let at = mid_row(&nodes);
        window.frame(
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -(rows as f64 * row_height) as f32),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, view, &|| Vec::new()),
        );
    }
    panic!("the list never reached its end")
}

/// The centre of the median drawn `list_row` node: a point inside the
/// list's clip wherever it is scrolled (`update.nodes` is unordered, and
/// an edge row's bounds can stand past the clip, where the wheel never
/// reaches the list).
fn mid_row(nodes: &[accesskit::Node]) -> egui::Pos2 {
    let mut rows: Vec<&accesskit::Node> = nodes.iter().filter(|node| list_row(node)).collect();
    rows.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().expect("bounds").y0;
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    centre(rows[rows.len() / 2])
}

/// Wheels the player list down until no drawn row matches `shown`, then
/// waits for the wheel's remaining scroll to finish (both waits bounded).
fn wheel_row_out_of_clip(
    window: &mut Headless,
    view: &mut SaveView,
    shown: impl Fn(&accesskit::Node) -> bool,
) {
    let nodes = draw(window, view);
    assert!(
        nodes.iter().filter(|node| list_row(node)).any(&shown),
        "premise: a drawn row matches `shown`"
    );
    let at = mid_row(&nodes);
    let mut out = false;
    for _ in 0..64 {
        notch(window, view, at, false);
        let nodes = draw(window, view);
        if !nodes.iter().filter(|node| list_row(node)).any(&shown) {
            out = true;
            break;
        }
    }
    assert!(out, "the list never scrolled the row out of the clip");
    for _ in 0..64 {
        if !window.ctx.input(|input| input.is_scrolling()) {
            return;
        }
        drain_frame(window, view);
    }
    panic!("the wheel's delta never drained")
}

/// Draws a frame and asserts the selected row is drawn inside the list's
/// clip: its bounds and the clip, for a caller's own placement check
/// (a team row at the clip's top, a player row's `Nearest` bottom).
#[track_caller]
fn assert_selected_row_in_clip(
    window: &mut Headless,
    view: &mut SaveView,
) -> (accesskit::Rect, egui::Rect) {
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let bounds = only(
        nodes
            .iter()
            .filter(|node| list_row(node) && node.toggled() == Some(accesskit::Toggled::True))
            .collect(),
        "the selected row",
    )
    .bounds()
    .expect("the selected row is drawn");
    let clip = list_clip(window, &shapes, bounds);
    assert!(
        bounds.y0 >= f64::from(clip.top()) - 0.5 && bounds.y1 <= f64::from(clip.bottom()) + 0.5,
        "the selected row inside the list's clip: {bounds:?} vs {clip:?}"
    );
    (bounds, clip)
}

/// Whether `node` sits on `anchor`'s row (same top within 4 points) and
/// right of it.
fn on_row_right_of(anchor: accesskit::Rect, node: &accesskit::Node) -> bool {
    node.bounds()
        .is_some_and(|b| (b.y0 - anchor.y0).abs() < 4.0 && b.x0 >= anchor.x1 - 1.0)
}

/// The leftmost node `keep` passes on `anchor`'s row, right of it.
fn first_right_of<'a>(
    nodes: &'a [accesskit::Node],
    anchor: &accesskit::Node,
    keep: impl Fn(&accesskit::Node) -> bool,
) -> Option<&'a accesskit::Node> {
    let bounds = anchor.bounds().expect("the anchor's bounds");
    nodes
        .iter()
        .filter(|node| keep(node) && on_row_right_of(bounds, node))
        .min_by(|a, b| {
            let x = |node: &&accesskit::Node| node.bounds().expect("bounds").x0;
            x(a).partial_cmp(&x(b)).expect("ordered bounds")
        })
}

/// The first node of `role` on `anchor`'s row to its right.
fn right_of<'a>(
    nodes: &'a [accesskit::Node],
    anchor: &accesskit::Node,
    role: Role,
) -> &'a accesskit::Node {
    first_right_of(nodes, anchor, |node| node.role() == role).expect("a node right of the anchor")
}

/// The `role` node on the row of the label whose value starts with
/// `prefix`, to its right — the counted fields' label-left layout puts
/// the field right of its `Name (n/max)`/`Shirt name (n/max)` label.
fn field_right_of_label<'a>(
    nodes: &'a [accesskit::Node],
    prefix: &str,
    role: Role,
) -> &'a accesskit::Node {
    let label = only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && node.value().is_some_and(|value| value.starts_with(prefix))
            })
            .collect(),
        &format!("label starting {prefix:?}"),
    );
    first_right_of(nodes, label, |node| node.role() == role)
        .unwrap_or_else(|| panic!("no {role:?} right of a {prefix:?} label"))
}

/// The Name field's `TextInput` node (the text edit right of the "Name
/// (n/max)" label).
fn name_field(nodes: &[accesskit::Node]) -> &accesskit::Node {
    field_right_of_label(nodes, "Name (", Role::TextInput)
}

/// The widget nodes of `role` on `label`'s row to its right, in x order.
fn right_of_label<'a>(
    nodes: &'a [accesskit::Node],
    label: &str,
    role: Role,
) -> Vec<&'a accesskit::Node> {
    let label_node = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(label))
            .collect(),
        &format!("label {label:?}"),
    );
    let bounds = label_node.bounds().expect("the label's bounds");
    let mut found: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == role && on_row_right_of(bounds, node))
        .collect();
    found.sort_by(|a, b| {
        let x = |node: &&accesskit::Node| node.bounds().expect("bounds").x0;
        x(a).partial_cmp(&x(b)).expect("ordered bounds")
    });
    found
}

/// The `C` `B` `A` buttons of `position`'s cell, in x order: the three
/// buttons on the ratings row under the cell's label, the closest to the
/// label's centre (the label is centred over its ratings).
fn rating_buttons<'a>(nodes: &'a [accesskit::Node], position: &str) -> Vec<&'a accesskit::Node> {
    let label = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(position))
            .collect(),
        &format!("label {position:?}"),
    );
    let bounds = label.bounds().expect("the label's bounds");
    let centre = (bounds.x0 + bounds.x1) / 2.0;
    let mut ratings: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && matches!(node.label(), Some("C" | "B" | "A"))
                && node
                    .bounds()
                    .is_some_and(|b| b.y0 >= bounds.y1 - 1.0 && b.y0 <= bounds.y1 + 40.0)
        })
        .collect();
    ratings.sort_by(|a, b| {
        let dist = |node: &&accesskit::Node| {
            let b = node.bounds().expect("bounds");
            ((b.x0 + b.x1) / 2.0 - centre).abs()
        };
        dist(a).partial_cmp(&dist(b)).expect("ordered bounds")
    });
    ratings.truncate(3);
    ratings.sort_by(|a, b| {
        let x = |node: &&accesskit::Node| node.bounds().expect("bounds").x0;
        x(a).partial_cmp(&x(b)).expect("ordered bounds")
    });
    assert_eq!(ratings.len(), 3, "{position}'s three ratings");
    ratings
}

/// The first interactive node (any role but Label) on `label`'s row to its
/// right: the control the label names.
fn control_right_of<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    let label_node = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(label))
            .collect(),
        &format!("label {label:?}"),
    );
    first_right_of(nodes, label_node, |node| node.role() != Role::Label)
        .unwrap_or_else(|| panic!("no control right of {label:?}"))
}

/// The outline strokes' shapes, painted in the selection colour (the
/// registered position's cell mark, the draft's `.poscell.reg`).
fn outlines(shapes: &[egui::epaint::ClippedShape]) -> Vec<egui::epaint::RectShape> {
    let selection = egui::Visuals::dark().selection.stroke.color;
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == egui::Color32::TRANSPARENT && shape.stroke.color == selection =>
            {
                Some(shape.clone())
            }
            _ => None,
        })
        .collect()
}

/// The rect holding `position`'s cell widgets (its label over its C
/// to A ratings, the cell's own edges 3.5 out on each side).
fn cell_rect(nodes: &[accesskit::Node], position: &str) -> egui::Rect {
    let label = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(position))
            .collect(),
        &format!("label {position:?}"),
    );
    let ratings = rating_buttons(nodes, position);
    let (x0, x1, top) = (
        label.bounds().expect("bounds").x0 as f32,
        label.bounds().expect("bounds").x1 as f32,
        label.bounds().expect("bounds").y0 as f32,
    );
    egui::Rect::from_min_max(
        egui::pos2(x0.min(ratings[0].bounds().expect("bounds").x0 as f32), top),
        egui::pos2(
            x1.max(ratings[2].bounds().expect("bounds").x1 as f32),
            ratings[2].bounds().expect("bounds").y1 as f32,
        ),
    )
}

/// The rows of a combo's open list, their AccessKit ids and nodes, top
/// to bottom then left to right: the Buttons inside its `ListBox`
/// subtree (the player list's rows are Buttons too, so the subtree
/// scopes the list's own out). `pairs` is a `frame_ids` frame's.
fn popup_rows(
    pairs: &[(accesskit::NodeId, accesskit::Node)],
) -> Vec<(accesskit::NodeId, &accesskit::Node)> {
    let parent: HashMap<accesskit::NodeId, accesskit::NodeId> = pairs
        .iter()
        .flat_map(|(id, node)| node.children().iter().map(move |child| (*child, *id)))
        .collect();
    let by_id: HashMap<accesskit::NodeId, &accesskit::Node> =
        pairs.iter().map(|(id, node)| (*id, node)).collect();
    let in_listbox = |mut at: accesskit::NodeId| {
        for _ in 0..64 {
            if by_id[&at].role() == Role::ListBox {
                return true;
            }
            let Some(id) = parent.get(&at) else {
                return false;
            };
            at = *id;
        }
        panic!("a node deeper than 64")
    };
    let mut rows: Vec<(accesskit::NodeId, &accesskit::Node)> = pairs
        .iter()
        .filter(|(id, node)| node.role() == Role::Button && in_listbox(*id))
        .map(|(id, node)| (*id, node))
        .collect();
    rows.sort_by(|a, b| {
        let key = |row: &(accesskit::NodeId, &accesskit::Node)| {
            let bounds = row.1.bounds().expect("row bounds");
            (bounds.y0, bounds.x0)
        };
        key(a).partial_cmp(&key(b)).expect("ordered bounds")
    });
    rows
}

/// The disabled `-` button right of `label` (a gated number control).
fn disabled_dash<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    only(
        right_of_label(nodes, label, Role::Button)
            .into_iter()
            .filter(|node| node.is_disabled() && node.label() == Some("-"))
            .collect(),
        &format!("disabled '-' after {label:?}"),
    )
}

/// The fill a disabled `number_box` paints in a frame on the window's
/// theme: what a gated number's stand-in reads as on the light theme.
fn disabled_number_box_fill(window: &mut Headless) -> egui::Color32 {
    let (boxed, _, shapes) = window.frame(Vec::new(), |ui| {
        studio_core::widgets::add_enabled_ui(ui, false, |ui| {
            ui.add(studio_core::widgets::number_box(egui::DragValue::new(
                &mut 0u8,
            )))
        })
        .inner
    });
    let rect = boxed.rect;
    let bounds = accesskit::Rect::new(
        f64::from(rect.min.x),
        f64::from(rect.min.y),
        f64::from(rect.max.x),
        f64::from(rect.max.y),
    );
    fill_at(&shapes, bounds).expect("the box's fill")
}

/// The tooltip text after the pointer rests at `pos` for a while (bounded:
/// a missing tooltip fails rather than hangs). The pointer first moves away
/// for a frame: egui refuses a tooltip while the last click is more recent
/// than the last movement plus 0.1 s, and both clocks advance together, so
/// a `PointerMoved` that only repeats the clicked position never clears it.
fn tooltip_after_hover(
    window: &mut Headless,
    view: &mut SaveView,
    pos: egui::Pos2,
) -> Option<String> {
    tooltip_containing(window, view, pos, "PES ")
}

/// `tooltip_after_hover` filtered to the tooltip node holding `needle`.
/// The hover must add a node holding `needle` to the frame the pointer
/// left from: a label the view always draws with the same text (the
/// ownership line, an error line) is counted there already, so it cannot
/// pass for the tooltip.
fn tooltip_containing(
    window: &mut Headless,
    view: &mut SaveView,
    pos: egui::Pos2,
    needle: &str,
) -> Option<String> {
    let holding = |nodes: &[accesskit::Node]| -> Vec<String> {
        nodes
            .iter()
            .filter_map(|node| node.value())
            .filter(|value| value.contains(needle))
            .map(str::to_owned)
            .collect()
    };
    let (_, resting, _) = window.frame(vec![egui::Event::PointerMoved(egui::Pos2::ZERO)], |ui| {
        show(ui, view, &|| Vec::new())
    });
    let resting = holding(&resting);
    window.frame(vec![egui::Event::PointerMoved(pos)], |ui| {
        show(ui, view, &|| Vec::new())
    });
    let count = |values: &[String], value: &String| values.iter().filter(|v| *v == value).count();
    for _ in 0..90 {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let values = holding(&nodes);
        if let Some(added) = values
            .iter()
            .find(|value| count(&values, value) > count(&resting, value))
        {
            return Some(added.clone());
        }
    }
    None
}

/// `player_id`'s first C-rated outfield position's stored byte: a spot
/// to move a starter to for a `FieldedNotA`, picked from his record as
/// `aatf`'s own `FieldedNotA` fixture picks AMF.
fn unrated_position_byte(view: &SaveView, player_id: u32) -> u8 {
    let unrated = player_entry(view, player_id).positions.playable[..12]
        .iter()
        .position(|rating| *rating == 0)
        .expect("a C-rated outfield position");
    u8::try_from(PLAYABLE_POSITIONS[unrated]).expect("a position byte")
}

/// The team's entry as the session holds it (the team view's tests).
fn team_entry(view: &SaveView, team_id: u32) -> TeamEntry {
    view.session
        .as_ref()
        .unwrap()
        .file()
        .team(team_id)
        .unwrap()
        .clone()
}

/// A PES 21 save open whose team 701 has `opened` as preset 2's first
/// Defence instruction and its target byte, then `held` in their place as
/// an unsaved edit where the two differ.
fn open_with_defence_1(test: &str, opened: (Instruction, u8), held: (Instruction, u8)) -> SaveView {
    let set = |team: &mut TeamEntry, (instruction, player)| {
        let encoded = pes_savefile::schema::instruction::encode(PesVersion::Pes21, instruction);
        let entry = &mut team.tactics.presets[1]
            .defence_instructions
            .as_mut()
            .expect("PES 21 stores instructions")[0];
        entry.instruction = encoded.expect("PES 21 stores it");
        entry.player = player;
    };
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    set(file.team_mut(701).unwrap(), opened);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut team = team_entry(&view, 701);
    set(&mut team, held);
    view.session.as_mut().unwrap().edit_team(1, team);
    view
}

/// Whether the nodes draw a Label with `value` as its text.
fn label_value(nodes: &[accesskit::Node], value: &str) -> bool {
    nodes
        .iter()
        .any(|node| node.role() == Role::Label && node.value() == Some(value))
}

/// Asserts `node` reports `role`, a name of `name` and enabled — the
/// three parts a `WidgetInfo::labeled` reports; a Label's name is its
/// value (matched from the front: a count may follow, as in
/// `Name (12/45)`), another role's its label.
#[track_caller]
fn assert_widget_named(node: &accesskit::Node, role: Role, name: &str) {
    assert_eq!(node.role(), role, "{name:?}");
    let named = if role == Role::Label {
        node.value().is_some_and(|value| value.starts_with(name))
    } else {
        node.label() == Some(name)
    };
    assert!(named, "{name:?}: {:?}", node.label().or(node.value()));
    assert!(!node.is_disabled(), "{name:?} reports disabled");
}

/// Asserts the window titled `title` reports a `Role::Splitter` node at
/// its bottom-right corner — the handle a resizable `egui::Window`
/// reports (`.resizable(false)` drops them all).
#[track_caller]
fn assert_resizable_window(nodes: &[accesskit::Node], title: &str) {
    let frame = only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Window
                    && node.label().is_some_and(|label| label.starts_with(title))
            })
            .collect(),
        &format!("the {title:?} window"),
    )
    .bounds()
    .unwrap_or_else(|| panic!("the {title:?} window"));
    let corner = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Splitter
                && node.label() == Some("Resize window bottom-right corner")
        })
        .filter_map(accesskit::Node::bounds)
        .any(|bounds| {
            ((bounds.x0 + bounds.x1) / 2.0 - frame.x1).abs() <= 8.0
                && ((bounds.y0 + bounds.y1) / 2.0 - frame.y1).abs() <= 8.0
        });
    assert!(corner, "{title:?} has no bottom-right resize handle");
}

/// `menu`'s entries top to bottom, and the y of each separator line
/// between them (the horizontal lines in the panel's stroke colour across
/// the entries' column, under the first entry's top: the toolbar band's
/// line above the menu crosses the column too).
fn menu_entries(
    window: &mut Headless,
    view: &mut SaveView,
    menu: &str,
    first: &str,
) -> (Vec<(String, f64, f64)>, Vec<f64>) {
    open_menu(window, view, menu, first);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let first = menu_item(&nodes, first).bounds().expect("bounds");
    let mut entries: Vec<(String, f64, f64)> = nodes
        .iter()
        .filter(|node| node.role() == Role::Button)
        .filter_map(|node| {
            let bounds = node.bounds()?;
            let label = node.label()?;
            ((bounds.x0 - first.x0).abs() < 0.5 && bounds.y0 >= first.y0)
                .then(|| (label.to_owned(), bounds.y0, bounds.y1))
        })
        .collect();
    entries.sort_by(|a, b| a.1.partial_cmp(&b.1).expect("ordered entries"));
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let lines = separator_lines(&shapes, first, stroke, first.y0);
    (entries, lines)
}

/// The y of each separator line in `stroke` spanning `entry`'s x range at
/// or under `top`, top first: a menu's and the welcome panel's alike
/// (`ui.separator` in the panel is the same `noninteractive` stroke the
/// menu's custom one draws).
fn separator_lines(
    shapes: &[egui::epaint::ClippedShape],
    entry: accesskit::Rect,
    stroke: egui::Stroke,
    top: f64,
) -> Vec<f64> {
    let mut lines: Vec<f64> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].y == points[1].y
                    && f64::from(points[0].y) >= top
                    && f64::from(points[0].x.min(points[1].x)) <= entry.x0 + 8.0
                    && f64::from(points[0].x.max(points[1].x)) >= entry.x1 - 8.0 =>
            {
                Some(f64::from(points[0].y))
            }
            _ => None,
        })
        .collect();
    lines.sort_by(|a, b| a.partial_cmp(b).expect("ordered lines"));
    lines
}

/// Whether a separator line stands between entries `above` and `below`.
fn separated(entries: &[(String, f64, f64)], lines: &[f64], above: usize, below: usize) -> bool {
    lines
        .iter()
        .any(|&y| entries[above].2 <= y && y <= entries[below].1)
}

/// The `.sep`'s painted row under the title's row and the detail pane's
/// top, of the frame `nodes` and `shapes` came from.
fn line_and_pane_top(
    window: &Headless,
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
) -> (f64, f64) {
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let (row_bottom, row_left) = ["Stats", "Appearance", "Gameplan"]
        .iter()
        .map(|label| {
            let bounds = node_labeled(nodes, Role::Button, label)
                .bounds()
                .expect("bounds");
            (bounds.y1, bounds.x0)
        })
        .fold((0.0_f64, f64::MAX), |(bottom, left), (y, x)| {
            (bottom.max(y), left.min(x))
        });
    let line = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].y == points[1].y
                    && f64::from(points[0].y) > row_bottom
                    && f64::from(points[0].x.min(points[1].x)) <= row_left + 1.0
                    && f64::from(points[0].x.max(points[1].x)) >= f64::from(PANE_RIGHT) - 1.0 =>
            {
                Some(f64::from(points[0].y))
            }
            _ => None,
        })
        .reduce(f64::min)
        .expect("the separator under the title's row");
    (
        line - f64::from(stroke.width) / 2.0,
        f64::from(pane_frame(shapes, window.screen).min.y),
    )
}

/// The pane the shell leaves a tool's view at the 1280 x 780 default
/// window (`spec/core/gui.md` "The window's size"): the sidebar's 56-point
/// rail (`studio_core`'s `RAIL_WIDTH`, which it does not export) and the
/// 24-point status bar taken off. It is also the narrowest pane a member
/// sees: a narrower window scales the UI down and lays it out at 1280
/// (`spec/core/gui.md` "Scaling with the width").
const DEFAULT_PANE: egui::Vec2 = egui::vec2(1224.0, 756.0);

/// A maximized window's pane, 640 points wider and 229 taller than
/// `DEFAULT_PANE`, so what keeps its place stands 320 right of its
/// default spot.
const WIDE_PANE: egui::Vec2 = egui::vec2(1864.0, 985.0);

/// A `CentralPanel`'s inner margin on each side (egui's
/// `Frame::central_panel`, `inner_margin(8)`): the shell's panel and the
/// view's own each take one off the pane's edge, but at the right, where
/// the view has none (`PANE_RIGHT`).
const PANEL_MARGIN: f32 = 8.0;

/// The screens' frames' right edge at `DEFAULT_PANE`: the draft's
/// `.detail` content ends 14 before the window's right edge (1266 of
/// the 1280-point client).
const PANE_RIGHT: f32 = DEFAULT_PANE.x - 14.0;

/// The detail pane's scroll bar's right edge at `DEFAULT_PANE`: the pane
/// reaches 4 points into the shell's right margin for it (the draft's
/// `.pane-bar`), so the 6-point bar ends 4 before the window's edge.
const PANE_BAR_RIGHT: f32 = DEFAULT_PANE.x - 4.0;

/// The circles painted inside `bounds` (a radio button's painted mark;
/// the popup's shapes may nest inside `Shape::Vec`s).
fn circles_in(
    shapes: &[egui::epaint::ClippedShape],
    bounds: accesskit::Rect,
) -> Vec<&egui::epaint::CircleShape> {
    let rect = egui::Rect::from_min_max(
        egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
        egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
    );
    let mut stack: Vec<&egui::Shape> = shapes.iter().map(|clipped| &clipped.shape).collect();
    let mut found = Vec::new();
    while let Some(shape) = stack.pop() {
        match shape {
            egui::Shape::Vec(children) => stack.extend(children.iter()),
            egui::Shape::Circle(circle) if rect.contains(circle.center) => found.push(circle),
            _ => {}
        }
    }
    found
}

/// The bounds of the Label node showing `value` (a grid's label cell).
fn label_bounds(nodes: &[accesskit::Node], value: &str) -> accesskit::Rect {
    only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(value))
            .collect(),
        &format!("label {value:?}"),
    )
    .bounds()
    .unwrap_or_else(|| panic!("no label {value:?}"))
}

/// The chips under `label`'s, top to bottom (each `.tset`'s chip shares
/// its label's left edge — the Player assignments' rows).
fn chips_below<'a>(nodes: &'a [accesskit::Node], label: &str) -> Vec<&'a accesskit::Node> {
    let bounds = label_bounds(nodes, label);
    let mut found: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node
                    .bounds()
                    .is_some_and(|b| b.y0 > bounds.y0 && (b.x0 - bounds.x0).abs() < 1.0)
        })
        .collect();
    found.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().expect("bounds").y0;
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    found
}

/// The chip under `label`'s of the "Player assignments" palette (the
/// first one below it — a role's own).
fn chip<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    chips_below(nodes, label)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no chip under {label:?}"))
}

/// The instruction grid's four combos inside the "Advanced
/// instructions" panel (between its heading and the next panel's), as
/// `[[attack 1, defence 1], [attack 2, defence 2]]` — attack the left
/// column, defence the right.
fn instruction_combos(nodes: &[accesskit::Node]) -> [[&accesskit::Node; 2]; 2] {
    let panel_top = label_bounds(nodes, "Advanced instructions").y0;
    let panel_bottom = label_bounds(nodes, "Automatic settings").y0;
    let mut combos: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::ComboBox
                && node
                    .bounds()
                    .is_some_and(|b| b.y0 > panel_top && b.y0 < panel_bottom)
        })
        .collect();
    combos.sort_by(|a, b| {
        let key = |node: &&accesskit::Node| {
            let bounds = node.bounds().expect("combo bounds");
            (bounds.x0, bounds.y0)
        };
        key(a).partial_cmp(&key(b)).expect("ordered bounds")
    });
    let [a1, a2, d1, d2] = <[&accesskit::Node; 4]>::try_from(combos.as_slice())
        .expect("the instruction grid's four combos");
    [[a1, d1], [a2, d2]]
}

/// The chip under `combo` in its column (an instruction's target chip:
/// the Button sharing the combo's left edge, nearest below it).
fn chip_under<'a>(nodes: &'a [accesskit::Node], combo: &accesskit::Node) -> &'a accesskit::Node {
    let bounds = combo.bounds().expect("combo bounds");
    nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node
                    .bounds()
                    .is_some_and(|b| b.y0 > bounds.y0 && (b.x0 - bounds.x0).abs() < 1.0)
        })
        .min_by(|a, b| {
            let y = |node: &&accesskit::Node| node.bounds().expect("bounds").y0;
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .expect("no chip under the combo")
}

/// The Formation settings' half width: the right label column's x less
/// the left's and the 16-point gap.
fn settings_half(nodes: &[accesskit::Node]) -> f64 {
    let xs = |label: &str| label_bounds(nodes, label).x0;
    xs("Defensive styles") - xs("Attacking styles") - 16.0
}

/// The `role` widgets under `label`'s, in its Formation settings
/// column (the label over its control).
fn widgets_below<'a>(
    nodes: &'a [accesskit::Node],
    label: &str,
    role: Role,
) -> Vec<&'a accesskit::Node> {
    let bounds = label_bounds(nodes, label);
    let half = settings_half(nodes);
    let mut found: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == role
                && node.bounds().is_some_and(|b| {
                    b.y0 > bounds.y0
                        && b.y0 <= bounds.y1 + 10.0
                        && b.x0 >= bounds.x0 - 1.0
                        && b.x0 <= bounds.x0 + half + 1.0
                })
        })
        .collect();
    found.sort_by(|a, b| {
        let x = |node: &&accesskit::Node| node.bounds().expect("bounds").x0;
        x(a).partial_cmp(&x(b)).expect("ordered bounds")
    });
    found
}

/// The Button labeled `text` under `label`'s, in its column (a
/// control's choice of a style pair or a numbers toggle).
fn choice_below<'a>(nodes: &'a [accesskit::Node], label: &str, text: &str) -> &'a accesskit::Node {
    only(
        widgets_below(nodes, label, Role::Button)
            .into_iter()
            .filter(|node| node.label() == Some(text))
            .collect(),
        &format!("{text:?} below {label:?}"),
    )
}

/// The AccessKit id of the `role` node on `label`'s row to its right (a
/// label/field pair's field: `right_of_label` on the node pairs `frame_ids`
/// returns).
fn node_id_right_of(
    ids: &[(accesskit::NodeId, accesskit::Node)],
    label: &str,
    role: Role,
) -> accesskit::NodeId {
    let bounds = only(
        ids.iter()
            .filter(|(_, node)| node.role() == Role::Label && node.value() == Some(label))
            .map(|(_, node)| node)
            .collect(),
        &format!("label {label:?}"),
    )
    .bounds()
    .unwrap_or_else(|| panic!("no label {label:?}"));
    ids.iter()
        .filter(|(_, node)| node.role() == role && on_row_right_of(bounds, node))
        .min_by(|a, b| {
            let x = |(_, node): &&(accesskit::NodeId, accesskit::Node)| {
                node.bounds().expect("bounds").x0
            };
            x(a).partial_cmp(&x(b)).expect("ordered bounds")
        })
        .map(|(id, _)| *id)
        .unwrap_or_else(|| panic!("no {role:?} right of {label:?}"))
}

/// The one node of `matches`, `None` when there is none: several panic, naming
/// `what` and each match's bounds, since the first of several would let a test
/// pass on the draw order alone.
fn at_most_one<'a>(matches: Vec<&'a accesskit::Node>, what: &str) -> Option<&'a accesskit::Node> {
    match matches.as_slice() {
        [] => None,
        [node] => Some(node),
        _ => {
            let bounds = matches
                .iter()
                .map(|node| format!("{:?}", node.bounds()))
                .collect::<Vec<_>>()
                .join(", ");
            panic!("{what} matches {} nodes: {bounds}", matches.len())
        }
    }
}

/// `at_most_one`'s node, which must be there.
fn only<'a>(matches: Vec<&'a accesskit::Node>, what: &str) -> &'a accesskit::Node {
    at_most_one(matches, what).unwrap_or_else(|| panic!("no {what}"))
}

/// `at_most_one` for a lookup that needs the node's id: the `(id, node)` pair
/// `keep` passes among `pairs`.
fn only_pair<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    keep: impl Fn(&accesskit::Node) -> bool,
    what: &str,
) -> Option<(accesskit::NodeId, &'a accesskit::Node)> {
    let pairs = pairs.iter().map(|(id, node)| (*id, node)).collect();
    only_borrowed(pairs, keep, what)
}

/// `only_pair` over pairs whose nodes are borrowed already (a popup's rows, a
/// window's nodes).
fn only_borrowed<'a>(
    mut pairs: Vec<(accesskit::NodeId, &'a accesskit::Node)>,
    keep: impl Fn(&accesskit::Node) -> bool,
    what: &str,
) -> Option<(accesskit::NodeId, &'a accesskit::Node)> {
    pairs.retain(|(_, node)| keep(node));
    at_most_one(pairs.iter().map(|(_, node)| *node).collect(), what)?;
    pairs.pop()
}

/// The node of `role` labeled `label`, which must be the only one:
/// two nodes carrying the label panic with each match's bounds, since
/// returning the first would let the test pass on the draw order alone.
fn node_labeled<'a>(nodes: &'a [accesskit::Node], role: Role, label: &str) -> &'a accesskit::Node {
    let matches: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == role && node.label() == Some(label))
        .collect();
    only(matches, &format!("{role:?} labeled {label:?}"))
}

/// `only`'s refusal of a second match, over two hand-built nodes of one
/// label and two bounds.
#[test]
#[should_panic(expected = "matches 2 nodes")]
fn a_lookup_matching_two_nodes_panics() {
    let mut first = accesskit::Node::new(Role::Button);
    first.set_label("Copy/swap");
    first.set_bounds(accesskit::Rect::new(0.0, 0.0, 10.0, 10.0));
    let mut second = accesskit::Node::new(Role::Button);
    second.set_label("Copy/swap");
    second.set_bounds(accesskit::Rect::new(20.0, 0.0, 30.0, 10.0));
    only(vec![&first, &second], "the Copy/swap menu");
}

/// `only`'s refusal of no match.
#[test]
#[should_panic(expected = "no ")]
fn a_lookup_matching_no_node_panics() {
    only(Vec::new(), "the Copy/swap menu");
}

/// The lineup rows' name labels in draw order (the 11 starting-eleven
/// rows, then the bench rows): each row's last label is its name, found
/// through the ≡ handles since the fixture's players share names. The
/// name is the label right of the row's position label (≡, position,
/// name) — the rightmost label of the row is no answer on the
/// three-column Tactics frame, where a settings label can share the
/// row's y beside the lists. The two lists sit side by side, so the
/// order is a column's top-to-bottom then the next's (x, then y).
fn lineup_names(nodes: &[accesskit::Node]) -> Vec<&accesskit::Node> {
    let mut handles: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == Role::Label && node.value() == Some("≡"))
        .collect();
    handles.sort_by(|a, b| {
        let key = |node: &&accesskit::Node| {
            let bounds = node.bounds().expect("handle bounds");
            (bounds.x0, bounds.y0)
        };
        key(a).partial_cmp(&key(b)).expect("ordered bounds")
    });
    handles
        .iter()
        .map(|handle| {
            let position = first_right_of(nodes, handle, |node| node.role() == Role::Label)
                .expect("a position label on the lineup row");
            first_right_of(nodes, position, |node| node.role() == Role::Label)
                .expect("a name on the lineup row")
        })
        .collect()
}

/// The pitch canvas' rect (the widget's "pitch" node).
fn canvas_of(nodes: &[accesskit::Node]) -> accesskit::Rect {
    only(
        nodes
            .iter()
            .filter(|node| node.label() == Some("pitch"))
            .collect(),
        "the pitch canvas",
    )
    .bounds()
    .expect("the pitch canvas")
}

/// `slot`'s badge centre on `canvas` (the widget's spot mapping, fitted
/// on the screen's capture): an outfield slot at (12.8 + 2.827 x,
/// 363.8 - 6.793 y) from the canvas' top-left, high y (the attack end) on
/// top; the keeper at (160, 358.5), where the screen draws him.
fn badge_centre(canvas: accesskit::Rect, slot: FormationSlot) -> egui::Pos2 {
    if slot.position == 0 {
        return egui::pos2(canvas.x0 as f32 + 160.0, canvas.y0 as f32 + 358.5);
    }
    egui::pos2(
        canvas.x0 as f32 + 12.8 + f32::from(slot.x) * 2.827,
        canvas.y0 as f32 + 363.8 - f32::from(slot.y) * 6.793,
    )
}

/// `slot`'s badge centre clamped so the marker's whole box (the badge's
/// 50 width, 57 above and 20 below the centre) stays inside the canvas.
fn clamped_centre(canvas: accesskit::Rect, slot: FormationSlot) -> egui::Pos2 {
    let centre = badge_centre(canvas, slot);
    egui::pos2(
        centre
            .x
            .clamp(canvas.x0 as f32 + 25.0, canvas.x1 as f32 - 25.0),
        centre
            .y
            .clamp(canvas.y0 as f32 + 57.0, canvas.y1 as f32 - 20.0),
    )
}

/// `slot`'s marker box on `canvas` (the badge's width, the portrait's
/// top to the name's bottom).
fn marker_rect(canvas: accesskit::Rect, slot: FormationSlot) -> egui::Rect {
    let centre = clamped_centre(canvas, slot);
    egui::Rect::from_min_max(
        egui::pos2(centre.x - 25.0, centre.y - 57.0),
        egui::pos2(centre.x + 25.0, centre.y + 20.0),
    )
}

/// The indices' draw order (the widget's): markers sort by their clamped
/// badge centre's y, top of the canvas first, and a press or drop hits
/// the marker drawn last.
fn draw_order(canvas: accesskit::Rect, players: &[FormationSlot; 11]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..11).collect();
    order.sort_by(|&a, &b| {
        clamped_centre(canvas, players[a])
            .y
            .total_cmp(&clamped_centre(canvas, players[b]).y)
            .then(a.cmp(&b))
    });
    order
}

/// A point inside `index`'s marker box that no marker drawn after it
/// covers, so a press or a drop there resolves to `index`: the box's
/// centre when free, else the first free of a coarse scan; `None` when
/// the box is fully covered.
fn marker_point(
    canvas: accesskit::Rect,
    players: &[FormationSlot; 11],
    index: usize,
) -> Option<egui::Pos2> {
    let order = draw_order(canvas, players);
    let after = order
        .iter()
        .position(|&i| i == index)
        .expect("every marker is in the order");
    let free = |point: egui::Pos2| {
        order[after + 1..]
            .iter()
            .all(|&other| !marker_rect(canvas, players[other]).contains(point))
    };
    let rect = marker_rect(canvas, players[index]);
    if free(rect.center()) {
        return Some(rect.center());
    }
    (0..=10)
        .flat_map(|ix| {
            (0..=15).map(move |iy| {
                rect.min
                    + egui::vec2(
                        ix as f32 * rect.width() / 10.0,
                        iy as f32 * rect.height() / 15.0,
                    )
            })
        })
        .find(|point| free(*point))
}

/// A click at `pos` (press on one frame, release on the next): the
/// release frame's nodes.
fn click_at(window: &mut Headless, pos: egui::Pos2, view: &mut SaveView) -> Vec<accesskit::Node> {
    press_release(window, pos, |ui| show(ui, view, &|| Vec::new()))
}

/// One frame, its nodes.
fn draw(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    nodes
}

/// One frame with `events` and Help open over the view: a window of the
/// test's own, drawn as the shell draws its Help. Returns its rect and the
/// frame's nodes.
fn frame_with_help(
    window: &mut Headless,
    view: &mut SaveView,
    events: Vec<egui::Event>,
) -> (egui::Rect, Vec<accesskit::Node>) {
    let (rect, nodes, _) = window.frame(events, |ui| {
        show(ui, view, &|| Vec::new());
        let help = egui::Window::new("Help")
            .collapsible(false)
            .fixed_pos([500.0, 300.0]);
        studio_core::widgets::show_window(ui.ctx(), help, |ui| ui.label("Contents"))
            .expect("Help is open")
            .response
            .rect
    });
    (rect, nodes)
}

/// A click at `at` with Help open over the view, as `frame_with_help` draws
/// it: the release frame's rect and nodes.
fn click_with_help(
    window: &mut Headless,
    view: &mut SaveView,
    at: egui::Pos2,
) -> (egui::Rect, Vec<accesskit::Node>) {
    frame_with_help(window, view, pointer_at(at, true));
    frame_with_help(window, view, pointer_at(at, false))
}

/// One frame with no input, `WHEEL_DRAIN_STEP` after the last: its nodes.
fn drain_frame(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    let (_, pairs, _) = window.frame_after(WHEEL_DRAIN_STEP, Vec::new(), |ui| {
        show(ui, view, &|| Vec::new())
    });
    pairs.into_iter().map(|(_, node)| node).collect()
}

/// One wheel notch (`up` or down) with the pointer at `at`: a pointer
/// move and the wheel event in one frame.
fn notch(window: &mut Headless, view: &mut SaveView, at: egui::Pos2, up: bool) {
    let wheel = egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: egui::vec2(0.0, if up { 1.0 } else { -1.0 }),
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Wheel,
        modifiers: egui::Modifiers::default(),
    };
    window.frame(vec![egui::Event::PointerMoved(at), wheel], |ui| {
        show(ui, view, &|| Vec::new())
    });
}

/// `frames` frames with no input, each moving egui's clock 1/60 s: for a
/// wait counted in frames, a wheel's delta left to run out at 60 frames a
/// second, or the wheel's 500 ms pane rest, whose constant `studio_core`
/// keeps private (31 frames pass it). A pause whose constant this crate
/// holds is waited out with `wait_out`.
fn idle_frames(window: &mut Headless, view: &mut SaveView, frames: usize) {
    for _ in 0..frames {
        window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    }
}

/// One frame with no input that moves egui's clock `seconds` and one
/// 60 Hz frame more, so a pause of `seconds` has passed by its end, one
/// that still holds at exactly `seconds` included.
fn wait_out(window: &mut Headless, view: &mut SaveView, seconds: f64) {
    window.frame_after((seconds + 1.0 / 60.0) as f32, Vec::new(), |ui| {
        show(ui, view, &|| Vec::new())
    });
}

/// `text` loaded as an imported ruleset named `file_name` and picked, as
/// `Tool::view` would hand the view a copy read from the data folder's
/// `rules/` and the setting naming it.
fn pick_imported(view: &mut SaveView, file_name: &str, text: &str) {
    let rules = aatf::Rules::load(text).expect("the imported rules load");
    view.imported.push(crate::session::rules::Imported {
        file_name: file_name.to_owned(),
        rules: std::sync::Arc::new(rules),
    });
    view.aatf_ruleset = file_name.to_owned();
}

/// Frames until `landed` holds for the view's worker result (bounded, so
/// a worker that never replies fails rather than hangs); `message` is the
/// deadline's panic. Returns the landing frame's node pairs. The frames
/// carry no input, so a save changed between two of them fails at once:
/// each change restarts the worker, whose reply then never lands.
fn frames_until(
    window: &mut Headless,
    view: &mut SaveView,
    landed: impl Fn(&SaveView) -> bool,
    message: &str,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    // A hang guard, not a speed bound: a passing test returns when the
    // reply lands, so the bound costs nothing and only stops a worker
    // that never replies (four AATF-panel tests starved past 30 s under
    // a mutation run's below-normal priority, 2026-10-26).
    let deadline = Instant::now() + Duration::from_secs(120);
    let revision = |view: &SaveView| view.session.as_ref().map(Session::revision);
    let mut previous = None;
    loop {
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        if landed(view) {
            return pairs;
        }
        let current = revision(view);
        assert!(
            previous.is_none_or(|previous| previous == current),
            "{message}: the save changed on a frame with no input"
        );
        previous = Some(current);
        assert!(Instant::now() < deadline, "{message}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Frames until none of the view's workers has a run in flight: each
/// replies on its own thread, so a test comparing frames, or timing its
/// input frame by frame, would otherwise meet a reply landing at a moment
/// set by the machine's load. A frame with no pointer down and nothing
/// holding the keyboard starts every run the view is due, so after the
/// view's first frame an empty set means every reply has landed.
fn workers_replied(window: &mut Headless, view: &mut SaveView) {
    frames_until(
        window,
        view,
        |view| {
            view.cards.pending.is_none()
                && view.live.check.pending.is_none()
                && view.medals.pending.is_none()
                && view.multi_aatf.check.pending.is_none()
                && view.comparator.comparison.pending.is_none()
        },
        "a view worker never replied",
    );
}

/// Frames until the Live AATF dock's check lands: `pending` empty and the
/// result keyed to the session's current revision, `ids`, the active
/// ruleset and the Show suggestions checkbox (bounded, so a worker that
/// never replies fails rather than hangs).
fn live_checked(window: &mut Headless, view: &mut SaveView, ids: &[u32]) -> Vec<accesskit::Node> {
    frames_until(
        window,
        view,
        |view| {
            let revision = view.session.as_ref().expect("an open save").revision();
            let ruleset = &view
                .rules
                .as_ref()
                .expect("a frame resolved the ruleset")
                .key;
            let check = &view.live.check;
            check.pending.is_none()
                && check.result.as_ref().is_some_and(|(key, _)| {
                    key.revision == revision
                        && key.ids == ids
                        && key.ruleset == *ruleset
                        && key.suggestions == view.live_suggestions
                })
        },
        "the AATF check never returned",
    )
    .into_iter()
    .map(|(_, node)| node)
    .collect()
}

/// The group header `slot`'s player gets in the violations list
/// (`player_head`).
fn player_header(view: &SaveView, team_id: u32, slot: u8) -> String {
    let file = view.session.as_ref().expect("the save opened").file();
    let team = file.team(team_id).expect("the team");
    let roster = &team.roster[usize::from(slot)];
    let player = file.player(roster.player_id).expect("rostered");
    team_widgets::violations::player_head(roster.player_id, roster.number, &player.name)
}

/// The `FieldedNotA` row under `header`'s group (two players can share
/// the row's label, so the group header picks the right one).
fn fielded_row_below<'a>(nodes: &'a [accesskit::Node], header: &str) -> &'a accesskit::Node {
    let header = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(header))
            .collect(),
        &format!("header {header:?}"),
    );
    let top = header.bounds().expect("header bounds").y0;
    nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Fielded position:"))
        })
        .filter(|node| node.bounds().is_some_and(|b| b.y0 > top))
        .min_by(|a, b| {
            let y = |n: &&accesskit::Node| n.bounds().expect("bounds").y0;
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .expect("a FieldedNotA row below the header")
}

/// The Height row under `header`'s group (two players share the row's
/// label, so the group header picks the right one).
fn height_row_below<'a>(nodes: &'a [accesskit::Node], header: &str) -> &'a accesskit::Node {
    let header = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(header))
            .collect(),
        &format!("header {header:?}"),
    );
    let top = header.bounds().expect("header bounds").y0;
    nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node.label() == Some("Height: height 183 takes no bracket (185 has room)")
        })
        .filter(|node| node.bounds().is_some_and(|b| b.y0 > top))
        .min_by(|a, b| {
            let y = |n: &&accesskit::Node| n.bounds().expect("bounds").y0;
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .expect("a Height row below the header")
}

/// The Height-183 rows among `nodes` (the two players' row).
fn height_rows(nodes: &[accesskit::Node]) -> usize {
    nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node.label() == Some("Height: height 183 takes no bracket (185 has room)")
        })
        .count()
}

/// `view` on `version`'s fixture save under `test`, the save open and
/// team 734 selected with players `ids`' heights set to `height` as one
/// sealed edit.
fn open_734_with(test: &str, ids: &[u32], height: u8) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes17, test);
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(734);
    view.selected = Some(Selection::Player(734, 0));
    let mut edits = Vec::new();
    for &id in ids {
        let mut entry = player_entry(&view, id);
        assert_eq!(entry.basic.height, 185, "premise: {id} is tall");
        entry.basic.height = height;
        edits.push(entry);
    }
    view.session
        .as_mut()
        .expect("the save opened")
        .edit_players(edits);
    (view, Headless::sized(DEFAULT_PANE.x, 800.0))
}

/// The PES 15 fixture save open with the CLI's `official_legal.toml`
/// imported onto team 714: the one team the official ruleset finds
/// clean (its 32 findings are all suggestions).
fn open_legal_714(test: &str, window: Headless) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes15, test);
    let mut view = SaveView::new();
    view.open(&path);
    let toml = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/aatf/official_legal.toml"
    ))
    .unwrap();
    let document = pes_savefile::interchange::team_toml::TeamToml::parse(&toml).unwrap();
    view.session
        .as_mut()
        .expect("the save opened")
        .import_team(&document)
        .expect("the legal team imports");
    view.team = TeamChoice::Team(714);
    view.selected = Some(Selection::Player(714, 0));
    (view, window)
}

/// The nodes inside the window titled `title`, with their AccessKit ids
/// (its subtree: the player list's rows share the screen). `pairs` is
/// `frame_ids`' output.
fn nodes_in_window<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    title: &str,
) -> Vec<(accesskit::NodeId, &'a accesskit::Node)> {
    let (window, _) = only_pair(
        pairs,
        |node| node.label().is_some_and(|label| label.starts_with(title)),
        "the window",
    )
    .expect("the window");
    let by_id: HashMap<accesskit::NodeId, &accesskit::Node> =
        pairs.iter().map(|(id, node)| (*id, node)).collect();
    let mut nodes = Vec::new();
    let mut stack = vec![window];
    while let Some(id) = stack.pop() {
        let node = by_id[&id];
        stack.extend(node.children());
        nodes.push((id, node));
    }
    nodes
}

/// The window titled `title`'s Label values and Button labels, in
/// top-to-bottom order.
fn window_lines(window: &mut Headless, view: &mut SaveView, title: &str) -> Vec<String> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let nodes = nodes_in_window(&pairs, title);
    let mut lines: Vec<(f64, f64, String)> = Vec::new();
    for (_, node) in nodes {
        let text = match node.role() {
            Role::Label => node.value().map(str::to_owned),
            _ => node.label().map(str::to_owned),
        };
        if let (Some(text), Some(bounds)) = (text, node.bounds()) {
            lines.push((bounds.y0, bounds.x0, text));
        }
    }
    lines.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .expect("drawn bounds")
            .then(a.1.partial_cmp(&b.1).expect("drawn bounds"))
    });
    lines.into_iter().map(|(_, _, text)| text).collect()
}

/// The official file with the CLI's custom check that throws on captain 19
/// (team 743's; `a_check_that_fails_on_one_team_does_not_stop_the_rest`).
fn throw19() -> String {
    aatf::official_file().replacen(
        "fn custom_checks(team) { [] }",
        "fn custom_checks(team) { if team.captain == 19 { throw \"boom\" } [] }",
        1,
    )
}

mod abilities;
mod appearance;
mod changes_popup;
mod clipboard;
mod comparator;
mod copy_stats;
mod event_logo;
mod file_menu;
mod generate;
mod interchange;
mod interchange_export;
mod list;
mod live_aatf;
mod live_marks;
mod overlap;
mod patch;
mod pictures;
mod player;
mod prompt;
mod quick_actions;
mod ruleset_picker;
mod savefile;
mod shell;
mod similar;
mod squad;
mod stretch;
mod strip;
mod tactics;
mod tactics_undo;
mod team;
mod toggle;
mod toolbar;
mod workers;
