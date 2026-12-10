//! The stat number dialogs' buttons (SE-GUI-92): Set all stats' reads
//! Set, Bump all stats' reads Add, each beside Cancel — never OK.

use super::*;

/// The buttons inside the open number dialog titled `title`, its labels.
fn dialog_buttons(pairs: &[(accesskit::NodeId, accesskit::Node)], title: &str) -> Vec<String> {
    super::prompt::dialog_nodes(pairs, title)
        .into_iter()
        .filter(|node| node.role() == Role::Button)
        .filter_map(|node| node.label().map(str::to_owned))
        .collect()
}

// SE-GUI-92
#[test]
fn the_number_dialogs_button_says_what_it_does() {
    for (item, title, button) in [
        ("Set all stats", "Set all stats", "Set"),
        ("Bump all stats", "Bump all stats", "Add"),
    ] {
        let path = fixture(PesVersion::Pes21, &format!("stat_num_button_{button}"));
        let mut view = SaveView::new();
        view.open(&path);
        let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
        choose(&mut window, &mut view, "Player", item);
        let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let buttons = dialog_buttons(&pairs, title);
        assert!(
            buttons.iter().any(|label| label == button),
            "{title}: {buttons:?}"
        );
        assert!(
            buttons.iter().any(|label| label == "Cancel"),
            "{title}: {buttons:?}"
        );
        assert!(
            !buttons.iter().any(|label| label == "OK"),
            "{title}: {buttons:?}"
        );
    }
}
