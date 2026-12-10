//! The running-game question under the File menu (SE-GUI-21's window
//! rule): Save as asks it first while the save's own PES runs, and its
//! Reload and Save writes the picked target.

use super::*;

// Save as with the save's own PES running asks the
// running-game question first; its Reload and Save writes to the Save as
// target, with the write's notice.
// SE-GUI-21, SE-GUI-26
#[test]
fn save_as_with_the_game_running_asks_then_writes_the_target() {
    let path = fixture(PesVersion::Pes21, "save_as_running");
    let original = std::fs::read(&path).unwrap();
    let target = path.parent().unwrap().join("target_EDIT00000000");
    let running_own = || {
        vec![RunningPes {
            version: PesVersion::Pes21,
            exe: None,
        }]
    };
    let mut view = edited_view(&path, &target);
    let mut window = Headless::new();

    let nodes = open_menu(&mut window, &mut view, "File", "Save as\u{2026}");
    let save_as = centre(menu_item(&nodes, "Save as\u{2026}"));
    press_release(&mut window, save_as, |ui| show(ui, &mut view, &running_own));
    assert!(!target.exists(), "nothing written while the question waits");
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &running_own));
    let reload = centre(modal_button(
        &pairs,
        "PES 2021 is running",
        "Reload and Save",
    ));
    press_release(&mut window, reload, |ui| show(ui, &mut view, &running_own));

    let reopened = Session::open(&target, Recorder::default())
        .expect("the question's Reload and Save wrote the target");
    assert_eq!(reopened.file().player(70101).unwrap().basic.height, 170);
    assert_eq!(
        view.notice
            .as_ref()
            .map(|notice| (notice.text.as_str(), notice.kind)),
        Some((
            "target_EDIT00000000 read again and saved with your changes",
            NoticeKind::Success
        )),
        "the write's notice"
    );
    assert_eq!(
        std::fs::read(&path).unwrap(),
        original,
        "the opened file is unchanged"
    );
    assert_eq!(view.save_path(), Some(target.as_path()));
}
