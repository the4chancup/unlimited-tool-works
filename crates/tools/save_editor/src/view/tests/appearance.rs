use pes_savefile::model::PlayerMotion;
use pes_savefile::schema::ingame_face::IngameFaceField;
use studio_core::StudioTool;

use super::*;

/// The node of the Appearance section's "Edit aesthetics anyway" switch.
fn edit_anyway(nodes: &[accesskit::Node]) -> &accesskit::Node {
    only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::CheckBox && node.label() == Some("Edit aesthetics anyway")
            })
            .collect(),
        "the Edit aesthetics anyway switch",
    )
}

/// The locked section drawn on `version` under "Aesthetics from exports": a
/// fresh `SaveView` on the Appearance section of `version`'s fixture, one
/// frame's nodes in, window and view back.
fn locked_section(version: PesVersion, test: &str) -> (SaveView, Headless, Vec<accesskit::Node>) {
    let path = fixture(version, test);
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_appearance(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    (view, window, nodes)
}

// SE-GUI-07
#[test]
fn the_section_is_locked_on_a_fox_save_until_the_switch_unlocks_it() {
    let (mut view, mut window, nodes) = locked_section(PesVersion::Pes21, "appearance_lock_fox");

    // Locked: the ownership line with the patch step and the Apply
    // aesthetics patch link, every control of the groups disabled, the
    // switch the one that is not (Presentation's two lock with the rest:
    // the group sits under the lock like the others).
    assert!(
        label_value(
            &nodes,
            "The team's export owns the aesthetics, so edit its settings.toml (or its ingame_face.toml, for the face, hair and iris), recompile, then apply the patch."
        ),
        "the ownership line"
    );
    let sentence = nodes
        .iter()
        .find(|node| {
            node.value()
                .is_some_and(|value| value.starts_with("The team's export"))
        })
        .and_then(accesskit::Node::bounds)
        .expect("the ownership line's bounds");
    let link = nodes
        .iter()
        .find(|node| node.label() == Some("Apply aesthetics patch"))
        .and_then(accesskit::Node::bounds)
        .expect("the patch link");
    assert_eq!(link.x0, sentence.x0, "the link starts a row of its own");
    assert!(
        (link.y0 - sentence.y1).abs() < 1.0,
        "the link's row follows the sentence as its next line: {link:?} under {sentence:?}"
    );
    // The self-labeled controls (checkboxes, the switch, a swatch, the
    // button) and the label/pair ones (a Label node beside its control).
    for (label, role) in [
        ("Face", Role::CheckBox),
        ("Motion", Role::CheckBox),
        ("Edit aesthetics anyway", Role::CheckBox),
        ("Skin Light", Role::ColorWell),
        ("Randomize", Role::Button),
    ] {
        let control = nodes
            .iter()
            .find(|node| node.role() == role && node.label() == Some(label))
            .unwrap_or_else(|| panic!("the {label} control"));
        assert_eq!(
            control.is_disabled(),
            label != "Edit aesthetics anyway",
            "{label}"
        );
    }
    for (label, role) in [
        ("Chest", Role::SpinButton),
        ("Corner kick", Role::SpinButton),
        ("Goal celebration 1", Role::SpinButton),
        ("Star rating", Role::SpinButton),
        ("Playing attitude", Role::SpinButton),
        ("Boots ID", Role::SpinButton),
        ("Copy from ID", Role::SpinButton),
        ("Sleeves", Role::ComboBox),
        ("Outfielder gloves", Role::ComboBox),
        ("Gloves color", Role::ComboBox),
        ("Shirttail out", Role::CheckBox),
        ("Ankle taping", Role::CheckBox),
    ] {
        let control = right_of_label(&nodes, label, role)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("the {label} control"));
        assert!(control.is_disabled(), "{label}");
    }

    // On: the note warns a later patch might overwrite hand edits, and the
    // controls draw enabled. The switch sits below the fold: its click goes
    // through the AccessKit action.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (anyway, _) = pairs
        .iter()
        .find(|(_, node)| {
            node.role() == Role::CheckBox && node.label() == Some("Edit aesthetics anyway")
        })
        .expect("the Edit aesthetics anyway switch");
    action_click(&mut window, &mut view, *anyway);
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Chest")
    });
    assert!(
        label_value(
            &nodes,
            "A later patch might overwrite whatever is edited by hand."
        ),
        "the note"
    );
    let chest = right_of_label(&nodes, "Chest", Role::SpinButton)
        .first()
        .copied()
        .expect("the Chest control");
    assert!(!chest.is_disabled(), "unlocked, Chest is enabled");

    // A physique edit lands in the session's player as one undo step
    // (shown -7 to 7, stored +7: typed 5 stores 12).
    assert_eq!(
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .chest,
        7,
        "premise: Chest stores 7 (shown 0)"
    );
    click(&mut window, chest, &mut view);
    window.frame(vec![egui::Event::Text("5".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .appearance
            .chest,
        12,
        "typed 5 stores 12"
    );
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");

    // A fresh view (the tool's next start) is locked again; the same view
    // opening another save keeps the switch on.
    let path = fixture(PesVersion::Pes21, "appearance_lock_fox_fresh");
    let mut fresh = SaveView::new();
    fresh.open(&path);
    fresh.aesthetics_from_exports = true;
    open_appearance(&mut window, &mut fresh);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut fresh, &|| Vec::new()));
    assert!(
        right_of_label(&nodes, "Chest", Role::SpinButton)[0].is_disabled(),
        "the next start is locked again"
    );

    let other = fixture(PesVersion::Pes21, "appearance_lock_fox_other");
    view.open(&other);
    open_appearance(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !right_of_label(&nodes, "Chest", Role::SpinButton)[0].is_disabled(),
        "opening another save keeps it unlocked"
    );

    // The link opens the patch panel. It may sit above the fold: its click
    // goes through the AccessKit action.
    assert_ne!(view.panel, Some(Panel::Patch), "premise: no panel open");
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (link, _) = pairs
        .iter()
        .find(|(_, node)| node.label() == Some("Apply aesthetics patch"))
        .expect("the patch link");
    action_click(&mut window, &mut view, *link);
    assert_eq!(view.panel, Some(Panel::Patch), "the link opens the panel");
}

// SE-GUI-07
#[test]
fn the_section_is_locked_on_a_pre_fox_save_with_the_patch_step() {
    let (mut view, mut window, nodes) = locked_section(PesVersion::Pes17, "appearance_lock_prefox");

    // Locked: the pre-Fox ownership line carries the patch step and the
    // Apply aesthetics patch link (disabled controls' hover is the same
    // sentence).
    assert!(
        label_value(
            &nodes,
            "The team's export owns the aesthetics, so edit its settings.toml (or its ingame_face.toml, for the face, hair and iris), recompile, then apply the patch."
        ),
        "the pre-Fox ownership line"
    );
    assert!(
        nodes
            .iter()
            .any(|node| node.label() == Some("Apply aesthetics patch")),
        "the patch link"
    );
    assert!(
        right_of_label(&nodes, "Chest", Role::SpinButton)[0].is_disabled(),
        "locked on PES 17 too"
    );
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Chest")
    });
    let ownership_hover = right_of_label(&nodes, "Chest", Role::SpinButton)[0];
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(ownership_hover), "The team's export"),
        Some(
            "The team's export owns the aesthetics, so edit its settings.toml (or its ingame_face.toml, for the face, hair and iris), recompile, then apply the patch."
                .to_string()
        ),
        "the disabled controls' hover is the ownership line"
    );

    // On: the note warns a later patch might overwrite hand edits. The switch
    // sits above the fold again after the scroll: its click goes through
    // the AccessKit action.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let (anyway, _) = pairs
        .iter()
        .find(|(_, node)| {
            node.role() == Role::CheckBox && node.label() == Some("Edit aesthetics anyway")
        })
        .expect("the Edit aesthetics anyway switch");
    let label = |nodes: &[accesskit::Node], text: &str| {
        let node = nodes.iter().find(|node| node.value() == Some(text));
        node.and_then(accesskit::Node::bounds)
            .unwrap_or_else(|| panic!("{text}"))
    };
    let locked: Vec<_> = pairs.iter().map(|(_, node)| node.clone()).collect();
    let switch = node_labeled(&locked, Role::CheckBox, "Edit aesthetics anyway")
        .bounds()
        .expect("the switch's bounds");
    action_click(&mut window, &mut view, *anyway);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let note = label(
        &nodes,
        "A later patch might overwrite whatever is edited by hand.",
    );
    assert!(
        note.x0 > switch.x1 && note.y0 < switch.y1 && switch.y0 < note.y1,
        "the note {note:?} is right of the switch {switch:?}"
    );
    assert_eq!(
        label(&nodes, "Strip style"),
        label(&locked, "Strip style"),
        "the note moves nothing under it"
    );
    assert!(
        !right_of_label(&nodes, "Chest", Role::SpinButton)[0].is_disabled(),
        "unlocked on PES 17 too"
    );
    // PES 17 still has the base-copy flag, enabled with the rest.
    let base_copy = nodes
        .iter()
        .find(|node| node.role() == Role::CheckBox && node.label() == Some("Base copy"))
        .expect("the Base copy flag on PES 17");
    assert!(!base_copy.is_disabled(), "PES 17 holds the flag");
}

// SE-GUI-06
#[test]
fn the_gated_star_and_attitude_draw_disabled_in_place_on_pes17() {
    // The Presentation group's half of the scenario (the stronger hand's
    // is the Abilities test): star and playing attitude draw in the
    // Appearance screen, disabled `-` with the `PES NN+` tooltip on PES 17,
    // enabled in the same rects on PES 21.
    let bounds_of = |version: PesVersion, test: &str| {
        let path = fixture(version, test);
        let mut view = SaveView::new();
        view.open(&path);
        let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
        open_appearance(&mut window, &mut view);
        // The group's controls sit below the fold: the hovers need them
        // inside the scroll's clip (the attitude's row is the lower one).
        scroll_into_view(&mut window, &mut view, |node| {
            node.role() == Role::Label && node.value() == Some("Playing attitude")
        });
        let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let star = control_right_of(&nodes, "Star rating")
            .bounds()
            .expect("bounds");
        let attitude = control_right_of(&nodes, "Playing attitude")
            .bounds()
            .expect("bounds");
        (view, window, nodes, shapes, (star, attitude))
    };
    let (mut view17, mut window17, _nodes17, _shapes17, (star17, attitude17)) =
        bounds_of(PesVersion::Pes17, "gated_presentation_17");
    let (_view21, _window21, nodes21, shapes21, (star21, attitude21)) =
        bounds_of(PesVersion::Pes21, "gated_presentation_21");

    let visuals = window17.ctx.style_of(window17.ctx.theme()).visuals.clone();
    let text_color = visuals.text_color();
    let dimmed = dimmed_text_color(&visuals);
    assert_ne!(
        dimmed, text_color,
        "premise: the disabled grey is not the normal text colour"
    );
    for (control, tooltip) in [("Star rating", "PES 19+"), ("Playing attitude", "PES 20+")] {
        // Each hover needs its own dash inside the clip: scrolling for one
        // can push the other out.
        scroll_into_view(&mut window17, &mut view17, |node| {
            node.role() == Role::Label && node.value() == Some(control)
        });
        let (_, nodes, shapes) =
            window17.frame(Vec::new(), |ui| show(ui, &mut view17, &|| Vec::new()));
        let button = disabled_dash(&nodes, control);
        assert_eq!(
            tooltip_after_hover(&mut window17, &mut view17, centre(button)),
            Some(tooltip.to_string()),
            "{control}'s tooltip"
        );
        // The label is dimmed with its `-` and answers the same hover.
        assert_eq!(
            painted_label_color(&nodes, &shapes, control),
            dimmed,
            "{control}'s label dimmed with its `-`"
        );
        let label = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(control))
            .expect("the gated label");
        assert_eq!(
            tooltip_after_hover(&mut window17, &mut view17, centre(label)),
            Some(tooltip.to_string()),
            "{control}'s label answers a hover with the same version"
        );
    }
    for label in ["Star rating", "Playing attitude"] {
        assert!(
            !control_right_of(&nodes21, label).is_disabled(),
            "{label} is enabled on PES 21"
        );
        assert_eq!(
            painted_label_color(&nodes21, &shapes21, label),
            text_color,
            "{label} stored on PES 21 paints the normal text colour"
        );
    }
    assert_eq!(star17, star21, "the Star control's rect");
    assert_eq!(
        attitude17, attitude21,
        "the Playing attitude control's rect"
    );
}

// SE-GUI-07
#[test]
fn the_presentation_group_locks_with_the_groups_below_the_ownership_line() {
    // Locked PES 21: the group's two controls draw disabled under the
    // ownership line like every other group's, the line itself first over
    // Full Player Customization's title; the switch on, a Star edit lands
    // as one undoable edit.
    let (mut view, mut window, nodes) = locked_section(PesVersion::Pes21, "presentation_locked");
    let ownership_y = nodes
        .iter()
        .find(|node| {
            node.role() == Role::Label
                && node
                    .value()
                    .is_some_and(|v| v.starts_with("The team's export owns"))
        })
        .and_then(accesskit::Node::bounds)
        .map(|bounds| bounds.y0)
        .expect("the ownership line");
    assert!(
        ownership_y < label_bounds(&nodes, "Full Player Customization").y0,
        "the ownership line stands above Full Player Customization's title"
    );
    for label in ["Star rating", "Playing attitude"] {
        let control = right_of_label(&nodes, label, Role::SpinButton)
            .into_iter()
            .next()
            .unwrap_or_else(|| panic!("the {label} control"));
        assert!(control.is_disabled(), "{label} is locked with the rest");
        assert!(
            control.bounds().expect("bounds").y0 > ownership_y,
            "{label} sits under the ownership line"
        );
    }

    // The switch on: the group's controls edit like the rest.
    view.edit_aesthetics = true;
    let star_of = |view: &SaveView| {
        view.session
            .as_ref()
            .unwrap()
            .file()
            .player(70101)
            .unwrap()
            .stats
            .star
    };
    assert_eq!(star_of(&view), Some(0), "premise: star 0");
    let nodes = scroll_into_view(&mut window, &mut view, |node| {
        node.role() == Role::Label && node.value() == Some("Star rating")
    });
    let star = right_of_label(&nodes, "Star rating", Role::SpinButton)
        .first()
        .copied()
        .expect("the Star control");
    click(&mut window, star, &mut view);
    window.frame(vec![egui::Event::Text("5".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(star_of(&view), Some(5), "the typed star stores");
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(star_of(&view), Some(0), "the undo restores it");
}

mod controls;
mod layout;
