//! The ID cell typed into: an ID entered for a team the teams list lacks, written to the
//! data folder's teams list on Enter, the notes a refused entry leaves in the cell's tooltip,
//! and the question an ID another team holds asks in the row's place.

use teams_list::{TeamId, TeamName, TeamsList};

use super::live_check::{a_compile, finish_run_and_check, no_check_starts, watching_tool};
use super::*;

/// The tracer's `/egg/` export over a teams list that lacks it (`702 /a/`, `714 /co/`), the
/// window's first check ended: the export's ID cell is the one to type into.
fn unlisted_egg(test: &str) -> (ScratchFolder, ToolContext, Tool, Headless) {
    let temp = sandbox(test);
    list_teams_but_egg(temp.path());
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    (temp, ctx, tool, window)
}

/// The teams list on disk, as text.
pub(super) fn list_text(root: &Path) -> String {
    fs::read_to_string(root.join("data/teams_list.txt")).unwrap()
}

/// The ID `name` has in the teams list on disk.
pub(super) fn id_on_disk(root: &Path, name: &str) -> Option<u16> {
    let list = TeamsList::parse(&list_text(root)).unwrap();
    list.id_of(&TeamName::new(name).unwrap()).map(TeamId::get)
}

/// The node of the ID cell that reads `???`, the one typed into.
fn id_cell(nodes: &[accesskit::Node]) -> &accesskit::Node {
    nodes
        .iter()
        .find(|node| node.role() == accesskit::Role::Label && node.value() == Some("???"))
        .expect("an ID cell reads ???")
}

/// The tooltip of an ID cell whose ID could not be written.
const READ_ONLY: &str = "teams_list_read_only: the teams list was not changed. Its folder cannot \
                         be written to, or the file is not a teams list";

/// Every `???` ID cell's node, the rows' top to bottom order.
fn id_cells(nodes: &[accesskit::Node]) -> Vec<&accesskit::Node> {
    // Sorted by position: the order egui hands the nodes over in is no row order.
    let mut cells: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some("???"))
        .collect();
    cells.sort_by(|a, b| centre(a).y.total_cmp(&centre(b).y));
    cells
}

/// One frame of `tool`'s window with `events`; its nodes.
fn frame(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    events: Vec<egui::Event>,
) -> Vec<accesskit::Node> {
    window.frame(events, |ui| tool.view(ui, ctx)).1
}

/// A click into the `???` ID cell and `text` typed into it, no Enter; the nodes of the
/// frame after.
fn type_id(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    text: &str,
) -> Vec<accesskit::Node> {
    let nodes = frame(window, tool, ctx, Vec::new());
    type_at(window, tool, ctx, centre(id_cell(&nodes)), text)
}

/// `type_id` for the ID cell at `at`.
fn type_at(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    at: egui::Pos2,
    text: &str,
) -> Vec<accesskit::Node> {
    frame(window, tool, ctx, press(at));
    frame(window, tool, ctx, release(at));
    let mut typed = vec![key(egui::Key::End)];
    typed.extend((0..8).map(|_| key(egui::Key::Backspace)));
    typed.push(egui::Event::Text(text.to_owned()));
    frame(window, tool, ctx, typed)
}

/// A click into the `???` ID cell, its text replaced by `text`, then Enter; the nodes of the
/// frame after Enter, which shows what it changed.
pub(super) fn enter_id(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    text: &str,
) -> Vec<accesskit::Node> {
    type_id(window, tool, ctx, text);
    frame(window, tool, ctx, vec![key(egui::Key::Enter)]);
    frame(window, tool, ctx, Vec::new())
}

/// The tooltip of the `???` ID cell in `nodes`, just clicked, is `expected`.
fn id_tooltip_is(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    nodes: &[accesskit::Node],
    expected: &str,
) {
    // egui shows no tooltip over a widget clicked less than a tenth of a second before the
    // pointer last moved, and this window's frames are egui's 1/60 s each: the pointer
    // leaves the cell, and comes back only once seven frames have passed.
    let away = centre(id_cell(nodes)) + egui::vec2(0.0, 200.0);
    frame(window, tool, ctx, vec![egui::Event::PointerMoved(away)]);
    for _ in 0..7 {
        frame(window, tool, ctx, Vec::new());
    }
    tooltip_is(window, id_cell(nodes), expected, |window, events| {
        frame(window, tool, ctx, events)
    });
}

// TC-GUI-07
#[test]
fn an_id_typed_and_entered_is_written_to_the_teams_list_and_its_row_checked_again() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_written");
    let root = temp.path();
    assert_eq!(id_on_disk(root, "egg"), None);
    enter_id(&mut window, &mut tool, &ctx, "713");
    assert_eq!(id_on_disk(root, "egg"), Some(713));
    assert_eq!(id_on_disk(root, "a"), Some(702), "the other rows kept");
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    cell_rect(&nodes, "713");
    assert!(!nodes.iter().any(|node| node.value() == Some("???")));
}

// TC-GUI-07
#[test]
fn the_recheck_a_write_starts_draws_the_id_cell_with_no_field() {
    let (_temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_recheck");
    enter_id(&mut window, &mut tool, &ctx, "713");
    // The check the write started is in flight until a `tick` takes its end: the frames
    // below run none, so it stays in flight for the test's length.
    assert!(
        tool.live_check.is_running(),
        "the write's re-check is in flight"
    );
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    let cell = node_rect(id_cell(&nodes)).expect("the ??? cell's bounds");
    let field = nodes.iter().any(|node| {
        node.role() == accesskit::Role::TextInput
            && node.bounds().is_some_and(|bounds| {
                let rect = egui::Rect::from_min_max(
                    egui::pos2(bounds.x0 as f32, bounds.y0 as f32),
                    egui::pos2(bounds.x1 as f32, bounds.y1 as f32),
                );
                rect.intersects(cell)
            })
    });
    assert!(
        !field,
        "the egg row's ID cell offers no field while the check runs"
    );
}

/// Whether the ID cell on the line of the row labelled `label` has a field to type into.
fn has_field(nodes: &[accesskit::Node], label: &str) -> bool {
    let line = cell_rect(nodes, label).y_range();
    let mut fields = nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::TextInput);
    fields.any(|field| line.contains(centre(field).y))
}

// TC-GUI-05, TC-GUI-07
#[test]
fn an_id_entered_during_a_run_is_checked_after_it_its_row_alone_drawn_as_checked() {
    let temp = sandbox("view_id_cell_during_run");
    let root = temp.path();
    list_teams_but_egg(root);
    for name in ["3 Midcup Cup", "v Midcup Spring"] {
        add_player(root, name, "05 - B");
    }
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    // By Enter, then by the question's Yes: 702 is /a/'s.
    let at = id_cell_of(&nodes, "/egg/");
    type_at(&mut window, &mut tool, &ctx, at, "713");
    frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    let at = id_cell_of(&nodes, "/3/");
    type_at(&mut window, &mut tool, &ctx, at, "702");
    frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    click_labeled(&mut window, &nodes, "Yes", &mut tool, &ctx);
    assert_eq!(id_on_disk(root, "egg"), Some(713));
    assert_eq!(id_on_disk(root, "3"), Some(702));

    for when in ["at once", "after a tick"] {
        assert!(!tool.live_check.is_running(), "{when}: no check beside it");
        let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
        for (label, entered) in [("/egg/", true), ("/3/", true), ("/v/", false)] {
            let drawn = drawn_as_checked(&window, &nodes, label);
            assert_eq!(drawn, entered, "{when}: {label}");
            assert_eq!(has_field(&nodes, label), !entered, "{when}: {label}");
        }
        tool.tick(&ctx);
    }

    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    for (label, id) in [("/egg/", "713"), ("/3/", "702")] {
        let known = row(tool.rows(), label).id.clone();
        assert_eq!(known, Some(IdCell::Known(id.to_owned())), "{label}");
        assert!(!drawn_as_checked(&window, &nodes, label), "{label}");
    }
}

// The compile lets go of the check that the entry had just started, before its first step or
// once it has listed the exports and read none.
// TC-GUI-07
#[test]
fn an_id_entered_just_before_a_compile_keeps_its_row_drawn_as_checked() {
    for listed in [false, true] {
        entered_then_compiled(listed);
    }
}

/// Enters an ID and starts a compile, after the first step of the check that the entry starts
/// when `listed`, and asserts how the rows are drawn until the check at the compile's end.
fn entered_then_compiled(listed: bool) {
    let temp = sandbox(&format!("view_id_cell_before_run_{listed}"));
    let root = temp.path();
    list_teams_but_egg(root);
    add_player(root, "v Midcup Spring", "05 - B");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let at = id_cell_of(&nodes, "/egg/");
    type_at(&mut window, &mut tool, &ctx, at, "713");
    frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    if listed {
        next_step(&mut tool, &ctx);
        let unread = &row(tool.rows(), "/egg/").id;
        assert!(matches!(unread, Some(IdCell::Missing { .. })), "premise");
    }
    tool.start(&ctx, a_compile());
    assert!(tool.run_log.is_running(), "premise");
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    for (label, entered) in [("/egg/", true), ("/v/", false)] {
        let drawn = drawn_as_checked(&window, &nodes, label);
        assert_eq!(drawn, entered, "{label}, listed: {listed}");
        assert_eq!(has_field(&nodes, label), !entered, "{label}");
    }

    finish_run_and_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    let known = row(tool.rows(), "/egg/").id.clone();
    assert_eq!(known, Some(IdCell::Known("713".to_owned())));
    assert!(!drawn_as_checked(&window, &nodes, "/egg/"));
}

// The write replaces the very file the last check watches.
// TC-GUI-05
#[test]
fn an_id_entered_starts_one_check() {
    let temp = sandbox("view_id_cell_one_check");
    list_teams_but_egg(temp.path());
    let ctx = tool_context(temp.path(), "");
    let mut tool = watching_tool();
    let mut window = Headless::new();
    first_check_alone(&mut tool, &ctx, &mut window);
    enter_id(&mut window, &mut tool, &ctx, "713");
    assert!(tool.live_check.is_running(), "premise: the entry's check");
    finish_check(&mut tool, &ctx);
    let known = row(tool.rows(), "/egg/").id.clone();
    assert_eq!(known, Some(IdCell::Known("713".to_owned())), "premise");
    no_check_starts(&mut tool, &ctx, "a second check after the entry's");
}

// TC-GUI-07
#[test]
fn an_id_another_team_holds_asks_first_and_is_written_only_on_yes() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_reassign");
    let root = temp.path();
    let before = list_text(root);
    let entries = names_in(&root.join("data"));
    let question = "702 is in use by /a/; reassign?";
    let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
    assert!(shows_text(&nodes, question), "the row asks");
    assert!(
        !shows_text(&nodes, "05"),
        "the question stands in place of the cells"
    );
    assert_eq!(
        names_in(&root.join("data")),
        entries,
        "the folder test left nothing"
    );
    assert_eq!(list_text(root), before, "nothing written before Yes");
    id_tooltip_is(&mut window, &mut tool, &ctx, &nodes, "702 is in use by /a/");

    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    let nodes = click_labeled(&mut window, &nodes, "No", &mut tool, &ctx);
    assert!(!shows_text(&nodes, question));
    assert!(shows_text(&nodes, "05"), "the cells are back");
    assert!(shows_text(&nodes, "702"), "the field keeps 702");
    assert_eq!(list_text(root), before, "No writes nothing");

    let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
    let nodes = click_labeled(&mut window, &nodes, "Yes", &mut tool, &ctx);
    assert!(
        !shows_text(&nodes, question),
        "Yes takes the question away before the check it starts ends"
    );
    assert_eq!(id_on_disk(root, "egg"), Some(702));
    assert_eq!(id_on_disk(root, "a"), None, "/a/ lost the ID");
    finish_check(&mut tool, &ctx);
}

// TC-GUI-07
#[test]
fn an_id_taken_from_another_team_has_both_teams_exports_checked_alone() {
    let temp = sandbox("view_id_cell_both_teams");
    let root = temp.path();
    list_teams_but_egg(root);
    for name in ["a Midcup Cup", "co Midcup Map"] {
        add_rostered(root, name);
    }
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    break_unseen(root, "co Midcup Map");
    let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
    click_labeled(&mut window, &nodes, "Yes", &mut tool, &ctx);
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    for (label, checked) in [("/egg/", true), ("/a/", true), ("/co/", false)] {
        let drawn = drawn_as_checked(&window, &nodes, label);
        assert_eq!(drawn, checked, "{label}");
    }
    finish_check(&mut tool, &ctx);
    let gained = row(tool.rows(), "/egg/").id.clone();
    assert_eq!(gained, Some(IdCell::Known("702".to_owned())));
    let lost = row(tool.rows(), "/a/").id.clone();
    assert!(matches!(lost, Some(IdCell::Missing { .. })), "{lost:?}");
    assert!(!line_unreadable(&mut tool, "/co/"), "not read");

    // The next check, of nothing new, draws neither row as being checked.
    tool.start_check(&ctx, Reach::Changed);
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    for label in ["/egg/", "/a/"] {
        assert!(!drawn_as_checked(&window, &nodes, label), "{label}, later");
    }
    finish_check(&mut tool, &ctx);
}

// No `tick` runs until the end, so no step of the check the first ID starts is taken, and the
// last list the grid has is one in which no team holds 713.
// TC-GUI-07
#[test]
fn an_id_another_row_was_given_since_the_last_check_asks_first() {
    let temp = sandbox("view_id_cell_given_since");
    let root = temp.path();
    list_teams_but_egg(root);
    add_player(root, "v Midcup Spring", "05 - B");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    for team in ["/egg/", "/v/"] {
        let at = id_cell_of(&nodes, team);
        type_at(&mut window, &mut tool, &ctx, at, "713");
        frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
        assert_eq!(id_on_disk(root, "egg"), Some(713), "after {team}'s Enter");
    }
    assert_eq!(id_on_disk(root, "v"), None);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    let question = "713 is in use by /egg/; reassign?";
    assert!(shows_text(&nodes, question), "/v/'s row asks");

    click_labeled(&mut window, &nodes, "Yes", &mut tool, &ctx);
    assert_eq!(id_on_disk(root, "v"), Some(713));
    assert_eq!(id_on_disk(root, "egg"), None);
    finish_check(&mut tool, &ctx);
    let given = row(tool.rows(), "/v/").id.clone();
    assert_eq!(given, Some(IdCell::Known("713".to_owned())));
    let lost = row(tool.rows(), "/egg/").id.clone();
    assert!(matches!(lost, Some(IdCell::Missing { .. })), "{lost:?}");
}

// TC-GUI-07
#[test]
fn an_entry_over_a_file_that_is_no_teams_list_still_gets_its_note() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_no_list");
    let root = temp.path();
    fs::write(root.join("data/teams_list.txt"), "no team\n").unwrap();
    for (text, note) in [
        ("abc", "A team ID is a number from 701 to 920"),
        ("713", READ_ONLY),
    ] {
        let nodes = enter_id(&mut window, &mut tool, &ctx, text);
        id_tooltip_is(&mut window, &mut tool, &ctx, &nodes, note);
        assert_eq!(list_text(root), "no team\n", "{text}: the file as it was");
    }
}

// TC-GUI-06
#[test]
fn a_typed_id_stays_in_its_field_through_another_export_s_check() {
    let temp = sandbox("view_id_cell_through_check");
    let root = temp.path();
    list_teams_but_egg(root);
    add_rostered(root, "co Midcup Map");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let nodes = type_id(&mut window, &mut tool, &ctx, "71");
    assert!(shows_text(&nodes, "71"), "premise: typed");
    add_file(root, "co Midcup Map/players.txt", b"01 Hibiki\nHibiki\n");
    tool.start_check(&ctx, Reach::Changed);
    let nodes = compared_frame(&mut window, &mut tool, &ctx);
    assert!(drawn_as_checked(&window, &nodes, "/co/"), "premise");
    assert!(shows_text(&nodes, "71"), "during the check");
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(shows_text(&nodes, "71"), "after it");
    // The field was never taken away, so it still has the keyboard.
    let more = vec![egui::Event::Text("3".to_owned())];
    let nodes = frame(&mut window, &mut tool, &ctx, more);
    assert!(shows_text(&nodes, "713"), "typed on");
}

// TC-GUI-07
#[test]
fn an_id_another_team_holds_asks_after_the_rows_own_message() {
    let temp = sandbox("view_id_cell_message_and_question");
    let root = temp.path();
    list_teams_but_egg(root);
    add_player(root, "v Spring", "05 - B");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    assert!(
        shows_text(&nodes, "Full or Midcup?"),
        "premise: the untagged row's message"
    );
    assert!(
        nodes.iter().any(|node| node.value() == Some("???")),
        "premise: the row's ID cell reads ???"
    );
    // The sandbox's tracer is a `???` cell too, above the untagged row's: the last one is
    // `v Spring`'s.
    let at = centre(
        id_cells(&nodes)
            .last()
            .copied()
            .expect("v Spring's ID cell"),
    );
    type_at(&mut window, &mut tool, &ctx, at, "702");
    frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        shows_text(&nodes, "702 is in use by /a/; reassign?"),
        "the question is drawn"
    );
    // The row's own message stays beside it: the label's finding would show the text
    // even with the body replaced, so the body itself is what is asserted.
    let message_texts = |tool: &mut Tool| {
        let asked = tool
            .rows()
            .iter()
            .find(|row| {
                matches!(row.id, Some(IdCell::Missing { .. }))
                    && matches!(row.body, RowBody::Messages(_))
            })
            .expect("the untagged row typed into");
        let RowBody::Messages(messages) = &asked.body else {
            panic!("the row's messages: {:?}", asked.body)
        };
        messages
            .iter()
            .map(|message| message.text.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        message_texts(&mut tool),
        ["Full or Midcup?", "702 is in use by /a/; reassign?"]
    );
    let nodes = click_labeled(&mut window, &nodes, "No", &mut tool, &ctx);
    assert_eq!(
        message_texts(&mut tool),
        ["Full or Midcup?"],
        "No leaves it alone"
    );
    assert!(
        !shows_text(&nodes, "702 is in use by /a/; reassign?"),
        "and takes the question away"
    );
}

// TC-GUI-07
#[test]
fn yes_on_the_question_writes_the_id_the_field_now_holds() {
    for (typed, egg, a, co) in [
        // /co/ holds 714: the reassign takes it from /co/.
        (714, Some(714), Some(702), None),
        // No team holds 713: every row keeps its ID.
        (713, Some(713), Some(702), Some(714)),
    ] {
        let (temp, ctx, mut tool, mut window) =
            unlisted_egg(&format!("view_id_cell_yes_current_{typed}"));
        let root = temp.path();
        let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
        assert!(
            shows_text(&nodes, "702 is in use by /a/; reassign?"),
            "premise: the question"
        );
        // The field is changed without Enter, then Yes: the draft's `confirmId(r, true)`
        // judges the field's current text, not the ID the question asked about.
        let nodes = type_id(&mut window, &mut tool, &ctx, typed.to_string().as_str());
        click_labeled(&mut window, &nodes, "Yes", &mut tool, &ctx);
        assert_eq!(
            id_on_disk(root, "egg"),
            egg,
            "{typed}: the field's ID, not 702"
        );
        assert_eq!(id_on_disk(root, "a"), a, "{typed}: /a/");
        assert_eq!(id_on_disk(root, "co"), co, "{typed}: /co/");
        finish_check(&mut tool, &ctx);
    }
}

// TC-GUI-07
#[test]
fn yes_on_the_question_with_no_team_id_leaves_the_not_an_id_note() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_yes_not_an_id");
    let root = temp.path();
    let before = list_text(root);
    enter_id(&mut window, &mut tool, &ctx, "702");
    let nodes = type_id(&mut window, &mut tool, &ctx, "abc");
    let nodes = click_labeled(&mut window, &nodes, "Yes", &mut tool, &ctx);
    assert_eq!(list_text(root), before, "nothing written");
    assert!(
        !shows_text(&nodes, "702 is in use by /a/; reassign?"),
        "the question is gone"
    );
    assert!(shows_text(&nodes, "abc"), "the field keeps abc");
    id_tooltip_is(
        &mut window,
        &mut tool,
        &ctx,
        &nodes,
        "A team ID is a number from 701 to 920",
    );
}

// TC-GUI-07
#[test]
fn an_entry_that_is_no_team_id_writes_nothing_and_says_why_in_the_tooltip() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_not_an_id");
    let before = list_text(temp.path());
    for text in ["7a", "921"] {
        let nodes = enter_id(&mut window, &mut tool, &ctx, text);
        id_tooltip_is(
            &mut window,
            &mut tool,
            &ctx,
            &nodes,
            "A team ID is a number from 701 to 920",
        );
        assert!(shows_text(&nodes, text), "the field keeps {text}");
        assert_eq!(list_text(temp.path()), before, "{text} writes nothing");
    }
}

// The note goes once a check finds the team's ID, and stays gone when the team leaves the list
// again: the cell then asks for the ID as at first.
// TC-GUI-07
#[test]
fn a_note_goes_once_a_check_finds_the_id() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_note_gone");
    enter_id(&mut window, &mut tool, &ctx, "7a");
    for more in ["792\t/egg/\n", ""] {
        write_teams_list(temp.path(), more);
        tool.start_check(&ctx, Reach::Every);
        finish_check(&mut tool, &ctx);
    }
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    let asks = crate::id_cell::unknown_team_tooltip(&TeamName::new("egg").unwrap());
    id_tooltip_is(&mut window, &mut tool, &ctx, &nodes, &asks);
}

/// The centre of the `???` ID cell on the line of the row labelled `label`.
fn id_cell_of(nodes: &[accesskit::Node], label: &str) -> egui::Pos2 {
    let line = cell_rect(nodes, label).center().y;
    nodes
        .iter()
        .filter(|node| node.role() == accesskit::Role::Label && node.value() == Some("???"))
        .map(centre)
        .find(|at| (at.y - line).abs() <= 1.0)
        .unwrap_or_else(|| panic!("no ??? cell on {label}'s line"))
}

// TC-GUI-07
#[test]
fn an_id_written_beside_another_rows_note_shows_once_its_check_ends() {
    let temp = sandbox("view_id_cell_beside_a_note");
    let root = temp.path();
    list_teams_but_egg(root);
    add_player(root, "v Midcup Spring", "05 - B");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let (egg, v) = (id_cell_of(&nodes, "/egg/"), id_cell_of(&nodes, "/v/"));
    type_at(&mut window, &mut tool, &ctx, egg, "7a");
    frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    type_at(&mut window, &mut tool, &ctx, v, "713");
    frame(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    assert_eq!(id_on_disk(root, "v"), Some(713), "/v/'s own row written");
    assert_eq!(id_on_disk(root, "egg"), None);
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    // The check's rows are drawn while /egg/'s note still stands.
    cell_rect(&nodes, "713");
    id_tooltip_is(
        &mut window,
        &mut tool,
        &ctx,
        &nodes,
        "A team ID is a number from 701 to 920",
    );
}

// TC-GUI-07
#[test]
fn a_settings_change_takes_the_open_question_away_and_keeps_the_typed_text() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_settings_change");
    let root = temp.path();
    let before = list_text(root);
    let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
    assert!(
        shows_text(&nodes, "702 is in use by /a/; reassign?"),
        "premise: the question"
    );
    fs::write(
        root.join("data/other_list.txt"),
        "ID\tName\n702\t/a/\n714\t/co/\n",
    )
    .unwrap();
    name_teams_list(&ctx, "other_list.txt");
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        !nodes.iter().any(|node| {
            node.value()
                .is_some_and(|text| text.contains("is in use by"))
        }),
        "one frame: no question"
    );
    assert_eq!(
        export_grid::typed_id(&window.ctx, "egg Midcup Tracer").as_deref(),
        Some("702"),
        "the field still holds 702"
    );
    assert_eq!(list_text(root), before, "the list is unchanged");
    finish_check(&mut tool, &ctx);
    let nodes = frame(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        !nodes.iter().any(|node| {
            node.value()
                .is_some_and(|text| text.contains("is in use by"))
        }),
        "after the re-check: still no question"
    );
}

// TC-GUI-07
#[test]
fn an_id_entered_writes_the_file_the_setting_names() {
    let temp = sandbox("view_id_cell_other_list");
    let root = temp.path();
    list_teams_but_egg(root);
    let sentinel = list_text(root);
    fs::write(
        root.join("data/other_list.txt"),
        "ID\tName\n702\t/cm/\n714\t/co/\n",
    )
    .unwrap();
    let ctx = tool_context(root, "");
    name_teams_list(&ctx, "other_list.txt");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let nodes = enter_id(&mut window, &mut tool, &ctx, "702");
    assert!(
        shows_text(&nodes, "702 is in use by /cm/; reassign?"),
        "the other list's holder is asked about"
    );
    click_labeled(&mut window, &nodes, "No", &mut tool, &ctx);
    enter_id(&mut window, &mut tool, &ctx, "713");
    let other =
        TeamsList::parse(&fs::read_to_string(root.join("data/other_list.txt")).unwrap()).unwrap();
    assert_eq!(
        other.id_of(&TeamName::new("egg").unwrap()),
        TeamId::new(713).ok(),
        "/egg/ 713 written to other_list.txt"
    );
    assert_eq!(
        list_text(root),
        sentinel,
        "teams_list.txt byte for byte as written"
    );
}

// TC-GUI-07
#[test]
fn a_data_folder_that_takes_no_file_empties_the_cell_and_says_so() {
    for (text, test) in [
        ("713", "view_id_cell_read_only"),
        ("702", "view_id_cell_in_use_read_only"),
    ] {
        let (temp, ctx, mut tool, mut window) = unlisted_egg(test);
        // A file where the data folder was — no file can be written inside it, on any
        // system.
        let data = temp.path().join("data");
        fs::remove_dir_all(&data).unwrap();
        fs::write(&data, "a file").unwrap();
        let nodes = enter_id(&mut window, &mut tool, &ctx, text);
        assert!(
            !nodes.iter().any(|node| {
                node.value()
                    .is_some_and(|value| value.contains("is in use by"))
            }),
            "{text}: no question before the folder is tested"
        );
        assert!(!shows_text(&nodes, text), "{text}: the field is emptied");
        id_tooltip_is(&mut window, &mut tool, &ctx, &nodes, READ_ONLY);
        assert_eq!(
            fs::read_to_string(temp.path().join("data")).unwrap(),
            "a file"
        );
    }
}

// TC-GUI-07
#[test]
fn each_id_cell_has_its_tooltip() {
    let temp = sandbox("view_id_cell_tooltips");
    let root = temp.path();
    list_teams_but_egg(root);
    add_player(root, "co Midcup Spring", "03 - B");
    add_file(root, "refs Cup/players.txt", b"01 A\n");
    add_player(root, "refs Cup", "A");
    let ctx = tool_context(root, "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = first_check(&mut tool, &ctx, &mut window);
    let mut draw = |window: &mut Headless, events| frame(window, &mut tool, &ctx, events);
    let known = cell_rect(&nodes, "714");
    // The referees' blank cell has no text to find it by: it stands in the ID column, on
    // the referees' line.
    let referees = cell_rect(&nodes, "/refs/");
    let blank = egui::pos2(known.center().x, referees.center().y);
    let unknown = centre(id_cell(&nodes));
    for (at, tooltip) in [
        (known.center(), "From the teams list"),
        (blank, "The referee export has no team ID"),
        (
            unknown,
            "team_name_unknown: /egg/ is not on the teams list. Type its ID (701-920) and \
             press Enter to add it",
        ),
    ] {
        tooltip_at(&mut window, at, tooltip, &mut draw);
    }
}

// TC-GUI-07
#[test]
fn an_id_entered_while_a_run_holds_the_grid_goes_to_the_list_it_was_checked_against() {
    let (temp, ctx, mut tool, mut window) = unlisted_egg("view_id_cell_run_holds_grid");
    let root = temp.path();
    fs::write(
        root.join("data/other_list.txt"),
        "ID\tName\n702\t/a/\n713\t/cm/\n714\t/co/\n",
    )
    .unwrap();
    let other = fs::read(root.join("data/other_list.txt")).unwrap();
    // The setting now names the other list, but a run holds the grid: no check
    // rereads it, so the cell's verdict still comes from teams_list.txt, where
    // /cm/ does not hold 713.
    name_teams_list(&ctx, "other_list.txt");
    let (release_run, until) = unbounded();
    tool.run_log = RunLog::in_flight(until);
    enter_id(&mut window, &mut tool, &ctx, "713");
    assert_eq!(
        id_on_disk(root, "egg"),
        Some(713),
        "the list the check read took the ID"
    );
    assert_eq!(
        fs::read(root.join("data/other_list.txt")).unwrap(),
        other,
        "the other list is byte for byte as written: /cm/ keeps 713"
    );
    release_run.send(()).unwrap();
    poll_until_done(|| {
        tool.run_log.poll(Instant::now());
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
}
