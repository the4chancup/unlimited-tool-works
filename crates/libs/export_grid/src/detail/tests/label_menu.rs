//! The menu a tool puts on a row's label: which labels it is asked for, what the detail
//! window does while it is open, and whose it stays when the rows change.

use studio_core::widgets::context_menu;

use super::*;

const CO: &str = "co Midcup Map";
const A: &str = "a Midcup Grid";

#[test]
fn the_label_menu_is_asked_for_each_row_with_that_row_s_own_label() {
    let mut scene = Scene::new();
    let drawn = scene.idle();
    assert_eq!(
        scene.labels,
        [
            (CO.to_owned(), drawn.one("/co/")),
            (A.to_owned(), drawn.one("/a/")),
        ]
    );
}

// TC-GUI-44
#[test]
fn an_open_label_menu_keeps_that_label_s_window_closed_and_no_other_s() {
    let mut scene = Scene::new();
    let drawn = scene.idle();
    let (co, a) = (drawn.one("/co/").center(), drawn.one("/a/").center());
    let rest = |scene: &mut Scene, at: Pos2| {
        scene.hover(at);
        scene.wait(HOVER_DELAY);
        scene.settled()
    };

    scene.label_menu_of = Some(CO);
    assert!(!any_window(&rest(&mut scene, co)), "none opens");
    let drawn = rest(&mut scene, a);
    assert!(shows(&drawn, A), "the other row's label opens its own");

    scene.label_menu_of = None;
    assert!(shows(&rest(&mut scene, co), CO), "premise: open, no menu");
    scene.label_menu_of = Some(CO);
    assert!(!any_window(&scene.idle()), "the menu closes it");
}

#[test]
fn a_pinned_label_window_stays_under_the_label_s_menu_and_a_click_still_pins() {
    let mut scene = Scene::new();
    let co = scene.idle().one("/co/").center();
    scene.label_menu_of = Some(CO);
    let (_, drawn) = scene.click(co);
    assert!(shows(&drawn, CO), "the click pins with the menu open");
    scene.wait(APART);
    assert!(shows(&scene.settled(), CO), "the pinned window stays");
}

/// One frame of the grid of `rows`, each label with a right-click menu naming its row.
fn menu_frame(window: &mut Headless, rows: &[Row], events: Vec<egui::Event>) -> Drawn {
    let mut label_menu = |row: &Row, label: &egui::Response| {
        context_menu(label, |ui| ui.label(format!("the menu of {}", row.key))).is_some()
    };
    let mut sources = Sources {
        catalog: &[],
        pictures: &mut |_| None,
        label_menu: &mut label_menu,
        fixes: &|_, _| None,
    };
    window.frame(events, |ui| {
        show(
            ui,
            "grid",
            &COLUMNS,
            rows,
            crate::Painting::default(),
            &mut Detail::default(),
            &mut sources,
        )
    })
}

// A check can put a new export's row above the one whose menu is open: an entry clicked
// there would act on the new export.
#[test]
fn an_open_label_menu_stays_its_own_row_s_when_another_row_takes_its_place() {
    let mut window = Headless::new();
    let mut rows = vec![co_row()];
    let label = menu_frame(&mut window, &rows, Vec::new())
        .one("/co/")
        .center();
    let secondary = |pressed| egui::Event::PointerButton {
        pos: label,
        button: egui::PointerButton::Secondary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    let down = vec![egui::Event::PointerMoved(label), secondary(true)];
    menu_frame(&mut window, &rows, down);
    menu_frame(&mut window, &rows, vec![secondary(false)]);
    let drawn = menu_frame(&mut window, &rows, Vec::new());
    drawn.one("the menu of co Midcup Map");

    rows.insert(0, a_row());
    menu_frame(&mut window, &rows, Vec::new());
    let drawn = menu_frame(&mut window, &rows, Vec::new());
    assert_eq!(drawn.one("/a/").center(), label, "premise: in its place");
    assert!(drawn.all("the menu of a Midcup Grid").is_empty());
    drawn.one("the menu of co Midcup Map");
}
