use std::cell::Cell;
use std::rc::Rc;

use super::*;
use crate::view::ruleset_picker::RulesDialog;

// SE-GUI-05's last clause (the Save editor becomes the active view on
// the held close) is the shell's own:
// `a_close_is_held_by_the_first_tool_with_unsaved_work_then_the_next`
// (`studio_core::shell`'s tests).
// SE-GUI-05
#[test]
fn a_window_close_prompts_and_each_answer_does_what_it_says() {
    let path = fixture(PesVersion::Pes21, "prompt_close");
    let original = std::fs::read(&path).unwrap();
    let (ctx, requests) = tool_ctx("prompt_close_ctx");
    let mut window = Headless::new();

    // Cancel keeps everything: the session as it was, no close asked.
    let mut tool = dirty_tool(&path);
    assert!(
        StudioTool::holds_close(&tool),
        "a dirty session would hold a close"
    );
    assert!(tool.view.prompt.is_none(), "asking that opens no prompt");
    assert!(
        StudioTool::hold_close(&mut tool),
        "a dirty session holds the close"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(prompt_drawn(&nodes), "the prompt is up");
    click_labeled_tool(&mut window, &nodes, "Cancel", &mut tool, &ctx);
    assert!(tool.view.prompt.is_none(), "Cancel closes it");
    assert!(tool.view.is_dirty(), "the session is as it was");
    assert!(
        requests.try_recv().is_err(),
        "no close is asked after Cancel"
    );

    // Discard drops the session and re-asks: the shell gets the close,
    // and the re-asked hold_close lets it through.
    assert!(
        StudioTool::hold_close(&mut tool),
        "a later close asks again"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    click_labeled_tool(&mut window, &nodes, "Discard", &mut tool, &ctx);
    assert_eq!(
        requests.try_recv().expect("the close request"),
        ShellRequest::Close
    );
    assert!(!StudioTool::holds_close(&tool), "nothing left to hold");
    assert!(
        !StudioTool::hold_close(&mut tool),
        "the re-asked close is not held"
    );

    // Save writes it first, then goes on: the file holds the edit, and
    // the close and the write's notice follow.
    let mut tool = dirty_tool(&path);
    assert!(StudioTool::hold_close(&mut tool));
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| tool.view(ui, &ctx));
    press_release(
        &mut window,
        centre(modal_button(&pairs, "Unsaved changes", "Save")),
        |ui| tool.view(ui, &ctx),
    );
    assert_eq!(
        requests.try_recv().expect("the close request"),
        ShellRequest::Close
    );
    assert_eq!(
        requests
            .try_recv()
            .map(|request| match request {
                ShellRequest::Notify(notice) => notice.text,
                other => panic!("the save's notice, not {other:?}"),
            })
            .expect("the save's notice")
            .as_str(),
        "EDIT00000000 saved (the replaced file is kept once as EDIT00000000.bak)"
    );
    let reopened = Session::open(&path, Recorder::default()).unwrap();
    assert_eq!(
        reopened.file().player(70101).unwrap().basic.height,
        170,
        "the reopened file holds the edit"
    );
    assert_ne!(std::fs::read(&path).unwrap(), original, "the save wrote");

    // With the probe reporting the save's own PES, Save opens the
    // question instead of writing (the field `Tool::new` fills with a
    // no-game stub under `cargo test`).
    let path = crate::test_support::game_save(PesVersion::Pes21, "prompt_close_question");
    let original = std::fs::read(&path).unwrap();
    let mut tool = dirty_tool(&path);
    tool.running = || {
        vec![RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }]
    };
    assert!(StudioTool::hold_close(&mut tool));
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| tool.view(ui, &ctx));
    press_release(
        &mut window,
        centre(modal_button(&pairs, "Unsaved changes", "Save")),
        |ui| tool.view(ui, &ctx),
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(
        nodes.iter().any(|node| node
            .value()
            .is_some_and(|value| value.contains("PES 2021 is running"))),
        "the question opens instead of writing"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "nothing wrote while the question waits"
    );
    assert!(tool.view.prompt.is_some(), "the prompt stays up behind it");
    // A settings write may ask the shell to save the file; no close.
    assert!(
        requests
            .try_iter()
            .all(|request| request != ShellRequest::Close),
        "no close is asked while the question waits"
    );
}

// SE-GUI-05
#[test]
fn opening_another_save_prompts_and_each_answer_does_what_it_says() {
    let first = fixture(PesVersion::Pes21, "prompt_open_first");
    let original = std::fs::read(&first).unwrap();
    let other = fixture(PesVersion::Pes21, "prompt_open_second");
    let mut window = Headless::new();

    // A dirty session's Open… shows the prompt, not the picker (the
    // test-build default dialog panics if it is reached).
    let mut view = dirty_view(&first);
    choose_file(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(prompt_drawn(&nodes), "the prompt is up");

    // Cancel keeps the first save open and dirty.
    click_label(&mut window, &mut view, "Cancel");
    assert!(view.prompt.is_none(), "Cancel closes it");
    assert_eq!(view.session.as_ref().unwrap().path(), first.as_path());
    assert!(view.is_dirty(), "the first save stays dirty");

    // Discard goes on: the picker follows and the picked save opens; the
    // first file is unchanged on disk.
    let picked = other.clone();
    view.open_dialog = Box::new(move |_| Some(picked.clone()));
    choose_file(&mut window, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(prompt_drawn(&nodes), "Discard's prompt is up");
    click_label(&mut window, &mut view, "Discard");
    assert_eq!(
        view.session.as_ref().unwrap().path(),
        other.as_path(),
        "the picked save opened"
    );
    assert!(!view.is_dirty(), "a fresh open has no unsaved changes");
    assert_eq!(
        std::fs::read(&first).unwrap(),
        original,
        "the first file is unchanged"
    );
}

// Discard on the question of `Open…`, then the picker cancelled: nothing
// opened, so the edited save is still open with its edit.
// SE-GUI-05
#[test]
fn a_picker_cancelled_after_discard_keeps_the_edited_save() {
    let path = fixture(PesVersion::Pes21, "prompt_open_cancelled");
    let mut view = dirty_view(&path);
    let asked = Rc::new(Cell::new(0));
    let counted = Rc::clone(&asked);
    view.open_dialog = Box::new(move |_| {
        counted.set(counted.get() + 1);
        None
    });
    let mut window = Headless::new();
    choose_file(&mut window, &mut view);
    click_label(&mut window, &mut view, "Discard");
    assert_eq!(asked.get(), 1, "premise: the picker opened");
    assert!(view.prompt.is_none(), "the question is answered");
    assert_edit_kept(&view, &path);
}

// SE-GUI-05
#[test]
fn the_prompts_save_runs_the_window_save_first() {
    let path = crate::test_support::game_save(PesVersion::Pes21, "prompt_save_question");
    let original = std::fs::read(&path).unwrap();
    let mut view = dirty_view(&path);
    prompt::open(&mut view, Pending::Close);
    let running_own = || {
        vec![RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }]
    };
    let mut window = Headless::new();

    // Save opens the question over the prompt; its Cancel keeps the
    // prompt and asks nothing of the shell.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    click_with(
        &mut window,
        &mut view,
        &running_own,
        modal_button(&pairs, "Unsaved changes", "Save"),
    );
    let pairs = question_nodes_with(&mut window, &mut view, &running_own);
    click_with(
        &mut window,
        &mut view,
        &running_own,
        modal_button(&pairs, "PES 2021 is running", "Cancel"),
    );
    assert!(view.prompt.is_some(), "the prompt stays up");
    assert!(view.edit_mode_question.is_none());
    assert!(!view.request_close, "no close is asked");
    assert_eq!(std::fs::read(&path).unwrap(), original);

    // Its Reload and Save writes and goes on: the file holds the edit,
    // the notice says the file was read again, and the close follows.
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    click_with(
        &mut window,
        &mut view,
        &running_own,
        modal_button(&pairs, "Unsaved changes", "Save"),
    );
    let pairs = question_nodes_with(&mut window, &mut view, &running_own);
    click_with(
        &mut window,
        &mut view,
        &running_own,
        modal_button(&pairs, "PES 2021 is running", "Reload and Save"),
    );
    assert_eq!(
        view.notice
            .as_ref()
            .map(|notice| (notice.text.as_str(), notice.kind)),
        Some((
            "EDIT00000000 read again and saved with your changes \
             (the replaced file is kept once as EDIT00000000.bak)",
            NoticeKind::Success
        )),
        "the write's notice"
    );
    let reopened = Session::open(&path, Recorder::default()).unwrap();
    assert_eq!(
        reopened.file().player(70101).unwrap().basic.height,
        170,
        "the file holds the edit"
    );
    assert!(view.prompt.is_none(), "the prompt is done");
    assert!(view.session.is_none(), "the session dropped");
    assert!(view.request_close, "the close is asked");
}

// The window's close asked while a dialog of the rulesets is up: the
// question stands over it, and its Cancel takes the click.
// SE-GUI-05
#[test]
fn a_close_asked_over_a_rulesets_dialog_can_be_cancelled() {
    let path = fixture(PesVersion::Pes21, "prompt_over_rules");
    let mut view = dirty_view(&path);
    view.rules_dialog = Some(RulesDialog::Remove {
        file_name: "autumn25.4ccrules".to_owned(),
        description: "4cc Autumn 25".to_owned(),
    });
    let mut window = Headless::new();
    draw(&mut window, &mut view);
    prompt::open(&mut view, Pending::Close);
    draw(&mut window, &mut view);

    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let layer = |id: &str| egui::LayerId::new(egui::Order::Foreground, egui::Id::unique(id));
    let layers: Vec<egui::LayerId> = window
        .ctx
        .memory(|memory| memory.layer_ids().collect::<Vec<_>>());
    let rank = |id: &str| {
        layers
            .iter()
            .position(|held| *held == layer(id))
            .unwrap_or_else(|| panic!("{id} is drawn in the foreground"))
    };
    assert!(
        rank("save_editor_unsaved") > rank("save_editor_rules_remove"),
        "the question over the rulesets' dialog"
    );
    let cancel = modal_button(&pairs, "Unsaved changes", "Cancel").clone();
    click(&mut window, &cancel, &mut view);
    assert!(view.prompt.is_none(), "Cancel answered the question");
    assert!(view.rules_dialog.is_some(), "the dialog under it stays");
    assert_edit_kept(&view, &path);
}

// SE-GUI-21's window rule: the running-game question says to leave the
// game's Edit mode first — Reload and Save reads the game's changes and
// adds this editor's — and nothing more (no pointer to the game's Data
// Management > Load, which P66 dropped), its answers Reload and Save and
// Cancel, no plain Save beside them.
#[test]
fn the_question_says_how_to_keep_the_write() {
    let path = fixture(PesVersion::Pes21, "question_text");
    let mut view = dirty_view(&path);
    view.edit_mode_question = Some(EditModeQuestion {
        game: PesVersion::Pes21,
        target: path,
    });
    let mut window = Headless::new();
    let pairs = question_nodes_with(&mut window, &mut view, &|| Vec::new());
    // The question's own labels: those under the lowest node holding both
    // its title and its Reload and Save button, sorted.
    let node = |id: &accesskit::NodeId| &pairs.iter().find(|(at, _)| at == id).unwrap().1;
    let under = |root: accesskit::NodeId| {
        let mut found = Vec::new();
        let mut stack = vec![root];
        while let Some(id) = stack.pop() {
            found.push(id);
            stack.extend(node(&id).children().iter().rev().copied());
        }
        found
    };
    let id_of = |role: Role, text: &str| {
        pairs
            .iter()
            .find(|(_, node)| {
                node.role() == role && (node.value() == Some(text) || node.label() == Some(text))
            })
            .map(|(id, _)| *id)
            .unwrap()
    };
    let button = id_of(Role::Button, "Reload and Save");
    let mut dialog = id_of(Role::Label, "PES 2021 is running");
    while !under(dialog).contains(&button) {
        dialog = pairs
            .iter()
            .find(|(_, parent)| parent.children().contains(&dialog))
            .map(|(id, _)| *id)
            .expect("the title and the button share an ancestor");
    }
    let mut labels: Vec<&str> = under(dialog)
        .iter()
        .map(node)
        .filter(|node| node.role() == Role::Label)
        .filter_map(|node| node.value())
        .collect();
    labels.sort_unstable();
    assert_eq!(
        labels,
        [
            "If the game's Edit mode is open, leave it first: \
             Reload and Save reads the game's changes and adds yours.",
            "PES 2021 is running",
        ],
        "the question's title and its sentence, nothing more"
    );
    let nodes: Vec<accesskit::Node> = pairs.into_iter().map(|(_, node)| node).collect();
    let button = |label: &str| {
        nodes
            .iter()
            .any(|node| node.role() == Role::Button && node.label() == Some(label))
    };
    assert!(button("Reload and Save"), "the Reload and Save button");
    assert!(button("Cancel"), "the Cancel button");
    assert!(!button("Save"), "no plain Save beside Reload and Save");
}

// The question's buttons read in order, Reload and Save then Cancel, as
// every sibling dialog draws them: `modal_buttons` adds from the right,
// so Cancel is added first and stands at the row's right edge.
#[test]
fn the_questions_buttons_read_reload_and_save_then_cancel() {
    let path = fixture(PesVersion::Pes21, "question_button_order");
    let mut view = dirty_view(&path);
    view.edit_mode_question = Some(EditModeQuestion {
        game: PesVersion::Pes21,
        target: path.clone(),
    });
    let mut window = Headless::new();
    let pairs = question_nodes_with(&mut window, &mut view, &|| Vec::new());
    let reload = modal_button(&pairs, "PES 2021 is running", "Reload and Save");
    let cancel = modal_button(&pairs, "PES 2021 is running", "Cancel");
    assert!(
        reload.bounds().expect("bounds").x0 < cancel.bounds().expect("bounds").x0,
        "Reload and Save stands left of Cancel"
    );
}

// A window close asked while the Open prompt waits retargets
// it — the answer goes toward the close, the picker never runs.
// SE-GUI-05
#[test]
fn a_close_asked_while_the_open_prompt_waits_takes_the_answer() {
    let first = fixture(PesVersion::Pes21, "prompt_close_retarget");
    let (ctx, requests) = tool_ctx("prompt_close_retarget_ctx");
    let mut window = Headless::new();

    let mut tool = dirty_tool(&first);
    choose_file(&mut window, &mut tool.view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    assert!(prompt_drawn(&nodes), "the Open prompt is up");

    // The close retargets it: Discard drops the session and asks the
    // shell to close — the picker (the test-build stub, a panic if
    // reached) is never called.
    assert!(StudioTool::hold_close(&mut tool), "the close is held");
    let (_, nodes, _) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    click_labeled_tool(&mut window, &nodes, "Discard", &mut tool, &ctx);
    assert_eq!(
        requests.try_recv().expect("the close request"),
        ShellRequest::Close
    );
    assert!(tool.view.session.is_none(), "the session dropped");
    assert!(
        !StudioTool::hold_close(&mut tool),
        "the re-asked close is not held"
    );
}

// A Save the write refuses leaves the prompt up and shows
// the refusal on top of it (the modals' top layer), its OK clickable.
// SE-GUI-05
#[test]
fn a_refused_write_under_the_prompt_shows_the_refusal_on_top() {
    let path = fixture(PesVersion::Pes21, "prompt_refusal_top");
    let mut view = dirty_view(&path);
    prompt::open(&mut view, Pending::Close);
    let mut window = Headless::new();

    // A directory in the save's place: `EditFile::save`'s copy to `.bak`
    // then fails on every OS, so the write refuses and the prompt keeps
    // up.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        modal_button(&pairs, "Unsaved changes", "Save"),
        &mut view,
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(view.prompt.is_some(), "the failed write keeps the prompt");
    assert!(view.is_dirty(), "and the session stays dirty");
    let ok = dialog_nodes(&pairs, "Save refused")
        .into_iter()
        .find(|node| node.role() == Role::Button && node.label() == Some("OK"))
        .expect("the refusal's OK in the top dialog's subtree");
    click(&mut window, ok, &mut view);
    assert!(
        view.refusal.is_none(),
        "the click reached the refusal's OK, not the backdrop"
    );
    assert!(view.prompt.is_some(), "the prompt stays up behind it");
}

// A write refused when asked through the running-game question keeps the
// prompt, the session and the close unanswered, since a failed write is no
// Discard, and shows the refusal on top.
// SE-GUI-05
#[test]
fn a_refused_write_under_the_question_keeps_the_prompt_and_shows_the_refusal() {
    let path = crate::test_support::game_save(PesVersion::Pes21, "prompt_question_refusal");
    let mut view = dirty_view(&path);
    prompt::open(&mut view, Pending::Close);
    let running_own = || {
        vec![RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }]
    };
    let mut window = Headless::new();

    // A directory in the save's place: `reload_and_save` reads the file
    // again before writing, and the read fails on a directory, so the
    // write refuses.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    click_with(
        &mut window,
        &mut view,
        &running_own,
        modal_button(&pairs, "Unsaved changes", "Save"),
    );
    let pairs = question_nodes_with(&mut window, &mut view, &running_own);
    click_with(
        &mut window,
        &mut view,
        &running_own,
        modal_button(&pairs, "PES 2021 is running", "Reload and Save"),
    );

    assert!(
        view.refusal.is_some(),
        "the refused write shows its refusal"
    );
    assert!(view.prompt.is_some(), "the prompt stays up");
    assert!(view.session.is_some(), "the session stays open");
    assert!(view.is_dirty(), "and dirty");
    assert!(!view.request_close, "no close is asked");
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    dialog_nodes(&pairs, "Save refused")
        .into_iter()
        .find(|node| node.role() == Role::Button && node.label() == Some("OK"))
        .expect("the refusal's OK in the top dialog's subtree");
}

// Esc on the prompt is its Cancel — it closes, the session
// untouched and still dirty.
// SE-GUI-05
#[test]
fn escape_on_the_prompt_closes_it_and_changes_nothing() {
    let path = fixture(PesVersion::Pes21, "prompt_escape");
    let original = std::fs::read(&path).unwrap();
    let mut view = dirty_view(&path);
    prompt::open(&mut view, Pending::Close);
    let mut window = Headless::new();
    // One frame for the modal to register as the top one, then Escape.
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(view.prompt.is_some(), "premise: the prompt is up");
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(view.prompt.is_none(), "Escape closes the prompt");
    let session = view.session.as_ref().expect("the session kept");
    assert!(session.is_dirty(), "still dirty");
    assert_eq!(
        session.file().player(70101).unwrap().basic.height,
        170,
        "the edit kept"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "the file unchanged"
    );
    assert!(!view.request_close, "no close is asked");
}

// SE-GUI-21's window rule: Esc on the running-game question closes it;
// the prompt behind stays, the file unchanged.
#[test]
fn escape_on_the_question_closes_it_and_keeps_the_prompt() {
    let path = fixture(PesVersion::Pes21, "question_escape");
    let original = std::fs::read(&path).unwrap();
    let mut view = dirty_view(&path);
    prompt::open(&mut view, Pending::Close);
    view.edit_mode_question = Some(EditModeQuestion {
        game: PesVersion::Pes21,
        target: path.clone(),
    });
    let mut window = Headless::new();
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        view.edit_mode_question.is_some(),
        "premise: the question is up"
    );
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(
        view.edit_mode_question.is_none(),
        "Escape closes the question"
    );
    assert!(view.prompt.is_some(), "the prompt stays up");
    assert!(view.is_dirty(), "still dirty");
    assert_eq!(std::fs::read(&path).unwrap(), original, "nothing wrote");
}

// The prompt alone holds every shortcut dead while up (the prompt's own
// buttons are the way out): Ctrl+S saves nothing, Ctrl+Z undoes nothing.
#[test]
fn the_shortcuts_do_not_act_behind_the_unsaved_prompt_alone() {
    let path = fixture(PesVersion::Pes21, "keys_prompt_alone");
    let original = std::fs::read(&path).unwrap();
    let mut view = dirty_view(&path);
    prompt::open(&mut view, Pending::Close);
    let revision = view.session.as_ref().unwrap().revision();
    let mut window = Headless::new();
    for key_event in [egui::Key::S, egui::Key::Z] {
        window.frame(vec![key(key_event, egui::Modifiers::CTRL, true)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
    }
    assert!(view.prompt.is_some(), "the prompt stays up");
    assert_eq!(
        view.session.as_ref().unwrap().revision(),
        revision,
        "Ctrl+Z undid nothing"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "Ctrl+S wrote nothing"
    );
    assert!(view.is_dirty(), "still dirty");
}

// The running-game question alone holds them dead too (the question's
// buttons are the way out).
#[test]
fn the_shortcuts_do_not_act_behind_the_edit_mode_question_alone() {
    let path = fixture(PesVersion::Pes21, "keys_question_alone");
    let original = std::fs::read(&path).unwrap();
    let mut view = dirty_view(&path);
    view.edit_mode_question = Some(EditModeQuestion {
        game: PesVersion::Pes21,
        target: path.clone(),
    });
    let revision = view.session.as_ref().unwrap().revision();
    let mut window = Headless::new();
    for key_event in [egui::Key::S, egui::Key::Z] {
        window.frame(vec![key(key_event, egui::Modifiers::CTRL, true)], |ui| {
            show(ui, &mut view, &|| Vec::new())
        });
    }
    assert!(view.edit_mode_question.is_some(), "the question stays up");
    assert_eq!(
        view.session.as_ref().unwrap().revision(),
        revision,
        "Ctrl+Z undid nothing"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "Ctrl+S wrote nothing"
    );
}
