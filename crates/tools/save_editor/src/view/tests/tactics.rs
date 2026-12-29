use pes_savefile::model::instruction::Instruction;
use pes_savefile::model::tactics::Formation;

use super::*;
use crate::view::prompt::{self, Pending};

/// The open menu's items (labels starting "Copy " or "Swap "), in draw
/// order.
fn menu_items(nodes: &[accesskit::Node]) -> Vec<String> {
    let mut items: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("Copy ") || label.starts_with("Swap "))
        })
        .collect();
    items.sort_by(|a, b| {
        let key = |node: &&accesskit::Node| {
            let bounds = node.bounds().expect("item bounds");
            (bounds.y0, bounds.x0)
        };
        key(a).partial_cmp(&key(b)).expect("ordered bounds")
    });
    items
        .iter()
        .filter_map(|node| node.label().map(str::to_owned))
        .collect()
}

/// The "Copy/swap ⏷" menu button nearest `anchor` on its row, on the
/// named side: both bars carry one under the same label on the same
/// row, so each is found beside the bar's own widget — the preset
/// bar's right of Fluid formation, the formation bar's left of Scroll.
fn copy_swap_on_row<'a>(
    nodes: &'a [accesskit::Node],
    anchor: &accesskit::Node,
    left: bool,
) -> &'a accesskit::Node {
    let at = anchor.bounds().expect("the anchor's bounds");
    let centre = (at.y0 + at.y1) / 2.0;
    let label = menu_label("Copy/swap");
    let mut menus: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button
                && node.label() == Some(label.as_str())
                && node
                    .bounds()
                    .is_some_and(|b| ((b.y0 + b.y1) / 2.0 - centre).abs() < 8.0)
        })
        .collect();
    menus.retain(|node| {
        let bounds = node.bounds().expect("menu bounds");
        if left {
            bounds.x1 <= at.x0
        } else {
            bounds.x0 >= at.x1
        }
    });
    let pick = if left {
        menus.iter().max_by(|a, b| {
            a.bounds()
                .expect("menu bounds")
                .x1
                .total_cmp(&b.bounds().expect("menu bounds").x1)
        })
    } else {
        menus.iter().min_by(|a, b| {
            a.bounds()
                .expect("menu bounds")
                .x0
                .total_cmp(&b.bounds().expect("menu bounds").x0)
        })
    };
    pick.copied()
        .unwrap_or_else(|| panic!("no Copy/swap menu by the anchor ({at:?})"))
}

/// The preset bar's Copy/swap menu (the draft's `presetMenu`).
pub(super) fn preset_copy_swap(nodes: &[accesskit::Node]) -> &accesskit::Node {
    copy_swap_on_row(
        nodes,
        node_labeled(nodes, Role::CheckBox, "Fluid formation"),
        false,
    )
}

/// The formation bar's Copy/swap menu (the draft's `formationMenu`).
pub(super) fn formation_copy_swap(nodes: &[accesskit::Node]) -> &accesskit::Node {
    copy_swap_on_row(nodes, node_labeled(nodes, Role::CheckBox, "Scroll"), true)
}

// SE-GUI-25
#[test]
fn the_tactics_bars_copy_presets_and_swap_formations_as_undoable_edits() {
    let path = fixture(PesVersion::Pes21, "tactics_copy_swap");
    // Distinct sliders per preset and coordinates per formation, so the
    // copy and the swap are real changes (the fixture's are placeholders).
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for (preset, value) in [(0, 7), (1, 5), (2, 1)] {
        file.team_mut(701).unwrap().tactics.presets[preset]
            .sliders
            .support_range = value;
    }
    for (formation, x) in [(0, 10), (1, 20), (2, 30)] {
        file.team_mut(701).unwrap().tactics.presets[0].formations[formation].players[0].x = x;
    }
    // Fluid formation on, so the formation bar can show In-possession.
    file.team_mut(701).unwrap().tactics.presets[0].style.fluid = Some(true);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    open_team_view(&mut window, &mut view, 701);
    let preset1_before = team_entry(&view, 701).tactics.presets[0].clone();
    let formations_before = team_entry(&view, 701).tactics.presets[0].formations.clone();
    let preset2_before = team_entry(&view, 701).tactics.presets[1].clone();
    assert_ne!(
        preset1_before, preset2_before,
        "premise: presets 1 and 2 differ"
    );

    // The preset bar's Copy/swap (the first menu button): the other two
    // presets ascending, a copy to then a swap with each.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, preset_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        menu_items(&nodes),
        ["Copy to 2", "Copy to 3", "Swap with 2", "Swap with 3"],
        "the preset menu's entries on preset 1"
    );
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Copy to 2"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.presets[1],
        preset1_before,
        "preset 2 equals preset 1 as it was"
    );

    // The formation bar's Copy/swap, on Kick-off: the other two
    // formations in order.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, formation_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        menu_items(&nodes),
        [
            "Copy to In-possession",
            "Copy to Out-of-possession",
            "Swap with In-possession",
            "Swap with Out-of-possession",
        ],
        "the formation menu's entries on Kick-off"
    );
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Swap with In-possession"),
        &mut view,
    );
    let formations = &team_entry(&view, 701).tactics.presets[0].formations;
    assert_eq!(
        formations[0], formations_before[1],
        "in-possession took kick-off's place"
    );
    assert_eq!(
        formations[1], formations_before[0],
        "kick-off took in-possession's"
    );
    assert_eq!(
        formations[2], formations_before[2],
        "out-of-possession untouched"
    );
    // Preset 2 still holds preset 1 as it was before the swap.
    assert_eq!(team_entry(&view, 701).tactics.presets[1], preset1_before);

    // The formation menu's "Copy to" kind: out-of-possession takes the
    // shown formation's slots.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, formation_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Copy to Out-of-possession"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0].formations[2],
        formations_before[1],
        "out-of-possession is the shown formation's copy"
    );

    // Another formation's menu: on In-possession it acts on her — a
    // swap with Out-of-possession trades the two.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "In-possession"),
        &mut view,
    );
    assert_eq!(view.tactics.formation, 1, "in-possession is on screen");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, formation_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        menu_items(&nodes),
        [
            "Copy to Kick-off",
            "Copy to Out-of-possession",
            "Swap with Kick-off",
            "Swap with Out-of-possession",
        ],
        "the formation menu's entries on In-possession"
    );
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Swap with Out-of-possession"),
        &mut view,
    );
    let formations = &team_entry(&view, 701).tactics.presets[0].formations;
    assert_eq!(
        formations[1], formations_before[1],
        "in-possession took out-of-possession's copy"
    );
    assert_eq!(
        formations[2], formations_before[0],
        "out-of-possession took in-possession's"
    );

    // The preset menu's "Swap with" kind: preset 1 and preset 3 trade —
    // preset 3 holds the worked-on preset 1 afterwards.
    let preset3_before = team_entry(&view, 701).tactics.presets[2].clone();
    let preset1_now = team_entry(&view, 701).tactics.presets[0].clone();
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, preset_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Swap with 3"),
        &mut view,
    );
    let presets = &team_entry(&view, 701).tactics.presets;
    assert_eq!(presets[0], preset3_before, "preset 1 took preset 3's place");
    assert_eq!(presets[2], preset1_now, "preset 3 took preset 1's");

    // Five undo entries, one per op, restored in reverse order.
    for (name, check) in [
        (
            "the preset swap",
            Box::new(|view: &SaveView| {
                team_entry(view, 701).tactics.presets[0] == preset1_now
                    && team_entry(view, 701).tactics.presets[2] == preset3_before
            }) as Box<dyn Fn(&SaveView) -> bool>,
        ),
        (
            "the in-possession swap",
            Box::new(|view: &SaveView| {
                team_entry(view, 701).tactics.presets[0].formations[1] == formations_before[0]
                    && team_entry(view, 701).tactics.presets[0].formations[2]
                        == formations_before[1]
            }) as Box<dyn Fn(&SaveView) -> bool>,
        ),
        (
            "the out-of-possession copy",
            Box::new(|view: &SaveView| {
                team_entry(view, 701).tactics.presets[0].formations[2] == formations_before[2]
            }) as Box<dyn Fn(&SaveView) -> bool>,
        ),
        (
            "the formation swap",
            Box::new(|view: &SaveView| {
                team_entry(view, 701).tactics.presets[0].formations == formations_before
            }) as Box<dyn Fn(&SaveView) -> bool>,
        ),
        (
            "the preset copy",
            Box::new(|view: &SaveView| team_entry(view, 701).tactics.presets[1] == preset2_before)
                as Box<dyn Fn(&SaveView) -> bool>,
        ),
    ] {
        window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
        assert!(check(&view), "one undo restores {name}");
    }
    assert!(
        !view.session.as_ref().unwrap().can_undo(),
        "exactly five entries"
    );

    // Redo all five, save, and the reopened file holds the result.
    for _ in 0..5 {
        window.frame(
            vec![key(
                egui::Key::Z,
                egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
                true,
            )],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let reopened = EditFile::load(&path).unwrap();
    let tactics = &reopened.team(701).unwrap().tactics;
    assert_eq!(tactics.presets[0], preset3_before, "preset 1 saved");
    assert_eq!(tactics.presets[1], preset1_before, "preset 2 saved");
    assert_eq!(tactics.presets[2], preset1_now, "preset 3 saved");
    assert_eq!(
        tactics.presets[2].formations[0], formations_before[1],
        "the swap saved"
    );
    assert_eq!(tactics.presets[2].formations[1], formations_before[1]);
    assert_eq!(tactics.presets[2].formations[2], formations_before[0]);
}

// The formation bar acts on the shown preset, not a fixed one: with
// preset 2 selected through the preset bar, its Swap
// with and Copy to change preset 2's formations alone, preset 1's (where
// a swap would show too) and every other field unchanged.
#[test]
fn the_formation_bar_copies_and_swaps_in_the_shown_preset() {
    let path = fixture(PesVersion::Pes21, "tactics_copy_swap_preset_2");
    // Distinct coordinates per formation in presets 1 and 2, so a swap
    // or a copy in either is a real change.
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for (preset, xs) in [(0, [10, 20, 30]), (1, [11, 21, 31])] {
        let formations = &mut file.team_mut(701).unwrap().tactics.presets[preset].formations;
        for (formation, x) in formations.iter_mut().zip(xs) {
            formation.players[0].x = x;
        }
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    open_team_view(&mut window, &mut view, 701);
    let before = team_entry(&view, 701).tactics;
    let formations_before = before.presets[1].formations.clone();
    assert!(
        formations_before[0] != formations_before[1]
            && formations_before[1] != formations_before[2],
        "premise: the swap and the copy are real changes"
    );

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "2"),
        &mut view,
    );
    assert_eq!(view.tactics.preset, 1, "preset 2 is on screen");
    assert_eq!(view.tactics.formation, 0, "on its Kick-off");

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, formation_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Swap with In-possession"),
        &mut view,
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, formation_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Copy to Out-of-possession"),
        &mut view,
    );

    let mut expected = before;
    expected.presets[1].formations = [
        formations_before[1].clone(),
        formations_before[0].clone(),
        formations_before[1].clone(),
    ];
    assert_eq!(
        team_entry(&view, 701).tactics,
        expected,
        "only preset 2's formations swapped and copied"
    );
}

// The preset selector writes `TacticsView`, not the record: switching
// presets leaves the session clean (no undo entry, no unsaved dot).
#[test]
fn the_preset_selector_writes_nothing() {
    let path = fixture(PesVersion::Pes21, "tactics_preset_select");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    open_team_view(&mut window, &mut view, 701);
    assert_eq!(view.tactics.preset, 0, "preset 1 is on screen first");

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "2"),
        &mut view,
    );
    assert_eq!(view.tactics.preset, 1, "preset 2 is on screen now");
    let session = view.session.as_ref().unwrap();
    assert!(!session.is_dirty(), "the selector wrote nothing");
    assert!(!session.can_undo(), "and pushed no undo entry");

    // And back to preset 1: still nothing.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "1"),
        &mut view,
    );
    assert_eq!(view.tactics.preset, 0);
    let session = view.session.as_ref().unwrap();
    assert!(!session.is_dirty());
    assert!(!session.can_undo());
}

// The preset bar's Copy/swap menu and Fluid formation checkbox (the
// draft's `presetSel`, `fluid`, `presetMenu`): on preset 2 the menu lists
// the other two presets ascending, a copy to then a swap with each, and
// Copy to 3 makes preset 3 equal preset 2 — one undoable edit. The bar's
// Fluid formation checkbox toggles the shown preset's flag — one
// undoable edit — and draws disabled with its gate tooltip on a version
// whose schema stores none (PES 2015).
#[test]
fn the_preset_bars_menu_and_fluid_checkbox() {
    let path = fixture(PesVersion::Pes21, "tactics_preset_bar");
    // Distinct sliders per preset (the copy is a real change), preset 2's
    // fluid flag unset (the checkbox toggles it on).
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    for (preset, value) in [(0, 7), (1, 5), (2, 1)] {
        file.team_mut(701).unwrap().tactics.presets[preset]
            .sliders
            .support_range = value;
    }
    file.team_mut(701).unwrap().tactics.presets[1].style.fluid = Some(false);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "2"),
        &mut view,
    );
    assert_eq!(view.tactics.preset, 1, "preset 2 is on screen");
    let preset2_before = team_entry(&view, 701).tactics.presets[1].clone();
    let preset3_before = team_entry(&view, 701).tactics.presets[2].clone();
    assert_ne!(preset2_before, preset3_before, "premise: presets differ");

    // The preset menu on preset 2: the other two ascending.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, preset_copy_swap(&nodes), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        menu_items(&nodes),
        ["Copy to 1", "Copy to 3", "Swap with 1", "Swap with 3"],
        "the preset menu's entries on preset 2"
    );
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Copy to 3"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.presets[2],
        preset2_before,
        "preset 3 equals preset 2 as it was"
    );
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "the copy was one undo entry"
    );
    // The bar's Fluid formation checkbox toggles the shown preset's flag:
    // one undo entry, the session marked.
    let fluid1_before = team_entry(&view, 701).tactics.presets[0].style.fluid;
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let fluid = node_labeled(&nodes, Role::CheckBox, "Fluid formation");
    assert_eq!(fluid.toggled(), Some(accesskit::Toggled::False));
    click(&mut window, fluid, &mut view);
    assert_eq!(
        team_entry(&view, 701).tactics.presets[1].style.fluid,
        Some(true),
        "the shown preset's flag toggled"
    );
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0].style.fluid,
        fluid1_before,
        "preset 1 untouched"
    );
    assert!(
        view.session.as_ref().unwrap().is_dirty(),
        "the toggle marked the team changed"
    );
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "the fluid toggle was one undo entry"
    );
}

// The same bar on PES 2015, the version whose schema stores no fluid
// flag: the checkbox stays in place, disabled with its `PES NN+`
// tooltip.
#[test]
fn the_fluid_checkbox_is_gated_on_pes15() {
    let path = fixture(PesVersion::Pes15, "tactics_fluid_gated");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    window
        .ctx
        .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let fluid = node_labeled(&nodes, Role::CheckBox, "Fluid formation");
    assert!(fluid.is_disabled(), "the flag is disabled on PES 15");
    assert_eq!(
        tooltip_after_hover(&mut window, &mut view, centre(fluid)),
        Some("PES 16+".to_owned()),
        "the gate tooltip names the first version with the flag"
    );
}

// SE-GUI-12
#[test]
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn the_pitch_moves_assigns_and_swaps_on_the_tactics_editor() {
    let path = fixture(PesVersion::Pes21, "tactics_pitch");
    // The join-attack list starts empty so the scenario's clicks alone
    // fill it, and the eleven is shuffled so a pick's or the dragged
    // marker's roster slot never equals its position index (an arm that
    // confuses the two would look right on the fixture's [0, 1, ...]).
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.team_mut(701).unwrap().tactics.players_to_join_attack = [u8::MAX; 3];
    file.team_mut(701)
        .unwrap()
        .tactics
        .starting_eleven
        .swap(4, 9);
    file.team_mut(701)
        .unwrap()
        .tactics
        .starting_eleven
        .swap(5, 7);
    file.team_mut(701)
        .unwrap()
        .tactics
        .starting_eleven
        .swap(6, 10);
    // Fluid formation on in preset 2, so its In-possession can be shown.
    file.team_mut(701).unwrap().tactics.presets[1].style.fluid = Some(true);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    // /vg/ League 27, which does not allow illegal formations: under the
    // default Autumn 26 a marker dropped on another lands beside or on him.
    view.aatf_ruleset = "vgl27".to_owned();
    let mut window = Headless::sized(1600.0, 1400.0);
    open_team_view(&mut window, &mut view, 701);
    let index = 4;
    let before = team_entry(&view, 701).tactics;
    assert_ne!(
        usize::from(before.starting_eleven[index]),
        index,
        "premise: the dragged marker's slot differs from its index"
    );
    let slot_before = before.presets[0].formations[0].players[index];

    // A pitch player dragged to another spot: the slot's x and y are the
    // snapped drop point, undoable. The drop lands off-grid, as every
    // real one does — `+vec2(1.6, -3.5)` past a free grid point, 0.57
    // and 0.52 of a unit, so the written unit is the rounded (x + 1,
    // y + 1), which a `.floor()` snap would read (x, y) — plus the
    // press's offset from his badge centre, since a held marker stands
    // at the pointer less it; the release point stays on the canvas and
    // inside no other marker.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let players = before.presets[0].formations[0].players;
    let from =
        marker_point(canvas, &players, index).expect("a point on the marker a press can reach");
    let offset = from - badge_centre(canvas, slot_before);
    // Written (x + 1, y + 1) must stay inside the movable range, x 5 to
    // 99 and y 4 to 47.
    let (x, y, onto) = (4..99_u8)
        .flat_map(|x| (3..47_u8).map(move |y| (x, y)))
        .map(|(x, y)| {
            (
                x,
                y,
                badge_centre(canvas, FormationSlot { position: 1, x, y })
                    + egui::vec2(1.6, -3.5)
                    + offset,
            )
        })
        .find(|(x, y, point)| {
            (*x + 1 != slot_before.x || *y + 1 != slot_before.y)
                && point.x >= canvas.x0 as f32
                && point.x <= canvas.x1 as f32
                && point.y >= canvas.y0 as f32
                && point.y <= canvas.y1 as f32
                && players.iter().enumerate().all(|(other, slot)| {
                    other == index || !marker_rect(canvas, *slot).contains(*point)
                })
        })
        .map(|(x, y, point)| (x + 1, y + 1, point))
        .expect("an off-grid point free of other markers");
    assert_ne!(
        (slot_before.x, slot_before.y),
        (x, y),
        "premise: a real move"
    );
    drag(&mut window, from, onto, &mut view);
    let written = team_entry(&view, 701).tactics.presets[0].formations[0].players[index];
    assert_eq!((written.x, written.y), (x, y), "the snapped drop point");

    window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let undone = team_entry(&view, 701).tactics.presets[0].formations[0].players[index];
    assert_eq!(
        (undone.x, undone.y),
        (slot_before.x, slot_before.y),
        "undo restored"
    );
    window.frame(
        vec![key(
            egui::Key::Z,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
            true,
        )],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let redone = team_entry(&view, 701).tactics.presets[0].formations[0].players[index];
    assert_eq!((redone.x, redone.y), (x, y), "redo moved it back");

    // Saved and reopened: the file holds the new spot.
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let reopened = EditFile::load(&path).unwrap();
    let saved = reopened.team(701).unwrap().tactics.presets[0].formations[0].players[index];
    assert_eq!((saved.x, saved.y), (x, y), "the file holds the drop point");

    // A bench player dragged onto a pitch player: the two swap.
    let out = team_entry(&view, 701).tactics.starting_eleven[index];
    let inn = team_entry(&view, 701).tactics.bench_order[0];
    assert_ne!(out, inn, "premise: two different slots");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let onto = marker_point(
        canvas,
        &team_entry(&view, 701).tactics.presets[0].formations[0].players,
        index,
    )
    .expect("a point on the marker a drop can reach");
    let names = lineup_names(&nodes);
    drag(&mut window, centre(names[11]), onto, &mut view);
    let tactics = team_entry(&view, 701).tactics;
    assert_eq!(
        tactics.starting_eleven[index], inn,
        "the bench player starts"
    );
    assert_eq!(tactics.bench_order[0], out, "the starter sits");

    // A set-piece role assigned from the palette: arm Penalty kick, click
    // a pitch player; the taker field holds him.
    let assignee = 7;
    let starter = team_entry(&view, 701).tactics.starting_eleven[assignee];
    assert_ne!(
        starter, assignee as u8,
        "premise: the picked position's slot differs from its index"
    );
    assert_ne!(
        tactics.set_pieces.penalty, starter,
        "premise: the marker's player is not already the taker"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, chip(&nodes, "Penalty kick"), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let at = marker_point(
        canvas,
        &team_entry(&view, 701).tactics.presets[0].formations[0].players,
        assignee,
    )
    .expect("a point on the marker a click can reach");
    click_at(&mut window, at, &mut view);
    assert_eq!(
        team_entry(&view, 701).tactics.set_pieces.penalty,
        starter,
        "the taker field holds the clicked player"
    );

    // Join mode with two pitch players clicked: they are the setting's
    // players, the third entry 255.
    let members = [5_usize, 6_usize].map(|i| team_entry(&view, 701).tactics.starting_eleven[i]);
    assert!(
        members.iter().enumerate().all(|(i, s)| *s != (i + 5) as u8),
        "premise: the clicked positions' slots differ from their indices"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, chip(&nodes, "Join the attack"), &mut view);
    for member in [5_usize, 6_usize] {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let canvas = canvas_of(&nodes);
        let at = marker_point(
            canvas,
            &team_entry(&view, 701).tactics.presets[0].formations[0].players,
            member,
        )
        .expect("a point on the marker a click can reach");
        click_at(&mut window, at, &mut view);
    }
    assert_eq!(
        team_entry(&view, 701).tactics.players_to_join_attack,
        [members[0], members[1], u8::MAX],
        "the two clicked players are the setting's players"
    );
    // Join mode off again, so the pitch drags below drag.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(&mut window, chip(&nodes, "Join the attack"), &mut view);

    // A pitch player dropped on another on Kick-off: the two slots
    // exchange position and spot in preset 1's Kick-off alone, the
    // starting eleven, the other two formations and presets 2 and 3
    // unchanged.
    let before = team_entry(&view, 701).tactics;
    let (from, onto) = (3, 6);
    let players = before.presets[0].formations[0].players;
    assert_ne!(players[from], players[onto], "premise: two different slots");
    for (preset, formation) in [(0, 1), (0, 2), (1, 0), (2, 0)] {
        let players = before.presets[preset].formations[formation].players;
        assert_ne!(
            players[from], players[onto],
            "premise: a swap there too would show (preset {preset}, formation {formation})"
        );
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let at = marker_point(canvas, &players, from).expect("a point on the marker a press can reach");
    let over =
        marker_point(canvas, &players, onto).expect("a point on the marker a drop can reach");
    drag(&mut window, at, over, &mut view);
    let mut expect = before.clone();
    expect.presets[0].formations[0].players.swap(from, onto);
    assert_eq!(
        team_entry(&view, 701).tactics,
        expect,
        "only Kick-off's two slots exchanged"
    );

    // The same drop on preset 2's In-possession, switched to through the
    // editor's own bars: only that formation's two slots exchange.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "2"),
        &mut view,
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "In-possession"),
        &mut view,
    );
    assert_eq!(
        (view.tactics.preset, view.tactics.formation),
        (1, 1),
        "preset 2's In-possession is on screen"
    );
    let before = team_entry(&view, 701).tactics;
    let players = before.presets[1].formations[1].players;
    assert_ne!(players[from], players[onto], "premise: two different slots");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let at = marker_point(canvas, &players, from).expect("a point on the marker a press can reach");
    let over =
        marker_point(canvas, &players, onto).expect("a point on the marker a drop can reach");
    drag(&mut window, at, over, &mut view);
    let mut expect = before;
    expect.presets[1].formations[1].players.swap(from, onto);
    assert_eq!(
        team_entry(&view, 701).tactics,
        expect,
        "only preset 2's In-possession's two slots exchanged"
    );

    // An XI row dropped on another: the two players exchange in the
    // starting eleven, every formation unchanged. Row 1 on row 4, not
    // on row 2: on adjacent rows a move (the bench rows' shift) gives
    // the same eleven as the exchange.
    let before = team_entry(&view, 701).tactics;
    assert_ne!(
        before.starting_eleven[1], before.starting_eleven[4],
        "premise: two different players"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let names = lineup_names(&nodes);
    drag(&mut window, centre(names[1]), centre(names[4]), &mut view);
    let mut expect = before.clone();
    expect.starting_eleven.swap(1, 4);
    assert_eq!(
        team_entry(&view, 701).tactics,
        expect,
        "only the starting eleven's two entries exchanged"
    );
}

/// The position the held marker's badge at `badge` reads: of the badge
/// texts painted there (each marker's position, then his overall), the
/// second last, since the held marker paints after every other marker.
/// The formation name, painted after them in the `label` family, is
/// left out.
fn held_badge_position(shapes: &[egui::epaint::ClippedShape], badge: egui::Rect) -> String {
    let label = egui::FontFamily::Name("label".into());
    let texts: Vec<&str> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if badge.contains(shape.pos + shape.galley.size() / 2.0)
                    && shape
                        .galley
                        .job
                        .sections
                        .iter()
                        .all(|section| section.format.font_id.family != label) =>
            {
                Some(shape.galley.job.text.as_str())
            }
            _ => None,
        })
        .collect();
    match texts.as_slice() {
        [.., position, _overall] => (*position).to_owned(),
        _ => panic!("no position and overall painted on {badge:?}: {texts:?}"),
    }
}

/// The badge of an outfield marker standing at `(x, y)` on `canvas`.
fn badge_at(canvas: accesskit::Rect, x: u8, y: u8) -> egui::Rect {
    egui::Rect::from_center_size(
        clamped_centre(canvas, FormationSlot { position: 1, x, y }),
        egui::vec2(50.0, 14.0),
    )
}

/// The AccessKit id of the open popover's `glyph` arrow (`⏴` or `⏵`)
/// right of `label` (`"X"` or `"Y"`): the nearest on the label's row.
fn popover_arrow(
    ids: &[(accesskit::NodeId, accesskit::Node)],
    label: &str,
    glyph: &str,
) -> (accesskit::NodeId, accesskit::Node) {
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
        .filter(|(_, node)| {
            node.role() == Role::Button
                && node.label() == Some(glyph)
                && on_row_right_of(bounds, node)
        })
        .min_by(|a, b| {
            let x = |(_, node): &&(accesskit::NodeId, accesskit::Node)| {
                node.bounds().expect("bounds").x0
            };
            x(a).partial_cmp(&x(b)).expect("ordered bounds")
        })
        .cloned()
        .unwrap_or_else(|| panic!("no {glyph} right of {label:?}"))
}

// SE-GUI-45
#[test]
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn under_illegal_formations_the_pitch_sets_a_starters_spot_and_position_apart() {
    let path = fixture(PesVersion::Pes17, "tactics_illegal_formations");
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "dbc7".to_owned();
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(702));
    let position = |label: &str| {
        POSITIONS
            .iter()
            .position(|name| *name == label)
            .and_then(|index| u8::try_from(index).ok())
            .unwrap_or_else(|| panic!("{label} is a position"))
    };
    let at = |label: &str, x: u8, y: u8| FormationSlot {
        position: position(label),
        x,
        y,
    };
    let slot_of = |view: &SaveView, index: usize| {
        team_entry(view, 702).tactics.presets[0].formations[0].players[index]
    };
    let team = team_entry(&view, 702);
    let start = team.tactics.clone();
    let players = start.presets[0].formations[0].players;
    let cf = 10;
    assert_eq!(
        team.roster[usize::from(start.starting_eleven[cf])].player_id,
        70223,
        "premise: COWBOY BEBOP starts in slot {cf}"
    );
    assert_eq!(players[cf], at("CF", 40, 45), "premise: the CF at (40, 45)");
    let ss = players
        .iter()
        .position(|slot| *slot == at("SS", 64, 42))
        .expect("premise: the SS at (64, 42)");
    let palette = studio_core::theme::palette(&window.ctx.global_style().visuals);
    let corner_arms = |shapes: &[egui::epaint::ClippedShape]| {
        shapes
            .iter()
            .filter(|clipped| {
                matches!(
                    &clipped.shape,
                    egui::Shape::LineSegment { stroke, .. } if stroke.color == palette.selected_corners
                )
            })
            .count()
    };

    // Held at (42, 30), clear of his teammates' markers, his badge reads
    // CF; released there, his slot holds (42, 30) and CF, one undoable
    // edit.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let from = marker_point(canvas, &players, cf).expect("a point on the CF's marker");
    let offset = from - badge_centre(canvas, players[cf]);
    let held = badge_centre(canvas, at("CF", 42, 30)) + offset;
    assert!(
        players.iter().enumerate().all(|(other, slot)| other == cf
            || (!marker_rect(canvas, *slot).contains(held)
                && !marker_rect(canvas, *slot).contains(badge_at(canvas, 42, 30).center()))),
        "premise: (42, 30) is clear of his teammates' markers"
    );
    window.frame(pointer_at(from, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, _, shapes) = window.frame(vec![egui::Event::PointerMoved(held)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(
        held_badge_position(&shapes, badge_at(canvas, 42, 30)),
        "CF",
        "held at (42, 30) his badge reads CF"
    );
    window.frame(pointer_at(held, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(slot_of(&view, cf), at("CF", 42, 30), "released a CF");
    window.frame(vec![key(egui::Key::Z, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(
        team_entry(&view, 702).tactics,
        start,
        "one undo restores him"
    );
    window.frame(
        vec![key(
            egui::Key::Z,
            egui::Modifiers::CTRL | egui::Modifiers::SHIFT,
            true,
        )],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(slot_of(&view, cf), at("CF", 42, 30), "redo moves him back");

    // Held with the pointer below the pitch, his badge stands on y 0;
    // released on the grass at a point the mapping reads as y 0, his slot
    // holds y 0. The column is one whose y 0 badge and release point
    // are clear of every other marker, the keeper's included.
    let players = team_entry(&view, 702).tactics.presets[0].formations[0].players;
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let from = marker_point(canvas, &players, cf).expect("a point on the CF's marker");
    let offset = from - badge_centre(canvas, players[cf]);
    let (x, release) = (0..=104_u8)
        .map(|x| (x, badge_centre(canvas, at("CF", x, 0)) + offset))
        .find(|(x, release)| {
            release.y <= canvas.y1 as f32
                && players.iter().enumerate().all(|(other, slot)| {
                    other == cf
                        || (!marker_rect(canvas, *slot).contains(*release)
                            && !marker_rect(canvas, *slot).intersects(badge_at(canvas, *x, 0)))
                })
        })
        .expect("a column whose y 0 is clear of every other marker");
    let below = egui::pos2(release.x, canvas.y1 as f32 + 40.0);
    window.frame(pointer_at(from, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, _, shapes) = window.frame(vec![egui::Event::PointerMoved(below)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(
        held_badge_position(&shapes, badge_at(canvas, x, 0)),
        "CF",
        "held below the pitch his badge stands on y 0"
    );
    window.frame(pointer_at(release, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(slot_of(&view, cf), at("CF", x, 0), "released on y 0");

    // His popover: the Position combo lists the twelve outfield
    // positions, CB to CF, and Y's ⏴ is disabled; Y's ⏵ gives y 1.
    let players = team_entry(&view, 702).tactics.presets[0].formations[0].players;
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let point = marker_point(canvas_of(&nodes), &players, cf).expect("a point on the CF's marker");
    click_at(&mut window, point, &mut view);
    let (_, closed, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (down, _) = popover_arrow(&closed, "Y", "⏴");
    assert!(
        closed
            .iter()
            .any(|(id, node)| *id == down && node.is_disabled()),
        "Y's ⏴ is disabled at y 0"
    );
    let (up, _) = popover_arrow(&closed, "Y", "⏵");
    action_click(&mut window, &mut view, up);
    assert_eq!(slot_of(&view, cf), at("CF", x, 1), "Y's ⏵ gives y 1");
    let (_, closed, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combo = closed
        .iter()
        .find(|(_, node)| node.role() == Role::ComboBox && node.label() == Some("Position"))
        .map(|(id, _)| *id)
        .expect("the Position combo");
    action_click(&mut window, &mut view, combo);
    let (_, open, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let shown: std::collections::HashSet<accesskit::NodeId> =
        closed.iter().map(|(id, _)| *id).collect();
    let mut items: Vec<&accesskit::Node> = open
        .iter()
        .filter(|(id, node)| !shown.contains(id) && node.role() == Role::Button)
        .map(|(_, node)| node)
        .collect();
    items.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().expect("item bounds").y0;
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    assert_eq!(
        items
            .iter()
            .filter_map(|node| node.label())
            .collect::<Vec<_>>(),
        [
            "CB", "LB", "RB", "DMF", "CMF", "LMF", "RMF", "AMF", "LWF", "RWF", "SS", "CF"
        ],
        "the twelve outfield positions"
    );

    // LB picked: his slot holds LB, its X and y 1 unchanged; then Y set to
    // 36 and X to 60: LB at (60, 36).
    let lb = open
        .iter()
        .find(|(id, node)| !shown.contains(id) && node.label() == Some("LB"))
        .map(|(id, _)| *id)
        .expect("the Position list's LB");
    action_click(&mut window, &mut view, lb);
    assert_eq!(
        slot_of(&view, cf),
        at("LB", x, 1),
        "LB picked, X and Y kept"
    );
    for (label, value) in [("Y", "36"), ("X", "60")] {
        let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        action_focus(
            &mut window,
            &mut view,
            node_id_right_of(&ids, label, Role::SpinButton),
        );
        type_text(&mut window, &mut view, value);
    }
    assert_eq!(slot_of(&view, cf), at("LB", 60, 36), "LB at (60, 36)");
    let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let close = ids
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some("Close"))
        .map(|(id, _)| *id)
        .expect("the popover's Close");
    action_click(&mut window, &mut view, close);

    // Held over the SS's marker at (64, 42): his badge reads LB at full
    // opacity and the SS carries no corner brackets; released there, his
    // slot holds LB at (64, 42) and the SS's slot is unchanged.
    let before = team_entry(&view, 702).tactics;
    let players = before.presets[0].formations[0].players;
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    // The press 3 points inside his box, on no marker drawn after his: the
    // hold, at the same offset from the SS's badge, is then as far inside
    // the SS's box, not on its edge, where the widget's arithmetic and
    // this test's can disagree.
    let order = draw_order(canvas, &players);
    let later = &order[order
        .iter()
        .position(|&index| index == cf)
        .expect("every marker is in the order")
        + 1..];
    let inner = marker_rect(canvas, players[cf]).shrink(3.0);
    let from = (0..=10)
        .flat_map(|ix| {
            (0..=15).map(move |iy| {
                inner.min
                    + egui::vec2(
                        ix as f32 * inner.width() / 10.0,
                        iy as f32 * inner.height() / 15.0,
                    )
            })
        })
        .find(|point| {
            later
                .iter()
                .all(|&other| !marker_rect(canvas, players[other]).contains(*point))
        })
        .expect("a point well inside the LB's marker");
    let offset = from - badge_centre(canvas, players[cf]);
    let over = badge_centre(canvas, players[ss]) + offset;
    assert!(
        marker_rect(canvas, players[ss]).shrink(2.0).contains(over),
        "premise: the hold is well inside the SS's marker"
    );
    assert_eq!(
        order
            .iter()
            .rev()
            .find(|&&other| other != cf && marker_rect(canvas, players[other]).contains(over)),
        Some(&ss),
        "premise: the hold is on the SS's marker, under no later one"
    );
    window.frame(pointer_at(from, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, _, shapes) = window.frame(vec![egui::Event::PointerMoved(over)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let badge = badge_at(canvas, 64, 42);
    assert_eq!(
        held_badge_position(&shapes, badge),
        "LB",
        "held over the SS his badge reads LB"
    );
    // His badge is the last filled rect of the badge's size there: a
    // medal's outline over it is a stroked rect, not the fill.
    let fill = shapes
        .iter()
        .rev()
        .find_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.rect.center().distance(badge.center()) <= 0.5
                    && (shape.rect.size() - badge.size()).length() <= 0.5
                    && shape.stroke.is_empty() =>
            {
                Some(shape.fill)
            }
            _ => None,
        })
        .expect("his badge");
    assert_eq!(fill, palette.badge_fill, "his badge at full opacity");
    assert_eq!(corner_arms(&shapes), 0, "the SS carries no corner brackets");
    window.frame(pointer_at(over, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let mut expect = before;
    expect.presets[0].formations[0].players[cf] = at("LB", 64, 42);
    assert_eq!(
        team_entry(&view, 702).tactics,
        expect,
        "LB at (64, 42), the SS's slot unchanged"
    );

    // /vg/ League 27, which does not allow illegal formations: his slot is
    // as he left it, and held at (42, 30) his badge reads AMF.
    view.aatf_ruleset = "vgl27".to_owned();
    let left = team_entry(&view, 702).tactics;
    let players = left.presets[0].formations[0].players;
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        team_entry(&view, 702).tactics,
        left,
        "the switch changes nothing stored"
    );
    let canvas = canvas_of(&nodes);
    let from = marker_point(canvas, &players, cf).expect("a point on the LB's marker");
    let offset = from - badge_centre(canvas, players[cf]);
    let held = badge_centre(canvas, at("LB", 42, 30)) + offset;
    window.frame(pointer_at(from, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let (_, _, shapes) = window.frame(vec![egui::Event::PointerMoved(held)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_eq!(
        held_badge_position(&shapes, badge_at(canvas, 42, 30)),
        "AMF",
        "held at (42, 30) under /vg/ League 27 his badge reads AMF"
    );
    assert_eq!(
        team_entry(&view, 702).tactics,
        left,
        "his slot is as he left it"
    );
}

/// A formation of eleven `(position, x, y)` slots, the position by its
/// label.
fn formation_of(slots: [(&str, u8, u8); 11]) -> Formation {
    Formation {
        players: slots.map(|(label, x, y)| FormationSlot {
            position: POSITIONS
                .iter()
                .position(|name| *name == label)
                .and_then(|index| u8::try_from(index).ok())
                .unwrap_or_else(|| panic!("{label} is a position")),
            x,
            y,
        }),
    }
}

/// The formation name the pitch's corner paints this frame: the one text
/// shape in the `label` family.
fn formation_label(shapes: &[egui::epaint::ClippedShape]) -> String {
    let label = egui::FontFamily::Name("label".into());
    let texts: Vec<&str> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape
                    .galley
                    .job
                    .sections
                    .iter()
                    .any(|section| section.format.font_id.family == label) =>
            {
                Some(shape.galley.job.text.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(texts.len(), 1, "one formation name painted: {texts:?}");
    texts[0].to_owned()
}

/// `view`'s next frame's formation name.
fn shown_formation_name(window: &mut Headless, view: &mut SaveView) -> String {
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    formation_label(&shapes)
}

// SE-GUI-39
#[test]
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
fn the_pitchs_corner_names_the_shown_formation_as_the_game_does() {
    // The fixture save's teams carry a fresh save's default formations,
    // so each team's slots are set from the draft's PES 21 sample save
    // (transcribed from the real save the game's screen was read on,
    // 2026-10-27): /f/'s preset 1 with fluid formation on, /gd/'s three
    // presets, /3/'s Kick-off.
    let path = fixture(PesVersion::Pes21, "tactics_formation_name");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let f = &mut file.team_mut(718).unwrap().tactics.presets[0];
    f.style.fluid = Some(true);
    f.formations = [
        formation_of([
            ("GK", 52, 3),
            ("SS", 69, 35),
            ("CMF", 53, 26),
            ("DMF", 66, 17),
            ("CB", 32, 6),
            ("CB", 72, 6),
            ("CB", 52, 7),
            ("RMF", 84, 27),
            ("LMF", 20, 26),
            ("DMF", 42, 17),
            ("CF", 42, 41),
        ]),
        formation_of([
            ("GK", 52, 3),
            ("SS", 65, 38),
            ("CMF", 54, 26),
            ("DMF", 76, 25),
            ("CB", 32, 6),
            ("CB", 72, 6),
            ("CB", 52, 7),
            ("RWF", 87, 35),
            ("LWF", 18, 35),
            ("DMF", 32, 25),
            ("CF", 44, 40),
        ]),
        formation_of([
            ("GK", 52, 3),
            ("CMF", 63, 26),
            ("CMF", 43, 26),
            ("DMF", 65, 16),
            ("CB", 32, 6),
            ("CB", 72, 6),
            ("CB", 52, 7),
            ("RMF", 84, 27),
            ("LMF", 20, 26),
            ("DMF", 42, 16),
            ("CF", 43, 40),
        ]),
    ];
    let gd = [
        formation_of([
            ("GK", 52, 3),
            ("CB", 64, 11),
            ("CB", 40, 11),
            ("RB", 88, 13),
            ("LB", 16, 13),
            ("CMF", 69, 24),
            ("SS", 70, 42),
            ("DMF", 41, 21),
            ("AMF", 53, 33),
            ("SS", 35, 42),
            ("CF", 53, 46),
        ]),
        formation_of([
            ("GK", 52, 3),
            ("CB", 64, 11),
            ("CB", 40, 11),
            ("RB", 88, 13),
            ("LB", 16, 13),
            ("CMF", 32, 25),
            ("CMF", 73, 25),
            ("DMF", 52, 19),
            ("AMF", 52, 32),
            ("SS", 40, 43),
            ("CF", 65, 45),
        ]),
        formation_of([
            ("GK", 52, 3),
            ("CB", 64, 11),
            ("CB", 40, 11),
            ("RB", 88, 13),
            ("LB", 16, 13),
            ("CMF", 28, 25),
            ("CMF", 77, 25),
            ("DMF", 52, 19),
            ("AMF", 65, 34),
            ("AMF", 42, 34),
            ("CF", 53, 45),
        ]),
    ];
    for (preset, formation) in file
        .team_mut(722)
        .unwrap()
        .tactics
        .presets
        .iter_mut()
        .zip(gd)
    {
        preset.formations = [formation.clone(), formation.clone(), formation];
    }
    file.team_mut(701).unwrap().tactics.presets[0].formations[0] = formation_of([
        ("GK", 52, 3),
        ("CB", 51, 8),
        ("CB", 29, 8),
        ("CB", 74, 8),
        ("DMF", 53, 17),
        ("CMF", 77, 24),
        ("CMF", 27, 24),
        ("SS", 69, 44),
        ("SS", 50, 36),
        ("AMF", 52, 27),
        ("CF", 37, 45),
    ]);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);

    // /f/: Kick-off, In possession and Out of possession in turn. (The
    // team list draws no row for 718 at this window's size: the team is
    // selected as a row click would.)
    view.selected = Some(Selection::Team(718));
    assert_eq!(shown_formation_name(&mut window, &mut view), "3-3-2-2");
    for (button, name) in [("In-possession", "3-3-4"), ("Out-of-possession", "3-4-2-1")] {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        click(
            &mut window,
            node_labeled(&nodes, Role::Button, button),
            &mut view,
        );
        assert_eq!(
            shown_formation_name(&mut window, &mut view),
            name,
            "/f/'s {button}"
        );
    }

    // /gd/: presets 1, 2 and 3 (its three formations alike, so the
    // Out-of-possession left on screen reads the same).
    view.selected = Some(Selection::Team(722));
    assert_eq!(
        shown_formation_name(&mut window, &mut view),
        "4-2-1-3",
        "/gd/'s preset 1"
    );
    for (button, name) in [("2", "4-3-1-2"), ("3", "4-3-2-1")] {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        click(
            &mut window,
            node_labeled(&nodes, Role::Button, button),
            &mut view,
        );
        assert_eq!(
            shown_formation_name(&mut window, &mut view),
            name,
            "/gd/'s preset {button}"
        );
    }

    // /3/: its AMF dragged to another spot in AMF's area (x 21 to 83, y
    // 26 to 34), which offers CMF and his AMF, keeps `3-3-1-3`; given CMF
    // through his popover's Position combo, `3-4-3`. A team change keeps
    // the shown preset and formation: back to preset 1's Kick-off first.
    view.selected = Some(Selection::Team(701));
    for button in ["1", "Kick-off"] {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        click(
            &mut window,
            node_labeled(&nodes, Role::Button, button),
            &mut view,
        );
    }
    assert_eq!(shown_formation_name(&mut window, &mut view), "3-3-1-3");
    let amf = 9;
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    assert_eq!(
        POSITIONS[usize::from(players[amf].position)],
        "AMF",
        "premise: /3/'s AMF"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let from = marker_point(canvas, &players, amf).expect("a point on the AMF's marker");
    // A held marker stands at the pointer less the press's offset.
    let offset = from - badge_centre(canvas, players[amf]);
    let onto = (21..=83_u8)
        .flat_map(|x| (26..=34_u8).map(move |y| (x, y)))
        .map(|(x, y)| badge_centre(canvas, FormationSlot { position: 1, x, y }) + offset)
        .find(|point| {
            point.x >= canvas.x0 as f32
                && point.x <= canvas.x1 as f32
                && point.y >= canvas.y0 as f32
                && point.y <= canvas.y1 as f32
                && players
                    .iter()
                    .all(|slot| !marker_rect(canvas, *slot).contains(*point))
        })
        .expect("a grass point free of markers");
    drag(&mut window, from, onto, &mut view);
    let moved = team_entry(&view, 701).tactics.presets[0].formations[0].players[amf];
    assert_ne!(
        (moved.x, moved.y),
        (players[amf].x, players[amf].y),
        "premise: the drag moved him"
    );
    assert_eq!(
        shown_formation_name(&mut window, &mut view),
        "3-3-1-3",
        "a drag keeps the name"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    let at = marker_point(canvas_of(&nodes), &players, amf).expect("a point on the AMF's marker");
    click_at(&mut window, at, &mut view);
    // The popover's Position combo opened, then its CMF picked, both by
    // AccessKit clicks: a pointer click does not reach a combo's popup.
    let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combo = ids
        .iter()
        .find(|(_, node)| node.role() == Role::ComboBox && node.label() == Some("Position"))
        .map(|(id, _)| *id)
        .expect("the Position combo");
    action_click(&mut window, &mut view, combo);
    let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let cmf = ids
        .iter()
        .find(|(_, node)| node.role() == Role::Button && node.label() == Some("CMF"))
        .map(|(id, _)| *id)
        .expect("the Position list's CMF");
    action_click(&mut window, &mut view, cmf);
    assert_eq!(
        POSITIONS[usize::from(
            team_entry(&view, 701).tactics.presets[0].formations[0].players[amf].position
        )],
        "CMF",
        "premise: he is a CMF now"
    );
    assert_eq!(
        shown_formation_name(&mut window, &mut view),
        "3-4-3",
        "the position change renames the formation"
    );
}

/// The stroked rects the frame drew (the panels' `Frame::group` boxes
/// and the pitch's border — transparent fill, a visible stroke — and the
/// lineup lists' boxes, filled in `window`'s extreme background), in
/// (y, x) order, `min_height` tall or more (badges, checkboxes and
/// buttons never reach it).
fn stroked_rects(
    window: &Headless,
    shapes: &[egui::epaint::ClippedShape],
    min_height: f32,
) -> Vec<egui::Rect> {
    let extreme = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .extreme_bg_color;
    let mut rects: Vec<egui::Rect> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.fill == egui::Color32::TRANSPARENT || shape.fill == extreme)
                    && !shape.stroke.is_empty()
                    && shape.rect.height() >= min_height =>
            {
                Some(shape.rect)
            }
            _ => None,
        })
        .collect();
    rects.sort_by(|a, b| {
        (a.min.y, a.min.x)
            .partial_cmp(&(b.min.y, b.min.x))
            .expect("ordered bounds")
    });
    rects
}

/// The stroked rect (a panel's box or the pitch's border) whose left
/// edge is `left` within `tol`.
fn box_at(rects: &[egui::Rect], left: f64, tol: f64) -> egui::Rect {
    *rects
        .iter()
        .find(|rect| (f64::from(rect.min.x) - left).abs() <= tol)
        .unwrap_or_else(|| panic!("no stroked rect at left {left} (have {rects:?})"))
}

// The editor's grid, the draft's `.tacgrid`: at the default pane (1224
// x 756) the editor is one grid of three columns and three rows, so
// every panel lines up with its neighbours — the settings panels' boxes
// at the column's 422 width, the pitch's border 8 points past them, the
// Player assignments box 8 past the pitch's border and out to the pane's
// edge; the preset bar and the formation bar share one line's centre,
// the formation bar's first button on the pitch's left; row 3's panels
// top 8 under row 2's bottom, the two lists halves of columns 2-3 less an
// 8-point gap.
// SE-GUI-81
#[test]
fn the_tactics_editor_is_one_grid_at_the_default_pane() {
    let path = fixture(PesVersion::Pes21, "tactics_grid");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let rects = stroked_rects(&window, &shapes, 60.0);
    // The settings column's left and width: the Formation settings box
    // holds the heading's label at its inner edge (the group margin and
    // stroke in).
    let heading = label_bounds(&nodes, "Formation settings");
    let settings_left = heading.x0 - 7.0;
    let panels: Vec<egui::Rect> = rects
        .iter()
        .copied()
        .filter(|rect| (f64::from(rect.min.x) - settings_left).abs() < 1.0)
        .collect();
    assert_eq!(
        panels.len(),
        3,
        "Formation settings, Advanced instructions and Automatic settings on column 1 ({panels:?})"
    );
    for box_ in &panels {
        assert!(
            (f64::from(box_.width()) - 422.0).abs() <= 1.0,
            "a settings panel 422 wide ({box_:?})"
        );
    }
    // The pitch's border is a point a side outside its canvas, and the
    // column's track holds canvas and border alike: the visible gap
    // either side of the border is the 8 points between every pair of
    // panels in the window.
    let canvas = canvas_of(&nodes);
    let pitch_left = canvas.x0 - 1.0;
    let assigns_left = label_bounds(&nodes, "Player assignments").x0 - 7.0;
    let mut misfits = Vec::new();
    let gap = pitch_left - (settings_left + 422.0);
    if (gap - 8.0).abs() > 0.5 {
        misfits.push(format!(
            "the settings frame's right to the pitch's border's left is {gap}, not 8"
        ));
    }
    let gap = assigns_left - (canvas.x1 + 1.0);
    if (gap - 8.0).abs() > 0.5 {
        misfits.push(format!(
            "the pitch's border's right to Player assignments' frame's left is {gap}, not 8"
        ));
    }
    assert!(misfits.is_empty(), "{}", misfits.join("\n"));
    let pane_right = f64::from(PANE_RIGHT);
    let assigns = box_at(&rects, assigns_left, 1.0);
    assert!(
        (f64::from(assigns.max.x) - pane_right).abs() <= 1.0,
        "Player assignments' right at the pane's ({assigns:?}, pane right {pane_right})"
    );

    // The bars on one line: preset 2's and Kick-off's centres within a
    // point; Kick-off's left at the pitch's.
    let two = node_labeled(&nodes, Role::Button, "2");
    let kick_off = node_labeled(&nodes, Role::Button, "Kick-off");
    let centre_y = |node: &accesskit::Node| {
        let b = node.bounds().expect("bounds");
        (b.y0 + b.y1) / 2.0
    };
    assert!(
        (centre_y(two) - centre_y(kick_off)).abs() <= 0.5,
        "the two bars' centres on one line ({:?} vs {:?})",
        two.bounds(),
        kick_off.bounds()
    );
    assert!(
        (kick_off.bounds().expect("bounds").x0 - pitch_left).abs() <= 1.0,
        "the formation bar starts at the pitch's left ({:?})",
        kick_off.bounds()
    );
    // And the bar fits its span at the design width: the Portraits
    // checkbox, its last item, ends inside the pane's right edge, and
    // each of the two checkboxes' hover names what it switches.
    let scroll = node_labeled(&nodes, Role::CheckBox, "Scroll");
    let portraits = node_labeled(&nodes, Role::CheckBox, "Portraits");
    assert!(
        portraits.bounds().expect("bounds").x1 <= pane_right,
        "Portraits ends inside the pane's right edge ({:?})",
        portraits.bounds()
    );
    // The bar's tail order: the formations' Copy/swap, then Scroll, then
    // Portraits.
    let (copy_swap, scroll_b, portraits_b) = (
        formation_copy_swap(&nodes).bounds().expect("bounds"),
        scroll.bounds().expect("bounds"),
        portraits.bounds().expect("bounds"),
    );
    assert!(
        copy_swap.x1 <= scroll_b.x0 && scroll_b.x1 <= portraits_b.x0,
        "Copy/swap, Scroll, Portraits left to right ({copy_swap:?} {scroll_b:?} {portraits_b:?})"
    );
    for (checkbox, hover) in [
        (
            scroll,
            "Scroll long names on the pitch, as the game does. \
             Off, they stand still, cut short.",
        ),
        (
            portraits,
            "Show the players' portraits on the pitch. Off, the formation's shape is \
             easier to see.",
        ),
    ] {
        assert_eq!(
            tooltip_containing(&mut window, &mut view, centre(checkbox), hover).as_deref(),
            Some(hover),
            "the checkbox's hover"
        );
    }

    // The bars are the draft's `.tacbar`, 23 points tall above row 2
    // (the preset selector's 3-point margins round its 17), their widgets
    // centred in it, and row 2's cells start ROW_GAP (8) below the bar
    // (the Formation settings box's top), 11 below the 17-point choices'
    // bottom.
    let bar = 23.0;
    let row2_top = f64::from(box_at(&rects, settings_left, 1.0).min.y);
    let preset = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("Preset"))
        .expect("the preset bar's label");
    for widget in [preset, two, kick_off, scroll, portraits] {
        assert!(
            (centre_y(widget) - (row2_top - 8.0 - bar / 2.0)).abs() <= 0.5,
            "a bar's widget centred in the bar above row 2 ({:?}, row 2 at {row2_top})",
            widget.bounds()
        );
    }
    let bars_bottom = two.bounds().expect("bounds").y1;
    assert!(
        (row2_top - (bars_bottom + 11.0)).abs() <= 0.5,
        "row 2 starts 11 below the bars' choices ({row2_top} vs the choices' bottom {bars_bottom})"
    );

    // Row 3's tops 8 under row 2's bottom: row 2's bottom is the deepest
    // of the settings box, the pitch's and the assignments'.
    let settings_box = box_at(&rects, settings_left, 1.0);
    let pitch_box = box_at(&rects, pitch_left, 1.0);
    let row2_bottom = f64::from(settings_box.max.y.max(pitch_box.max.y).max(assigns.max.y));
    let row3_top = row2_bottom + 8.0;
    // The two lists over columns 2-3, halves less the 8-point gap.
    let span = pane_right - pitch_left;
    let half = (span - 8.0) / 2.0;
    let mut lists: Vec<egui::Rect> = rects
        .iter()
        .copied()
        .filter(|rect| (f64::from(rect.min.y) - row3_top).abs() <= 1.0)
        .collect();
    lists.sort_by(|a, b| a.min.x.total_cmp(&b.min.x));
    assert_eq!(
        lists.len(),
        3,
        "the stack's and the two lists' boxes in row 3 ({lists:?})"
    );
    let eleven = lists[1];
    let bench = lists[2];
    assert!(
        (f64::from(eleven.min.x) - pitch_left).abs() <= 1.0,
        "the eleven's left at column 2 ({eleven:?})"
    );
    assert!(
        (f64::from(eleven.width()) - half).abs() <= 1.0,
        "the eleven half of the span less 8 ({eleven:?}, half {half})"
    );
    assert!(
        (f64::from(bench.min.x) - (pitch_left + half + 8.0)).abs() <= 1.0,
        "the bench's left a half and a gap later ({bench:?})"
    );
    assert!(
        (f64::from(bench.max.x) - pane_right).abs() <= 1.0,
        "the bench's right at the pane's ({bench:?})"
    );

    // No "Starting eleven" or "Bench" headings (the lists' labels are
    // gone): the labels are nowhere in the tree.
    for heading in ["Starting eleven", "Bench"] {
        assert!(
            !nodes
                .iter()
                .any(|node| node.role() == Role::Label && node.value() == Some(heading)),
            "no {heading:?} heading"
        );
    }
}

// The grid's second row, the draft's `.tacgrid` stretching its cells:
// the Formation settings' and Player assignments' frames are exactly as
// tall as the pitch with its border — tops and bottoms level at the 1280
// x 780 default pane.
#[test]
fn the_two_panels_frames_are_level_with_the_pitchs() {
    let path = fixture(PesVersion::Pes21, "tactics_panel_frames");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let rects = stroked_rects(&window, &shapes, 60.0);
    let settings_left = label_bounds(&nodes, "Formation settings").x0 - 7.0;
    let pitch_left = settings_left + 422.0 + 8.0;
    // The assignments' column starts 8 past the pitch's 322-point track,
    // which holds the canvas and its border.
    let assigns_left = pitch_left + 322.0 + 8.0;
    let settings = box_at(&rects, settings_left, 1.0);
    let pitch_box = box_at(&rects, pitch_left, 1.0);
    let assigns = box_at(&rects, assigns_left, 1.0);
    for (name, frame) in [
        ("Formation settings", settings),
        ("Player assignments", assigns),
    ] {
        assert!(
            (f64::from(frame.min.y) - f64::from(pitch_box.min.y)).abs() <= 0.5,
            "{name}'s top level with the pitch's ({frame:?} vs {pitch_box:?})"
        );
        assert!(
            (f64::from(frame.max.y) - f64::from(pitch_box.max.y)).abs() <= 0.5,
            "{name}'s bottom level with the pitch's ({frame:?} vs {pitch_box:?})"
        );
    }
}

// The grid's third row, the draft's `#tac-auto { flex: 1 }` and
// `.tacauto`'s `align-content: center`: at the 1280 x 780 default pane
// the Automatic settings' frame reaches the lineup lists' bottom, its
// two rows centred in it.
#[test]
fn the_automatic_settings_frame_reaches_the_lists_bottom() {
    let path = fixture(PesVersion::Pes21, "tactics_auto_frame");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let rects = stroked_rects(&window, &shapes, 60.0);
    let settings_left = label_bounds(&nodes, "Formation settings").x0 - 7.0;
    // Column 1's three boxes, top to bottom: Formation settings,
    // Advanced instructions, Automatic settings.
    let panels: Vec<egui::Rect> = rects
        .iter()
        .copied()
        .filter(|rect| (f64::from(rect.min.x) - settings_left).abs() < 1.0)
        .collect();
    assert_eq!(panels.len(), 3, "the settings column's boxes");
    let automatic = panels[2];
    // The lists' boxes share row 3's top — the first box right of the
    // settings column whose top is below the pitch's is theirs (the
    // stack's Advanced instructions is at settings_left).
    let pitch_left = settings_left + 422.0 + 8.0;
    let pitch_box = box_at(&rects, pitch_left, 1.0);
    let row3_top = f64::from(pitch_box.max.y) + 8.0;
    let lists_bottom = rects
        .iter()
        .filter(|rect| {
            f64::from(rect.min.x) > settings_left + 1.0
                && (f64::from(rect.min.y) - row3_top).abs() <= 1.0
        })
        .map(|rect| rect.max.y)
        .reduce(f32::max)
        .expect("the lists' boxes in row 3");
    assert!(
        (f64::from(automatic.max.y) - f64::from(lists_bottom)).abs() <= 0.5,
        "the frame's bottom is the lists' ({automatic:?}, lists' bottom {lists_bottom})"
    );

    // The rows centred in `.tacauto`, the region under the heading:
    // the four controls' vertical centre is the centre of the space
    // between the heading's bottom (plus its 3-point gap) and the
    // frame's bottom inner edge (the 7-point margin and stroke).
    let heading_bottom = label_bounds(&nodes, "Automatic settings").y1 + 3.0;
    let region_bottom = f64::from(automatic.max.y) - 7.0;
    let controls = [
        right_of_label(&nodes, "Substitution", Role::ComboBox)
            .into_iter()
            .next()
            .expect("the Substitution combo"),
        node_labeled(&nodes, Role::CheckBox, "Preset change"),
        node_labeled(&nodes, Role::CheckBox, "Offside trap"),
        node_labeled(&nodes, Role::CheckBox, "Attack/defence levels"),
    ];
    let centre = controls
        .iter()
        .map(|node| {
            let bounds = node.bounds().expect("control bounds");
            (bounds.y0 + bounds.y1) / 2.0
        })
        .sum::<f64>()
        / controls.len() as f64;
    let region_centre = (heading_bottom + region_bottom) / 2.0;
    assert!(
        (centre - region_centre).abs() <= 1.0,
        "the rows centred under the heading ({centre} vs {region_centre})"
    );
}

// At the 1280 x 780 default window the Gameplan view needs no scroll: the
// fields' row stands 24 tall as the draft's does (the name row's own
// margins and the id cells' padding), so the rows and the grid take the
// draft's offsets under the title's line and the detail's content ends
// inside the pane, the lineup lists' bottom stroke inside the scroll
// area's clip.
#[test]
fn the_team_view_fits_the_pane_at_the_drafts_offsets() {
    let path = fixture(PesVersion::Pes21, "gameplan_pane_fit");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The separator under the title's row: the first stroke line below
    // the toggle that spans the pane (a short inner line is not it).
    let stroke = window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let toggle = node_labeled(&nodes, Role::Button, "Gameplan")
        .bounds()
        .expect("the Gameplan button");
    let line = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::LineSegment { points, stroke: s }
                if *s == stroke
                    && points[0].y == points[1].y
                    && f64::from(points[0].y) > toggle.y1
                    && f64::from(points[0].x.min(points[1].x)) < toggle.x0
                    && f64::from(points[0].x.max(points[1].x))
                        > f64::from(DEFAULT_PANE.x) - 100.0 =>
            {
                Some(f64::from(points[0].y))
            }
            _ => None,
        })
        .reduce(f64::min)
        .expect("the title's separator line");

    // The Name box's top, the Preset buttons' top and the Formation
    // settings' frame top at the draft's offsets under the line.
    let name = right_of_label(&nodes, "Name", Role::TextInput)
        .first()
        .and_then(|node| node.bounds())
        .expect("the Name box");
    let preset = right_of_label(&nodes, "Preset", Role::Button)
        .first()
        .and_then(|node| node.bounds())
        .expect("a Preset button");
    let settings_left = label_bounds(&nodes, "Formation settings").x0 - 7.0;
    let settings = box_at(&stroked_rects(&window, &shapes, 60.0), settings_left, 1.0);
    for (what, top, draft) in [
        ("the Name box", name.y0, 10.5),
        ("the Preset buttons", preset.y0, 42.5),
        ("Formation settings' frame", f64::from(settings.min.y), 70.5),
    ] {
        assert!(
            (top - line - draft).abs() <= 1.0,
            "{what} stands {} under the title's line, the draft's {draft}",
            top - line
        );
    }

    // The editor's blocks at the draft's offsets and sizes under the
    // line's top edge (the draft at 1280 x 780): the pitch's group 71
    // under it and 386 tall as every row-2 group's; the settings column's
    // panels under it, Advanced instructions 465 under the line's top and
    // 134 tall, Automatic settings 84 tall and 8 under the first; the
    // two lineup lists 226 tall beside them, so the screen's lowest edge
    // is the pane's bottom.
    let sep_top = line - f64::from(stroke.width) / 2.0;
    let rects = stroked_rects(&window, &shapes, 60.0);
    let pitch_left = settings_left + 422.0 + 8.0;
    let pitch = box_at(&rects, pitch_left, 1.0);
    let column1: Vec<egui::Rect> = rects
        .iter()
        .copied()
        .filter(|rect| (f64::from(rect.min.x) - settings_left).abs() <= 1.0)
        .collect();
    let advanced = *column1
        .iter()
        .find(|rect| (f64::from(rect.min.y) - sep_top - 465.0).abs() <= 4.0)
        .expect("the Advanced instructions box");
    let automatic = *column1
        .iter()
        .find(|rect| rect.min.y > advanced.max.y)
        .expect("the Automatic settings box");
    for (what, rect, draft_top, draft_height) in [
        ("the pitch's group", pitch, 71.0, 386.0),
        ("Advanced instructions", advanced, 465.0, 134.0),
        ("Automatic settings", automatic, 607.0, 84.0),
    ] {
        let (top, height) = (f64::from(rect.min.y) - sep_top, f64::from(rect.height()));
        assert!(
            (top - draft_top).abs() <= 0.5 && (height - draft_height).abs() <= 0.5,
            "{what}: top {top}, height {height} against the draft's {draft_top}, {draft_height}"
        );
    }
    assert!(
        (f64::from(automatic.min.y - advanced.max.y) - 8.0).abs() <= 0.5,
        "the second row's panels 8 apart ({advanced:?} then {automatic:?})"
    );
    for (rect, name) in lineup_boxes(&window, &nodes, &shapes)
        .iter()
        .zip(["the starting eleven", "the bench"])
    {
        let (top, height) = (
            f64::from(rect.0.min.y) - sep_top,
            f64::from(rect.0.height()),
        );
        assert!(
            (top - 465.0).abs() <= 0.5 && (height - 226.0).abs() <= 0.5,
            "{name}: top {top}, height {height} against the draft's 465, 226"
        );
    }

    // The lists' frames end inside the pane (its bottom PANE_BOTTOM_MARGIN
    // over the status bar), their bottom stroke inside the scroll area's
    // clip: the draft's `.detail` has no bottom padding.
    let pane_bottom = f64::from(DEFAULT_PANE.y - PANE_BOTTOM_MARGIN);
    for (rect, clip) in lineup_boxes(&window, &nodes, &shapes) {
        assert!(
            rect.max.y <= clip.max.y + 0.5,
            "a list's frame's bottom inside the scroll's clip ({:?} vs {clip:?})",
            rect.max.y
        );
        assert!(
            f64::from(rect.max.y) <= pane_bottom + 0.5,
            "a list's frame ends at {:?}, the pane's bottom is {pane_bottom}",
            rect.max.y
        );
    }
}

/// The lineup lists' boxes on a frame, left to right, each with the clip
/// it was painted inside (the scroll area's): the stroked rects right of
/// the settings column filled in the extreme background and taller than
/// the dock's well.
fn lineup_boxes(
    window: &Headless,
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
) -> Vec<(egui::Rect, egui::Rect)> {
    let extreme = window
        .ctx
        .style_of(window.ctx.theme())
        .visuals
        .extreme_bg_color;
    let settings_right = label_bounds(nodes, "Formation settings").x0 - 7.0 + 422.0;
    let mut boxes: Vec<(egui::Rect, egui::Rect)> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if shape.fill == extreme
                    && !shape.stroke.is_empty()
                    && shape.rect.height() >= 200.0
                    && f64::from(shape.rect.min.x) > settings_right =>
            {
                Some((shape.rect, clipped.clip_rect))
            }
            _ => None,
        })
        .collect();
    boxes.sort_by(|a, b| a.0.min.x.total_cmp(&b.0.min.x));
    boxes
}

// The Live AATF dock takes height from the detail, not from the lineup
// lists: at the default pane, team 701's starting eleven and bench are
// drawn at one size and place with the dock open as with it closed (the
// detail scrolls instead, as for any view taller than its pane).
#[test]
fn the_live_aatf_dock_leaves_the_lineup_lists_their_size() {
    let path = fixture(PesVersion::Pes21, "tactics_lists_dock");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    // Three frames: the scroll's claimed content size lands a frame late.
    for _ in 0..2 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let closed = lineup_boxes(&window, &nodes, &shapes);
    assert_eq!(closed.len(), 2, "premise: the two lists ({closed:?})");

    view.live_aatf = true;
    live_checked(&mut window, &mut view, &[701]);
    for _ in 0..2 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        nodes.iter().any(|node| node.value() == Some("Live AATF")),
        "premise: the dock is drawn"
    );
    let open = lineup_boxes(&window, &nodes, &shapes);
    assert_eq!(
        open.iter().map(|(rect, _)| *rect).collect::<Vec<_>>(),
        closed.iter().map(|(rect, _)| *rect).collect::<Vec<_>>(),
        "the lists with the dock open as with it closed"
    );
}

// The editor's blocks stand where the draft's do (the draft at 1280 x 780,
// PES 21 save, team 701), each box's top measured from the Tactics' first
// control (the Fluid formation checkbox) and its height: the bars 23 tall
// (the preset selector's 3-point margins), Advanced instructions' header
// row a line of text, the stack's two panels 8 apart and the lists padded
// 4 inside their borders, so the whole editor is the draft's height.
#[test]
fn the_tactics_blocks_stand_where_the_drafts_do_from_the_first_control() {
    let path = fixture(PesVersion::Pes21, "tactics_blocks");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let first = node_labeled(&nodes, Role::CheckBox, "Fluid formation")
        .bounds()
        .expect("bounds")
        .y0;
    let rects = stroked_rects(&window, &shapes, 60.0);
    let settings_left = label_bounds(&nodes, "Formation settings").x0 - 7.0;
    let pitch_left = settings_left + 422.0 + 8.0;
    // The assignments' column starts 8 past the pitch's 322-point track,
    // which holds the canvas and its border.
    let assigns_left = pitch_left + 322.0 + 8.0;
    let column = |left: f64| -> Vec<egui::Rect> {
        rects
            .iter()
            .copied()
            .filter(|rect| (f64::from(rect.min.x) - left).abs() <= 1.0)
            .collect()
    };
    let settings = column(settings_left);
    assert_eq!(
        settings.len(),
        3,
        "the settings column's boxes ({settings:?})"
    );
    let middle = column(pitch_left);
    assert_eq!(
        middle.len(),
        2,
        "the pitch's border and the eleven's box ({middle:?})"
    );
    let row3_top = middle[1].min.y;
    let bench = rects
        .iter()
        .copied()
        .find(|rect| rect.min.y == row3_top && f64::from(rect.min.x) > pitch_left + 1.0)
        .expect("the bench's box");
    let assigns = box_at(&rects, assigns_left, 1.0);
    let blocks = [
        ("Formation settings", settings[0], 28.5, 386.0),
        ("the pitch", middle[0], 28.5, 386.0),
        ("Player assignments", assigns, 28.5, 386.0),
        ("Advanced instructions", settings[1], 422.5, 134.0),
        ("Automatic settings", settings[2], 564.5, 84.0),
        ("the starting eleven", middle[1], 422.5, 226.0),
        ("the bench", bench, 422.5, 226.0),
    ];
    // Every block's misfit at once, so a failure shows the whole table.
    let mut misfits = Vec::new();
    for (block, rect, draft_top, draft_height) in blocks {
        let top = f64::from(rect.min.y) - first;
        let height = f64::from(rect.height());
        if (top - draft_top).abs() > 1.0 {
            misfits.push(format!(
                "the top of {block} stands {draft_top} under the first control, got {top}"
            ));
        }
        if (height - draft_height).abs() > 1.0 {
            misfits.push(format!("{block} is {draft_height} tall, got {height}"));
        }
    }
    assert!(misfits.is_empty(), "{}", misfits.join("\n"));
}

// The bars' items stand where the draft's do (the draft at 1280 x 780,
// PES 21 save, team 701), x in the client less the 56-point rail the pane
// starts after: the preset and formation choices padded 5 across and 2
// apart (the draft's `.sel`s in a `gap: 2px` row), the bars' other items 8
// apart, and the assignments' column 8 past the pitch's 322-point track,
// which holds the canvas and its border.
#[test]
fn the_tactics_bars_items_stand_where_the_drafts_do() {
    let path = fixture(PesVersion::Pes21, "tactics_bar_items");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let rail = 1280.0 - f64::from(DEFAULT_PANE.x);
    let items: [(&str, accesskit::Rect, f64, Option<f64>); 11] = [
        ("1", button_bounds(&nodes, "1"), 362.48, Some(17.13)),
        ("2", button_bounds(&nodes, "2"), 381.61, Some(17.13)),
        ("3", button_bounds(&nodes, "3"), 400.73, Some(17.13)),
        (
            "Fluid formation",
            check_bounds(&nodes, "Fluid formation"),
            425.86,
            None,
        ),
        (
            "Kick-off",
            button_bounds(&nodes, "Kick-off"),
            755.0,
            Some(52.92),
        ),
        (
            "In-possession",
            button_bounds(&nodes, "In-possession"),
            809.92,
            Some(88.5),
        ),
        (
            "Out-of-possession",
            button_bounds(&nodes, "Out-of-possession"),
            900.42,
            Some(113.77),
        ),
        (
            "the formations' Copy/swap",
            formation_copy_swap(&nodes).bounds().expect("bounds"),
            1022.19,
            None,
        ),
        ("Scroll", check_bounds(&nodes, "Scroll"), 1115.55, None),
        (
            "Portraits",
            check_bounds(&nodes, "Portraits"),
            1173.31,
            None,
        ),
        (
            "Player assignments",
            label_bounds(&nodes, "Player assignments"),
            1092.0,
            None,
        ),
    ];
    // Every item's misfit at once, so a failure shows the whole table.
    let mut misfits = Vec::new();
    for (item, bounds, draft_x, draft_width) in items {
        let x = bounds.x0 + rail;
        if (x - draft_x).abs() > 1.0 {
            misfits.push(format!("{item} stands at {draft_x}, got {x}"));
        }
        let width = bounds.x1 - bounds.x0;
        if let Some(draft_width) = draft_width
            && (width - draft_width).abs() > 1.0
        {
            misfits.push(format!("{item} is {draft_width} wide, got {width}"));
        }
    }
    assert!(misfits.is_empty(), "{}", misfits.join("\n"));
}

/// The bounds of the Button node labelled `label`.
fn button_bounds(nodes: &[accesskit::Node], label: &str) -> accesskit::Rect {
    node_labeled(nodes, Role::Button, label)
        .bounds()
        .expect("bounds")
}

/// The bounds of the CheckBox node labelled `label`.
fn check_bounds(nodes: &[accesskit::Node], label: &str) -> accesskit::Rect {
    node_labeled(nodes, Role::CheckBox, label)
        .bounds()
        .expect("bounds")
}

// The draft's `.rate` toggles write their field, one undo entry: a
// click on Defensive style's "All-out Def." stores the flag.
#[test]
fn a_style_toggle_click_is_one_undo_entry() {
    let path = fixture(PesVersion::Pes21, "tactics_toggle_undo");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    open_team_view(&mut window, &mut view, 701);
    let before = team_entry(&view, 701).tactics.presets[0]
        .style
        .defensive_style;

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let choice = node_labeled(&nodes, Role::Button, "All-out Def.");
    click(&mut window, choice, &mut view);
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0]
            .style
            .defensive_style,
        !before,
        "the click wrote the field"
    );
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "the click was one undo entry"
    );
}

// The settings column is as narrow as the widest toggle choice allows:
// the Defensive style's "Frontline Press." (the draft's `STYLE_SHORT`),
// laid out in the theme's button font with the draft's choice padding of
// 5 a side ("97 points with its padding"), fits the width one choice gets
// at `SETTINGS_WIDTH` — the width `tactics::show` gives the drawn button.
#[test]
fn frontline_press_fits_its_choice_at_the_settings_width() {
    let path = fixture(PesVersion::Pes21, "tactics_frontline_fits");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let choice = choice_below(&nodes, "Defensive styles", "Frontline Press.");
    let bounds = choice.bounds().expect("the choice's bounds");
    let choice_width = bounds.x1 - bounds.x0;
    let style = window.ctx.global_style();
    let font = egui::TextStyle::Button.resolve(&style);
    let text = window.ctx.fonts_mut(|fonts| {
        f64::from(
            fonts
                .layout_no_wrap("Frontline Press.".to_owned(), font, egui::Color32::WHITE)
                .size()
                .x,
        )
    });
    let padded = text + 2.0 * 5.0;
    assert!(
        padded <= choice_width + 0.5,
        "Frontline Press. and its padding fit a choice's width ({padded} vs {choice_width})"
    );
}

// The draft's `.rate.tri` toggles write their field, one undo entry:
// a click on Auto attack level's "Many" stores 3.
#[test]
fn a_numbers_choice_click_is_one_undo_entry() {
    let path = fixture(PesVersion::Pes21, "tactics_tri_undo");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let tactics = &mut file.team_mut(701).unwrap().tactics;
    tactics.presets[0].sliders.numbers_in_attack = 1;
    // On PES 21 the toggle is live only while Attack/defence levels is on
    // (and under the default ruleset, which allows illegal formations).
    tactics.auto.attack_defence_levels = Some(true);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    open_team_view(&mut window, &mut view, 701);

    // "Auto attack level"'s "Many" is the choice under its label.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let many = choice_below(&nodes, "Auto attack level", "Many");
    click(&mut window, many, &mut view);
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0]
            .sliders
            .numbers_in_attack,
        3,
        "Many stored"
    );
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "the click was one undo entry"
    );
}

/// One locked-numbers leg of the numbers test below: under `draw` (the
/// window's `show`, or `tactics::show` alone for a leg no `show` frame
/// can draw) both toggles' three choices are disabled with the stored
/// one marked, and a click on Many and a wheel step over it write
/// nothing.
fn numbers_locked(
    window: &mut Headless,
    view: &mut SaveView,
    team_id: u32,
    draw: impl Fn(&mut egui::Ui, &mut SaveView),
) {
    let frame = |window: &mut Headless, view: &mut SaveView, events: Vec<egui::Event>| {
        window.frame(events, |ui| draw(ui, view))
    };
    let (_, nodes, _) = frame(window, view, Vec::new());
    for (label, index, picked) in [
        ("Auto attack level", 1usize, "Medium"),
        ("Auto defence level", 0usize, "Few"),
    ] {
        let choices = widgets_below(&nodes, label, Role::Button);
        assert_eq!(choices.len(), 3, "{label}: the three choices");
        for choice in &choices {
            assert!(choice.is_disabled(), "{label}: the choice is locked");
        }
        assert_eq!(
            choices[index].label(),
            Some(picked),
            "premise: {label}'s stored choice is {picked}"
        );
        assert_eq!(
            choices[index].toggled(),
            Some(accesskit::Toggled::True),
            "{label}: the stored choice still marked"
        );
    }
    let before = team_entry(view, team_id).tactics;
    let many = centre(choice_below(&nodes, "Auto attack level", "Many"));
    frame(window, view, pointer_at(many, true));
    frame(window, view, pointer_at(many, false));
    assert_eq!(
        team_entry(view, team_id).tactics,
        before,
        "a click on Many writes nothing"
    );
    frame(
        window,
        view,
        vec![
            egui::Event::PointerMoved(many),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Line,
                delta: egui::vec2(0.0, 1.0),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Wheel,
                modifiers: egui::Modifiers::default(),
            },
        ],
    );
    assert_eq!(
        team_entry(view, team_id).tactics,
        before,
        "a wheel step over it writes nothing"
    );
}

/// `version`'s fixture save under `test`'s scratch folder, team 701's
/// preset 1 storing Medium in attack and Few in defence and its
/// Attack/defence levels flag set to `levels` (`None` on a version that
/// stores none).
fn numbers_save(version: PesVersion, test: &str, levels: Option<bool>) -> PathBuf {
    let path = fixture(version, test);
    let mut file = EditFile::from_bytes(&fixture_save(version)).unwrap();
    let tactics = &mut file.team_mut(701).unwrap().tactics;
    assert_eq!(
        tactics.auto.attack_defence_levels.is_some(),
        levels.is_some(),
        "premise: {version:?} stores Attack/defence levels or not"
    );
    tactics.presets[0].sliders.numbers_in_attack = 2;
    tactics.presets[0].sliders.numbers_in_defence = 1;
    tactics.auto.attack_defence_levels = levels;
    file.save(&path).unwrap();
    path
}

/// The hover over Auto attack level's Many holding `needle`.
fn auto_attack_tooltip(window: &mut Headless, view: &mut SaveView, needle: &str) -> Option<String> {
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let many = centre(choice_below(&nodes, "Auto attack level", "Many"));
    tooltip_containing(window, view, many, needle)
}

// SE-GUI-71
#[test]
fn the_numbers_are_disabled_from_pes17_unless_the_ruleset_and_the_levels_allow_them() {
    const STOCK: &str = "Not editable in the game from PES 2017 on";
    const LEVELS_OFF: &str = "Used only while Attack/defence levels is on, in Automatic settings";
    let mut window = Headless::sized(1600.0, 1400.0);
    let draw = |ui: &mut egui::Ui, view: &mut SaveView| show(ui, view, &|| Vec::new());

    // The PES 17 save under /vg/ League 27, which does not allow illegal
    // formations, with Attack/defence levels off: the two numbers go by
    // their PES 2017 names, locked.
    let path = numbers_save(PesVersion::Pes17, "tactics_numbers_17", Some(false));
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vgl27".to_owned();
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| draw(ui, &mut view));
    for old in ["Numbers in attack", "Numbers in defence"] {
        assert!(
            !nodes.iter().any(|node| node.value() == Some(old)),
            "PES 17 shows no {old:?}"
        );
    }
    numbers_locked(&mut window, &mut view, 701, draw);
    assert_eq!(
        auto_attack_tooltip(&mut window, &mut view, STOCK),
        Some(STOCK.to_owned()),
        "the stock game's hover"
    );

    // The same with no ruleset active: the window resolves one on its
    // first frame, so this leg draws the editor alone with `rules` unset.
    view.rules = None;
    numbers_locked(&mut window, &mut view, 701, |ui, view| {
        crate::view::tactics::show(ui, view)
    });

    // Under DBC7, which allows illegal formations, they stay locked while
    // Attack/defence levels is off.
    view.aatf_ruleset = "dbc7".to_owned();
    numbers_locked(&mut window, &mut view, 701, draw);
    assert_eq!(
        auto_attack_tooltip(&mut window, &mut view, LEVELS_OFF),
        Some(LEVELS_OFF.to_owned()),
        "the hover while Attack/defence levels is off"
    );

    // Attack/defence levels switched on through its checkbox.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| draw(ui, &mut view));
    click(
        &mut window,
        node_labeled(&nodes, Role::CheckBox, "Attack/defence levels"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.auto.attack_defence_levels,
        Some(true),
        "premise: the checkbox switched Attack/defence levels on"
    );

    // /vg/ League 27 still locks them with the flag on.
    view.aatf_ruleset = "vgl27".to_owned();
    numbers_locked(&mut window, &mut view, 701, draw);
    assert_eq!(
        auto_attack_tooltip(&mut window, &mut view, STOCK),
        Some(STOCK.to_owned()),
        "the stock game's hover, whatever the flag"
    );

    // Under DBC7 with the flag on a click on Many of Auto attack level
    // stores 3, and the unsaved changes list names it so.
    view.aatf_ruleset = "dbc7".to_owned();
    let (_, nodes, _) = window.frame(Vec::new(), |ui| draw(ui, &mut view));
    click(
        &mut window,
        choice_below(&nodes, "Auto attack level", "Many"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0]
            .sliders
            .numbers_in_attack,
        3,
        "Many stored under DBC7"
    );
    let rows = crate::view::prompt::rows(view.session.as_ref().unwrap()).unwrap();
    assert!(
        rows.iter()
            .any(|row| row.cells.term.label == "Preset 1 · Auto attack level"),
        "the unsaved changes list names Auto attack level"
    );

    // The same lock on a PES 21 save under /vg/ League 27.
    let path = numbers_save(PesVersion::Pes21, "tactics_numbers_21", Some(true));
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vgl27".to_owned();
    open_team_view(&mut window, &mut view, 701);
    numbers_locked(&mut window, &mut view, 701, draw);

    // On a PES 16 save under /vg/ League 27, whose game plan still shows
    // the two numbers, they keep their names, the choices are enabled and
    // a click on Many of Numbers in attack stores 3.
    let path = numbers_save(PesVersion::Pes16, "tactics_numbers_16", None);
    let mut view = SaveView::new();
    view.open(&path);
    view.aatf_ruleset = "vgl27".to_owned();
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| draw(ui, &mut view));
    let attack = widgets_below(&nodes, "Numbers in attack", Role::Button);
    let defence = widgets_below(&nodes, "Numbers in defence", Role::Button);
    for choice in attack.iter().chain(defence.iter()) {
        assert!(!choice.is_disabled(), "PES 16: the choices are enabled");
    }
    click(
        &mut window,
        choice_below(&nodes, "Numbers in attack", "Many"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0]
            .sliders
            .numbers_in_attack,
        3,
        "Many stored on PES 16"
    );
}

// The Substitution combo's pick writes the stored byte — Flexible stores
// 2 — as one undo entry.
#[test]
fn a_substitution_pick_is_one_undo_entry() {
    let path = fixture(PesVersion::Pes21, "tactics_subs_undo");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.team_mut(701).unwrap().tactics.auto.substitution = Some(0);
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    open_team_view(&mut window, &mut view, 701);

    // The combo right of the Substitution label, opened by an
    // AccessKit click; its items join the tree the frame after.
    let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combo = node_id_right_of(&ids, "Substitution", Role::ComboBox);
    action_click(&mut window, &mut view, combo);
    let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combo_bounds = ids
        .iter()
        .find(|(id, _)| *id == combo)
        .and_then(|(_, node)| node.bounds())
        .expect("the combo's bounds");
    // The popup's "Flexible", below the combo — Positioning's own
    // "Flexible" choice is up in Formation settings.
    let flexible = ids
        .iter()
        .find(|(_, node)| {
            node.role() == Role::Button
                && node.label() == Some("Flexible")
                && node.bounds().is_some_and(|b| b.y0 > combo_bounds.y0)
        })
        .map(|(id, _)| *id)
        .expect("the popup's Flexible item");
    action_click(&mut window, &mut view, flexible);
    assert_eq!(
        team_entry(&view, 701).tactics.auto.substitution,
        Some(2),
        "Flexible stored as 2"
    );
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "the pick was one undo entry"
    );
}

// Click-to-assign on the fixtures' real team: each taker and the captain
// show their holder's name on a chip under the label, "Join the attack"
// shows its members' names or "Unassigned", and a join chip's click arms
// the one mode, all three chips selected, in which a pitch click adds a
// starter; an armed click disarms.
#[test]
fn the_assignments_rows_name_holders_and_arm_join() {
    let path = fixture(PesVersion::Pes17, "assignments_rows_734");
    // Two join members and a non-identity eleven (an arm writing the
    // index for the slot would look right on a [0, 1, ...] eleven).
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    {
        let tactics = &mut file.team_mut(734).unwrap().tactics;
        tactics.starting_eleven.swap(4, 9);
        tactics.players_to_join_attack = [
            tactics.starting_eleven[3],
            tactics.starting_eleven[5],
            u8::MAX,
        ];
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    // Team 734's own team view (its row is below the list's fold).
    view.selected = Some(Selection::Team(734));
    let name_of = |view: &SaveView, slot: u8| {
        let team = team_entry(view, 734);
        let player_id = team.roster[usize::from(slot)].player_id;
        display_name(
            &view
                .session
                .as_ref()
                .unwrap()
                .file()
                .player(player_id)
                .unwrap()
                .name,
        )
    };

    // The captain's chip reads his name; the join list's chips read
    // the two names and one "Unassigned".
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let captain = team_entry(&view, 734).tactics.set_pieces.captain;
    assert_ne!(captain, u8::MAX, "premise: a captain is assigned");
    let captain_chip = chip(&nodes, "Captain");
    assert_eq!(
        captain_chip.label(),
        Some(name_of(&view, captain).as_str()),
        "the captain chip names the captain"
    );
    let starters = team_entry(&view, 734).tactics.starting_eleven;
    let expected: Vec<String> = [
        name_of(&view, starters[3]),
        name_of(&view, starters[5]),
        "Unassigned".to_owned(),
    ]
    .into_iter()
    .collect();
    let join_chips = chips_below(&nodes, "Join the attack");
    assert_eq!(join_chips.len(), 3, "three join chips");
    for (chip, expected) in join_chips.iter().zip(&expected) {
        assert_eq!(chip.label(), Some(expected.as_str()));
    }

    // Clicking the third join chip arms the one mode, all three
    // selected; a pitch click on a starter adds him; clicking it again
    // disarms.
    let third = join_chips[2];
    click(&mut window, third, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for chip in chips_below(&nodes, "Join the attack") {
        assert_eq!(
            chip.toggled(),
            Some(accesskit::Toggled::True),
            "all three chips show armed"
        );
    }
    let added = team_entry(&view, 734).tactics.starting_eleven[7];
    let canvas = canvas_of(&nodes);
    let at = marker_point(
        canvas,
        &team_entry(&view, 734).tactics.presets[0].formations[0].players,
        7,
    )
    .expect("a point on the marker a click can reach");
    click_at(&mut window, at, &mut view);
    assert_eq!(
        team_entry(&view, 734).tactics.players_to_join_attack[2],
        added,
        "the pitch click added him"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let third = chips_below(&nodes, "Join the attack")[2];
    click(&mut window, third, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for chip in chips_below(&nodes, "Join the attack") {
        assert_eq!(
            chip.toggled(),
            Some(accesskit::Toggled::False),
            "the armed click disarms all three"
        );
    }
}

// On the fixtures' real team, an instruction's target chip arms the same
// pitch pick as the roles' — click it, then a starter's marker writes
// his roster slot as the target, one undo entry, and the mode is off
// after. Under a target-less instruction the chip is disabled ("No
// target"), under a held Tight Marking it reads "An opponent".
#[test]
fn the_instruction_target_is_picked_on_the_pitch() {
    let path = fixture(PesVersion::Pes17, "instruction_target_734");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    {
        let encode = |inst| {
            pes_savefile::schema::instruction::encode(PesVersion::Pes17, inst)
                .expect("PES 17 stores it")
        };
        let tactics = &mut file.team_mut(734).unwrap().tactics;
        let defence = tactics.presets[0]
            .defence_instructions
            .as_mut()
            .expect("PES 17 stores instructions");
        // Defence 1 Counter Target, its pick unset; defence 2 a
        // target-less attacking one held (the combo keeps the wrong
        // side's stored value); attack 1 a held Tight Marking.
        defence[0].instruction = encode(Instruction::CounterTarget);
        defence[0].player = u8::MAX;
        defence[1].instruction = encode(Instruction::HugTheTouchline);
        let attack = tactics.presets[0]
            .attack_instructions
            .as_mut()
            .expect("instructions");
        attack[0].instruction = encode(Instruction::TightMarking);
        attack[0].player = 4;
        // A non-identity eleven: an arm writing the position index for
        // the roster slot would look right on a [0, 1, ...] eleven.
        tactics.starting_eleven.swap(4, 9);
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    // /vg/ League 27, which does not allow illegal formations: under it
    // defence 2's held attacking instruction is a wrong-side value the
    // combo keeps, not a listed choice.
    view.aatf_ruleset = "vgl27".to_owned();
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(734));

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let combos = instruction_combos(&nodes);
    // The disabled chips first: the target-less one reads "No target",
    // the held Tight Marking "An opponent".
    let no_target = chip_under(&nodes, combos[1][1]);
    assert!(no_target.is_disabled(), "the target-less chip is disabled");
    assert_eq!(no_target.label(), Some("No target"));
    let opponent = chip_under(&nodes, combos[0][0]);
    assert!(opponent.is_disabled(), "the Tight Marking chip is disabled");
    assert_eq!(opponent.label(), Some("An opponent"));

    // Defence 1's chip arms the pick: it toggles on, then a starter's
    // marker writes his roster slot, one undo entry, the chip back off.
    let chip = chip_under(&nodes, combos[0][1]);
    assert!(!chip.is_disabled(), "Counter Target's chip is enabled");
    click(&mut window, chip, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    assert_eq!(
        chip.toggled(),
        Some(accesskit::Toggled::True),
        "the armed chip is selected"
    );
    let index = 4;
    let starter = team_entry(&view, 734).tactics.starting_eleven[index];
    assert_ne!(
        starter, index as u8,
        "premise: the picked position's slot differs from its index"
    );
    let canvas = canvas_of(&nodes);
    let at = marker_point(
        canvas,
        &team_entry(&view, 734).tactics.presets[0].formations[0].players,
        index,
    )
    .expect("a point on the marker a click can reach");
    click_at(&mut window, at, &mut view);
    assert_eq!(
        team_entry(&view, 734).tactics.presets[0]
            .defence_instructions
            .as_ref()
            .expect("instructions")[0]
            .player,
        starter,
        "the clicked starter's roster slot is the target"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    assert_eq!(
        chip.toggled(),
        Some(accesskit::Toggled::False),
        "the write disarmed the mode"
    );
    assert_eq!(
        undo_entries(&mut window, &mut view),
        1,
        "the pick was one undo entry"
    );
}

// SE-GUI-112
#[test]
fn a_keeper_made_after_the_pick_reads_unassigned_and_refuses_the_pick() {
    let path = fixture(PesVersion::Pes21, "counter_target_keeper_701");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    {
        let encode = |inst| {
            pes_savefile::schema::instruction::encode(PesVersion::Pes21, inst)
                .expect("PES 21 stores it")
        };
        let preset = &mut file.team_mut(701).unwrap().tactics.presets[0];
        preset
            .attack_instructions
            .as_mut()
            .expect("PES 21 stores instructions")[0]
            .instruction = encode(Instruction::Defensive);
        preset.attack_instructions.as_mut().expect("instructions")[0].player = u8::MAX;
        preset.defence_instructions.as_mut().expect("instructions")[0].instruction =
            encode(Instruction::CounterTarget);
        preset.defence_instructions.as_mut().expect("instructions")[0].player = u8::MAX;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let defence_target = |view: &SaveView| {
        team_entry(view, 701).tactics.presets[0]
            .defence_instructions
            .as_ref()
            .expect("instructions")[0]
            .player
    };

    // Defence 1's chip arms the pick; a click on formation slot 5's
    // starter writes his roster slot as the target.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    click(&mut window, chip, &mut view);
    let canvas = canvas_of(&nodes);
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    let starter = team_entry(&view, 701).tactics.starting_eleven[5];
    let at = marker_point(canvas, &players, 5).expect("a point on the marker a click can reach");
    click_at(&mut window, at, &mut view);
    assert_eq!(
        defence_target(&view),
        starter,
        "the clicked starter is the target"
    );

    // He is made the keeper through his popover's Make GK.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    let at = marker_point(canvas, &players, 5).expect("a point on the marker a click can reach");
    click_at(&mut window, at, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Make GK"),
        &mut view,
    );
    assert_eq!(
        team_entry(&view, 701).tactics.starting_eleven[0],
        starter,
        "he sits in the keeper's slot now"
    );

    // The chip reads Unassigned; the byte keeps his roster slot.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    assert_eq!(chip.label(), Some("Unassigned"), "the keeper reads as none");
    assert_eq!(defence_target(&view), starter, "the file keeps its byte");

    // The pick armed again, the keeper's click leaves the byte and the
    // armed mode both.
    click(&mut window, chip, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    assert_eq!(chip.toggled(), Some(accesskit::Toggled::True), "armed");
    let canvas = canvas_of(&nodes);
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    let at = marker_point(canvas, &players, 0).expect("a point on the keeper's marker");
    click_at(&mut window, at, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    assert_eq!(
        chip.toggled(),
        Some(accesskit::Toggled::True),
        "still armed"
    );
    assert_eq!(
        defence_target(&view),
        starter,
        "the keeper's click wrote nothing"
    );

    // Defensive's pick takes a pitch player: disarm, arm Attack 1's
    // chip, and the keeper's click makes him its target.
    click(&mut window, chip, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][0]);
    click(&mut window, chip, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    let at = marker_point(canvas, &players, 0).expect("a point on the keeper's marker");
    assert_ne!(
        team_entry(&view, 701).tactics.presets[0]
            .attack_instructions
            .as_ref()
            .expect("instructions")[0]
            .player,
        starter,
        "Defensive's target is not him yet"
    );
    click_at(&mut window, at, &mut view);
    assert_eq!(
        team_entry(&view, 701).tactics.presets[0]
            .attack_instructions
            .as_ref()
            .expect("instructions")[0]
            .player,
        starter,
        "Defensive takes the keeper"
    );
}

/// Whether the assignments' chip under `label` is armed.
fn role_armed(window: &mut Headless, view: &mut SaveView, label: &str) -> bool {
    let nodes = draw(window, view);
    chip(&nodes, label).toggled() == Some(accesskit::Toggled::True)
}

/// A click on the pitch marker of slot `index` of the formation `team_id`
/// shows.
fn click_marker(window: &mut Headless, view: &mut SaveView, team_id: u32, index: usize) {
    let nodes = draw(window, view);
    let preset = &team_entry(view, team_id).tactics.presets[view.tactics.preset];
    let players = &preset.formations[view.tactics.formation].players;
    let at = marker_point(canvas_of(&nodes), players, index).expect("a point on the marker");
    click_at(window, at, view);
}

/// The PES 21 fixture open on team 701's Gameplan.
fn gameplan_701(test: &str) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    (view, window)
}

// The captain's chip clicked, then the pitch left: a marker clicked on
// another team's pitch, or on the same one once back from a player or
// from Squad, opens its popover and makes no captain.
// SE-GUI-120
#[test]
fn a_role_armed_on_a_pitch_that_was_left_takes_no_click() {
    type Leave = fn(&mut Headless, &mut SaveView);
    let cases: [(&str, u32, Leave); 3] = [
        ("team 718's row", 718, |window, view| {
            pick_team(window, view, "/f/");
            open_team_view(window, view, 718);
        }),
        ("a player's row and back", 701, |window, view| {
            let nodes = draw(window, view);
            let row = nodes.iter().find(|node| player_row(node));
            click(window, row.expect("a player's row"), view);
            assert!(
                matches!(view.selected, Some(Selection::Player(701, _))),
                "premise: a player of 701 is shown"
            );
            open_team_view(window, view, 701);
        }),
        ("Squad and back", 701, |window, view| {
            press_segment(window, view, "Squad");
            press_segment(window, view, "Gameplan");
        }),
    ];
    for (name, team_id, leave) in cases {
        let (mut view, mut window) = gameplan_701("tactics_role_left");
        let nodes = draw(&mut window, &mut view);
        click(&mut window, chip(&nodes, "Captain"), &mut view);
        assert!(
            role_armed(&mut window, &mut view, "Captain"),
            "premise: armed"
        );
        // The medals' reply lands only while the pitch is drawn.
        workers_replied(&mut window, &mut view);
        leave(&mut window, &mut view);

        let captain = team_entry(&view, team_id).tactics.set_pieces.captain;
        let index = team_entry(&view, team_id)
            .tactics
            .starting_eleven
            .iter()
            .position(|&slot| slot != captain)
            .expect("a starter who is not the captain");
        click_marker(&mut window, &mut view, team_id, index);
        assert!(
            view.tactics.popover_area().is_some(),
            "{name}: the click opens the popover"
        );
        assert!(!view.is_dirty(), "{name}: and changes no captain");
    }
}

// An instruction's target is of the preset it was armed on: with another
// one picked, a marker's click opens its popover and no target changes, and
// so with the instruction changed to Unassigned. A role is the team's, so it
// stays armed on another preset.
// SE-GUI-120
#[test]
fn a_target_ends_with_its_preset_and_a_role_does_not() {
    let path = fixture(PesVersion::Pes21, "tactics_target_preset");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let encoded =
        pes_savefile::schema::instruction::encode(PesVersion::Pes21, Instruction::CounterTarget)
            .expect("PES 21 stores it");
    // Both presets hold a Counter Target, so a click would write either's.
    for preset in &mut file.team_mut(701).unwrap().tactics.presets[..2] {
        let entry = &mut preset.defence_instructions.as_mut().unwrap()[0];
        (entry.instruction, entry.player) = (encoded, u8::MAX);
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let press_button = |window: &mut Headless, view: &mut SaveView, label: &str| {
        let nodes = draw(window, view);
        click(window, node_labeled(&nodes, Role::Button, label), view);
    };

    let nodes = draw(&mut window, &mut view);
    let target = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    click(&mut window, target, &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        chip_under(&nodes, instruction_combos(&nodes)[0][1]).toggled(),
        Some(accesskit::Toggled::True),
        "premise: armed"
    );
    press_button(&mut window, &mut view, "2");
    click_marker(&mut window, &mut view, 701, 5);
    assert!(view.tactics.popover_area().is_some(), "the popover opens");
    assert!(!view.is_dirty(), "and no target changes");

    // The same for the instruction changed to one that takes no player.
    press_button(&mut window, &mut view, "Close");
    let nodes = draw(&mut window, &mut view);
    let target = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    click(&mut window, target, &mut view);
    let mut team = team_entry(&view, 701);
    team.tactics.presets[1]
        .defence_instructions
        .as_mut()
        .unwrap()[0]
        .instruction = 0;
    view.session.as_mut().unwrap().edit_team(1, team.clone());
    draw(&mut window, &mut view);
    click_marker(&mut window, &mut view, 701, 5);
    assert!(view.tactics.popover_area().is_some(), "the popover opens");
    assert_eq!(team_entry(&view, 701), team, "and no target changes");

    press_button(&mut window, &mut view, "Close");
    let nodes = draw(&mut window, &mut view);
    click(&mut window, chip(&nodes, "Captain"), &mut view);
    press_button(&mut window, &mut view, "1");
    assert!(
        role_armed(&mut window, &mut view, "Captain"),
        "a role stays armed on another preset"
    );
}

// Join the attack stays armed while its pitch stands: through a Ctrl+Z,
// which takes back a wrong click, and under the unsaved-changes prompt.
// SE-GUI-120
#[test]
fn join_the_attack_stays_armed_through_an_undo_and_the_prompt() {
    let (mut view, mut window) = gameplan_701("tactics_join_undo");
    let nodes = draw(&mut window, &mut view);
    click(&mut window, chip(&nodes, "Join the attack"), &mut view);
    let joined = |view: &SaveView| team_entry(view, 701).tactics.players_to_join_attack;
    let before = joined(&view);
    assert!(before.contains(&u8::MAX), "premise: the list has room");
    click_marker(&mut window, &mut view, 701, 5);
    assert_ne!(joined(&view), before, "premise: the click changed the list");
    prompt::open(&mut view, Pending::Close);
    draw(&mut window, &mut view);
    assert!(view.prompt.take().is_some(), "premise: the prompt was up");
    assert!(role_armed(&mut window, &mut view, "Join the attack"));

    ctrl_z(&mut window, &mut view);
    assert_eq!(joined(&view), before, "the click is undone");
    assert!(role_armed(&mut window, &mut view, "Join the attack"));
}

// Escape closes a marker's popover, after the Position list open in it
// or the number half typed in its X, which each take the first one.
// SE-GUI-120
#[test]
fn escape_closes_the_slots_popover_last() {
    let (mut view, mut window) = gameplan_701("tactics_popover_escape");
    // An Escape: whether the popover is still open after it.
    let escape = |window: &mut Headless, view: &mut SaveView| {
        let press = key(egui::Key::Escape, egui::Modifiers::NONE, true);
        window.frame(vec![press], |ui| show(ui, view, &|| Vec::new()));
        view.tactics.popover_area().is_some()
    };
    click_marker(&mut window, &mut view, 701, 5);
    assert!(view.tactics.popover_area().is_some(), "premise: open");
    assert!(!escape(&mut window, &mut view), "Escape closes it");

    click_marker(&mut window, &mut view, 701, 5);
    let nodes = draw(&mut window, &mut view);
    let list = node_labeled(&nodes, Role::ComboBox, "Position");
    click(&mut window, list, &mut view);
    assert!(egui::Popup::is_any_open(&window.ctx), "premise: list open");
    assert!(escape(&mut window, &mut view), "the list's Escape");
    assert!(!egui::Popup::is_any_open(&window.ctx), "the list closed");
    assert!(!escape(&mut window, &mut view), "the next closes it");

    click_marker(&mut window, &mut view, 701, 5);
    let nodes = draw(&mut window, &mut view);
    let x = right_of_label(&nodes, "X", Role::SpinButton)[0];
    click(&mut window, x, &mut view);
    window.frame(vec![egui::Event::Text("9".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let typing = || window.ctx.memory(|memory| memory.focused()).is_some();
    assert!(typing(), "premise: a number half typed");
    assert!(escape(&mut window, &mut view), "the number's Escape");
    assert!(!escape(&mut window, &mut view), "the next closes it");
}

// A Defence combo's list follows the active ruleset: under DBC7,
// which allows illegal formations, it offers the whole table and an
// attacking instruction is a pick; under /vg/ League 27, which does
// not, the game's Attack/Defence split stays.
#[test]
fn under_illegal_formations_a_defence_combo_offers_the_whole_table() {
    let path = fixture(PesVersion::Pes17, "instruction_lists_by_ruleset");
    // Every entry Unassigned, so no popup item is a wrong-side hold.
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    {
        let off = pes_savefile::schema::instruction::encode(PesVersion::Pes17, Instruction::Off)
            .expect("PES 17 stores Off");
        let preset = &mut file.team_mut(701).unwrap().tactics.presets[0];
        for entry in preset
            .attack_instructions
            .as_mut()
            .expect("PES 17 stores instructions")
            .iter_mut()
            .chain(
                preset
                    .defence_instructions
                    .as_mut()
                    .expect("instructions")
                    .iter_mut(),
            )
        {
            entry.instruction = off;
        }
    }
    file.save(&path).unwrap();
    for (ruleset, attacking_offered) in [("dbc7", true), ("vgl27", false)] {
        let mut view = SaveView::new();
        view.open(&path);
        view.aatf_ruleset = ruleset.to_owned();
        let mut window = Headless::sized(1600.0, 1400.0);
        view.selected = Some(Selection::Team(701));

        // Defence 1's combo opened; the popup's items join the
        // AccessKit tree the frame after.
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        click(&mut window, instruction_combos(&nodes)[0][1], &mut view);
        let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let offered = |label: &str| {
            ids.iter()
                .any(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
        };
        assert!(
            offered("Deep Defensive Line"),
            "{ruleset}: the popup lists a defending instruction"
        );
        assert_eq!(
            offered("Hug the Touchline"),
            attacking_offered,
            "{ruleset}: an attacking instruction on a Defence combo"
        );
    }
}

// The draft's `.rolechip` ellipsis: the target chip is its column's
// width and truncates, so a real player's long name cannot push the
// chip past the settings column; the chip's label keeps the whole
// string (its hover does).
#[test]
fn the_target_chip_stays_inside_the_settings_column() {
    let path = fixture(PesVersion::Pes21, "target_chip_long_name");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let slot = file.team(701).unwrap().tactics.starting_eleven[2];
    let player_id = file.team(701).unwrap().roster[usize::from(slot)].player_id;
    file.player_mut(player_id).unwrap().name = "3DSMAX HAS STOPPED WORKING".to_owned();
    {
        let defence = file.team_mut(701).unwrap().tactics.presets[0]
            .defence_instructions
            .as_mut()
            .expect("PES 21 stores instructions");
        defence[0].instruction = pes_savefile::schema::instruction::encode(
            PesVersion::Pes21,
            Instruction::CounterTarget,
        )
        .expect("PES 21 stores Counter Target");
        defence[0].player = slot;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The target chip under defence 1's combo — its label keeps the
    // whole name though the text truncates.
    let chip = chip_under(&nodes, instruction_combos(&nodes)[0][1]);
    assert_eq!(
        chip.label(),
        Some("3DSMAX HAS STOPPED WORKING"),
        "premise: the target names the player"
    );
    // The settings column's right edge: the column's left and 422.
    let column_right = label_bounds(&nodes, "Formation settings").x0 - 7.0 + 422.0;
    assert!(
        chip.bounds().expect("bounds").x1 <= column_right,
        "the truncating chip ends inside the settings column ({:?})",
        chip.bounds()
    );
}

// The pitch draws a starter's portrait read off the UI thread from the
// open save's game's `download/` CPKs; the markers without one paint the
// bundled placeholder (the turf's is the only other image).
#[test]
fn the_pitch_draws_a_starter_s_portrait_from_the_open_saves_game() {
    let dir = crate::test_support::scratch("tactics_portrait");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, fixture_save(PesVersion::Pes21)).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    // A portrait for the starter of position index 4, at his player id's
    // CPK path, in the one listed CPK.
    let starter = usize::from(team_entry(&view, 701).tactics.starting_eleven[4]);
    let player_id = team_entry(&view, 701).roster[starter].player_id;
    let entry = pes_savefile::portrait::portrait_path(PesVersion::Pes21, player_id);
    let bytes: &[u8] = include_bytes!("../../../tests/fixtures/portraits/75823_faces.dds");
    let folder = crate::test_support::pes_folder(
        "tactics_portrait_pes",
        &[("4cc_40_faces.cpk", &[(entry.as_str(), bytes)])],
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    open_team_view(&mut window, &mut view, 701);
    view.select_portraits(&window.ctx, &folder, PesVersion::Pes21);

    // The canvas is stable: the starter's spot computed once, the
    // portrait rect matched by size and centre (a pixel's tolerance for
    // the AccessKit bounds' rounding), not by exact rect equality.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let spot = portrait_spot(&view, canvas_of(&nodes), 701, 4);
    portrait_drawn(&mut window, &mut view, spot);

    // With the Portraits checkbox off, an outdated source is not read again until it is ticked.
    for (ticked, outdated) in [(false, true), (true, false)] {
        view.tactics.portraits = ticked;
        view.portraits.outdated = true;
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        assert_eq!(view.portraits.outdated, outdated, "ticked: {ticked}");
    }
}

// The portraits are read again once the window comes back into focus, or the
// editor is shown again after another tool, and on no other frame.
#[test]
fn the_window_or_the_editor_coming_back_outdates_the_portraits() {
    let folder = crate::test_support::scratch("portraits_back");
    let mut view = SaveView::new();
    let mut window = Headless::new();
    let mut outdated = |shown: bool, events: Vec<egui::Event>| {
        window.frame(events, |ui| {
            if shown {
                view.select_portraits(ui.ctx(), &folder, PesVersion::Pes21);
            }
        });
        std::mem::take(&mut view.portraits.outdated)
    };
    outdated(true, Vec::new());
    assert!(!outdated(true, Vec::new()), "the next frame");
    assert!(outdated(true, vec![egui::Event::WindowFocused(true)]));
    assert!(!outdated(true, vec![egui::Event::WindowFocused(false)]));
    outdated(false, vec![egui::Event::WindowFocused(true)]);
    assert!(outdated(true, Vec::new()), "shown again");

    for events in [vec![egui::Event::WindowFocused(true)], Vec::new()] {
        window.frame(events, |ui| {
            view.select_portraits(ui.ctx(), &folder, PesVersion::Pes21);
        });
    }
    assert!(
        view.portraits.outdated,
        "still, after a frame that read no portrait"
    );
}

/// Frames of the whole tool until the marker whose portrait stands at `spot` draws another one than
/// `old` (`None`: the placeholder every marker shares), which it draws until then.
fn next_portrait(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
    spot: egui::Pos2,
    old: Option<egui::TextureId>,
) -> egui::TextureId {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let (nodes, shapes) = tool_frame(window, tool, ctx);
        let shown = lone_portrait_at(&nodes, &shapes, spot);
        if shown != old {
            return shown.expect("the old portrait stays until the new one is read");
        }
        assert!(Instant::now() < deadline, "no other portrait in 120 s");
        std::thread::sleep(Duration::from_millis(10));
    }
}

// SE-GUI-111
#[test]
fn a_new_portrait_replaces_the_shown_one_once_the_editor_comes_back() {
    use studio_core::StudioTool;

    let dir = crate::test_support::scratch("tactics_portrait_back");
    let folder = dir.join("PES 2017");
    game_portraits(&folder, 71808);
    let mut settings = studio_core::Settings::default();
    settings
        .common
        .pes_folders
        .insert(PesVersion::Pes17, folder.display().to_string());
    let (ctx, _events_rx, _requests_rx) = tool_context(&dir, settings);
    let mut tool = crate::Tool::new();
    tool.view
        .open(&fixture(PesVersion::Pes17, "tactics_portrait_back_save"));
    tool.view.selected = Some(Selection::Team(718));
    let mut window = Headless::sized(1600.0, 1400.0);
    let position = starter_position(&tool.view, 718, 71808);
    let (nodes, _) = tool_frame(&mut window, &mut tool, &ctx);
    let spot = portrait_spot(&tool.view, canvas_of(&nodes), 718, position);
    let mut shown = next_portrait(&mut window, &mut tool, &ctx, spot, None);
    let image = |tool: &crate::Tool| tool.view.portraits.decoded_image(71808).cloned();
    let first = image(&tool);

    let entry = pes_savefile::portrait::portrait_path(PesVersion::Pes17, 71808);
    let other: &[u8] = include_bytes!("../../../tests/fixtures/portraits/75823_midcup66.dds");
    let download = folder.join("download");
    crate::test_support::write_cpk(
        &download.join("4cc_66_midcup.cpk"),
        &[(entry.as_str(), other)],
    );
    std::fs::write(
        download.join("DpFileList.bin"),
        crate::test_support::dp_file_list(&["4cc_40_faces.cpk", "4cc_66_midcup.cpk"]),
    )
    .unwrap();

    // The window comes back into focus.
    window.frame(vec![egui::Event::WindowFocused(true)], |ui| {
        tool.view(ui, &ctx);
    });
    shown = next_portrait(&mut window, &mut tool, &ctx, spot, Some(shown));
    assert_ne!(image(&tool), first, "the new CPK's portrait");

    // Another tool is shown for a frame, then the editor again.
    window.frame(Vec::new(), |_| ());
    next_portrait(&mut window, &mut tool, &ctx, spot, Some(shown));
}

/// The pitch's portrait meshes in `shapes`: each 50-point image mesh drawn
/// inside `canvas`, with its texture.
fn portrait_meshes(
    canvas: egui::Rect,
    shapes: &[egui::epaint::ClippedShape],
) -> Vec<(egui::Rect, egui::TextureId)> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Mesh(mesh) => {
                Some((clipped.shape.visual_bounding_rect(), mesh.texture_id))
            }
            _ => None,
        })
        .filter(|(rect, _)| {
            canvas.contains_rect(*rect) && (rect.size() - egui::vec2(50.0, 50.0)).length() < 0.5
        })
        .collect()
}

/// The texture at the portrait spot centred `expected`, when exactly one of
/// the pitch's portraits carries it: `None` while every marker shares the
/// placeholder or the spot has none (the worker's answer has not landed).
fn lone_portrait_at(
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    expected: egui::Pos2,
) -> Option<egui::TextureId> {
    let canvas = canvas_of(nodes);
    let canvas = egui::Rect::from_min_max(
        egui::pos2(canvas.x0 as f32, canvas.y0 as f32),
        egui::pos2(canvas.x1 as f32, canvas.y1 as f32),
    );
    let portraits = portrait_meshes(canvas, shapes);
    let at: Vec<egui::TextureId> = portraits
        .iter()
        .filter(|(rect, _)| (rect.center() - expected).length() < 1.0)
        .map(|(_, texture)| *texture)
        .collect();
    (at.len() == 1
        && portraits
            .iter()
            .filter(|(_, texture)| *texture == at[0])
            .count()
            == 1)
        .then(|| at[0])
}

/// `player_id`'s formation position in `team_id`'s starting eleven.
fn starter_position(view: &SaveView, team_id: u32, player_id: u32) -> usize {
    let entry = team_entry(view, team_id);
    entry
        .tactics
        .starting_eleven
        .iter()
        .position(|slot| entry.roster[usize::from(*slot)].player_id == player_id)
        .unwrap_or_else(|| panic!("{player_id} starts on {team_id}"))
}

/// The centre of the portrait spot of `team_id`'s formation position
/// `position` on `canvas`.
fn portrait_spot(
    view: &SaveView,
    canvas: accesskit::Rect,
    team_id: u32,
    position: usize,
) -> egui::Pos2 {
    let centre = clamped_centre(
        canvas,
        team_entry(view, team_id).tactics.presets[0].formations[0].players[position],
    );
    egui::pos2(centre.x, centre.y - 32.0)
}

/// The Set PES path button's bounds, if the frame drew it.
fn set_path_button(nodes: &[accesskit::Node]) -> Option<accesskit::Rect> {
    let matches: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some("Set PES path"))
        .collect();
    at_most_one(matches, "the Set PES path button")?.bounds()
}

/// Asserts the Set PES path button stands in the corner beside the bottom
/// penalty box: its left edge `margin` from the box's right line (`line`
/// points from the canvas' left), its right edge `margin` in from the
/// canvas', its bottom `margin` up from the canvas', each within half a
/// point.
fn assert_set_path_margins(nodes: &[accesskit::Node], line: f64, margin: f64, what: &str) {
    let canvas = canvas_of(nodes);
    let button = set_path_button(nodes).expect("the check fails: the button is drawn");
    for (side, gap) in [
        ("left", button.x0 - (canvas.x0 + line)),
        ("right", canvas.x1 - button.x1),
        ("bottom", canvas.y1 - button.y1),
    ] {
        assert!(
            (gap - margin).abs() < 0.5,
            "{what}: the button's {side} margin is {gap}, not {margin} ({button:?} in {canvas:?})"
        );
    }
}

// While the open save's version's exe check fails the pitch carries a Set
// PES path button in the corner beside the bottom penalty box, the portraits
// all placeholders; it is gone while the check finds the save's game's exe,
// back on another version's, and its picker's folder becomes the view's
// ask. PES 2017's box is 130 wide, its right line's outer edge at 160 + 65
// + 1 = 226, leaving 94 points for the 76-point button: margins of 9.
// PES 2021's box is 160 wide, the line at 241, 79 points left: 1.5.
// SE-GUI-50
#[test]
fn a_set_pes_folder_button_stands_over_the_pitch_while_the_exe_check_fails() {
    let path = fixture(PesVersion::Pes17, "tactics_set_pes_folder");
    let scratch = path.parent().expect("the save's folder").to_path_buf();
    let mut view = SaveView::new();
    view.open(&path);
    view.pes_exe_check = Some(ExeCheck::NoFolder);
    view.pes_folder = Some(scratch.join("missing"));
    let mut window = Headless::sized(1600.0, 1400.0);
    // The folder the check found missing: the portraits worker reads nothing.
    view.select_portraits(&window.ctx, &scratch.join("missing"), PesVersion::Pes17);
    view.selected = Some(Selection::Team(718));

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_set_path_margins(&nodes, 226.0, 9.0, "PES 2017");
    // Filled in the drafts' selection blue (`--sel-bg`), its label in the
    // selection's text colour (`--sel-fg`), with no grey outline.
    let button = set_path_button(&nodes).expect("the button is drawn");
    let on_button = |rect: egui::Rect| {
        (f64::from(rect.min.x) - button.x0).abs() < 0.5
            && (f64::from(rect.max.x) - button.x1).abs() < 0.5
            && (f64::from(rect.min.y) - button.y0).abs() < 0.5
            && (f64::from(rect.max.y) - button.y1).abs() < 0.5
    };
    let fills: Vec<egui::Color32> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) if on_button(shape.rect) => Some(shape.fill),
            _ => None,
        })
        .collect();
    assert!(
        fills.contains(&egui::Color32::from_rgb(0x00, 0x5c, 0x80)),
        "the button is filled in the selection blue: {fills:?}"
    );
    let label_colours: Vec<egui::Color32> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) if shape.galley.job.text == "Set PES path" => {
                Some(shape.fallback_color)
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        label_colours,
        [egui::Color32::from_rgb(0xc0, 0xde, 0xff)],
        "the label in the selection's text colour"
    );
    assert!(
        !shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(shape)
                if on_button(shape.rect)
                    && shape.stroke.color == egui::Color32::from_gray(0x8c))),
        "no grey outline on the button"
    );
    let canvas = canvas_of(&nodes);
    let canvas_rect = egui::Rect::from_min_max(
        egui::pos2(canvas.x0 as f32, canvas.y0 as f32),
        egui::pos2(canvas.x1 as f32, canvas.y1 as f32),
    );
    let portraits: Vec<egui::TextureId> = portrait_meshes(canvas_rect, &shapes)
        .into_iter()
        .map(|(_, texture)| texture)
        .collect();
    assert_eq!(
        portraits.len(),
        11,
        "every starter's marker paints a portrait"
    );
    assert!(
        portraits.iter().all(|texture| *texture == portraits[0]),
        "every starter paints the one placeholder texture: {portraits:?}"
    );

    view.pes_exe_check = Some(ExeCheck::Found);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(set_path_button(&nodes), None, "the check passes: no button");

    view.pes_exe_check = Some(ExeCheck::OtherVersion(PesVersion::Pes19));
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        set_path_button(&nodes).is_some(),
        "another version's exe: the button is back"
    );

    let picked = scratch.join("Pro Evolution Soccer 2017");
    view.pick_folder_dialog = {
        let picked = picked.clone();
        Box::new(move || Some(picked.clone()))
    };
    assert_eq!(view.picked_pes_folder, None, "premise: nothing asked yet");
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Set PES path"),
        &mut view,
    );
    assert_eq!(
        view.picked_pes_folder,
        Some((PesVersion::Pes17, picked)),
        "the save's version and the picked folder are the view's ask"
    );

    // PES 2021's wider box leaves the narrower corner.
    let path = fixture(PesVersion::Pes21, "tactics_set_pes_folder_21");
    let mut view = SaveView::new();
    view.open(&path);
    view.pes_exe_check = Some(ExeCheck::NoFolder);
    view.selected = Some(Selection::Team(701));
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_set_path_margins(&nodes, 241.0, 1.5, "PES 2021");
}

/// One frame of the tool over `ctx` (the shell's own call, so the context's
/// per-version reads drive the view), returning the frame's nodes and shapes.
fn tool_frame(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
) -> (Vec<accesskit::Node>, Vec<egui::epaint::ClippedShape>) {
    use studio_core::StudioTool;

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    (nodes, shapes)
}

/// A `tool_frame` after `player_id`'s portrait drew: the check's holding
/// `Found` restarts no worker — the turn to `Found` re-asked the id once —
/// so the answer stands.
fn a_second_found_frame_keeps_the_portrait(
    window: &mut Headless,
    tool: &mut crate::Tool,
    ctx: &studio_core::ToolContext,
    player_id: u32,
) {
    tool_frame(window, tool, ctx);
    assert!(
        tool.view.portraits.answered(player_id).flatten().is_some(),
        "a second Found frame keeps the portrait"
    );
}

// The editor reads the sidebar's selector for nothing: over a PES 2017 save
// and a selector on PES 2021, the button and the placeholders follow PES
// 2017's folder, the tooltip names PES 2017, and a picked folder is stored
// for PES 2017 with the selector unmoved.
// SE-GUI-50
#[test]
fn the_editor_follows_the_open_saves_version_not_the_selectors() {
    use studio_core::StudioTool;

    let dir = crate::test_support::scratch("tactics_sel_pes");
    // `games`: PES 2021's folder holds its exe; PES 2017's does not exist.
    // `games_ok`: PES 2017's folder holds it, and the portraits. `games_wrong`:
    // it holds PES 2019's.
    let games = dir.join("games");
    std::fs::create_dir_all(games.join("PES 2021")).unwrap();
    std::fs::write(games.join("PES 2021/PES2021.exe"), b"").unwrap();
    let games_ok = dir.join("games_ok");
    let games_ok_17 = games_ok.join("PES 2017");
    std::fs::create_dir_all(&games_ok_17).unwrap();
    std::fs::write(games_ok_17.join("PES2017.exe"), b"").unwrap();
    game_portraits(&games_ok_17, 71808);
    let games_wrong = dir.join("games_wrong");
    std::fs::create_dir_all(games_wrong.join("PES 2017")).unwrap();
    std::fs::write(games_wrong.join("PES 2017/PES2019.exe"), b"").unwrap();
    let mut settings = studio_core::Settings::default();
    settings.common.pes_version = PesVersion::Pes21;
    let (ctx, shared, _events_rx, _requests_rx) =
        crate::test_support::shared_tool_context(&dir, settings);
    let set_pattern = |pattern: &std::path::Path| {
        shared.lock().unwrap().common.pes_folder_path =
            pattern.join("PES 20**").display().to_string();
    };
    set_pattern(&games);

    let mut tool = crate::Tool::new();
    let path = fixture(PesVersion::Pes17, "tactics_sel_pes_save");
    tool.view.open(&path);
    tool.view.selected = Some(Selection::Team(718));
    let position = starter_position(&tool.view, 718, 71808);
    let mut window = Headless::sized(1600.0, 1400.0);

    // PES 2017's folder missing: the button stands in its corner, the
    // tooltip names PES 2017's folder, and every starter paints the
    // placeholder — PES 2017's, not the selector's PES 2021's.
    let (nodes, shapes) = tool_frame(&mut window, &mut tool, &ctx);
    assert_eq!(
        tool.view.pes_exe_check,
        Some(ExeCheck::NoFolder),
        "the save's version's check, not the selector's Found"
    );
    assert_eq!(
        tool.view.portrait_folder(),
        Some(games.join("PES 2017").as_path()),
        "the portraits read PES 2017's folder, not PES 2021's"
    );
    assert_set_path_margins(&nodes, 226.0, 9.0, "PES 2017");
    let canvas = canvas_of(&nodes);
    let canvas_rect = egui::Rect::from_min_max(
        egui::pos2(canvas.x0 as f32, canvas.y0 as f32),
        egui::pos2(canvas.x1 as f32, canvas.y1 as f32),
    );
    let portraits: Vec<egui::TextureId> = portrait_meshes(canvas_rect, &shapes)
        .into_iter()
        .map(|(_, texture)| texture)
        .collect();
    assert_eq!(
        portraits.len(),
        11,
        "every starter's marker paints a portrait"
    );
    assert!(
        portraits.iter().all(|texture| *texture == portraits[0]),
        "every starter paints the one placeholder texture"
    );
    assert_eq!(
        Some(portraits[0]),
        tool.view.portraits.placeholder_id(PesVersion::Pes17),
        "PES 2017's placeholder, not the selector's PES 2021's"
    );

    // The tooltip: where the portraits are read from, then what the check
    // found.
    let at = centre(node_labeled(&nodes, Role::Button, "Set PES path"));
    window.frame(vec![egui::Event::PointerMoved(at)], |ui| {
        tool.view(ui, &ctx)
    });
    let mut tip = None;
    for _ in 0..90 {
        let (nodes, _) = tool_frame(&mut window, &mut tool, &ctx);
        if let Some(value) = nodes
            .iter()
            .filter_map(|node| node.value())
            .find(|value| value.contains("PES 2017 folder"))
        {
            tip = Some(value.to_owned());
            break;
        }
    }
    assert_eq!(
        tip.as_deref(),
        Some(
            format!(
                "The players' portraits are read from the PES 2017 folder. {} does not \
                 exist.",
                games.join("PES 2017").display()
            )
            .as_str()
        ),
        "the button's tooltip"
    );

    // PES 2017's folder found: the button is gone and the portraits are read
    // from it, not from PES 2021's — the starter's own `player_` portrait, a
    // path only a pre-Fox version asks for.
    set_pattern(&games_ok);
    let (nodes, _) = tool_frame(&mut window, &mut tool, &ctx);
    assert_eq!(
        set_path_button(&nodes),
        None,
        "PES2017.exe found: no button"
    );
    assert_eq!(
        tool.view.portrait_folder(),
        Some(games_ok.join("PES 2017").as_path()),
        "the portraits read the folder PES 2017 resolves, not PES 2021's"
    );
    let spot = portrait_spot(&tool.view, canvas, 718, position);
    portrait_drawn(&mut window, &mut tool.view, spot);
    a_second_found_frame_keeps_the_portrait(&mut window, &mut tool, &ctx, 71808);

    // Another version's exe in it: the button is back.
    set_pattern(&games_wrong);
    let (nodes, _) = tool_frame(&mut window, &mut tool, &ctx);
    assert_eq!(
        tool.view.pes_exe_check,
        Some(ExeCheck::OtherVersion(PesVersion::Pes19)),
        "PES2019.exe found: another version's"
    );
    assert!(set_path_button(&nodes).is_some(), "the button is back");

    // Its pick is stored for the save's version, the selector unmoved.
    let picked = dir.join("Pro Evolution Soccer 2017");
    tool.view.pick_folder_dialog = {
        let picked = picked.clone();
        Box::new(move || Some(picked.clone()))
    };
    press_release(
        &mut window,
        centre(node_labeled(&nodes, Role::Button, "Set PES path")),
        |ui| tool.view(ui, &ctx),
    );
    let common = shared.lock().unwrap().common.clone();
    assert_eq!(
        PathBuf::from(common.pes_folder_path),
        dir.join("Pro Evolution Soccer 20**"),
        "the picked folder stored as the setting with its year as 20**"
    );
    assert_eq!(
        common.pes_version,
        PesVersion::Pes21,
        "the selector's setting unchanged"
    );
}

/// A WESYS-wrapped portrait DDS as a pre-Fox game ships it (`game_portraits`
/// writes it under whichever `player_` entry a test's starter owns; the bytes
/// are a real PES 2017 portrait's).
const PES17_PORTRAIT: &[u8] =
    include_bytes!("../../../tests/fixtures/portraits/player_71801_pes17.dds");

/// `folder` made to hold the game's portrait files: `download/DpFileList.bin`
/// listing `4cc_40_faces.cpk`, which holds `player_id`'s portrait.
pub(super) fn game_portraits(folder: &Path, player_id: u32) {
    let download = folder.join("download");
    std::fs::create_dir_all(&download).unwrap();
    std::fs::write(
        download.join("DpFileList.bin"),
        crate::test_support::dp_file_list(&["4cc_40_faces.cpk"]),
    )
    .unwrap();
    let entry = pes_savefile::portrait::portrait_path(PesVersion::Pes17, player_id);
    crate::test_support::write_cpk(
        &download.join("4cc_40_faces.cpk"),
        &[(entry.as_str(), PES17_PORTRAIT)],
    );
}

/// Frames until `view`'s portrait source answered `player_id`, a real nap
/// between polls: the bound makes a worker that never answers a failure,
/// not a hang.
fn portrait_answered(window: &mut Headless, view: &mut SaveView, player_id: u32) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        if view.portraits.answered(player_id).is_some() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "no answer for {player_id} in 120 s"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Frames until the starter's marker paints a texture no other shares (his
/// portrait, the placeholder being the one texture every unanswered marker
/// carries).
fn portrait_drawn(window: &mut Headless, view: &mut SaveView, canvas_spot: egui::Pos2) {
    let deadline = Instant::now() + Duration::from_secs(120);
    loop {
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        if lone_portrait_at(&nodes, &shapes, canvas_spot).is_some() {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "the starter's marker never painted his portrait"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

// A folder whose portraits came back empty is read again when the member
// picks it once more with Set PES path, the game unpacked into it since:
// the starter's portrait, not the placeholder. 71808 starts on the PES 17
// save's team 718 (roster slot 7); the button shows while the exe check
// fails, so `NoExe` on the same folder.
// SE-GUI-50
#[test]
fn a_repicked_pes_folder_restarts_the_portrait_source() {
    let path = fixture(PesVersion::Pes17, "tactics_repicked_pes");
    let scratch = path.parent().expect("the save's folder").to_path_buf();
    let folder = scratch.join("PES 2017");
    std::fs::create_dir_all(&folder).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.pes_exe_check = Some(ExeCheck::NoExe);
    view.pes_folder = Some(folder.clone());
    view.selected = Some(Selection::Team(718));
    let mut window = Headless::sized(1600.0, 1400.0);
    view.select_portraits(&window.ctx, &folder, PesVersion::Pes17);
    let position = starter_position(&view, 718, 71808);

    // The empty folder's worker answers him empty: the placeholder.
    portrait_answered(&mut window, &mut view, 71808);
    assert_eq!(
        view.portraits.answered(71808),
        Some(None),
        "premise: the empty folder's answer landed"
    );

    // The game unpacked into the same folder, picked again with Set PES path.
    game_portraits(&folder, 71808);
    view.pick_folder_dialog = {
        let folder = folder.clone();
        Box::new(move || Some(folder.clone()))
    };
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Set PES path"),
        &mut view,
    );
    assert_eq!(
        view.picked_pes_folder,
        Some((PesVersion::Pes17, folder)),
        "the pick went to the settings"
    );
    assert_eq!(
        view.portraits.answered(71808),
        None,
        "the pick re-asks the answered id"
    );

    let canvas = canvas_of(&nodes);
    let spot = portrait_spot(&view, canvas, 718, position);
    portrait_drawn(&mut window, &mut view, spot);
}

// The window coming back to a folder repaired on disk: the exe check reads
// Found where it read no exe, and the portrait source starts again, the
// starter's portrait, not the placeholder. `set_pes_folder_for`'s drop of
// the version's cached verdict stands in for the window's regained focus,
// which the shell serves the same way; the folder gains its exe with the
// portrait files.
// SE-GUI-50
#[test]
fn the_portrait_source_restarts_when_the_check_reads_found() {
    let dir = crate::test_support::scratch("tactics_repaired_pes");
    let folder = dir.join("PES 2017");
    std::fs::create_dir_all(&folder).unwrap();
    let mut settings = studio_core::Settings::default();
    settings.common.pes_version = PesVersion::Pes21;
    settings
        .common
        .pes_folders
        .insert(PesVersion::Pes17, folder.display().to_string());
    let (ctx, _events_rx, _requests_rx) = tool_context(&dir, settings);
    let mut tool = crate::Tool::new();
    let path = fixture(PesVersion::Pes17, "tactics_repaired_save");
    tool.view.open(&path);
    tool.view.selected = Some(Selection::Team(718));
    let mut window = Headless::sized(1600.0, 1400.0);
    let position = starter_position(&tool.view, 718, 71808);

    // The empty folder: no exe, and the worker answers him empty.
    tool_frame(&mut window, &mut tool, &ctx);
    assert_eq!(
        tool.view.pes_exe_check,
        Some(ExeCheck::NoExe),
        "premise: no exe"
    );
    portrait_answered(&mut window, &mut tool.view, 71808);
    assert_eq!(
        tool.view.portraits.answered(71808),
        Some(None),
        "premise: the empty folder's answer landed"
    );

    // The game unpacked into the same folder: exe and portraits. The
    // cached verdict's drop has the next frame's ask list the folder again.
    game_portraits(&folder, 71808);
    std::fs::write(folder.join("PES2017.exe"), b"").unwrap();
    ctx.set_pes_folder_for(&folder, PesVersion::Pes17);
    let (nodes, _) = tool_frame(&mut window, &mut tool, &ctx);
    assert_eq!(
        tool.view.pes_exe_check,
        Some(ExeCheck::Found),
        "the repaired folder reads Found"
    );
    assert_eq!(
        tool.view.portraits.answered(71808),
        None,
        "the verdict's turn re-asks the answered id"
    );

    let canvas = canvas_of(&nodes);
    let spot = portrait_spot(&tool.view, canvas, 718, position);
    portrait_drawn(&mut window, &mut tool.view, spot);
    a_second_found_frame_keeps_the_portrait(&mut window, &mut tool, &ctx, 71808);
}

// An empty PES folder setting (the default where no install path is known)
// names no path: the tooltip says none is set, not that a blank one is
// missing.
#[test]
fn the_set_pes_path_tooltip_says_when_no_folder_is_set() {
    assert_eq!(
        crate::view::tactics::set_folder_tip(
            PesVersion::Pes17,
            ExeCheck::NoFolder,
            Some(std::path::Path::new("")),
        ),
        "The players' portraits are read from the PES 2017 folder. No PES 2017 folder is set."
    );
    // A folder setting that names a file says so, not that it is missing.
    let file = std::path::Path::new("D:\\Games\\PES 2017\\PES2017.exe");
    assert_eq!(
        crate::view::tactics::set_folder_tip(PesVersion::Pes17, ExeCheck::NotFolder, Some(file)),
        "The players' portraits are read from the PES 2017 folder. \
         D:\\Games\\PES 2017\\PES2017.exe is not a folder."
    );
}

// The Automatic settings row wraps inside the settings column (the
// draft's `.row`): the Substitution pair and the three checkboxes each
// end inside the column's 422 width. And the armed mode draws no note:
// no Cancel, no Done, no "Click the pitch player" line while a mode is
// armed — the armed chip and the candidates' corner brackets say it.
#[test]
fn the_automatic_settings_wrap_inside_the_column_and_armed_draws_no_note() {
    let path = fixture(PesVersion::Pes21, "tactics_wrap2");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let column_right = label_bounds(&nodes, "Formation settings").x0 - 7.0 + 422.0;
    let substitution = control_right_of(&nodes, "Substitution");
    assert!(
        substitution.bounds().expect("field bounds").x1 <= column_right,
        "the Substitution field inside the settings column"
    );
    for label in ["Offside trap", "Preset change", "Attack/defence levels"] {
        let checkbox = node_labeled(&nodes, Role::CheckBox, label);
        assert!(
            checkbox.bounds().expect("checkbox bounds").x1 <= column_right,
            "{label} inside the settings column"
        );
    }

    // Arm join: no note and no Cancel or Done anywhere in the tree.
    click(&mut window, chip(&nodes, "Join the attack"), &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for label in ["Cancel", "Done"] {
        assert!(
            !nodes
                .iter()
                .any(|node| node.role() == Role::Button && node.label() == Some(label)),
            "no {label} button while armed"
        );
    }
    assert!(
        !nodes.iter().any(|node| {
            node.role() == Role::Label
                && node
                    .value()
                    .is_some_and(|value| value.starts_with("Click the pitch player"))
        }),
        "no note's text while armed"
    );
}

/// The open slot popover's rect, read off its own `Area` (another
/// Foreground layer, an open combo list, is never it).
fn popover_rect(window: &Headless, view: &SaveView) -> Option<egui::Rect> {
    let area = view.tactics.popover_area()?;
    window.ctx.memory(|memory| memory.area_rect(area))
}

// The popover is anchored to the canvas, not the screen (the draft's
// popover lives in the pitch's wrapper): opened on a marker, it follows
// the detail view's scroll by the canvas's own delta.
#[test]
fn the_popover_scrolls_with_the_pitch() {
    let path = fixture(PesVersion::Pes21, "tactics_popover_scroll");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 624.0);
    open_team_view(&mut window, &mut view, 701);

    // Open the popover on an outfield marker a click can reach.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    let players = team_entry(&view, 701).tactics.presets[0].formations[0].players;
    let (_, at) = (0..11)
        .filter(|&index| players[index].position != 0)
        .find_map(|index| marker_point(canvas, &players, index).map(|at| (index, at)))
        .expect("a marker a click can reach");
    click_at(&mut window, at, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas_before = canvas_of(&nodes);
    let popover_before = popover_rect(&window, &view).expect("the popover is open");

    // Wheel the detail view down: the canvas moves up and the popover
    // follows it by the same delta. The pointer is over the pitch, clear
    // of the popover: a slider or a toggle under it would take the wheel.
    for _ in 0..3 {
        window.frame(
            vec![
                egui::Event::PointerMoved(egui::pos2(960.0, 200.0)),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas_after = canvas_of(&nodes);
    let popover_after = popover_rect(&window, &view).expect("the popover still open");
    let moved_y = canvas_after.y0 - canvas_before.y0;
    assert!(moved_y < -20.0, "premise: the canvas scrolled ({moved_y})");
    assert!(
        (popover_after.min.y - (popover_before.min.y + moved_y as f32)).abs() <= 1.0,
        "the popover moved by the canvas's delta ({:?} vs {:?}, moved {moved_y})",
        popover_after.min,
        popover_before.min
    );
}

// The scroll's content size is the advance rect the view claims: the
// view still scrolls to the grid's deepest control (its bottom inside
// the viewport) — the grid's claimed height feeds the scroll extent.
#[test]
fn the_view_scrolls_to_the_grids_last_control() {
    let path = fixture(PesVersion::Pes21, "stacked_scroll_bottom");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 624.0);
    open_team_view(&mut window, &mut view, 701);

    // Over the pitch: a slider or a toggle under the pointer would take
    // the wheel.
    let at = egui::pos2(960.0, 200.0);
    for _ in 0..40 {
        window.frame(
            vec![
                egui::Event::PointerMoved(at),
                egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Point,
                    delta: egui::vec2(0.0, -120.0),
                    phase: egui::TouchPhase::Move,
                    source: egui::MouseWheelSource::Wheel,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            |ui| show(ui, &mut view, &|| Vec::new()),
        );
    }
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let last = node_labeled(&nodes, Role::CheckBox, "Attack/defence levels");
    assert!(
        last.bounds().expect("bounds").y1 <= 620.0,
        "the deepest settings control reached the viewport ({:?})",
        last.bounds()
    );
}

// The window's 960 × 600 minimum (`spec/core/gui.md` "Shell layout",
// ST-WIN-01's last clause): the minimum window lays out at the design
// width (`spec/core/gui.md` "Scaling with the width"), so the pane it
// leaves is `DEFAULT_PANE`'s width, and that pane
// holds every view whole: every widget and label ends inside the pane's
// right edge.
#[test]
fn every_view_fits_the_pane_the_minimum_window_leaves() {
    /// The widget and label roles, plus `Unknown` (the pitch canvas'
    /// role).
    const NODE_ROLES: [Role; 12] = [
        Role::Button,
        Role::CheckBox,
        Role::ComboBox,
        Role::RadioButton,
        Role::SpinButton,
        Role::Slider,
        Role::TextInput,
        Role::ColorWell,
        Role::ScrollBar,
        Role::Link,
        Role::Label,
        Role::Unknown,
    ];
    // The pane the minimum window leaves: 960 × 600 at zoom 0.75 lays out
    // at the design window's 1280 width, the one edge this test measures.
    let pane = DEFAULT_PANE;
    let edge = f64::from(pane.x - PANEL_MARGIN);
    // The player view (the Appearance section closed as it opens, then
    // open); the team view's fit at this pane is the Tactics tests'.
    for version in [PesVersion::Pes21, PesVersion::Pes17] {
        let path = fixture(version, "min_pane_fit");
        for name in ["player", "appearance"] {
            let mut view = SaveView::new();
            view.open(&path);
            let mut window = Headless::sized(pane.x, pane.y);
            if name == "appearance" {
                open_appearance(&mut window, &mut view);
            }
            // Three frames: the scroll's claimed content size lands a
            // frame late.
            let mut nodes = Vec::new();
            for _ in 0..3 {
                let (_, n, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
                nodes = n;
            }
            for node in nodes
                .iter()
                .filter(|node| NODE_ROLES.contains(&node.role()))
            {
                let bounds = node
                    .bounds()
                    .unwrap_or_else(|| panic!("{:?} has no bounds", node.role()));
                assert!(
                    bounds.x1 <= edge,
                    "{version:?} {name}: {:?} {:?} ends at {:.0}, past the pane's right edge \
                     {edge:.0} ({bounds:?})",
                    node.role(),
                    node.label().or(node.value()).unwrap_or(""),
                    bounds.x1
                );
            }
        }
    }
}

// The formation bar's Scroll and Portraits checkboxes
// (`TacticsView::scroll_names`, `portraits`): view settings, not edits —
// on by default, a toggle writes its key to the tool's settings, the
// tool's other keys untouched, marks no unsaved change and pushes no
// undo entry; a fresh Tool on the same settings reads it back, and an
// open of another save keeps it.
// SE-GUI-81
#[test]
fn the_bar_checkboxes_are_remembered_view_settings() {
    use studio_core::StudioTool;

    for (label, key) in [("Scroll", "scroll_names"), ("Portraits", "portraits")] {
        let read = |view: &SaveView| {
            if key == "scroll_names" {
                view.tactics.scroll_names
            } else {
                view.tactics.portraits
            }
        };
        let save_path = fixture(PesVersion::Pes21, &format!("{key}_setting"));
        let other_path = fixture(PesVersion::Pes17, &format!("{key}_setting_other"));
        let dir = save_path.parent().expect("the scratch dir").to_path_buf();
        let mut tool = crate::Tool::new();
        tool.view.open(&save_path);
        let mut settings = studio_core::Settings::default();
        let mut table = tool.default_settings();
        table.insert("unread_key".to_owned(), toml::Value::Integer(3));
        settings.set_tool("save-editor", table);
        let (ctx, _events_rx, _requests_rx) = tool_context(&dir, settings);
        // The design pane: the grid is laid out at 1280, and a narrower
        // window scales (the core spec, "Scaling with the width"), so the
        // checkbox sits inside the pane here (below it, the bar's content
        // runs past the clip).
        let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
        open_team_view(&mut window, &mut tool.view, 701);

        // On by default; the toggle writes the setting false, the tool's
        // other keys untouched, and leaves the session clean (a view
        // setting, not an edit).
        let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        let checkbox = node_labeled(&nodes, Role::CheckBox, label);
        assert_eq!(
            checkbox.toggled(),
            Some(accesskit::Toggled::True),
            "{label}: on by default"
        );
        press_release(&mut window, centre(checkbox), |ui| tool.view(ui, &ctx));
        assert!(
            !read(&tool.view),
            "{label}: the pointer toggle flipped the checkbox"
        );
        let table = ctx.tool_settings("save-editor");
        assert_eq!(
            table[key].as_bool(),
            Some(false),
            "{label}: the toggle wrote the setting off"
        );
        assert_eq!(
            table["unread_key"].as_integer(),
            Some(3),
            "{label}: the tool's other keys survive"
        );
        let session = tool.view.session.as_ref().unwrap();
        assert!(!session.is_dirty(), "{label}: a view setting marks nothing");
        assert!(!session.can_undo(), "{label}: and pushes no undo entry");

        // A fresh tool on the same settings: off on the first frame.
        let mut tool2 = crate::Tool::new();
        tool2.view.open(&save_path);
        open_team_view(&mut window, &mut tool2.view, 701);
        let (_, nodes, _) = window.frame(Vec::new(), |ui| tool2.view(ui, &ctx));
        let checkbox = node_labeled(&nodes, Role::CheckBox, label);
        assert_eq!(
            checkbox.toggled(),
            Some(accesskit::Toggled::False),
            "{label}: the restart reads it back"
        );

        // Open… opens the next save — the view's and the settings
        // table's key both stay false (the open lands inside a
        // `Tool::view` frame, so the frame's own write-back is the check).
        let picked = other_path.clone();
        tool2.view.open_dialog = Box::new(move |_| Some(picked.clone()));
        tool2.view.discover = Box::new(|_| Vec::new());
        let (_, nodes, _) = window.frame(Vec::new(), |ui| tool2.view(ui, &ctx));
        let open = menu_button(&nodes, "File");
        press_release(&mut window, centre(open), |ui| tool2.view(ui, &ctx));
        let (_, nodes, _) = window.frame(Vec::new(), |ui| tool2.view(ui, &ctx));
        let choose = menu_item(&nodes, "Open\u{2026}");
        press_release(&mut window, centre(choose), |ui| tool2.view(ui, &ctx));
        assert_eq!(
            tool2.view.session.as_ref().unwrap().path(),
            other_path.as_path(),
            "{label}: premise: the other save opened"
        );
        assert!(!read(&tool2.view), "{label}: the view keeps it off");
        assert_eq!(
            ctx.tool_settings("save-editor")[key].as_bool(),
            Some(false),
            "{label}: and the settings table keeps it off"
        );
    }
}

/// Each starter's medal in team 734 of the PES 2017 fixture save
/// under the official ruleset, as the AATF check reads it: two silvers
/// and two golds, the other seven no medal tier.
const TEAM_734_MEDALS: [Option<team_widgets::tactics::Medal>; 11] = {
    use team_widgets::tactics::Medal::{Gold, Silver};
    [
        None,
        None,
        None,
        None,
        None,
        None,
        Some(Silver),
        None,
        Some(Gold),
        Some(Silver),
        Some(Gold),
    ]
};

/// The stroked rects painted on `rect`, each side within 0.5: a medal
/// outline over a pitch badge or a Squad Pos cell; empty when none was
/// painted.
pub(super) fn medal_outlines(
    shapes: &[egui::epaint::ClippedShape],
    rect: egui::Rect,
) -> Vec<&egui::epaint::RectShape> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if !shape.stroke.is_empty()
                    && (shape.rect.left() - rect.left()).abs() <= 0.5
                    && (shape.rect.right() - rect.right()).abs() <= 0.5
                    && (shape.rect.top() - rect.top()).abs() <= 0.5
                    && (shape.rect.bottom() - rect.bottom()).abs() <= 0.5 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .collect()
}

/// A medal tier's outline colour, written out rather than read from
/// `Medal::colour`, so a wrong palette entry fails.
pub(super) fn medal_colour(medal: team_widgets::tactics::Medal) -> egui::Color32 {
    match medal {
        team_widgets::tactics::Medal::Gold => egui::Color32::from_rgb(0xcc, 0x99, 0x00),
        team_widgets::tactics::Medal::Silver => egui::Color32::from_rgb(0xc0, 0xc0, 0xc0),
        team_widgets::tactics::Medal::Bronze => egui::Color32::from_rgb(0x8c, 0x4a, 0x20),
    }
}

/// The `MedalKey` a frame of `view` asks the medals for: the session's
/// revision, the selected team and the active ruleset.
fn current_medal_key(view: &SaveView) -> MedalKey {
    let team = match view.selected {
        Some(Selection::Team(id)) | Some(Selection::Player(id, _)) => id,
        None => panic!("a team is selected"),
    };
    MedalKey {
        revision: view.session.as_ref().expect("an open save").revision(),
        team,
        ruleset: view
            .rules
            .as_ref()
            .expect("a frame resolved the ruleset")
            .key
            .clone(),
    }
}

/// Frames until the medal worker's answer for the current key lands
/// (bounded, so a worker that never replies fails rather than hangs).
pub(super) fn medals_landed(window: &mut Headless, view: &mut SaveView) {
    frames_until(
        window,
        view,
        |view| {
            let key = current_medal_key(view);
            view.medals.pending.is_none()
                && view
                    .medals
                    .result
                    .as_ref()
                    .is_some_and(|(held, _)| *held == key)
        },
        "the medal worker never answered",
    );
}

/// Asserts each starter's badge on a frame of `view`, once the medal
/// worker answered, carries `medals[index]`'s outline in its tier's
/// colour, or none for `None`; `when` names the step in the messages.
fn assert_medal_outlines(
    window: &mut Headless,
    view: &mut SaveView,
    medals: [Option<team_widgets::tactics::Medal>; 11],
    when: &str,
) {
    medals_landed(window, view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    assert_frame_medal_outlines(view, &nodes, &shapes, medals, when);
}

/// `assert_medal_outlines` on one drawn frame's `nodes` and `shapes`.
fn assert_frame_medal_outlines(
    view: &SaveView,
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    medals: [Option<team_widgets::tactics::Medal>; 11],
    when: &str,
) {
    let canvas = canvas_of(nodes);
    let players = team_entry(view, 734).tactics.presets[0].formations[0].players;
    for (index, medal) in medals.iter().enumerate() {
        let badge = egui::Rect::from_center_size(
            clamped_centre(canvas, players[index]),
            egui::vec2(50.0, 14.0),
        );
        match medal {
            Some(medal) => {
                let colour = medal_colour(*medal);
                let outline = medal_outlines(shapes, badge)
                    .first()
                    .copied()
                    .unwrap_or_else(|| {
                        panic!("{when}: starter {index}: no outline over his badge")
                    });
                assert_eq!(outline.stroke.width, 1.5, "{when}: the outline's width");
                assert_eq!(
                    outline.stroke_kind,
                    egui::StrokeKind::Inside,
                    "{when}: starter {index}'s outline inside the badge's edge"
                );
                assert_eq!(
                    outline.stroke.color, colour,
                    "{when}: starter {index}'s outline in the tier's colour"
                );
            }
            None => assert!(
                medal_outlines(shapes, badge).is_empty(),
                "{when}: starter {index} carries no outline"
            ),
        }
    }
}

// A starter's badge names his medal tier: each starter's badge carries
// his tier's outline inside its edge — gold, silver or bronze in the
// tier's colour — and nothing for any other tier, no tier or a failed
// check; the tiers are read through `player_tier` under the active
// ruleset, not typed. One view throughout, so the outlines follow an
// edit, its undo and another ruleset picked, not only a fresh view's
// first frame.
#[test]
fn the_badges_name_the_starters_medal_tiers() {
    use team_widgets::tactics::Medal::{Gold, Silver};
    let path = fixture(PesVersion::Pes17, "tactics_medals");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(734));
    let mut medals = TEAM_734_MEDALS;
    assert_medal_outlines(&mut window, &mut view, medals, "the first frame");

    // Starter 6, a silver, edited to Speed 99: the ruleset's tier is
    // read from the best of its rating stats, Speed among them, and 99
    // is gold's rate.
    let team = team_entry(&view, 734);
    let slot = usize::from(team.tactics.starting_eleven[6]);
    let mut edited = player_entry(&view, team.roster[slot].player_id);
    assert_ne!(edited.stats.speed, 99, "premise: a real change");
    edited.stats.speed = 99;
    view.session.as_mut().unwrap().edit_player(1, edited);
    medals[6] = Some(Gold);
    assert_medal_outlines(&mut window, &mut view, medals, "after the edit");

    assert!(view.session.as_mut().unwrap().undo(), "the edit is undone");
    medals[6] = Some(Silver);
    assert_medal_outlines(&mut window, &mut view, medals, "after the undo");

    // VTL11 picked: the outlines are its reading of the starters, read
    // here through the lib's `player_tier` under VTL11.
    let vtl11 = aatf::builtin("vtl11").expect("VTL11 is built in");
    let under_vtl11 = {
        let file = view.session.as_ref().unwrap().file();
        let reading = vtl11
            .team_reading(aatf::TeamView::new(file, 734).unwrap())
            .expect("VTL11 reads the team");
        team_entry(&view, 734).tactics.starting_eleven.map(|slot| {
            let player = reading.team().player(slot).expect("a starter");
            vtl11
                .player_tier(&reading, player)
                .expect("VTL11 reads his tier")
                .and_then(|tier| team_widgets::tactics::Medal::from_tier_id(&tier.id))
        })
    };
    assert_ne!(under_vtl11, medals, "premise: VTL11 reads them otherwise");
    view.aatf_ruleset = "vtl11".to_owned();
    assert_medal_outlines(&mut window, &mut view, under_vtl11, "under VTL11");
}

// The medals are read on a worker thread: the team view's first frame,
// drawn with the pointer held so no run starts and none can reply within
// it, draws no outline (the rules' script never ran on the UI thread);
// the release frame starts the run and the outlines show once it
// answers. An answer held for another team or another ruleset draws
// nothing.
#[test]
fn the_medals_are_read_off_the_first_frame_and_never_from_another_team_or_ruleset() {
    use team_widgets::tactics::Medal::Gold;
    let path = fixture(PesVersion::Pes17, "tactics_medals_worker");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(734));
    // The toolbar's empty end: a press there starts no gesture.
    let at = egui::pos2(1090.0, 12.0);
    let (_, nodes, shapes) = window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_frame_medal_outlines(&view, &nodes, &shapes, [None; 11], "the first frame");
    assert!(
        view.medals.pending.is_none() && view.medals.result.is_none(),
        "premise: no run started while the pointer is held"
    );

    window.frame(pointer_at(at, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(
        view.medals.pending.is_some() || view.medals.result.is_some(),
        "the run starts on the release frame"
    );
    let medals = TEAM_734_MEDALS;
    assert_medal_outlines(&mut window, &mut view, medals, "once the worker answered");

    // Another team's answer held, the pointer down again so no run
    // replaces it: the badges draw none of its outlines.
    let other = view
        .session
        .as_ref()
        .expect("the save opened")
        .file()
        .teams()
        .iter()
        .map(|team| team.id)
        .find(|&id| id != 734)
        .expect("premise: the save holds another team");
    let mut stale = current_medal_key(&view);
    stale.team = other;
    view.medals.result = Some((stale, vec![Some(Gold); 23]));
    let (_, nodes, shapes) = window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_frame_medal_outlines(&view, &nodes, &shapes, [None; 11], "another team's answer");
    assert!(
        view.medals.pending.is_none(),
        "premise: no run started while the pointer is held"
    );

    // This team's answer under another ruleset, the pointer still down.
    let mut stale = current_medal_key(&view);
    assert_ne!(stale.ruleset, "vtl11", "premise: another ruleset");
    stale.ruleset = "vtl11".to_owned();
    view.medals.result = Some((stale, vec![Some(Gold); 23]));
    let (_, nodes, shapes) = window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_frame_medal_outlines(
        &view,
        &nodes,
        &shapes,
        [None; 11],
        "another ruleset's answer",
    );
    assert!(
        view.medals.pending.is_none(),
        "premise: no run started while the pointer is held"
    );
}

// An edit re-reads the medals once it settles, and until that answer
// lands the badges keep the team's last outlines: an edit of the
// formation drawn with the pointer held, so no run starts, keeps every
// starter's outline, and the re-read shows the same ones.
#[test]
fn an_edit_keeps_the_medal_outlines_until_the_re_read_lands() {
    let path = fixture(PesVersion::Pes17, "tactics_medals_edit");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(734));
    let medals = TEAM_734_MEDALS;
    assert_medal_outlines(&mut window, &mut view, medals, "before the edit");

    // The toolbar's empty end: a press there starts no gesture, so the
    // edit does not settle while it is held.
    let at = egui::pos2(1090.0, 12.0);
    let before = view.session.as_ref().unwrap().revision();
    let mut team = team_entry(&view, 734);
    // Starter 6, a silver, moved sideways on preset 1's first formation.
    let x = &mut team.tactics.presets[0].formations[0].players[6].x;
    *x = if *x > 20 { *x - 10 } else { *x + 10 };
    view.session.as_mut().unwrap().edit_team(1, team);
    let (_, nodes, shapes) = window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_ne!(
        view.session.as_ref().unwrap().revision(),
        before,
        "premise: the edit moved the revision"
    );
    assert!(
        view.medals.pending.is_none(),
        "premise: no run started while the pointer is held"
    );
    assert!(
        view.medals
            .result
            .as_ref()
            .is_some_and(|(held, _)| held.revision == before),
        "premise: the held answer is the revision before the edit's"
    );
    assert_frame_medal_outlines(&view, &nodes, &shapes, medals, "while the re-read waits");

    window.frame(pointer_at(at, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_medal_outlines(&mut window, &mut view, medals, "once the re-read landed");
}

// Opening another save drops the medals with the rest of the old save's
// state: on the same team the first frame, drawn with the pointer held
// so no run starts and none can reply within it, paints no outline —
// the answer the badges would hold was the previous save's — and the
// new save's run paints them back once it lands.
#[test]
fn opening_another_save_keeps_no_medal_outlines_from_the_previous_one() {
    let path = fixture(PesVersion::Pes17, "tactics_medals_open");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(734));
    let medals = TEAM_734_MEDALS;
    assert_medal_outlines(&mut window, &mut view, medals, "before the second open");

    // The same fixture opened again: the point is the open, not the
    // file.
    open_again(&mut view, &path);
    view.selected = Some(Selection::Team(734));

    // The toolbar's empty end: a press there starts no gesture, so no
    // run starts and no reply can land inside the frame.
    let at = egui::pos2(1090.0, 12.0);
    let (_, nodes, shapes) = window.frame(pointer_at(at, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(
        view.medals.result.is_none() && view.medals.pending.is_none(),
        "the previous save's medals went with it"
    );
    assert_frame_medal_outlines(&view, &nodes, &shapes, [None; 11], "the second open");

    window.frame(pointer_at(at, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert_medal_outlines(
        &mut window,
        &mut view,
        medals,
        "once the new save's run landed",
    );
}

// The badge's right end shows the starter's overall at the position his
// slot fields him at, read off his record: every starter's number
// equals his record's `overall_at` at his slot's position.
#[test]
fn the_pitch_badges_show_each_starters_overall_from_his_record() {
    let path = fixture(PesVersion::Pes17, "tactics_overalls");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(734));
    let team = team_entry(&view, 734);
    let players = team.tactics.presets[0].formations[0].players;
    let expected: Vec<u8> = (0..11)
        .map(|index| {
            let roster_slot = usize::from(team.tactics.starting_eleven[index]);
            let player = player_entry(&view, team.roster[roster_slot].player_id);
            player
                .overall_at(players[index].position)
                .expect("a position byte is never past CF")
        })
        .collect();
    assert!(
        expected
            .iter()
            .collect::<std::collections::HashSet<_>>()
            .len()
            >= 2,
        "premise: at least two starters' overalls differ ({expected:?})"
    );

    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let canvas = canvas_of(&nodes);
    for (index, slot) in players.iter().enumerate() {
        let badge =
            egui::Rect::from_center_size(clamped_centre(canvas, *slot), egui::vec2(50.0, 14.0));
        let number = shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape)
                    if (shape.pos.x + shape.galley.size().x - (badge.right() - 2.0)).abs()
                        <= 0.5
                        && (shape.pos.y + shape.galley.size().y / 2.0 - badge.center().y).abs()
                            <= 0.5 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .next()
            .unwrap_or_else(|| panic!("starter {index}: no number at his badge's right end"));
        assert_eq!(
            number.galley.job.text,
            expected[index].to_string(),
            "starter {index}'s overall at his slot's position"
        );
    }
}

// The positions a held marker lights come from the player's playable
// ratings, B or better, moved from the record's order (CF first, GK last)
// to the position byte's. The PES 17 save's Housefires (72115, team 721)
// is rated LB A and LMF B: his row's `rated` is true at LB (2) and LMF (6)
// alone. An empty roster slot's is `None`.
#[test]
fn the_tactics_rows_mark_the_positions_a_player_is_rated_a_or_b_at() {
    let file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    let team = file.team(721).expect("team 721 is in the fixture");
    let housefires = file.player(72115).expect("Housefires is in the fixture");
    assert_eq!(
        housefires.positions.playable,
        [0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 2, 0, 0],
        "premise: LMF B and LB A, C elsewhere, in the record's order"
    );
    assert!(
        team.roster.iter().any(|slot| slot.player_id == 72115),
        "premise: he is on team 721's roster"
    );
    let mut expected = [false; 13];
    expected[2] = true;
    expected[6] = true;
    assert_eq!(
        crate::view::tactics::roster_slot(Some(housefires)).4,
        Some(expected),
        "LB and LMF alone"
    );
    let empty = team
        .roster
        .iter()
        .find(|slot| file.player(slot.player_id).is_none())
        .expect("team 721 has an empty roster slot");
    assert_eq!(
        crate::view::tactics::roster_slot(file.player(empty.player_id)).4,
        None,
        "an empty slot: no ratings"
    );
}

// The maintainer's round trip on the PES 17 fixture's real team 701,
// whose attack 1 the save holds as Unassigned over the game's own target
// byte: Hug the Touchline picked marks an unsaved change, and Unassigned
// picked again puts back the target byte as opened, so nothing is left
// unsaved and no team row reads "No target -> No target".
#[test]
fn an_instruction_picked_back_to_its_opened_one_leaves_nothing_unsaved() {
    let path = fixture(PesVersion::Pes17, "instruction_round_trip_701");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(1600.0, 1400.0);
    view.selected = Some(Selection::Team(701));
    let attack_1 = |view: &SaveView| {
        team_entry(view, 701).tactics.presets[0]
            .attack_instructions
            .as_ref()
            .expect("PES 17 stores instructions")[0]
    };
    let encode = |inst| {
        pes_savefile::schema::instruction::encode(PesVersion::Pes17, inst)
            .expect("PES 17 stores it")
    };
    let opened = attack_1(&view);
    assert_eq!(
        opened.instruction,
        encode(Instruction::Off),
        "premise: attack 1 is Unassigned"
    );
    assert_ne!(
        opened.player,
        u8::MAX,
        "premise: its target byte is not 255"
    );
    assert!(!view.is_dirty(), "premise: nothing unsaved");

    // Each pick opens attack 1's combo and takes the item below it, in its
    // column: a join chip elsewhere may read "Unassigned" too.
    let mut pick = |view: &mut SaveView, label: &str| {
        let nodes = draw(&mut window, view);
        let combo = instruction_combos(&nodes)[0][0]
            .bounds()
            .expect("the combo's bounds");
        click(&mut window, instruction_combos(&nodes)[0][0], view);
        let (_, ids, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let item = ids
            .iter()
            .find(|(_, node)| {
                node.role() == Role::Button
                    && node.label() == Some(label)
                    && node.bounds().is_some_and(|b| {
                        b.y0 > combo.y0 && b.x0 >= combo.x0 - 1.0 && b.x0 <= combo.x1
                    })
            })
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("the popup's {label:?} item"));
        action_click(&mut window, view, item);
    };

    pick(&mut view, "Hug the Touchline");
    assert_eq!(
        attack_1(&view).instruction,
        encode(Instruction::HugTheTouchline),
        "premise: Hug the Touchline picked"
    );
    assert!(view.is_dirty(), "the first pick is an unsaved change");

    pick(&mut view, "Unassigned");
    assert_eq!(attack_1(&view), opened, "attack 1 is back as opened");
    assert!(!view.is_dirty(), "the round trip leaves nothing unsaved");
    let changes = view
        .session
        .as_ref()
        .unwrap()
        .unsaved_changes()
        .expect("the changes read");
    assert!(changes.teams.is_empty(), "no team row: {:?}", changes.teams);
}

// SE-GUI-110
#[test]
fn the_pitch_draws_the_install_s_own_pitch_texture() {
    let dir = crate::test_support::scratch("tactics_pitch_texture");
    let path = dir.join("EDIT00000000");
    std::fs::write(&path, fixture_save(PesVersion::Pes21)).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let folder = crate::test_support::pes_folder("tactics_pitch_pes", &[]);
    crate::test_support::game_pitch(&folder);
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    open_team_view(&mut window, &mut view, 701);
    view.select_portraits(&window.ctx, &folder, PesVersion::Pes21);

    // The worker's answer lands: `tactics.turf` is the served texture.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    let (_, nodes, shapes) = loop {
        let frame = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        if view.tactics.turf.is_some() {
            break frame;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "no pitch texture in 120 s"
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    };
    let turf = view.tactics.turf.expect("the served texture");
    let canvas = canvas_of(&nodes);
    let canvas_rect = egui::Rect::from_min_max(
        egui::pos2(canvas.x0 as f32, canvas.y0 as f32),
        egui::pos2(canvas.x1 as f32, canvas.y1 as f32),
    );
    // The served texture paints the canvas whole, under the markers.
    assert!(
        shapes.iter().any(|clipped| matches!(&clipped.shape,
            egui::Shape::Rect(shape)
                if shape.fill_texture_id() == turf && shape.rect == canvas_rect)),
        "the install's pitch texture over the canvas"
    );
}
