//! An aesthetics patch another tool hands over: its panel over the open save, or the welcome
//! panel's line until a save is opened.

use studio_core::StudioTool;

use super::*;
use crate::Tool;
use crate::test_support::tool_context;

/// The welcome panel's line while `patch.toml` waits for its save.
const ASKS: &str = "Open the save to apply patch.toml to";

// TC-GUI-50
#[test]
fn a_patch_handed_over_shows_in_its_panel_over_the_open_save() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_handed_over");
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![co_block(&view)],
    );
    let path = write_patch(&view, &text);
    let before = revision(&view);
    let mut tool = Tool::new();
    tool.view = view;

    let folder = path.parent().expect("the test's folder");
    let (ctx, ..) = tool_context(folder, studio_core::Settings::default());
    tool.open_file(&path, &ctx);
    assert_eq!(
        ctx.recorder().step_lines(),
        [format!("picked {}", path.display())],
        "the journal names it like a patch picked by hand"
    );
    view = tool.view;
    let lines = panel_lines(&mut window, &mut view);
    assert_eq!(
        lines[..3],
        [
            "Open patch\u{2026}",
            "Apply",
            "patch.toml: team 714 /co/, player 03"
        ]
    );
    assert_eq!(lines[3..], table(&CO_ROWS));
    assert_eq!(revision(&view), before, "nothing applied yet");
    assert!(!view.is_dirty());
}

// TC-GUI-50
#[test]
fn a_patch_handed_over_with_no_save_open_waits_for_the_next_one() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_waits");
    view.discover = Box::new(|_| Vec::new());
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![co_block(&view)],
    );
    let path = write_patch(&view, &text);
    let save = view.save_path().expect("an open save").to_owned();
    view.close_save();
    let asks = |window: &mut Headless, view: &mut SaveView| {
        for _ in 0..2 {
            window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        }
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let top = |text: &str| {
            nodes
                .iter()
                .find(|node| {
                    node.value() == Some(text)
                        || node.label().is_some_and(|label| label.starts_with(text))
                })
                .map(|node| node.bounds().expect("a drawn node has bounds").y0)
        };
        let open = top("Open\u{2026}").expect("the welcome panel's first entry");
        top(ASKS).map(|asks| asks < open)
    };
    assert_eq!(asks(&mut window, &mut view), None, "no patch is waiting");

    let mut tool = Tool::new();
    tool.view = view;
    let folder = path.parent().expect("the test's folder");
    let (ctx, ..) = tool_context(folder, studio_core::Settings::default());
    tool.open_file(&path, &ctx);
    view = tool.view;
    assert_eq!(asks(&mut window, &mut view), Some(true), "above the opens");
    // A save that does not open leaves the patch waiting.
    view.open(&path);
    assert!(view.session.is_none(), "premise: a patch is no save");
    view.refusal = None;
    assert_eq!(asks(&mut window, &mut view), Some(true));

    view.open(&save);
    assert_eq!(panel_lines(&mut window, &mut view)[3..], table(&CO_ROWS));
    assert!(!view.is_dirty(), "nothing applied yet");

    // It is the next save's alone.
    view.close_save();
    assert_eq!(asks(&mut window, &mut view), None);
    view.open(&save);
    assert!(view.panel.is_none(), "no patch is left for the one after");
}

// TC-GUI-50
#[test]
fn a_patch_handed_over_a_save_of_another_version_shows_its_refusal() {
    let (mut view, mut window) = open_save(PesVersion::Pes17, "patch_handed_refused");
    let text = patch_text(PesVersion::Pes21, ALLOCATION_SCHEME_VERSION, vec![]);
    let path = write_patch(&view, &text);
    view.open_patch(&path);
    assert_eq!(
        panel_lines(&mut window, &mut view)[1..],
        [format!(
            "{}: the patch is for PES 2021, the save is PES 2017",
            path.display()
        )]
    );
}
