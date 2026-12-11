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
    popup_rows(pairs)
        .into_iter()
        .find(|(_, node)| node.label() == Some(label))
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

// SE-GUI-13
#[test]
fn the_wheel_steps_through_the_listed_saves() {
    let mut scene = scene("comparator_second_wheel");
    let mut step = |up: bool| {
        // Export appears with the first pick and moves the dropdown left:
        // the pointer goes to where it stands now.
        let pairs = draw_pairs(&mut scene.window, &mut scene.view);
        let at = centre(second_save_combo(&pairs));
        notch(&mut scene.window, &mut scene.view, at, up);
        idle_frames(&mut scene.window, &mut scene.view, 3);
        picked_path(&scene.view).map(Path::to_path_buf)
    };
    assert_eq!(step(false), Some(scene.game.clone()), "down from none");
    assert_eq!(step(false), Some(scene.newest.clone()), "down again");
    assert_eq!(step(true), Some(scene.game.clone()), "up");
    assert_eq!(
        step(true),
        Some(scene.game.clone()),
        "up to (pick a save) keeps the pick"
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
}
