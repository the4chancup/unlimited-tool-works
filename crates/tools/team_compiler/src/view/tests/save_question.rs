//! What the window asks when a compile reaches the save while the save's own game runs
//! (TC-GUI-49): the question over the grid, its answers, and the notice that asks in its place
//! while another tool is shown.

use pes_savefile::EditFile;
use pes_savefile::interchange::aesthetics_patch::AestheticsPatch;
use studio_core::{ActionEffect, Notice, NoticeAction, NoticeKind};

use super::*;
use crate::Asked;
use crate::testing::tool_context_with_requests;
use crate::view::tests::launch_pes::pes21_running;

const TITLE: &str = "Update PES 2021's save?";
/// What the question says of the changes that Edit mode wrote during the run.
const CHANGED_THERE: &str = "If you changed players there and left it after this compile started, \
                             click Skip, then compile again in this window: this update may write \
                             over those changes.";

/// Ticks `tool` until its compile asks about the save.
fn until_asked(tool: &mut Tool, ctx: &ToolContext) {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.save_asked().is_none()
    });
}

/// Ticks `tool` until its compile has ended, and gives the log's last line.
fn last_line(tool: &mut Tool, ctx: &ToolContext) -> String {
    poll_until_done(|| {
        tool.tick(ctx);
        tool.run_log.is_running()
    });
    tool.run_log.texts().pop().unwrap()
}

/// The notices among the requests `requests` holds.
pub(super) fn notices(requests: &Receiver<ShellRequest>) -> Vec<Notice> {
    requests
        .try_iter()
        .filter_map(|request| match request {
            ShellRequest::Notify(notice) => Some(notice),
            _ => None,
        })
        .collect()
}

/// How the member answers the question.
#[derive(Debug, Clone, Copy)]
enum Answer {
    Button(&'static str),
    Esc,
    Outside,
    /// The window closed, and its prompt's Cancel and close clicked.
    Close,
}

// The run ends with the answer it was given: exit code 1 for a yes, 0 for a no.
// TC-GUI-49
#[test]
fn only_update_save_answers_yes() {
    let temp = crate::testing::scratch("view_save_question_answers");
    let ctx = tool_context(temp.path(), "");
    for (answer, code) in [
        (Answer::Button("Update save"), 1),
        (Answer::Button("Skip"), 0),
        (Answer::Esc, 0),
        (Answer::Outside, 0),
        (Answer::Close, 0),
    ] {
        let mut tool = Tool::new();
        tool.run_log = RunLog::in_flight_asking(&ctx);
        let mut window = Headless::new();
        until_asked(&mut tool, &ctx);
        let mut nodes = Vec::new();
        for _ in 0..3 {
            nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
        }
        assert!(shows_text(&nodes, TITLE), "{answer:?}: the question is up");
        assert!(shows_text(&nodes, CHANGED_THERE), "{answer:?}");
        assert!(tool.run_log.is_running(), "{answer:?}: the run waits");
        let nodes = match answer {
            Answer::Button(label) => click_labeled(&mut window, &nodes, label, &mut tool, &ctx),
            Answer::Esc => {
                window.frame(vec![key(egui::Key::Escape)], |ui| tool.view(ui, &ctx));
                window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1
            }
            Answer::Outside => {
                let corner = egui::pos2(5.0, 5.0);
                window.frame(press(corner), |ui| tool.view(ui, &ctx));
                window.frame(release(corner), |ui| tool.view(ui, &ctx));
                window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1
            }
            Answer::Close => {
                assert!(
                    tool.hold_close(),
                    "premise: the waiting run holds the close"
                );
                let mut nodes = Vec::new();
                for _ in 0..3 {
                    nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
                }
                click_labeled(&mut window, &nodes, "Cancel and close", &mut tool, &ctx)
            }
        };
        assert!(!shows_text(&nodes, TITLE), "{answer:?}: answered, it goes");
        assert_eq!(
            last_line(&mut tool, &ctx),
            format!("Info - Run finished with exit code {code}"),
            "{answer:?}"
        );
        finish_check(&mut tool, &ctx);
    }
}

// The window's close is asked before the compile gets to the save.
// TC-GUI-49
#[test]
fn the_question_waits_for_the_close_prompt_s_answer() {
    let temp = crate::testing::scratch("view_save_question_close_first");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (reach, reached) = unbounded();
    tool.run_log = RunLog::in_flight_asking_once(&ctx, reached);
    let mut window = Headless::new();
    assert!(tool.hold_close(), "premise: the run holds the close");
    let draw = |tool: &mut Tool, window: &mut Headless| {
        for _ in 0..2 {
            window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        }
        window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1
    };
    draw(&mut tool, &mut window);
    reach.send(()).unwrap();
    until_asked(&mut tool, &ctx);
    let nodes = draw(&mut tool, &mut window);
    assert!(!shows_text(&nodes, TITLE), "not over the prompt");
    click_labeled(&mut window, &nodes, "Keep compiling", &mut tool, &ctx);
    let nodes = draw(&mut tool, &mut window);
    assert!(shows_text(&nodes, TITLE), "once the prompt is answered");
    tool.run_log.answer_save(false);
    last_line(&mut tool, &ctx);
    finish_check(&mut tool, &ctx);
}

// Its cancel comes too late to stop it, and before it gets to the save.
#[test]
fn a_cancelled_compile_leaves_the_save_and_does_not_ask() {
    let temp = crate::testing::scratch("view_save_question_cancelled");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (reach, reached) = unbounded();
    tool.run_log = RunLog::in_flight_asking_once(&ctx, reached);
    tool.run_log.cancel();
    reach.send(()).unwrap();
    assert_eq!(
        last_line(&mut tool, &ctx),
        "Info - Run finished with exit code 0"
    );
    finish_check(&mut tool, &ctx);
}

#[test]
fn the_question_s_two_sentences_stand_a_sentence_gap_apart() {
    let temp = crate::testing::scratch("view_save_question_gap");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    tool.run_log = RunLog::in_flight_asking(&ctx);
    let mut window = Headless::new();
    until_asked(&mut tool, &ctx);
    let mut nodes = Vec::new();
    for _ in 0..3 {
        nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    }
    let sentence = |first: &str| {
        nodes
            .iter()
            .find(|node| node.value().is_some_and(|text| text.starts_with(first)))
            .and_then(accesskit::Node::bounds)
            .expect("the sentence is drawn")
    };
    let gap = sentence("If the game's Edit mode").y0 - sentence("This puts the compiled").y1;
    assert!((gap - 8.0).abs() <= 0.5, "8 points apart, not {gap}");
    tool.run_log.answer_save(false);
    last_line(&mut tool, &ctx);
    finish_check(&mut tool, &ctx);
}

// The game leaves its Edit mode, and so writes its save, while the question is up: the compile
// adds its looks to that save, not to the one it found, nor to the one that a compile into the
// game opened before it read any export.
// TC-GUI-49
#[test]
fn update_save_adds_the_compiled_look_to_what_the_game_wrote_meanwhile() {
    for mode in [Mode::Sideload, Mode::Normal] {
        update_save_after_the_game_wrote_it(mode);
    }
}

/// A compile in `mode`, its question answered with **Update save** after the game wrote the save.
fn update_save_after_the_game_wrote_it(mode: Mode) {
    let temp = sandbox(&format!("view_save_question_update_{mode:?}"));
    let root = temp.path();
    install_pes(root);
    let save =
        root.join("KONAMI/eFootball PES 2021 SEASON UPDATE/444444444444444444/save/EDIT00000000");
    fs::create_dir_all(save.parent().unwrap()).unwrap();
    fs::write(&save, pes_savefile::fixture_save(PesVersion::Pes21)).unwrap();
    let before = fs::read(&save).unwrap();
    let ctx = tool_context(
        root,
        &format!("[compiler]\nsavefile_path = '{}'\n", save.display()),
    );
    let mut tool = Tool::with_running_probe(pes21_running);
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let compile = Asked::Compile {
        mode,
        quick: false,
        exports: Vec::new(),
    };
    tool.start(&ctx, compile);
    until_asked(&mut tool, &ctx);
    assert_eq!(fs::read(&save).unwrap(), before, "nothing written yet");

    let mut game = EditFile::load(&save).unwrap();
    let edited = game.player_mut(71405).unwrap();
    assert_ne!(edited.basic.age, 40, "premise: the game changes something");
    edited.basic.age = 40;
    game.save(&save).unwrap();
    let mut expected = EditFile::load(&save).unwrap();

    let mut nodes = Vec::new();
    for _ in 0..3 {
        nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    }
    click_labeled(&mut window, &nodes, "Update save", &mut tool, &ctx);
    last_line(&mut tool, &ctx);
    let lines = tool.run_log.texts();
    let written = format!(
        "Info - savefile_written (path={}, teams=792)",
        save.display()
    );
    assert!(lines.contains(&written), "{lines:#?}");

    let patch = fs::read_to_string(root.join("output/aesthetics_patch.toml")).unwrap();
    let game_wrote = expected.clone();
    AestheticsPatch::parse(&patch)
        .unwrap()
        .apply(&mut expected)
        .unwrap();
    let after = EditFile::load(&save).unwrap();
    assert_eq!(
        after.player(71405).unwrap().basic.age,
        40,
        "the game's change"
    );
    assert_ne!(
        game_wrote.player(79205),
        expected.player(79205),
        "premise: the compile changes the look"
    );
    for player in [71405, 79205] {
        assert_eq!(after.player(player), expected.player(player), "{player}");
    }
    finish_check(&mut tool, &ctx);
}

// TC-GUI-49
#[test]
fn a_notice_asks_once_while_another_tool_is_shown() {
    let temp = crate::testing::scratch("view_save_question_notice");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    tool.run_log = RunLog::in_flight_asking(&ctx);
    // No frame of the view is drawn: another tool's is.
    until_asked(&mut tool, &ctx);
    for _ in 0..3 {
        tool.tick(&ctx);
    }
    assert_eq!(
        notices(&requests),
        [Notice {
            text: "The Compiler asks: update PES 2021's save?".to_owned(),
            kind: NoticeKind::Info,
            action: Some(NoticeAction {
                label: "Show".to_owned(),
                effect: ActionEffect::SwitchTool(TOOL_ID.to_owned()),
            }),
        }]
    );
    tool.run_log.answer_save(false);
    last_line(&mut tool, &ctx);
    assert_eq!(notices(&requests).len(), 1, "the compile's end has its own");

    // The next compile's question gets a notice of its own.
    tool.run_log = RunLog::in_flight_asking(&ctx);
    until_asked(&mut tool, &ctx);
    tool.tick(&ctx);
    assert_eq!(notices(&requests).len(), 1, "one for the second question");
    tool.run_log.answer_save(false);
    last_line(&mut tool, &ctx);
    finish_check(&mut tool, &ctx);
}

// TC-GUI-49
#[test]
fn no_notice_asks_while_the_compiler_is_shown() {
    let temp = crate::testing::scratch("view_save_question_shown");
    let (ctx, requests) = tool_context_with_requests(temp.path(), "");
    let mut tool = Tool::new();
    tool.run_log = RunLog::in_flight_asking(&ctx);
    let mut window = Headless::new();
    poll_until_done(|| {
        window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        tool.tick(&ctx);
        tool.run_log.save_asked().is_none()
    });
    for _ in 0..3 {
        window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
        tool.tick(&ctx);
    }
    assert_eq!(notices(&requests), []);
    // The member goes to another tool with the question unanswered.
    tool.tick(&ctx);
    assert_eq!(notices(&requests).len(), 1, "once it is no longer shown");
    tool.run_log.answer_save(false);
    last_line(&mut tool, &ctx);
    finish_check(&mut tool, &ctx);
}

// The window's title and the status bar read the activity: with the game's window over this one,
// the title is all that a member sees of the question.
// TC-GUI-49
#[test]
fn the_compile_s_activity_says_that_it_waits_while_the_question_is_open() {
    let temp = crate::testing::scratch("view_save_question_activity");
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let (reach, reached) = unbounded();
    tool.run_log = RunLog::in_flight_asking_once(&ctx, reached);
    let waiting = |tool: &Tool| tool.activity().map(|activity| activity.waiting);
    assert_eq!(waiting(&tool), Some(false), "before the savefile step");
    reach.send(()).unwrap();
    until_asked(&mut tool, &ctx);
    assert_eq!(waiting(&tool), Some(true), "at the question");
    tool.run_log.answer_save(false);
    assert_ne!(waiting(&tool), Some(true), "once it is answered");
    last_line(&mut tool, &ctx);
    finish_check(&mut tool, &ctx);
}

// The question wakes the window: no input arrives while the member waits for the compile.
#[test]
fn the_question_wakes_the_window() {
    let temp = crate::testing::scratch("view_save_question_wake");
    let ctx = tool_context(temp.path(), "");
    let (woken_tx, woken) = unbounded();
    ctx.set_wake(move |delay| {
        // The receiver is gone once the test has read what it waits for.
        if woken_tx.send(delay).is_err() {
            log::debug!("a wake after the test");
        }
    });
    let question = crate::save_question::SaveQuestion::new(ctx.clone());
    question.answer(true);
    assert!(
        question.ask(PesVersion::Pes21),
        "answered before it is asked"
    );
    assert_eq!(woken.try_iter().collect::<Vec<_>>(), [Duration::ZERO]);
    assert_eq!(question.asked(), None, "and over");
}
