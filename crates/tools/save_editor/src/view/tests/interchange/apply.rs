use super::*;

/// The panel's node of `role` labeled `label`, with its bounds.
fn bounds_of(
    window: &mut Headless,
    view: &mut SaveView,
    role: Role,
    label: &str,
) -> accesskit::Rect {
    panel_node(window, view, role, label)
        .and_then(|node| node.bounds())
        .unwrap_or_else(|| panic!("the {label:?} {role:?} has bounds"))
}

/// Before Apply no line says the changes stay unsaved; after it the
/// Applied line reads `Applied <file>. The changes stay unsaved until you
/// click Save.`, and a Save takes it away — the sentence shows when it is
/// true.
#[test]
fn the_unsaved_sentence_shows_only_on_the_applied_line() {
    let (mut view, mut window) = open_on(PesVersion::Pes19, "interchange_unsaved_line", THREE);
    let co = export(&view, CO);
    picked(&mut window, &mut view, "co.toml", co.as_bytes());
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.iter().any(|line| line.starts_with("Sections")),
        "premise: the file is staged: {lines:#?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("stay unsaved")),
        "no stay-unsaved line before Apply: {lines:#?}"
    );

    apply(&mut window, &mut view);
    let lines = panel_lines(&mut window, &mut view);
    assert_eq!(
        lines.last().map(String::as_str),
        Some("Applied co.toml. The changes stay unsaved until you click Save."),
        "{lines:#?}"
    );

    // Saved, the changes no longer stay unsaved: the team holds the file.
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    assert!(
        !view.session.as_ref().unwrap().is_dirty(),
        "premise: the save was written"
    );
    let lines = panel_lines(&mut window, &mut view);
    assert_eq!(
        lines.last().map(String::as_str),
        Some("The team already holds every value of the chosen sections."),
        "{lines:#?}"
    );
}

/// The Applied line belongs to the team the file was applied onto: with
/// another team selected the panel shows none, and back on the first,
/// the save unchanged since, it stands again. The file was exported from
/// /co/, which the import renamed /3/ to as well: only /co/'s own id
/// tells the line keyed by id from one keyed by name.
#[test]
fn the_applied_line_stands_only_under_the_team_applied_onto() {
    let (mut view, mut window) = open_on(PesVersion::Pes19, "interchange_applied_team", THREE);
    let co = export(&view, CO);
    picked(&mut window, &mut view, "co.toml", co.as_bytes());
    apply(&mut window, &mut view);
    let applied = "Applied co.toml. The changes stay unsaved until you click Save.".to_owned();
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.contains(&applied),
        "premise: applied onto /3/: {lines:#?}"
    );

    view.selected = Some(Selection::Team(CO));
    let lines = panel_lines(&mut window, &mut view);
    assert!(
        lines.iter().any(|line| line.starts_with("Sections")),
        "premise: the file staged onto another team: {lines:#?}"
    );
    assert!(
        !lines.iter().any(|line| line.starts_with("Applied")),
        "no Applied line under a team the file was not applied onto: {lines:#?}"
    );

    view.selected = Some(Selection::Team(THREE));
    let lines = panel_lines(&mut window, &mut view);
    assert!(lines.contains(&applied), "back on /3/: {lines:#?}");
}

/// One section applied, then one that was not ticked along with it: the
/// Applied line goes, whether that section can be applied or is refused,
/// and is back once it is unticked.
// SE-GUI-67
#[test]
fn the_applied_line_goes_while_a_section_not_applied_is_ticked() {
    let applied = "Applied co.toml. The changes stay unsaved until you click Save.".to_owned();
    for (test, long_name, left_out) in [
        ("interchange_applied_then_other", false, "Aesthetics"),
        ("interchange_applied_then_refused", true, "Stats"),
    ] {
        let (mut view, mut window) = open_on(PesVersion::Pes19, test, THREE);
        let mut co = export(&view, CO);
        if long_name {
            let line = "name = \"/co/\"";
            assert_eq!(co.matches(line).count(), 1, "premise: [team] name");
            co = co.replacen(line, &format!("name = \"{}\"", "X".repeat(200)), 1);
        }
        picked(&mut window, &mut view, "co.toml", co.as_bytes());
        toggle(&mut window, &mut view, left_out);
        apply(&mut window, &mut view);
        let lines = panel_lines(&mut window, &mut view);
        assert!(lines.contains(&applied), "{left_out}: {lines:#?}");

        toggle(&mut window, &mut view, left_out);
        assert_eq!(
            apply_button(&mut window, &mut view).is_disabled(),
            long_name,
            "premise: {left_out} is refused only with the long name"
        );
        let lines = panel_lines(&mut window, &mut view);
        assert!(
            !lines.iter().any(|line| line.starts_with("Applied")),
            "{left_out} was not applied: {lines:#?}"
        );

        toggle(&mut window, &mut view, left_out);
        let lines = panel_lines(&mut window, &mut view);
        assert!(lines.contains(&applied), "{left_out}, back: {lines:#?}");
    }
}

/// Apply ends the Sections row at its right edge, its centre on the
/// Sections label's line — not beside the boxes on a row of its own.
#[test]
fn apply_ends_the_sections_row_at_its_right_edge() {
    let (mut view, mut window) = open_on(PesVersion::Pes19, "interchange_apply_row", CO);
    let co = export(&view, CO);
    picked(&mut window, &mut view, "co.toml", co.as_bytes());
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let panel = bounds_of(&mut window, &mut view, Role::Window, TITLE);
    let apply = bounds_of(&mut window, &mut view, Role::Button, "Apply");
    // The Sections row's right edge is the panel's content right edge:
    // the window frame's margin and stroke in from its bounds.
    let inset = f64::from(
        egui::Frame::window(&window.ctx.global_style())
            .total_margin()
            .right,
    );
    assert!(
        (apply.x1 - (panel.x1 - inset)).abs() <= 1.5,
        "Apply's right {apply:?} at the row's right ({})",
        panel.x1 - inset
    );

    // Its centre on the Sections label's line.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let nodes: Vec<accesskit::Node> = nodes_in_window(&pairs, TITLE)
        .into_iter()
        .map(|(_, node)| node.clone())
        .collect();
    let sections = nodes
        .iter()
        .find(|node| {
            node.role() == Role::Label && node.value().is_some_and(|v| v.starts_with("Sections"))
        })
        .and_then(accesskit::Node::bounds)
        .expect("the Sections label");
    let apply_centre = (apply.y0 + apply.y1) / 2.0;
    let label_centre = (sections.y0 + sections.y1) / 2.0;
    assert!(
        (apply_centre - label_centre).abs() <= 1.5,
        "Apply's centre {apply_centre} on the Sections label's line {label_centre}"
    );
}
