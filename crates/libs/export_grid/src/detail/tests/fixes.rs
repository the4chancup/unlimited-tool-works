//! The button under a finding: where it stands, how wide it gets, when it is greyed, and what a
//! click on it reports.

use super::*;

const WAITS: &str = "Once the check ends";

/// The unread file `file` of the player folder `Players/03 - B`.
fn unread(file: &str) -> Message {
    finding(
        "file_not_used",
        Severity::Warning,
        folder("Players/03 - B"),
        &[("file", file)],
    )
}

/// A fix for each finding with a `file`, its label `Rename <file>`.
fn rename_file(_row: &Row, finding: &Message) -> Option<FixButton> {
    let (_, file) = finding.context.iter().find(|(key, _)| key == "file")?;
    Some(FixButton {
        label: format!("Rename {file}"),
        tooltip: "Renames it",
        waits: WAITS,
    })
}

/// A scene whose /co/ label holds `messages`, its window pinned; with that window's drawing.
fn pinned(messages: Vec<Message>) -> (Scene, Drawn) {
    let mut scene = Scene::new();
    scene.window.screen = vec2(1280.0, 780.0);
    scene.fixes = rename_file;
    scene.rows[0].label.messages = messages;
    let label = spots(&scene.idle()).label;
    let (_, drawn) = scene.click(label);
    scene.wait(APART);
    (scene, drawn)
}

/// The button labelled `label` is greyed in `drawn`.
fn greyed(drawn: &Drawn, label: &str) -> bool {
    let mut nodes = drawn.nodes.iter();
    nodes
        .find(|node| node.label() == Some(label))
        .expect("the button is drawn")
        .is_disabled()
}

// TC-GUI-48
#[test]
fn a_fix_stands_under_its_own_finding_and_a_finding_with_none_has_no_button() {
    // By code: the unread file, then the orphaned folder, which has no fix.
    let orphaned = finding(
        "shared_folder_orphaned",
        Severity::Warning,
        folder("Boots/Solo"),
        &[],
    );
    let (_, drawn) = pinned(vec![orphaned, unread("a.toml.txt")]);
    let button = drawn.one("Rename a.toml.txt");
    let last_text = drawn.one("The file is left out.");
    assert_eq!(button.top(), last_text.bottom() + 4.0, "under its text");
    let next = drawn.one("shared_folder_orphaned");
    assert!(button.bottom() < next.top(), "{button:?} over {next:?}");
    let buttons = drawn.nodes.iter().filter_map(|node| node.label());
    let fixes = buttons.filter(|label| label.starts_with("Rename")).count();
    assert_eq!(fixes, 1);
}

// TC-GUI-48
#[test]
fn two_findings_of_one_code_each_report_their_own_click() {
    let files = ["a.toml.txt", "b.toml.txt"];
    let (mut scene, drawn) = pinned(files.map(unread).to_vec());
    for file in files {
        let at = drawn.one(&format!("Rename {file}")).center();
        let (response, _) = scene.click(at);
        let expected = FixClick {
            row: "co Midcup Map".to_owned(),
            finding: unread(file),
        };
        assert_eq!(response.fix, Some(expected), "{file}");
    }
}

// The first finding goes while its button is held down, and the second takes its place: the
// release is no click on the second.
#[test]
fn a_press_on_one_finding_s_button_is_no_click_on_the_finding_that_takes_its_place() {
    let (first, second) = (unread("a.toml.txt"), unread("sub/a.toml.txt"));
    let (mut scene, drawn) = pinned(vec![first, second.clone()]);
    scene.fixes = |row, finding| {
        rename_file(row, finding).map(|fix| FixButton {
            label: "Rename".to_owned(),
            ..fix
        })
    };
    // Near the left edge, which the shorter label's button reaches too.
    let at = drawn.one("Rename a.toml.txt").left_center() + vec2(10.0, 0.0);
    scene.hover(at);
    scene.frame(press(at));
    scene.rows[0].label.messages = vec![second];
    let drawn = scene.idle();
    assert!(drawn.one("Rename").contains(at), "premise: in its place");
    assert_eq!(scene.frame(release(at)).0.fix, None);
}

// TC-GUI-48
#[test]
fn a_fix_waits_as_a_row_s_button_does() {
    let label = "Rename a.toml.txt";
    for (checking, running, waits) in [
        (Checking::NoRow, false, false),
        (Checking::EveryRow, false, true),
        // The check a rename starts, of its own row, and one of another row.
        (Checking::Rows(&CO_ROW), false, true),
        (Checking::Rows(&A_ROW), false, false),
        (Checking::NoRow, true, true),
    ] {
        let (mut scene, _) = pinned(vec![unread("a.toml.txt")]);
        scene.rows[0].actions = vec![crate::rows::GridButton {
            label: "Enable",
            tooltip: None,
            waits: Some(WAITS),
        }];
        // The window at the screen's left, off the row's own button.
        scene.detail.position = Some(pos2(0.0, 200.0));
        (scene.checking, scene.running) = (checking, running);
        let drawn = scene.idle();
        let case = format!("{checking:?}, running {running}");
        assert_eq!(greyed(&drawn, "Enable"), waits, "{case}: the row's");
        assert_eq!(greyed(&drawn, label), waits, "{case}");
        let at = drawn.one(label).center();
        // The pointer rests before the click: egui shows no tooltip right after one.
        scene
            .window
            .ctx
            .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        scene.hover(at);
        let tooltip = if waits { WAITS } else { "Renames it" };
        let shown = (0..30).any(|_| !scene.idle().all(tooltip).is_empty());
        assert!(shown, "{case}: says {tooltip}");
        assert_eq!(scene.click(at).0.fix.is_none(), waits, "{case}: a click");
    }
}

// TC-GUI-48
#[test]
fn a_label_longer_than_the_window_wraps_inside_it() {
    let spaced = "a very long name of a file ".repeat(6);
    for file in [
        format!("{spaced}.toml.txt"),
        format!("{}.txt", "x".repeat(120)),
    ] {
        let (_, drawn) = pinned(vec![unread(&file)]);
        let window = window_rect(&drawn);
        assert_eq!(window.width(), WIDTH);
        let button = drawn.one(&format!("Rename {file}"));
        let line = drawn.one("Open folder").height();
        assert!(
            button.height() > 2.0 * line,
            "{button:?} takes several lines"
        );
        assert!(
            window.x_range().contains(button.left()) && window.x_range().contains(button.right()),
            "{button:?} in {window:?}"
        );
    }
}

// TC-GUI-48
#[test]
fn a_click_on_the_fix_of_a_window_that_follows_the_pointer_reaches_the_cell_under_it() {
    let mut scene = Scene::new();
    scene.window.screen = vec2(1280.0, 780.0);
    scene.fixes = rename_file;
    scene.rows[0].label.messages = vec![unread("a.toml.txt")];
    // Rows above /co/'s, so a window whose button is at its label's height fits on the screen.
    scene.rows.splice(0..0, repeated(&a_row(), 12));
    let label = scene.idle().one("/co/").center();
    // The window at the label's place, so the pointer that opened it rests on its button.
    let open_at = |scene: &mut Scene, position: Pos2| {
        scene.detail.position = Some(position);
        scene.hover(label);
        scene.wait(HOVER_DELAY);
        scene.settled().one("Rename a.toml.txt")
    };
    let away = pos2(500.0, 100.0);
    let button = open_at(&mut scene, away);
    let over = open_at(&mut scene, away + (label - button.center()));
    assert!(over.contains(label), "premise: {over:?} over {label:?}");
    assert_eq!(scene.detail.pinned, None, "premise");
    scene.frame(press(label));
    assert_eq!(scene.frame(release(label)).0.fix, None);
    let co = CellKey {
        row: "co Midcup Map".to_owned(),
        place: Place::Label,
    };
    assert_eq!(scene.detail.pinned, Some(co), "the click pins the cell");
}
