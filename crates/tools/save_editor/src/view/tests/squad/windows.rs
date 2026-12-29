//! Who has the keys while a floating window stands over the Squad table.

use super::super::clipboard::ctrl_c;
use super::super::comparator;
use super::super::copy_stats;
use super::super::live_marks::{live_result_held, violation};
use super::boxes::{gd_cards, heading_box, holders};
use super::marks::held_result;
use super::typing::{pick, press, speed, type_text};
use super::*;

// SE-GUI-121
#[test]
fn a_press_decides_whether_help_or_the_table_has_the_keys() {
    let (mut view, mut window) = gd_cards("squad_windows_help", &[72203]);
    let beside_box = heading_box(&mut window, &mut view, "P72203") - egui::vec2(8.0, 0.0);
    click_at(&mut window, beside_box, &mut view);
    let space = || vec![key(egui::Key::Space, egui::Modifiers::NONE, true)];

    frame_with_help(&mut window, &mut view, Vec::new());
    frame_with_help(&mut window, &mut view, space());
    assert_eq!(holders(&view), [72203], "Space with Help just opened");
    let digit = vec![egui::Event::Text("8".to_owned())];
    frame_with_help(&mut window, &mut view, digit);
    assert!(
        view.squad_typing.is_none(),
        "a digit with Help just opened is typed over no cell"
    );

    let (help, _) = click_with_help(&mut window, &mut view, beside_box);
    assert!(!help.contains(beside_box), "premise: Help covers no cell");
    frame_with_help(&mut window, &mut view, space());
    assert!(holders(&view).is_empty(), "Space once the cell is clicked");

    click_with_help(&mut window, &mut view, help.center());
    frame_with_help(&mut window, &mut view, space());
    assert!(holders(&view).is_empty(), "Space once Help is clicked");

    // Help closed.
    draw(&mut window, &mut view);
    press(&mut window, &mut view, egui::Key::Space);
    assert_eq!(holders(&view), [72203], "Space once Help is closed");
}

// A press on the menu gives the keys to the table, and the window, open already, does not
// appear anew.
// SE-GUI-121
#[test]
fn copy_swap_stats_picked_again_while_open_takes_the_keys() {
    let (mut view, mut window) = gd_cards("squad_windows_copy", &[72203]);
    let beside_box = heading_box(&mut window, &mut view, "P72203") - egui::vec2(8.0, 0.0);
    click_at(&mut window, beside_box, &mut view);
    copy_stats::open_window(&mut window, &mut view);
    click_at(&mut window, beside_box, &mut view);
    press(&mut window, &mut view, egui::Key::Space);
    assert!(
        holders(&view).is_empty(),
        "premise: the table has the keys once its cell is clicked"
    );

    copy_stats::open_window(&mut window, &mut view);
    press(&mut window, &mut view, egui::Key::Space);
    assert!(
        holders(&view).is_empty(),
        "Space with the entry picked again"
    );
}

// Ctrl+V waits for the keys as Space does. The Edit menu's Paste needs no
// click on the table first, since the press on the menu's own button takes the
// keys from Help. The text it asks for comes on the next frame, as Ctrl+V's
// does.
// SE-GUI-121
#[test]
fn a_paste_reaches_the_cells_only_while_the_table_has_the_keys() {
    let (mut view, mut window) = gd_cards("squad_windows_paste", &[]);
    let heading = stat_name(PesVersion::Pes21, "speed");
    pick(&mut window, &mut view, "P72203", &heading);
    type_text(&mut window, &mut view, "88");
    press(&mut window, &mut view, egui::Key::Enter);
    pick(&mut window, &mut view, "P72203", &heading);
    let copied = ctrl_c(&mut window, &mut view).expect("Ctrl+C copied the cell");
    assert_eq!(copied, "88", "premise: 72203's Speed is copied");
    let paste = || vec![egui::Event::Paste(copied.clone())];
    let nodes = draw(&mut window, &mut view);
    let cell = |name| centre(cell_in_row(&nodes, name, &heading, Role::Label));
    let (first, second) = (cell("P72205"), cell("P72207"));
    let before = speed(&view, 72205);
    assert!(
        before != 88 && speed(&view, 72207) == before,
        "premise: neither player has 88"
    );

    click_at(&mut window, first, &mut view);
    frame_with_help(&mut window, &mut view, Vec::new());
    frame_with_help(&mut window, &mut view, paste());
    assert_eq!(speed(&view, 72205), before, "a paste with Help just opened");
    let (help, _) = click_with_help(&mut window, &mut view, first);
    assert!(!help.contains(first), "premise: Help covers no cell");
    frame_with_help(&mut window, &mut view, paste());
    assert_eq!(speed(&view, 72205), 88, "a paste once the cell is clicked");

    click_with_help(&mut window, &mut view, second);
    click_with_help(&mut window, &mut view, help.center());
    frame_with_help(&mut window, &mut view, paste());
    assert_eq!(speed(&view, 72207), before, "a paste once Help is clicked");
    let (_, nodes) = frame_with_help(&mut window, &mut view, Vec::new());
    click_with_help(&mut window, &mut view, centre(menu_button(&nodes, "Edit")));
    let (_, nodes) = frame_with_help(&mut window, &mut view, Vec::new());
    click_with_help(&mut window, &mut view, centre(menu_item(&nodes, "Paste")));
    assert_eq!(
        speed(&view, 72207),
        before,
        "the menu only asks for the text"
    );
    frame_with_help(&mut window, &mut view, paste());
    assert_eq!(speed(&view, 72207), 88, "the menu's paste, Help still open");
}

/// Live AATF popped out over `view`'s screen, which shows /gd/, its check held
/// with one broken rule: the age of 72215, on roster slot 14. Returns the
/// middle of his row in the window.
pub(in crate::view::tests) fn popped_out_row(
    window: &mut Headless,
    view: &mut SaveView,
) -> egui::Pos2 {
    let age = aatf::ViolationKind::Age {
        age: 60,
        min: 15,
        max: 50,
    };
    let broken = vec![violation(Some(14), aatf::Severity::Error, age)];
    view.live_aatf = true;
    view.live_window = true;
    let result = held_result(view, 722, broken);
    live_result_held(window, view, result);
    let nodes = draw(window, view);
    let row = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Button && node.label().is_some_and(|label| label.contains("60"))
        })
        .collect();
    centre(only(row, "the row of 72215's age"))
}

// SE-GUI-121
#[test]
fn a_click_on_a_comparator_row_gives_the_table_the_keys() {
    let (mut view, _) = open_734_with("squad_windows_comparator", &[73401], 183);
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    let heading = stat_name(PesVersion::Pes17, "speed");
    click_squad_label(
        &mut window,
        &mut view,
        &nodes,
        "Muh Spooks",
        &heading,
        false,
    );
    let picked = comparator::picked_save(&comparator::scratch_of(&view), "picked", |_| {});
    view.panel = Some(Panel::Comparator);
    draw(&mut window, &mut view);
    comparator::pick(&mut window, &mut view, picked);
    comparator::compared(&mut window, &mut view);
    let pairs = comparator::scroll_to(&mut window, &mut view, "Height 185 \u{2192} 183");
    let (_, row) = comparator::comparator_button(&pairs, "Height 185 \u{2192} 183");
    type_text(&mut window, &mut view, "8");
    assert!(
        view.squad_typing.is_none(),
        "premise: the window has the keys"
    );

    click(&mut window, row, &mut view);
    draw(&mut window, &mut view);
    type_text(&mut window, &mut view, "8");
    assert!(
        view.squad_typing.is_some(),
        "the digit is typed in the cell"
    );
}

// SE-GUI-121
#[test]
fn a_click_on_a_popped_out_live_aatf_row_gives_the_table_the_keys() {
    let (mut view, mut window) =
        squad_selection_window("squad_windows_live", 1600.0, DEFAULT_PANE.y);
    let heading = stat_name(PesVersion::Pes21, "speed");
    pick(&mut window, &mut view, "P72203", &heading);
    let before = speed(&view, 72203);
    assert!(
        before != 88 && speed(&view, 72215) != 88,
        "premise: neither player has 88"
    );
    let row = popped_out_row(&mut window, &mut view);
    type_text(&mut window, &mut view, "8");
    assert!(
        view.squad_typing.is_none(),
        "premise: the window has the keys once it opens"
    );

    click_at(&mut window, row, &mut view);
    type_text(&mut window, &mut view, "88");
    press(&mut window, &mut view, egui::Key::Enter);
    assert_eq!(speed(&view, 72215), 88, "the row's player has the text");
    assert_eq!(speed(&view, 72203), before, "the one before him does not");
}
