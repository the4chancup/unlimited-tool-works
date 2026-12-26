use pes_savefile::model::KitSlot;

use crate::test_support::assert_write_refused;

use super::*;

/// The Savefile menu's popup open for one frame: a click on the Savefile
/// button (skipped when a previous call left it open), then the frame's
/// nodes.
fn open_savefile_menu(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    if nodes.iter().any(|node| {
        node.role() == Role::Button && node.label() == Some("Output rosters to TSV\u{2026}")
    }) {
        return nodes;
    }
    click(window, menu_button(&nodes, "Savefile"), view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    nodes
}

// SE-GUI-27
#[test]
fn fix_database_repairs_the_save_at_once_and_one_undo_restores_it() {
    let path = fixture(PesVersion::Pes17, "savefile_fix_database");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    // The three base-copy cases: the flag off with another player's id
    // (the id clears), the flag on with his own id (the flag clears), the
    // flag on with another player's id (a real base copy, untouched).
    {
        let player = file.player_mut(70101).unwrap();
        player.edit_flags.base_copy = Some(false);
        player.appearance.base_copy_id = 70102;
    }
    {
        let player = file.player_mut(70102).unwrap();
        player.edit_flags.base_copy = Some(true);
        player.appearance.base_copy_id = 70102;
    }
    {
        let player = file.player_mut(70103).unwrap();
        player.edit_flags.base_copy = Some(true);
        player.appearance.base_copy_id = 70104;
    }
    for id in [70101u32, 70102] {
        let flags = &mut file.player_mut(id).unwrap().edit_flags;
        flags.face = true;
        flags.hair = true;
        flags.physique = true;
        flags.strip = true;
    }
    file.team_mut(701).unwrap().edit_flags.strip = Some(true);
    file.team_mut(701)
        .unwrap()
        .kit_slots
        .as_mut()
        .expect("PES 17 kit slots")[0] = KitSlot {
        number: 5,
        binding: 12345,
    };
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);

    // Fix database runs at once, no question: the menu item applies the
    // whole repair and the notice names what it wrote.
    let nodes = open_savefile_menu(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Fix database"),
        &mut view,
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !pairs.iter().any(|(_, node)| node.role() == Role::Dialog),
        "no dialog opens"
    );
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some(
            "Database fixed: base copies repaired, visual and strip flags cleared, kit slots \
             reset"
        ),
        "the success notice names the repairs"
    );
    assert_eq!(
        player_entry(&view, 70101).appearance.base_copy_id,
        0,
        "the flag-off stray copy id clears"
    );
    assert_eq!(
        player_entry(&view, 70102).edit_flags.base_copy,
        Some(false),
        "the baseless flag clears"
    );
    let third = player_entry(&view, 70103);
    assert_eq!(
        third.edit_flags.base_copy,
        Some(true),
        "a real base copy keeps its flag"
    );
    assert_eq!(third.appearance.base_copy_id, 70104, "and its copy id");
    for id in [70101u32, 70102] {
        let flags = &player_entry(&view, id).edit_flags;
        assert!(
            !(flags.face || flags.hair || flags.physique || flags.strip),
            "{id}'s visual flags cleared"
        );
    }
    let team = team_entry(&view, 701);
    assert_eq!(team.edit_flags.strip, Some(false), "the strip flag cleared");
    let slots = team.kit_slots.expect("PES 17 kit slots");
    assert_eq!(
        slots[0],
        KitSlot {
            number: 0,
            binding: 701 * 64
        }
    );
    assert_eq!(
        slots[1],
        KitSlot {
            number: 1,
            binding: 701 * 64
        }
    );
    assert_eq!(
        slots[2],
        KitSlot {
            number: 0x80,
            binding: 701 * 64
        }
    );
    for slot in &slots[3..] {
        assert_eq!(
            *slot,
            KitSlot {
                number: 0,
                binding: 0xFFFFC0
            }
        );
    }

    // A second press finds nothing to repair: no dialog, the notice
    // says so, and no undo step is added (the count below stays 1).
    let nodes = open_savefile_menu(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Fix database"),
        &mut view,
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        !pairs.iter().any(|(_, node)| node.role() == Role::Dialog),
        "no dialog opens"
    );
    assert_eq!(
        view.notice.as_ref().map(|notice| notice.text.as_str()),
        Some("Database already fixed."),
        "the notice says nothing was repaired"
    );

    // One undo step restores every one of them.
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo step");
    assert_eq!(player_entry(&view, 70101).appearance.base_copy_id, 70102);
    assert_eq!(player_entry(&view, 70102).edit_flags.base_copy, Some(true));
    for id in [70101u32, 70102] {
        let flags = &player_entry(&view, id).edit_flags;
        assert!(
            flags.face && flags.hair && flags.physique && flags.strip,
            "{id}'s flags restored"
        );
    }
    let team = team_entry(&view, 701);
    assert_eq!(team.edit_flags.strip, Some(true), "the strip flag restored");
    assert_eq!(
        team.kit_slots.expect("kit slots")[0],
        KitSlot {
            number: 5,
            binding: 12345
        },
        "the kit slot restored"
    );

    // Redo, save, reopen: the file holds the repair.
    window.frame(vec![key(egui::Key::Y, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let reopened = EditFile::load(&path).unwrap();
    assert_eq!(reopened.player(70101).unwrap().appearance.base_copy_id, 0);
    assert_eq!(
        reopened.player(70102).unwrap().edit_flags.base_copy,
        Some(false)
    );
    assert_eq!(
        reopened.player(70103).unwrap().edit_flags.base_copy,
        Some(true)
    );
    assert_eq!(
        reopened.player(70103).unwrap().appearance.base_copy_id,
        70104
    );
    assert_eq!(
        reopened.team(701).unwrap().edit_flags.strip,
        Some(false),
        "the saved strip flag"
    );
    assert_eq!(
        reopened.team(701).unwrap().kit_slots.expect("kit slots")[0],
        KitSlot {
            number: 0,
            binding: 701 * 64
        },
        "the saved kit slot"
    );
}

/// Fix database chosen on the save at `path`: the notice it raises.
fn fix_database_notice(path: &Path) -> String {
    let mut view = SaveView::new();
    view.open(path);
    view.aesthetics_from_exports = true;
    view.edit_aesthetics = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let nodes = open_savefile_menu(&mut window, &mut view);
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Fix database"),
        &mut view,
    );
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    view.notice
        .expect("Fix database raises a notice")
        .text
        .clone()
}

// The notice names the repairs that changed a record, not every repair
// the save's version has: a PES 17 save repaired before and edited since
// hears only `visual flags cleared`.
// SE-GUI-27
#[test]
fn the_fix_database_notice_names_only_the_repairs_it_made() {
    for (version, notice) in [
        (PesVersion::Pes21, "Database fixed: visual flags cleared"),
        (
            PesVersion::Pes18,
            "Database fixed: base copies repaired, visual flags cleared",
        ),
    ] {
        let path = fixture(version, &format!("fix_db_notice_{}", version.number()));
        assert_eq!(fix_database_notice(&path), notice, "{version}'s notice");
    }

    // PES 2017's fixture carries every repair's records already fixed, so
    // Fix database would change nothing: any one of a player's four visual
    // flags is a change to make.
    type Edit = fn(&mut PlayerEntry);
    let flags: [(&str, Edit); 4] = [
        ("face", |player| player.edit_flags.face = true),
        ("hair", |player| player.edit_flags.hair = true),
        ("physique", |player| player.edit_flags.physique = true),
        ("strip", |player| player.edit_flags.strip = true),
    ];
    for (flag, set) in flags {
        let dir = crate::test_support::scratch(&format!("fix_db_notice_17_{flag}"));
        let path = dir.join("EDIT00000000");
        let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
        set(file.player_mut(70101).unwrap());
        file.save(&path).unwrap();
        assert_eq!(
            fix_database_notice(&path),
            "Database fixed: visual flags cleared",
            "the {flag} flag alone"
        );
    }

    // Only a team's strip flag changed: the strip clause alone.
    let dir = crate::test_support::scratch("fix_db_notice_strip");
    let path = dir.join("EDIT00000000");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    file.team_mut(701).unwrap().edit_flags.strip = Some(true);
    file.save(&path).unwrap();
    assert_eq!(
        fix_database_notice(&path),
        "Database fixed: strip flags cleared"
    );
}

// The lock's Savefile half: under the lock Fix database is disabled with
// the ownership line as its hover, while the read-only TSV item stays
// enabled.
// SE-GUI-22
#[test]
fn the_locked_savefile_menu_disables_fix_database_only() {
    let path = fixture(PesVersion::Pes21, "savefile_menu_locked");
    let mut view = SaveView::new();
    view.open(&path);
    view.aesthetics_from_exports = true;
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let nodes = open_savefile_menu(&mut window, &mut view);

    let item = node_labeled(&nodes, Role::Button, "Fix database");
    assert!(
        item.is_disabled(),
        "Fix database is disabled under the lock"
    );
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(item), "The team's export"),
        Some(
            "The team's export owns the aesthetics, so edit its settings.toml (or its ingame_face.toml, for the face, hair and iris), recompile, then apply the patch."
                .to_string(),
        ),
        "its hover is the ownership line"
    );
    assert!(
        !node_labeled(&nodes, Role::Button, "Output rosters to TSV\u{2026}").is_disabled(),
        "the TSV item stays enabled: it writes nothing of the save's"
    );
}

// A save made from the stock game holds none of the cup's teams, so the
// three reports have nothing to read. The other entries, which need no cup
// team to open or to run, stay.
// SE-GUI-119
#[test]
fn a_save_holding_no_cup_team_disables_the_three_reports() {
    let stock = stock_fixture(PesVersion::Pes21, "savefile_menu_stock");
    let cup = fixture(PesVersion::Pes21, "savefile_menu_cup");
    let reports = [
        "Output rosters to TSV\u{2026}",
        "Save formation pictures for a range of teams\u{2026}",
        "Multi-team AATF\u{2026}",
    ];
    for (save, disabled) in [(stock, true), (cup, false)] {
        let mut view = SaveView::new();
        view.open(&save);
        let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
        let nodes = open_savefile_menu(&mut window, &mut view);
        for report in reports {
            let entry = node_labeled(&nodes, Role::Button, report);
            assert_eq!(entry.is_disabled(), disabled, "{report}");
            assert_eq!(
                tooltip_containing(&mut window, &mut view, centre(entry), "cup team"),
                disabled.then(|| "This save holds no cup team (ids 701 to 920).".to_owned()),
                "{report}"
            );
        }
        for other in [
            "Comparator\u{2026}",
            "Apply aesthetics patch\u{2026}",
            "Fix database",
        ] {
            let entry = node_labeled(&nodes, Role::Button, other);
            assert!(!entry.is_disabled(), "{other}");
        }
    }
}

// A save with no cup team opens with nobody selected, so Ctrl+B, which
// raises the Bump dialog for the selected players, raises nothing: the
// players selected on the save open before are not its own.
#[test]
fn a_save_with_no_cup_team_keeps_nobody_selected_from_the_last_save() {
    let mut view = SaveView::new();
    view.open(&fixture(PesVersion::Pes21, "members_cup"));
    let mut window = Headless::new();
    draw(&mut window, &mut view);
    let dialog_after_ctrl_b = |window: &mut Headless, view: &mut SaveView| {
        window.frame(vec![key(egui::Key::B, egui::Modifiers::CTRL, true)], |ui| {
            show(ui, view, &|| Vec::new())
        });
        draw(window, view);
        window.ctx.memory(|memory| memory.top_modal_layer())
    };
    assert!(
        dialog_after_ctrl_b(&mut window, &mut view).is_some(),
        "premise: Ctrl+B raises the dialog on a player"
    );
    window.frame(
        vec![key(egui::Key::Escape, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );

    view.open(&stock_fixture(PesVersion::Pes21, "members_stock"));
    draw(&mut window, &mut view);
    assert!(view.selected.is_none(), "premise: nothing to select");
    assert!(
        dialog_after_ctrl_b(&mut window, &mut view).is_none(),
        "Ctrl+B with nobody selected"
    );
}

// The open save is refused as the roster sheet's destination: the
// refusal names it, the save's bytes stay, and the refused write records
// `could not write <path>`, keeping no output.
#[test]
fn output_rosters_to_tsv_refuses_the_open_save() {
    let path = fixture(PesVersion::Pes21, "tsv_refuses_the_save");
    let dir = path.parent().unwrap().to_path_buf();
    let before = std::fs::read(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.rosters_dialog = Box::new({
        let path = path.clone();
        move |_| Some(path.clone())
    });
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    let nodes = open_savefile_menu(&mut window, &mut view);
    click(
        &mut window,
        menu_item(&nodes, "Output rosters to TSV\u{2026}"),
        &mut view,
    );
    assert!(
        std::fs::read(&path).unwrap() == before,
        "the save's bytes are unchanged"
    );
    // The refusal's modal spends its first frame sizing itself, with no
    // nodes; the last of the frames drawn here holds them.
    draw(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    let sentence = format!(
        "{}: that is the open save, and writing the roster sheet over it would destroy the save",
        path.display()
    );
    for text in ["Cannot write the roster sheet", sentence.as_str()] {
        assert!(label_value(&nodes, text), "the refusal shows {text:?}");
    }
    assert_write_refused(&view.recorder, &dir, &path);
}

// SE-GUI-79
#[test]
fn output_rosters_to_tsv_says_what_it_wrote() {
    let path = fixture(PesVersion::Pes21, "tsv_notice");
    let dir = path.parent().unwrap().to_path_buf();
    let target = dir.join("EDIT.tsv");
    let mut view = SaveView::new();
    view.open(&path);
    view.rosters_dialog = Box::new({
        let target = target.clone();
        move |_| Some(target.clone())
    });
    let mut window = Headless::sized(DEFAULT_PANE.x, 900.0);
    let nodes = open_savefile_menu(&mut window, &mut view);
    click(
        &mut window,
        menu_item(&nodes, "Output rosters to TSV\u{2026}"),
        &mut view,
    );
    assert!(target.is_file(), "the sheet is written");
    assert_eq!(
        view.notice
            .as_ref()
            .map(|notice| (notice.text.as_str(), notice.kind)),
        Some((
            "EDIT.tsv written (one row per player of every cup team)",
            NoticeKind::Success
        ))
    );
    assert!(view.refusal.is_none(), "no refusal");
}

/// The Multi-team AATF dialog's title under 4cc Autumn 26, the ruleset a
/// view starts on.
const MULTI_TITLE: &str = "Multi-team AATF (4cc Autumn 26)";

/// The Savefile menu's Multi-team AATF… clicked.
fn open_multi_aatf(window: &mut Headless, view: &mut SaveView) {
    let nodes = open_savefile_menu(window, view);
    click(window, menu_item(&nodes, "Multi-team AATF\u{2026}"), view);
}

/// Frames until the dialog's check of `ids` lands (bounded, so a worker
/// that never replies fails rather than hangs). Returns the landing
/// frame's node pairs. Its first frame waits out the range's rest
/// (`multi_aatf::REST`), so ends picked just before have rested when the
/// polling starts.
pub(super) fn multi_checked(
    window: &mut Headless,
    view: &mut SaveView,
    ids: &[u32],
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    wait_out(window, view, multi_aatf::REST);
    frames_until(
        window,
        view,
        |view| {
            let check = &view.multi_aatf.check;
            check.pending.is_none() && check.result.as_ref().is_some_and(|(key, _)| key.ids == ids)
        },
        "the Multi-team AATF check never returned",
    )
}

/// The dialog's Label values and Button labels in top-to-bottom order
/// (the view's nodes behind its backdrop left out).
fn multi_lines(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<String> {
    let mut lines: Vec<(f64, f64, String)> = super::prompt::dialog_nodes(pairs, MULTI_TITLE)
        .into_iter()
        .filter_map(|node| {
            let text = match node.role() {
                Role::Label => node.value(),
                _ => node.label(),
            }?;
            let bounds = node.bounds()?;
            Some((bounds.y0, bounds.x0, text.to_owned()))
        })
        .collect();
    lines.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .expect("drawn bounds")
            .then(a.1.partial_cmp(&b.1).expect("drawn bounds"))
    });
    lines.into_iter().map(|(_, _, text)| text).collect()
}

/// The dialog's two team combos, left to right.
fn range_combos(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<&accesskit::Node> {
    let mut combos: Vec<&accesskit::Node> = super::prompt::dialog_nodes(pairs, MULTI_TITLE)
        .into_iter()
        .filter(|node| node.role() == Role::ComboBox)
        .collect();
    combos.sort_by(|a, b| {
        let x = |node: &&accesskit::Node| node.bounds().expect("drawn bounds").x0;
        x(a).partial_cmp(&x(b)).expect("ordered bounds")
    });
    combos
}

/// The popup items of the dialog's team combo `nth` from the left, top to
/// bottom: the combo clicked open, its items read, then a click on the
/// title closes the popup.
fn range_items(window: &mut Headless, view: &mut SaveView, nth: usize) -> Vec<String> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    click(window, range_combos(&pairs)[nth], view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    // The combo's edges are read in the frame the items are: a check's
    // result landing between the click and this frame grows the dialog and
    // moves the combo up, and the first item then stands above the edge the
    // earlier frame drew.
    let (left, right, below) = {
        let bounds = range_combos(&pairs)[nth].bounds().expect("drawn bounds");
        (bounds.x0, bounds.x1, bounds.y1)
    };
    // The popup's items stand under the combo, as `pick_range_end` finds
    // them; its scroll area draws the items it shows.
    let mut items: Vec<(f64, String)> = pairs
        .iter()
        .filter(|(_, node)| node.role() == Role::Button)
        .filter_map(|(_, node)| {
            let (bounds, label) = (node.bounds()?, node.label()?);
            ((left..right).contains(&bounds.x0) && bounds.y0 >= below)
                .then(|| (bounds.y0, label.to_owned()))
        })
        .collect();
    items.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("drawn bounds"));
    let title = only(
        super::prompt::dialog_nodes(&pairs, MULTI_TITLE)
            .into_iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(MULTI_TITLE))
            .collect(),
        "the title",
    );
    click(window, title, view);
    items.into_iter().map(|(_, label)| label).collect()
}

/// `label` picked in the dialog's team combo `nth` from the left: the
/// combo clicked open, the popup's item picked through its AccessKit
/// action (a popup item can sit where a pointer click lands on nothing),
/// then a click on the title, which closes the popup the action leaves
/// open.
pub(super) fn pick_range_end(window: &mut Headless, view: &mut SaveView, nth: usize, label: &str) {
    // The pick's frames read the combo's bounds and click them: a check's
    // reply landing between grows the dialog and moves the combo, so the
    // caller waits the check out or holds it first.
    assert!(
        view.multi_aatf.check.pending.is_none(),
        "a check in flight can move the dialog"
    );
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let combo = range_combos(&pairs)[nth];
    // The popup's items stand under the combo: the player list's team row
    // behind the dialog carries the same label.
    let (left, right) = {
        let bounds = combo.bounds().expect("drawn bounds");
        (bounds.x0, bounds.x1)
    };
    click(window, combo, view);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (item, _) = only_pair(
        &pairs,
        |node| {
            node.role() == Role::Button
                && node.label() == Some(label)
                && node
                    .bounds()
                    .is_some_and(|bounds| (left..right).contains(&bounds.x0))
        },
        &format!("team {label:?} in the combo's popup"),
    )
    .unwrap_or_else(|| panic!("no team {label:?} in the combo's popup"));
    action_click(window, view, item);
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let title = only(
        super::prompt::dialog_nodes(&pairs, MULTI_TITLE)
            .into_iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(MULTI_TITLE))
            .collect(),
        "the title",
    );
    click(window, title, view);
}

/// The dialog's button `label`.
fn multi_button<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> &'a accesskit::Node {
    only(
        super::prompt::dialog_nodes(pairs, MULTI_TITLE)
            .into_iter()
            .filter(|node| node.role() == Role::Button && node.label() == Some(label))
            .collect(),
        &format!("{label:?} button"),
    )
}

mod cup;
mod multi;
mod multi_copy;

/// The open save's team ids, in id order.
pub(super) fn all_team_ids(view: &SaveView) -> Vec<u32> {
    let file = view.session.as_ref().expect("the save opened").file();
    let mut ids: Vec<u32> = file.teams().iter().map(|team| team.id).collect();
    ids.sort_unstable();
    ids
}
