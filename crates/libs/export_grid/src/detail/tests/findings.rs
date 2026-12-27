use super::*;

// TC-GUI-09
#[test]
fn many_findings_scroll_inside_a_window_that_stays_on_screen() {
    let mut scene = Scene::new();
    scene.window.screen = vec2(1280.0, 780.0);
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });

    // A window whose findings fit keeps its size and shows no scroll bar.
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    assert_eq!(window_rect(&drawn).height(), 457.0, "a window that fits");

    // Thirty findings on the label: the window, its buttons included, stays on screen, and takes
    // its full height before any other input.
    scene.rows[0].label.messages = warnings(30);
    let (_, drawn) = scene.click(at.label);
    let window = window_rect(&drawn);
    for button in ["Open folder", "Copy messages"] {
        let button = drawn.one(button);
        assert!(
            button.bottom() <= 780.0,
            "{button:?} inside the screen: {button:?}"
        );
    }
    assert_eq!(
        window.bottom(),
        780.0,
        "the window ends at the screen's bottom: {window:?}"
    );

    // The last finding is reached by scrolling the findings.
    let last = || drawn.one("slot=30");
    assert!(
        last().top() > window.bottom(),
        "premise: the last finding starts below: {:?}",
        last()
    );
    let findings = drawn.one("slot=01").center();
    scene.frame(wheel(findings, vec2(0.0, -6000.0)));
    scene.wait(1.0);
    scene.idle();
    let drawn = scene.idle();
    let window = window_rect(&drawn);
    let last = drawn.one("slot=30");
    assert!(
        window.contains(last.center()) && last.bottom() < drawn.one("Open folder").top(),
        "the last finding in the drawn area: {last:?}"
    );
}

// TC-GUI-09
#[test]
fn each_cell_s_findings_scroll_by_themselves() {
    let mut scene = Scene::new();
    scene.window.ctx.global_style_mut(|style| {
        style.scroll_animation = egui::style::ScrollAnimation::none();
    });
    let cells = ["p1", "p2"].map(|text| cell(text, "Players/01 - A", warnings(30)));
    scene.rows = vec![look_row(cells.into())];
    let drawn = scene.settled();
    let [one, other] = ["p1", "p2"].map(|text| drawn.one(text).center());
    let (_, drawn) = scene.click(one);
    let top = drawn.one("slot=01").top();
    // To its end, where it stops.
    scene.frame(wheel(drawn.one("slot=01").center(), vec2(0.0, -6000.0)));
    scene.wait(1.0);
    scene.idle();
    let scrolled = scene.idle().one("slot=01").top();
    assert!(scrolled < top, "premise: scrolled");

    let (_, drawn) = scene.click(other);
    assert_eq!(drawn.one("slot=01").top(), top, "the other's, at its top");
    let (_, drawn) = scene.click(one);
    assert_eq!(drawn.one("slot=01").top(), scrolled, "where it was left");
}

#[test]
fn many_paths_scroll_and_leave_the_buttons_on_screen() {
    let mut scene = Scene::new();
    scene.rows = vec![look_row(vec![Cell {
        from: (1..=60).map(|file| format!("Old/{file:02}")).collect(),
        ..cell("p1", "", Vec::new())
    }])];
    let at = scene.settled().one("p1").center();
    let (_, drawn) = scene.click(at);
    let screen = scene.window.screen.y;
    assert!(
        drawn.one("Old/60").top() > screen,
        "premise: too many to fit"
    );
    assert_eq!(window_rect(&drawn).bottom(), screen);
    assert!(drawn.one("Open folder").bottom() <= screen);
}

// TC-GUI-09
#[test]
fn each_finding_starts_with_its_severity_left_of_its_code() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let code = drawn.one("fpc_conflict");
    let label = severity_label(&drawn, "Error", code);
    assert!(label.right() <= code.left(), "{label:?} left of {code:?}");
}

// The cell reports the later code first: the sort's tie-break by code, not the
// findings' order in the cell, decides which stands above.
// TC-GUI-09
#[test]
fn two_findings_of_one_severity_stand_by_code() {
    let mut scene = Scene::new();
    scene.rows[0].label.messages = vec![
        finding(
            "shared_folder_orphaned",
            Severity::Warning,
            folder("Boots/Solo"),
            &[],
        ),
        finding(
            "file_not_used",
            Severity::Warning,
            folder("Boots/Solo"),
            &[],
        ),
    ];
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.label);
    let used = drawn.one("file_not_used");
    let orphaned = drawn.one("shared_folder_orphaned");
    assert!(used.top() < orphaned.top(), "{used:?} over {orphaned:?}");
}

// TC-GUI-09
#[test]
fn a_passed_through_finding_s_window_says_kept_anyway() {
    let mut scene = Scene::new();
    scene.rows[0].label.messages = vec![
        disposed(
            finding(
                "file_not_used",
                Severity::Warning,
                folder("Boots/Solo"),
                &[],
            ),
            Disposition::PassedThrough,
        ),
        disposed(
            finding(
                "fpc_conflict",
                Severity::Error,
                folder("Players/03 - B"),
                &[],
            ),
            Disposition::DropFolder,
        ),
    ];
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.label);
    drawn.one("Kept anyway.");
    drawn.one("The folder is left out. Keep one marker.");
    assert!(drawn.all("The file is left out.").is_empty());
}

// TC-GUI-09
#[test]
fn a_catalog_text_s_code_spans_paint_in_the_monospace_font() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let shape =
        crate::testing::text_shape(&drawn, "A player folder holds both fpc_on and fpc_off.");
    let job = &shape.galley.job;
    assert_eq!(job.sections.len(), 5, "text and code spans: {job:?}");
    for section in &job.sections {
        let text = section.byte_range.slice(&job.text);
        let expected = if matches!(text, "fpc_on" | "fpc_off") {
            egui::FontFamily::Monospace
        } else {
            egui::FontFamily::Proportional
        };
        assert_eq!(section.format.font_id.family, expected, "{text:?}");
    }
}

// TC-GUI-09
#[test]
fn a_roster_or_an_export_finding_s_place_line_says_what_it_is_about() {
    let mut scene = Scene::new();
    scene.rows[0].label.messages = vec![
        finding(
            "players_txt_slot_invalid",
            Severity::Warning,
            Scope::RosterEntry {
                export_id: ExportId(1),
                file: ScopePath::new("players.txt").unwrap(),
                line: 2,
                slot: Some(24),
            },
            &[],
        ),
        finding(
            "export_identified",
            Severity::Info,
            Scope::Export {
                export_id: ExportId(1),
            },
            &[],
        ),
    ];
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.label);

    // A finding about a roster line names its file and line under its code.
    let code = drawn.one("players_txt_slot_invalid");
    let place = drawn.one("players.txt line 2");
    assert!(place.top() > code.top(), "{place:?} under {code:?}");

    // A finding about the export as a whole has no place line: nothing is
    // drawn between its code and the buttons, where one would stand.
    let window = window_rect(&drawn);
    let identified = drawn.one("export_identified");
    let first_button = ["Open folder", "Copy messages"]
        .map(|text| drawn.one(text).top())
        .into_iter()
        .fold(f32::INFINITY, f32::min);
    let texts: Vec<Rect> = drawn
        .nodes
        .iter()
        .filter(|node| node.role() != egui::accesskit::Role::TextRun)
        .filter(|node| node.value().is_some() || node.label().is_some())
        .map(crate::testing::bounds)
        .filter(|rect| window.contains(rect.center()))
        .filter(|rect| rect.top() > identified.bottom() && rect.top() < first_button)
        .collect();
    assert!(
        texts.is_empty(),
        "no text between the code and the buttons: {texts:?}"
    );
}

#[test]
fn no_findings_stands_where_a_windows_first_finding_would() {
    let mut scene = Scene::new();
    let at = spots(&scene.idle());
    let (_, drawn) = scene.click(at.three);
    let first = severity_label(&drawn, "Error", drawn.one("fpc_conflict")).top();
    let (_, drawn) = scene.click(at.one);
    assert_eq!(
        drawn.one("No findings.").top(),
        first,
        "as far down as a first finding"
    );
}
