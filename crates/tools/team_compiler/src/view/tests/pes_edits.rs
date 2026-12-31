//! The players changed in PES since the last compile, in the window: when they are looked for, the
//! notice, the button beside Compile, and the table that both open. The table's boxes and what they
//! bring are in `pes_edits/bring.rs`, what a click on Compile asks in `pes_edits/compile.rs`, and
//! what a search finds in the crate's `pes_edits/tests.rs`.

mod bring;
mod compile;

use studio_core::{ActionEffect, Notice, NoticeAction, NoticeKind};

use super::save_question::notices;
use super::*;
use crate::Asked;
use crate::pes_edits::tests::{SNUFFY, Scene, free_kick, kicks};
use crate::pes_edits::{Edit, PlayerEdits, PlayerFiles, SavedValue, watch_file};

const TITLE: &str = "Players changed in PES";
const BUTTON: &str = "Bring in PES edits";
const ONE_PLAYER: &str = "1 player changed in PES since the last compile";

/// Two exports that a compile has written, a player with the free kick motion 2 in each.
fn two_exports(name: &str) -> Scene {
    Scene::compiled(
        name,
        &[
            (&format!("{SNUFFY}/settings.toml"), &free_kick(2)),
            (
                "a Midcup Spring/Players/07 - Goku/settings.toml",
                &free_kick(2),
            ),
        ],
    )
}

/// Ticks `tool` until its search for edits has ended and its check too, no view drawn.
fn searched(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.edit_search.is_running() || tool.live_check.is_running()
    });
}

/// The third frame of `tool`'s view from now on, a dialog just opened being drawn by then.
fn settled_frame(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
) -> Vec<accesskit::Node> {
    for _ in 0..2 {
        window.frame(Vec::new(), |ui| tool.view(ui, ctx));
    }
    window.frame(Vec::new(), |ui| tool.view(ui, ctx)).1
}

/// The notice that reads `text`, its Show opening the table.
fn notice(text: &str) -> Notice {
    Notice {
        text: text.to_owned(),
        kind: NoticeKind::Info,
        action: Some(NoticeAction {
            label: "Show".to_owned(),
            effect: ActionEffect::ShowInTool(TOOL_ID.to_owned()),
        }),
    }
}

/// The table's sentence when a change in it has a box, and when none has.
const TICK: &str =
    "The next compile will write over these changes. Tick the ones to bring into the exports:";
const NONE: &str =
    "The next compile will write over these changes. None can be brought into the exports:";
/// The same two while a compile waits for the table to close.
const TICK_WAITING: &str = "A compile is waiting. It will start once you close this, and write \
                            over these changes. Tick the ones to bring into the exports:";
const NONE_WAITING: &str = "A compile is waiting. It will start once you close this, and write \
                            over these changes. None can be brought into the exports:";
/// The two sentences of a compile's question, in the same order.
const KEEP: &str = "This compile would write over these changes. Tick the ones to keep:";
const LOSE: &str = "This compile would write over these changes:";
/// What either dialog says over its sentence once a click found another list.
const CHANGED: &str = "The list has just changed, so nothing was done. Check it again.";
/// What the table says when its list changed with no click.
const CHANGED_ALONE: &str = "The list has just changed. Check it again.";
/// The notice for a click that asked to bring in changes of a list that is gone.
const GONE: &str = "The list of PES edits has just changed, so nothing was done";
/// The button that writes the ticked changes, in the table and in a compile's question.
const BRING_INTO: &str = "Bring into the exports";
const BRING_AND: &str = "Bring in and compile";
const WITHOUT: &str = "Compile without them";

/// The table's cells, from top to bottom and left to right: every label and box of the frame
/// between the table's sentence and its buttons, a box's text after `[x]` or `[ ]`.
fn cells(nodes: &[accesskit::Node]) -> Vec<(egui::Rect, String)> {
    let above = nodes
        .iter()
        .find(|node| matches!(node.value(), Some(TICK | TICK_WAITING | NONE | KEEP | LOSE)))
        .and_then(node_rect)
        .expect("the table's sentence");
    let right = ["Close", BRING_INTO, BRING_AND, WITHOUT]
        .into_iter()
        .find(|label| labeled(nodes, label))
        .expect("the table's last button");
    let right = node_rect(button(nodes, right)).unwrap();
    let mut cells: Vec<(egui::Rect, String)> = nodes
        .iter()
        .filter_map(|node| {
            let text = match node.role() {
                accesskit::Role::Label => node.value()?.to_owned(),
                accesskit::Role::CheckBox => {
                    let ticked = node.toggled() == Some(accesskit::Toggled::True);
                    format!("[{}] {}", if ticked { "x" } else { " " }, node.label()?)
                }
                _ => return None,
            };
            Some((node_rect(node)?, text))
        })
        .filter(|(rect, _)| {
            rect.top() > above.bottom()
                && rect.bottom() < right.top()
                && rect.left() >= above.left()
                && rect.right() <= right.right()
        })
        .collect();
    cells.sort_by_key(|(rect, _)| (rect.center().y.round() as i32, rect.left() as i32));
    cells
}

/// The texts of the table's cells.
fn table(nodes: &[accesskit::Node]) -> Vec<String> {
    cells(nodes).into_iter().map(|(_, text)| text).collect()
}

#[test]
fn an_edit_made_before_the_start_is_told_under_another_tool_and_show_opens_the_table() {
    let scene = two_exports("view_pes_edits_start");
    scene.edit(71405, kicks(5));
    let ctx = &scene.ctx;
    let mut tool = Tool::new();
    searched(&mut tool, ctx);
    assert!(!tool.live_check.has_started(), "premise: no view drawn");
    assert_eq!(notices(&scene.requests), [notice(ONE_PLAYER)]);

    // The shell switches to the Compiler, then says that the notice was followed.
    tool.notice_followed();
    let mut window = Headless::new();
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(shows_text(&nodes, TITLE));
    assert_eq!(
        table(&nodes),
        [
            "Setting",
            "Export",
            "PES",
            "/co/ 05 - Snuffy",
            "[x] Free kick motion",
            "2",
            "5"
        ]
    );
    // The first check's search finds the same edits, and the table stays.
    searched(&mut tool, ctx);
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(shows_text(&nodes, TITLE), "still open");
    assert_eq!(notices(&scene.requests), []);
    let nodes = click_labeled(&mut window, &nodes, "Cancel", &mut tool, ctx);
    assert!(!shows_text(&nodes, TITLE));
    // So does Esc.
    tool.notice_followed();
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(shows_text(&nodes, TITLE), "premise");
    window.frame(vec![key(egui::Key::Escape)], |ui| tool.view(ui, ctx));
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(!shows_text(&nodes, TITLE), "after Esc");
}

#[test]
fn the_button_stands_while_there_are_edits_and_opens_the_table() {
    let scene = two_exports("view_pes_edits_button");
    let ctx = &scene.ctx;
    let mut tool = Tool::new();
    let mut window = Headless::new();
    settled_frame(&mut window, &mut tool, ctx);
    searched(&mut tool, ctx);
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(!labeled(&nodes, BUTTON), "no edit, no button");
    tool.notice_followed();
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(!shows_text(&nodes, TITLE), "nor a table");

    for id in [71405, 70207] {
        scene.edit(id, kicks(5));
    }
    tool.start_check(ctx, Reach::Changed);
    searched(&mut tool, ctx);
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    let two_players = "2 players changed in PES since the last compile";
    assert_eq!(notices(&scene.requests), [notice(two_players)]);
    tooltip_is(
        &mut window,
        button(&nodes, BUTTON),
        two_players,
        |window, events| window.frame(events, |ui| tool.view(ui, ctx)).1,
    );
    let left = |label: &str| node_rect(button(&nodes, label)).unwrap().left();
    assert!(left(BUTTON) < left("Compile"));
    click_labeled(&mut window, &nodes, BUTTON, &mut tool, ctx);
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    let table = table(&nodes);
    let players: Vec<&String> = table.iter().filter(|text| text.starts_with('/')).collect();
    assert_eq!(players, ["/a/ 07 - Goku", "/co/ 05 - Snuffy"]);

    scene.edit(70207, kicks(2));
    tool.start_check(ctx, Reach::Changed);
    searched(&mut tool, ctx);
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    let kick = ["/co/ 05 - Snuffy", "[x] Free kick motion", "2", "5"];
    assert_eq!(
        self::table(&nodes)[3..],
        kick,
        "it stays open on the new list"
    );
    assert!(labeled(&nodes, BUTTON));
}

#[test]
fn the_button_is_painted_as_the_upgrade_s_is_and_stands_between_it_and_compile() {
    let temp = sandbox("view_pes_edits_blue");
    install(temp.path(), 2017, &pes17_list(), None);
    let ctx = tool_context_at(temp.path(), PesVersion::Pes17);
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    searched(&mut tool, &ctx);
    tool.detail.pes_edits.replace(vec![player(71405, 1)]);
    let nodes = settled_frame(&mut window, &mut tool, &ctx);
    let [upgrade, edits, compile] = ["Upgrade DpFileList", BUTTON, "Compile"]
        .map(|label| node_rect(button(&nodes, label)).unwrap());
    let blue = window.ctx.global_style().visuals.selection.bg_fill;
    assert_eq!(
        [upgrade, edits].map(|rect| painted_fill(&window, rect)),
        [blue; 2]
    );
    assert!(upgrade.right() < edits.left() && edits.right() < compile.left());
}

#[test]
fn the_same_edits_are_told_once_and_one_more_is_told_again() {
    let scene = two_exports("view_pes_edits_notices");
    let ctx = &scene.ctx;
    scene.edit(71405, kicks(5));
    let mut tool = Tool::new();
    searched(&mut tool, ctx);
    assert_eq!(notices(&scene.requests), [notice(ONE_PLAYER)]);
    let mut search_again = || {
        tool.start_edit_search(ctx);
        searched(&mut tool, ctx);
        notices(&scene.requests)
    };
    assert_eq!(search_again(), []);
    // One edit more of the same player, then another value of the first.
    scene.edit(71405, |player| player.motion.corner_kick += 1);
    assert_eq!(search_again(), [notice(ONE_PLAYER)]);
    scene.edit(71405, kicks(6));
    assert_eq!(search_again(), [notice(ONE_PLAYER)]);
    assert_eq!(search_again(), []);
    // Back to what the compile left, then the same edit made again.
    scene.edit(71405, |player| {
        kicks(2)(player);
        player.motion.corner_kick -= 1;
    });
    assert_eq!(search_again(), []);
    scene.edit(71405, |player| {
        kicks(6)(player);
        player.motion.corner_kick += 1;
    });
    assert_eq!(search_again(), [notice(ONE_PLAYER)]);
}

// A compile writes the save first and the record after it.
#[test]
fn a_compile_s_own_writes_are_no_edits_and_what_it_left_stays_listed() {
    let scene = two_exports("view_pes_edits_run");
    let ctx = &scene.ctx;
    for id in [71405, 70207] {
        scene.edit(id, kicks(5));
    }
    let mut tool = Tool::new();
    let mut window = Headless::new();
    settled_frame(&mut window, &mut tool, ctx);
    searched(&mut tool, ctx);
    assert_eq!(notices(&scene.requests).len(), 1, "premise: both are told");
    tool.notice_followed();
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(shows_text(&nodes, TITLE), "premise: the table is open");

    // A search goes as the compile starts.
    tool.start_edit_search(ctx);
    tool.start(
        ctx,
        Asked::Compile {
            mode: Mode::Normal,
            quick: false,
            exports: vec![scene.exports().join("co Midcup Spring")],
        },
    );
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(tool.run_log.is_running(), "premise: the compile goes");
    assert!(!shows_text(&nodes, TITLE), "its start closes the table");
    assert!(!labeled(&nodes, BUTTON));
    tool.notice_followed();
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert!(!shows_text(&nodes, TITLE), "nor does the notice open it");
    let mut during = Vec::new();
    poll_until_done(|| {
        during.extend(notices(&scene.requests));
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    assert_eq!(during, []);
    let end = notices(&scene.requests);
    assert_eq!(end.len(), 1);
    assert_eq!(end[0].text, "Compiled 1 export");

    searched(&mut tool, ctx);
    assert_eq!(notices(&scene.requests), [], "told before the compile");
    tool.notice_followed();
    let nodes = settled_frame(&mut window, &mut tool, ctx);
    assert_eq!(table(&nodes)[3], "/a/ 07 - Goku");
}

// The save changes while the run goes, and the search that was in flight at its start has read it.
#[test]
fn a_search_in_flight_when_a_run_starts_says_nothing_during_the_run() {
    let scene = two_exports("view_pes_edits_in_flight");
    let ctx = &scene.ctx;
    let mut tool = Tool::new();
    for id in [71405, 70207] {
        scene.edit(id, kicks(5));
    }
    tool.tick(ctx);
    let (release, until) = unbounded();
    tool.make_way();
    tool.run_log = RunLog::in_flight(until);
    poll_until_done(|| !tool.edit_search.has_ended());
    tool.tick(ctx);
    assert_eq!(notices(&scene.requests), [], "during the run");

    // The run writes over one of them.
    scene.edit(71405, kicks(2));
    drop(release);
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    searched(&mut tool, ctx);
    let told = notices(&scene.requests);
    assert_eq!(told.last(), Some(&notice(ONE_PLAYER)), "{told:?}");
    assert!(
        !told
            .iter()
            .any(|notice| notice.text.starts_with("2 players")),
        "{told:?}"
    );
}

// waitbound: a window in which a search nothing asked for must not start, never a bound on a wait.
/// A little over the second after which a changed save is read again.
const PAST_THE_QUIET_SECOND: Duration = Duration::from_millis(1200);

#[test]
fn a_change_of_the_save_or_of_the_record_starts_a_search() {
    let scene = two_exports("view_pes_edits_watch");
    let ctx = &scene.ctx;
    let mut tool = Tool::new();
    tool.edit_search = EditSearch::new(watch_file);
    searched(&mut tool, ctx);
    let until = Instant::now() + PAST_THE_QUIET_SECOND;
    poll_until_done(|| {
        tool.tick(ctx);
        assert!(!tool.edit_search.is_running(), "nothing has changed");
        Instant::now() < until
    });

    scene.edit(71405, kicks(5));
    let mut told = Vec::new();
    poll_until_done(|| {
        tool.tick(ctx);
        told = notices(&scene.requests);
        told.is_empty()
    });
    assert_eq!(told, [notice(ONE_PLAYER)], "the save");

    let record = scene.temp.path().join("output/compile_record.toml");
    fs::remove_file(record).unwrap();
    poll_until_done(|| {
        tool.tick(ctx);
        tool.detail.pes_edits.summary().is_some()
    });
}

#[test]
fn a_change_of_the_settings_looks_again_before_any_check() {
    let scene = two_exports("view_pes_edits_settings");
    let ctx = &scene.ctx;
    scene.edit(71405, kicks(5));
    let mut tool = Tool::new();
    // Relative, a path is read beside the program, as a compile reads it.
    let name_save = |name: &str| {
        let path = Path::new("save").join(name).display().to_string();
        let mut table = ctx.tool_settings(TOOL_ID);
        table.insert("savefile_path".to_owned(), path.into());
        ctx.set_tool_settings(TOOL_ID, table);
    };
    name_save("none");
    searched(&mut tool, ctx);
    let no_notice = |requests: &Receiver<ShellRequest>| notices(requests).is_empty();
    assert!(no_notice(&scene.requests), "premise: no such save");
    name_save("EDIT00000000");
    searched(&mut tool, ctx);
    assert_eq!(notices(&scene.requests), [notice(ONE_PLAYER)]);
    assert!(!tool.live_check.has_started(), "premise");
    // What was found with other settings goes at once.
    name_save("none");
    tool.recheck_settings(ctx);
    assert_eq!(tool.detail.pes_edits.summary(), None);
}

/// A made-up player `id` with `count` edits, whose values in PES are numbered after his slot: `5.0`.
fn player(id: u32, count: usize) -> PlayerEdits {
    use pes_savefile::interchange::aesthetics_patch::PatchKey;
    let edit = |number: usize| Edit {
        key: PatchKey::Name,
        setting: "Arm movement (dribbling) motion".to_owned(),
        export: "Worn in winter".to_owned(),
        save: format!("{}.{number}", id % 100),
        value: Ok(SavedValue::Name(format!("{number}"))),
        changed_in_both: false,
    };
    let folder = PathBuf::from(format!("co Midcup Spring/Players/{id}"));
    PlayerEdits {
        id,
        label: format!("/co/ {:02} - Snuffy", id % 100),
        row: "co Midcup Spring".to_owned(),
        files: Some(PlayerFiles {
            settings: folder.join("settings.toml"),
            ingame_face: folder.join("ingame_face.toml"),
        }),
        shared_with: Vec::new(),
        edits: (0..count).map(edit).collect(),
    }
}

// Another save put in the compiled one's place makes every value of every player look edited.
#[test]
fn a_long_list_scrolls_in_the_table_and_a_frame_draws_what_is_in_view() {
    let ctx = settings_only_context();
    let (log, mut panel, mut detail) =
        (RunLog::default(), LogPanel::new(TOOL_ID), GridDetail::new());
    let players: Vec<PlayerEdits> = (71401..=71408).map(|id| player(id, 40)).collect();
    // What tells each line of the table: a player's label, or an edit's value in PES.
    let expected: Vec<String> = players
        .iter()
        .flat_map(|player| {
            let edits = player.edits.iter().map(|edit| edit.save.clone());
            std::iter::once(player.label.clone()).chain(edits)
        })
        .collect();
    detail.pes_edits.replace(players);
    detail.pes_edits.open();
    let mut window = Headless::new();
    let mut nodes = Vec::new();
    for _ in 0..3 {
        nodes = view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, Vec::new());
    }
    let lines = table(&nodes);
    assert_eq!(lines[3], "/co/ 01 - Snuffy");
    // Counted wherever they are in the frame: what is out of the list's sight is laid out too.
    let boxes = |nodes: &[accesskit::Node]| {
        let boxes = nodes
            .iter()
            .filter(|node| node.role() == accesskit::Role::CheckBox);
        boxes.count()
    };
    assert!(boxes(&nodes) < 20, "{} boxes drawn", boxes(&nodes));
    let middle = |line: usize| cells(&nodes)[line].0.center().y;
    assert_eq!((middle(3) - middle(0)).round(), 26.0, "under the titles");

    let top = node_rect(
        nodes
            .iter()
            .find(|node| node.value() == Some(TICK))
            .unwrap(),
    );
    let close = node_rect(button(&nodes, "Cancel")).unwrap();
    let id = egui::Id::unique("compiler_pes_edits");
    let dialog = window.ctx.memory(|memory| memory.area_rect(id)).unwrap();
    let modal = studio_core::widgets::modal_frame(&window.ctx.style_of(window.ctx.theme()));
    let content = dialog.width() - modal.total_margin().sum().x;
    assert_eq!(content.round(), 460.0, "the dialog's content");
    let list = close.top() - top.unwrap().bottom();
    // The list's 280, the frame's 4 under it, and the gaps over and under the list.
    assert!((280.0..=304.0).contains(&list), "{list}");
    // The longest name of a setting is drawn whole, and so is a value of two or three words.
    let cut: Vec<&str> = window
        .shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(text) if text.galley.elided => Some(text.galley.text()),
            _ => None,
        })
        .collect();
    assert_eq!(cut, Vec::<&str>::new());

    let at = egui::pos2(close.left() - 100.0, close.top() - 60.0);
    let drawn_lines = |nodes: &[accesskit::Node]| -> Vec<(usize, egui::Rect)> {
        let lines = cells(nodes).into_iter().filter_map(|(rect, text)| {
            let line = expected.iter().position(|line| *line == text)?;
            Some((line, rect))
        });
        lines.collect()
    };
    let mut last_drawn = drawn_lines(&nodes).last().unwrap().0;
    let mut frames = 0;
    while last_drawn < expected.len() - 1 {
        frames += 1;
        assert!(frames < 2000, "the list ends at line {last_drawn}");
        nodes =
            view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, wheel_notches(at, -3.0));
        let lines = drawn_lines(&nodes);
        for pair in lines.windows(2) {
            let [(above, over), (below, under)] = [pair[0], pair[1]];
            assert_eq!(below, above + 1, "each line once, in order");
            let is_player = expected[below].starts_with('/');
            let apart = under.center().y - over.center().y;
            let expected = if is_player { 26.0 } else { 21.0 };
            assert_eq!(apart.round(), expected, "between lines {above} and {below}");
        }
        let first = lines[0].0;
        assert!(first <= last_drawn + 1, "{last_drawn} then {first}");
        last_drawn = lines.last().unwrap().0;
    }
    // A last frame lets the scroll come to its end.
    for _ in 0..3 {
        nodes =
            view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, wheel_notches(at, -3.0));
    }
    assert!(boxes(&nodes) < 20, "{} at the end", boxes(&nodes));
    let cells = cells(&nodes);
    let texts: Vec<&str> = cells.iter().map(|(_, text)| text.as_str()).collect();
    assert_eq!(texts[..3], ["Setting", "Export", "PES"], "the titles stay");
    let (last, text) = cells.last().unwrap();
    assert_eq!(text, "8.39", "the last edit");
    // The list's frame ends 10 over the buttons, and leaves 4 under its lines.
    let under = close.top() - last.bottom();
    assert!((13.5..=17.0).contains(&under), "{under} under {last:?}");

    detail.pes_edits.close();
    // The last turns of the wheel run out while the table is closed.
    for _ in 0..30 {
        view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, Vec::new());
    }
    detail.pes_edits.open();
    for _ in 0..3 {
        nodes = view_frame(&ctx, &log, &mut panel, &mut detail)(&mut window, Vec::new());
    }
    assert_eq!(drawn_lines(&nodes)[0].0, 0, "opened again at its top");
}
