//! The Second save dropdown (SE-GUI-13): what its list holds and in which
//! order, a listed save's hover and pick, `Browse…`, the list built once
//! while it is open, the wheel over the closed dropdown and the closed
//! dropdown's width.

use std::cell::Cell;
use std::rc::Rc;
use std::time::SystemTime;

use super::super::file_menu::{discover_counted, write_game_save};
use super::*;
use crate::settings::RecentSave;
use crate::view::file_menu::folder_and_file;

const PICK_A_SAVE: &str = "(pick a save)";
const BROWSE: &str = "Browse\u{2026}";

/// A PES 17 or PES 21 fixture save written as `name` in the `folder` under
/// `dir`; returns its path.
fn save_in(dir: &Path, folder: &str, name: &str, version: PesVersion) -> PathBuf {
    let folder = dir.join(folder);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, fixture_save(version)).unwrap();
    path
}

/// A recent save's entry.
fn recent(path: &Path, version: PesVersion) -> RecentSave {
    RecentSave {
        path: path.to_path_buf(),
        version,
    }
}

/// An open PES 17 save with the Comparator open and nothing picked, the
/// game's own PES 17 save under a scratch `Documents` (found through
/// `discover_savefiles_in`) and the recent saves the list is built from.
struct Scene {
    view: SaveView,
    window: Headless,
    /// The game's own PES 17 save.
    game: PathBuf,
    /// The two recent PES 17 saves still on disk, outside the game's
    /// folders, in the recents' order.
    newest: PathBuf,
    older: PathBuf,
    /// The recent PES 17 save whose file the scene deletes: a test writes
    /// it back so a list built again lists it.
    gone: PathBuf,
    /// How many times discovery ran.
    discoveries: Rc<Cell<usize>>,
}

/// The scene, its recents newest first: `newest`, the open save, a PES 21
/// save, the game's save, a PES 17 save whose file is gone, `older`.
fn scene(test: &str) -> Scene {
    let (mut view, window) = open_734_with(test, &[73401], 183);
    let dir = scratch_of(&view);
    let open = view
        .session
        .as_ref()
        .expect("an open save")
        .path()
        .to_path_buf();
    let documents = dir.join("Documents");
    let game = write_game_save(&documents, PesVersion::Pes17, None, SystemTime::now());
    let newest = save_in(&dir, "backups", "EDIT00000000 - VGL26", PesVersion::Pes17);
    let older = save_in(&dir, "backups", "EDIT00000000 - VGL25", PesVersion::Pes17);
    let other_version = save_in(&dir, "backups", "EDIT00000000 - PES21", PesVersion::Pes21);
    let gone = save_in(&dir, "backups", "EDIT00000000 - gone", PesVersion::Pes17);
    std::fs::remove_file(&gone).unwrap();
    view.recents = vec![
        recent(&newest, PesVersion::Pes17),
        recent(&open, PesVersion::Pes17),
        recent(&other_version, PesVersion::Pes21),
        recent(&game, PesVersion::Pes17),
        recent(&gone, PesVersion::Pes17),
        recent(&older, PesVersion::Pes17),
    ];
    let discoveries = discover_counted(&mut view, &documents);
    view.panel = Some(Panel::Comparator);
    Scene {
        view,
        window,
        game,
        newest,
        older,
        gone,
        discoveries,
    }
}

/// The open list's row labels, top to bottom.
fn list_labels(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<String> {
    popup_rows(pairs)
        .into_iter()
        .map(|(_, node)| node.label().expect("a labeled row").to_owned())
        .collect()
}

/// The open list's row labeled `label`.
fn list_row<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> (accesskit::NodeId, &'a accesskit::Node) {
    only_borrowed(
        popup_rows(pairs),
        |node| node.label() == Some(label),
        &format!("list row {label:?}"),
    )
    .unwrap_or_else(|| panic!("no list row {label:?} in {:?}", list_labels(pairs)))
}

/// The picked save's path, if one is picked.
fn picked_path(view: &SaveView) -> Option<&Path> {
    view.comparator
        .picked
        .as_ref()
        .map(|(path, _)| path.as_path())
}

// SE-GUI-13
#[test]
fn the_list_holds_the_game_save_then_the_recent_saves_of_its_version() {
    let mut scene = scene("comparator_second_list");
    let pairs = open_second_list(&mut scene.window, &mut scene.view);
    assert_eq!(
        list_labels(&pairs),
        [
            PICK_A_SAVE.to_owned(),
            folder_and_file(&scene.game),
            folder_and_file(&scene.newest),
            folder_and_file(&scene.older),
            BROWSE.to_owned(),
        ],
        "the game's save, then the recent PES 17 saves still on disk, each once, the open save left out"
    );
    let checked: Vec<&str> = popup_rows(&pairs)
        .into_iter()
        .filter(|(_, node)| node.toggled() == Some(accesskit::Toggled::True))
        .filter_map(|(_, node)| node.label())
        .collect();
    assert_eq!(
        checked,
        [PICK_A_SAVE],
        "nothing picked: the first row is the checked one"
    );
}

// SE-GUI-13
#[test]
fn each_listed_save_hovers_its_full_path() {
    let mut scene = scene("comparator_second_hover");
    let pairs = open_second_list(&mut scene.window, &mut scene.view);
    let (_, row) = list_row(&pairs, &folder_and_file(&scene.newest));
    let at = centre(row);
    let tip = tooltip_containing(
        &mut scene.window,
        &mut scene.view,
        at,
        &scene.newest.display().to_string(),
    );
    assert_eq!(tip, Some(scene.newest.display().to_string()));
}

// SE-GUI-13
#[test]
fn a_listed_saves_click_picks_and_compares_it() {
    let mut scene = scene("comparator_second_click");
    click_list_row(
        &mut scene.window,
        &mut scene.view,
        &folder_and_file(&scene.newest),
    );
    assert_eq!(picked_path(&scene.view), Some(scene.newest.as_path()));
    compared(&mut scene.window, &mut scene.view);
}

// SE-GUI-13
#[test]
fn a_save_picked_through_browse_stays_listed_while_picked() {
    let mut scene = scene("comparator_second_browse");
    let dir = scratch_of(&scene.view);
    let elsewhere = save_in(&dir, "elsewhere", "EDIT00000000", PesVersion::Pes17);
    browse(&mut scene.window, &mut scene.view, elsewhere.clone());
    assert_eq!(picked_path(&scene.view), Some(elsewhere.as_path()));
    compared(&mut scene.window, &mut scene.view);

    let pairs = open_second_list(&mut scene.window, &mut scene.view);
    let last = folder_and_file(&elsewhere);
    let labels = list_labels(&pairs);
    assert_eq!(
        labels[labels.len() - 2..],
        [last.clone(), BROWSE.to_owned()],
        "the picked save ends the saves: {labels:?}"
    );
    let checked: Vec<&str> = popup_rows(&pairs)
        .into_iter()
        .filter(|(_, node)| node.toggled() == Some(accesskit::Toggled::True))
        .filter_map(|(_, node)| node.label())
        .collect();
    assert_eq!(
        checked,
        [last.as_str()],
        "the picked save is the checked row"
    );
}

// The open save's own file, which only `Browse…` can reach, is refused
// under the dropdown, though its path is spelled another way: the earlier
// pick goes and nothing is compared.
// SE-GUI-13
#[test]
fn the_open_save_picked_through_browse_is_refused() {
    let mut scene = scene("comparator_second_open_save");
    click_list_row(
        &mut scene.window,
        &mut scene.view,
        &folder_and_file(&scene.newest),
    );
    compared(&mut scene.window, &mut scene.view);
    let open = scene.view.session.as_ref().unwrap().path().to_path_buf();
    let folder = open.parent().unwrap();
    let respelled = folder
        .join("..")
        .join(folder.file_name().unwrap())
        .join(open.file_name().unwrap());
    assert_ne!(respelled, open, "premise: another spelling");
    browse(&mut scene.window, &mut scene.view, respelled);
    assert_eq!(picked_path(&scene.view), None, "nothing picked any more");
    let lines = window_lines(&mut scene.window, &mut scene.view, "Comparator");
    assert!(
        lines
            .iter()
            .any(|line| line == "The picked save is the open one: pick another."),
        "the refusal: {lines:?}"
    );
    let comparison = &scene.view.comparator.comparison;
    assert!(
        comparison.pending.is_none() && comparison.result.is_none(),
        "no comparison"
    );
}

// Something else writes the picked save, as a compile writes the game's:
// while the window stays shown nothing reads the file again; shown again,
// after it was closed or after another tool stood in front, it compares
// what the file holds by then.
// SE-GUI-13
#[test]
fn a_picked_save_written_by_another_program_is_read_again_when_the_window_is_shown_again() {
    for (test, closed) in [
        ("comparator_second_written_closed", true),
        ("comparator_second_written_other_tool", false),
    ] {
        let mut scene = scene(test);
        click_list_row(
            &mut scene.window,
            &mut scene.view,
            &folder_and_file(&scene.game),
        );
        compared(&mut scene.window, &mut scene.view);
        let revision = |view: &SaveView| view.comparator.picked.as_ref().unwrap().1.revision();
        let before = revision(&scene.view);
        rewrite_with_height_180(&scene.game);
        idle_frames(&mut scene.window, &mut scene.view, 3);
        assert_eq!(
            revision(&scene.view),
            before,
            "{test}: not read again while the window stays shown"
        );

        if closed {
            scene.view.panel = None;
            draw(&mut scene.window, &mut scene.view);
            scene.view.panel = Some(Panel::Comparator);
        } else {
            scene.window.frame(Vec::new(), |_| {});
        }
        draw(&mut scene.window, &mut scene.view);
        assert_eq!(picked_path(&scene.view), Some(scene.game.as_path()));
        assert_ne!(revision(&scene.view), before, "{test}: read again");
        compared(&mut scene.window, &mut scene.view);
        let pairs = scroll_to(
            &mut scene.window,
            &mut scene.view,
            "Height 180 \u{2192} 185",
        );
        comparator_button(&pairs, "Height 180 \u{2192} 185");
    }
}

// The same with a save of another version written there: read again, it is
// refused as at a pick, and the earlier comparison goes.
// SE-GUI-13
#[test]
fn a_picked_save_replaced_by_another_version_s_is_refused_when_the_window_is_shown_again() {
    let mut scene = scene("comparator_second_replaced");
    click_list_row(
        &mut scene.window,
        &mut scene.view,
        &folder_and_file(&scene.game),
    );
    compared(&mut scene.window, &mut scene.view);
    std::fs::write(&scene.game, fixture_save(PesVersion::Pes21)).unwrap();

    scene.window.frame(Vec::new(), |_| {});
    draw(&mut scene.window, &mut scene.view);

    assert_eq!(picked_path(&scene.view), None, "nothing picked any more");
    assert!(scene.view.comparator.comparison.result.is_none());
    let lines = window_lines(&mut scene.window, &mut scene.view, "Comparator");
    assert!(
        lines
            .iter()
            .any(|line| line.starts_with("The picked save is a PES 2021 save")),
        "the refusal: {lines:?}"
    );
}

/// The save at `path` written over by the fixture with 73404's height 180,
/// where the open save has 185.
fn rewrite_with_height_180(path: &Path) {
    let name = path.file_name().and_then(|name| name.to_str());
    let written = picked_save(
        path.parent().expect("the save's folder"),
        name.expect("a file name"),
        |file| {
            file.player_mut(73404)
                .expect("73404 is a player")
                .basic
                .height = 180;
        },
    );
    assert_eq!(written, path, "the rewrite lands on the save");
}

// The list is built when the dropdown opens and kept until it closes:
// discovery and the recents' `exists` are file system calls.
// SE-GUI-13
#[test]
fn the_list_is_built_once_while_open() {
    let mut scene = scene("comparator_second_built_once");
    open_second_list(&mut scene.window, &mut scene.view);
    for _ in 0..3 {
        draw(&mut scene.window, &mut scene.view);
    }
    assert_eq!(
        scene.discoveries.get(),
        1,
        "built once for three frames open"
    );

    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    let combo = second_save_combo(&pairs).clone();
    click(&mut scene.window, &combo, &mut scene.view);
    draw(&mut scene.window, &mut scene.view);
    assert_eq!(scene.discoveries.get(), 1, "closing builds nothing");
    open_second_list(&mut scene.window, &mut scene.view);
    assert_eq!(scene.discoveries.get(), 2, "built again when it reopens");
}

// The list is not checked again while it stays open: a save written
// while it is open is not listed until it closes and opens again.
// SE-GUI-13
#[test]
fn the_list_is_not_built_again_while_it_stays_open() {
    let mut scene = scene("comparator_second_list_kept");
    let pairs = open_second_list(&mut scene.window, &mut scene.view);
    let before = list_labels(&pairs);
    assert!(
        !before.contains(&folder_and_file(&scene.gone)),
        "premise: the gone save is not listed: {before:?}"
    );

    std::fs::write(&scene.gone, fixture_save(PesVersion::Pes17)).unwrap();
    draw(&mut scene.window, &mut scene.view);
    draw(&mut scene.window, &mut scene.view);
    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    assert_eq!(
        list_labels(&pairs),
        before,
        "a save written while the list is open is not listed"
    );

    // Closed and opened again, the list is built anew and holds it.
    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    let combo = second_save_combo(&pairs).clone();
    click(&mut scene.window, &combo, &mut scene.view);
    draw(&mut scene.window, &mut scene.view);
    let pairs = open_second_list(&mut scene.window, &mut scene.view);
    assert_eq!(
        list_labels(&pairs),
        [
            PICK_A_SAVE.to_owned(),
            folder_and_file(&scene.game),
            folder_and_file(&scene.newest),
            folder_and_file(&scene.gone),
            folder_and_file(&scene.older),
            BROWSE.to_owned(),
        ],
        "the recents' order, the written-back save between newest and older"
    );
}

// SE-GUI-13
#[test]
fn the_wheel_steps_through_the_listed_saves() {
    let mut scene = scene("comparator_second_wheel");
    fn step(scene: &mut Scene, up: bool) -> Option<PathBuf> {
        // Export appears with the first pick and moves the dropdown left:
        // the pointer goes to where it stands now.
        let pairs = draw_pairs(&mut scene.window, &mut scene.view);
        let at = centre(second_save_combo(&pairs));
        notch(&mut scene.window, &mut scene.view, at, up);
        idle_frames(&mut scene.window, &mut scene.view, 3);
        picked_path(&scene.view).map(Path::to_path_buf)
    }
    assert_eq!(
        step(&mut scene, false),
        Some(scene.game.clone()),
        "down from none"
    );
    compared(&mut scene.window, &mut scene.view);
    assert_eq!(
        step(&mut scene, false),
        Some(scene.newest.clone()),
        "down again"
    );
    assert_eq!(step(&mut scene, true), Some(scene.game.clone()), "up");
    assert_eq!(
        step(&mut scene, true),
        Some(scene.game.clone()),
        "up to (pick a save) keeps the pick"
    );
}

// A notch up over the closed dropdown with nothing picked picks
// nothing: `(pick a save)` is the list's first row, and a step to it
// changes nothing — no pick, no refusal, no comparison.
// SE-GUI-13
#[test]
fn a_notch_up_with_nothing_picked_picks_nothing() {
    let mut scene = scene("comparator_second_wheel_up_none");
    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    let at = centre(second_save_combo(&pairs));
    notch(&mut scene.window, &mut scene.view, at, true);
    idle_frames(&mut scene.window, &mut scene.view, 3);
    assert_eq!(picked_path(&scene.view), None, "nothing picked");
    // `refused` is private to the comparator: the pick prompt stands
    // only while nothing is picked and nothing was refused.
    let lines = window_lines(&mut scene.window, &mut scene.view, "Comparator");
    assert!(
        lines
            .iter()
            .any(|line| line == "Pick a save of the same version to compare against."),
        "the pick prompt stands, so no refusal is shown: {lines:?}"
    );
    assert!(
        scene.view.comparator.comparison.pending.is_none(),
        "no comparison pending"
    );
}

// SE-GUI-13
#[test]
fn the_pick_a_save_row_changes_nothing() {
    let mut scene = scene("comparator_second_none");
    click_list_row(
        &mut scene.window,
        &mut scene.view,
        &folder_and_file(&scene.newest),
    );
    compared(&mut scene.window, &mut scene.view);
    let revision = scene.view.comparator.picked.as_ref().unwrap().1.revision();

    click_list_row(&mut scene.window, &mut scene.view, PICK_A_SAVE);
    idle_frames(&mut scene.window, &mut scene.view, 3);
    let picked = scene.view.comparator.picked.as_ref().expect("still picked");
    assert_eq!(picked.0, scene.newest, "the pick stays");
    assert_eq!(picked.1.revision(), revision, "the save was not read again");
    assert!(
        scene.view.comparator.comparison.pending.is_none(),
        "no comparison started"
    );
}

// A click on the checked row picks and compares again: the file may
// have changed on disk since the pick.
// SE-GUI-13
#[test]
fn a_click_on_the_checked_row_compares_again() {
    let mut scene = scene("comparator_second_repick_checked");
    click_list_row(
        &mut scene.window,
        &mut scene.view,
        &folder_and_file(&scene.newest),
    );
    compared(&mut scene.window, &mut scene.view);
    let revision = scene
        .view
        .comparator
        .picked
        .as_ref()
        .expect("a picked save")
        .1
        .revision();

    rewrite_with_height_180(&scene.newest);
    click_list_row(
        &mut scene.window,
        &mut scene.view,
        &folder_and_file(&scene.newest),
    );
    let picked = scene.view.comparator.picked.as_ref().expect("still picked");
    assert_ne!(picked.1.revision(), revision, "the save was read again");
    compared(&mut scene.window, &mut scene.view);
    let pairs = scroll_to(
        &mut scene.window,
        &mut scene.view,
        "Height 180 \u{2192} 185",
    );
    comparator_button(&pairs, "Height 180 \u{2192} 185");
}

// One separator stands between the saves and `Browse…`, and only
// there.
// SE-GUI-13
#[test]
fn the_only_separator_stands_between_the_saves_and_browse() {
    let mut scene = scene("comparator_second_separator");
    open_second_list(&mut scene.window, &mut scene.view);
    let (_, pairs, shapes) = scene
        .window
        .frame_ids(Vec::new(), |ui| show(ui, &mut scene.view, &|| Vec::new()));
    let rows = popup_rows(&pairs);
    let bounds: Vec<accesskit::Rect> = rows
        .iter()
        .map(|(_, node)| node.bounds().expect("a row's bounds"))
        .collect();
    assert_eq!(bounds.len(), 5, "premise: the five rows");
    let stroke = scene
        .window
        .ctx
        .global_style()
        .visuals
        .widgets
        .noninteractive
        .bg_stroke;
    let lines = separator_lines(&shapes, bounds[0], stroke, bounds[0].y0);
    assert_eq!(lines.len(), 1, "one separator line: {lines:?}");
    let gaps: Vec<usize> = bounds
        .windows(2)
        .map(|pair| {
            lines
                .iter()
                .filter(|&&y| pair[0].y1 <= y && y <= pair[1].y0)
                .count()
        })
        .collect();
    assert_eq!(
        gaps,
        [0, 0, 0, 1],
        "between the last save's row and Browse…, nowhere else"
    );
}

// The closed dropdown is as wide as its widest text, the picked save's
// folder and file name included, plus the combo's chrome.
// SE-GUI-13
#[test]
fn the_closed_dropdown_is_as_wide_as_its_widest_text_plus_the_chrome() {
    let mut scene = scene("comparator_second_width");
    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    assert_combo_width(
        &scene.window,
        second_save_combo(&pairs),
        &[PICK_A_SAVE.to_owned(), BROWSE.to_owned()],
    );
    let label = folder_and_file(&scene.newest);
    click_list_row(&mut scene.window, &mut scene.view, &label);
    compared(&mut scene.window, &mut scene.view);
    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    assert_combo_width(
        &scene.window,
        second_save_combo(&pairs),
        &[PICK_A_SAVE.to_owned(), BROWSE.to_owned(), label],
    );

    // A picked save whose folder and file name measures narrower than
    // `(pick a save)` keeps the closed width at its floor.
    let dir = scratch_of(&scene.view);
    let short = save_in(&dir, "x", "EDIT", PesVersion::Pes17);
    browse(&mut scene.window, &mut scene.view, short.clone());
    compared(&mut scene.window, &mut scene.view);
    let label = folder_and_file(&short);
    let style = scene.window.ctx.style_of(scene.window.ctx.theme());
    let font = egui::TextStyle::Button.resolve(&style);
    let width = |text: &str| {
        scene.window.ctx.fonts_mut(|fonts| {
            fonts
                .layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE)
                .size()
                .x
        })
    };
    assert!(
        width(PICK_A_SAVE) - width(&label) > 1.0,
        "premise: {label:?} measures narrower than {PICK_A_SAVE:?}"
    );
    let pairs = draw_pairs(&mut scene.window, &mut scene.view);
    assert_combo_width(
        &scene.window,
        second_save_combo(&pairs),
        &[PICK_A_SAVE.to_owned(), BROWSE.to_owned(), label],
    );
}
