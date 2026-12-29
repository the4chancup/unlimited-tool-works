//! Save when the open file changed since the editor read or
//! wrote it (a compile writes the players' looks into it): the file is read again
//! and gets the unsaved changes, where a plain write would lose the others'.

use super::*;
use crate::test_support::game_writes;

/// Ctrl+S with no game running, and the notice it leaves.
fn ctrl_s(window: &mut Headless, view: &mut SaveView) -> Option<String> {
    view.notice = None;
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, view, &|| Vec::new())
    });
    view.notice.as_ref().map(|notice| notice.text.clone())
}

/// Another height for the player: one more unsaved change.
fn edit_height(view: &mut SaveView, id: u32, height: u8) {
    let mut edited = player_entry(view, id);
    edited.basic.height = height;
    view.session.as_mut().unwrap().edit_player(1, edited);
}

/// What a compile writes into the save at `path`: boots that its players 70101 and 70102 don't
/// wear yet.
fn compile_writes_boots(path: &Path, boots: u32) {
    game_writes(path, |file| {
        for id in [70101, 70102] {
            let worn = &mut file.player_mut(id).unwrap().appearance.boots_id;
            assert_ne!(*worn, boots, "{id}: the premise");
            *worn = boots;
        }
    });
}

/// The height and the boots that the save at `path` holds for player 70101.
fn height_and_boots(path: &Path) -> (u8, u32) {
    let file = pes_savefile::EditFile::load(path).expect("the save reads");
    let player = file.player(70101).unwrap();
    (player.basic.height, player.appearance.boots_id)
}

const SAVED: &str = "EDIT00000000 saved (the replaced file is kept once as EDIT00000000.bak)";
const READ_AGAIN: &str = "EDIT00000000 read again and saved with your changes \
                          (the replaced file is kept once as EDIT00000000.bak)";

// SE-GUI-117
#[test]
fn a_save_keeps_what_a_compile_wrote_into_the_open_file() {
    let path = fixture(PesVersion::Pes21, "save_changed_file");
    let mut view = SaveView::new();
    view.open(&path);
    assert_ne!(player_entry(&view, 70101).basic.height, 170, "the premise");
    edit_height(&mut view, 70101, 170);
    let mut window = Headless::new();
    // On the edited player and on another one, as a compile writes a whole team.
    compile_writes_boots(&path, 915);

    let notice = ctrl_s(&mut window, &mut view);

    let written = Session::open(&path, Recorder::default()).expect("the save was written");
    for id in [70101, 70102] {
        let player = written.file().player(id).unwrap();
        assert_eq!(player.appearance.boots_id, 915, "{id}: the other's change");
    }
    assert_eq!(written.file().player(70101).unwrap().basic.height, 170);
    assert_eq!(notice.as_deref(), Some(READ_AGAIN), "the notice says so");
    assert_eq!(
        player_entry(&view, 70102).appearance.boots_id,
        915,
        "the view shows the file as written"
    );

    // The file is the editor's own again: the next Save is a plain one.
    edit_height(&mut view, 70101, 171);
    assert_eq!(ctrl_s(&mut window, &mut view).as_deref(), Some(SAVED));
    assert_eq!(height_and_boots(&path), (171, 915), "the second Save");

    // With nothing changed here, a Save still keeps the next compile's looks.
    compile_writes_boots(&path, 916);
    assert!(!view.is_dirty(), "the premise");
    assert_eq!(ctrl_s(&mut window, &mut view).as_deref(), Some(READ_AGAIN));
    assert_eq!(height_and_boots(&path), (171, 916), "the third Save");
}

// SE-GUI-117
#[test]
fn a_save_as_after_a_compile_keeps_its_looks_in_the_open_file_alone() {
    let path = fixture(PesVersion::Pes21, "save_as_changed_file");
    let other = path.with_file_name("EDIT00000000 - Copy");
    std::fs::copy(&path, &other).unwrap();
    let (_, own_boots) = height_and_boots(&path);
    let mut to_other = edited_view(&path, &other);
    let mut to_itself = edited_view(&path, &path);
    for file in [&path, &other] {
        compile_writes_boots(file, 915);
    }

    choose(
        &mut Headless::new(),
        &mut to_other,
        "File",
        "Save as\u{2026}",
    );
    assert_eq!(
        height_and_boots(&other),
        (170, own_boots),
        "another file is replaced whole"
    );

    choose(
        &mut Headless::new(),
        &mut to_itself,
        "File",
        "Save as\u{2026}",
    );
    assert_eq!(height_and_boots(&path), (170, 915), "the open file");
}

// SE-GUI-117
#[test]
fn a_save_after_the_editors_own_write_is_a_plain_one() {
    let path = fixture(PesVersion::Pes21, "save_own_write");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::new();
    for height in [170, 171] {
        edit_height(&mut view, 70101, height);
        assert_eq!(
            ctrl_s(&mut window, &mut view).as_deref(),
            Some(SAVED),
            "{height}"
        );
    }
}

// SE-GUI-117
#[test]
fn a_save_whose_file_is_gone_writes_it_anew() {
    let path = fixture(PesVersion::Pes21, "save_deleted_file");
    let mut view = SaveView::new();
    view.open(&path);
    edit_height(&mut view, 70101, 170);
    std::fs::remove_file(&path).unwrap();

    let notice = ctrl_s(&mut Headless::new(), &mut view);

    assert_eq!(notice.as_deref(), Some("EDIT00000000 saved"));
    let written = Session::open(&path, Recorder::default()).expect("the save was written");
    assert_eq!(written.file().player(70101).unwrap().basic.height, 170);
}
