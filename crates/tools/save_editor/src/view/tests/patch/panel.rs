use super::super::changes_popup::separator_lines;
use super::*;
use crate::test_support::{journal_bundle, steps_with, zip_entry};

/// Whether the panel is drawn on a frame.
fn panel_drawn(window: &mut Headless, view: &mut SaveView) -> bool {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    pairs
        .iter()
        .any(|(_, node)| node.label() == Some(TITLE) && node.role() != Role::Link)
}

/// The panel's node showing `text` (a Label's value or a widget's label),
/// `None` when it is not drawn.
fn panel_cell(window: &mut Headless, view: &mut SaveView, text: &str) -> Option<accesskit::Node> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let matches: Vec<&accesskit::Node> = panel_nodes(&pairs)
        .into_iter()
        .filter(|node| {
            (node.role() == Role::Label && node.value() == Some(text)) || node.label() == Some(text)
        })
        .collect();
    at_most_one(matches, &format!("the {text:?} cell")).cloned()
}

/// The panel's window as last drawn.
fn panel_rect(window: &Headless) -> egui::Rect {
    window
        .ctx
        .memory(|memory| memory.area_rect(egui::Id::unique("save_editor_patch")))
        .expect("the panel's area")
}

/// `panel_cell` on the row that also shows `near` — two players' rows can
/// carry the same item text (each lists his own missing "Copy from ID"), so
/// the row-mate's value picks the right one.
fn panel_cell_near(
    window: &mut Headless,
    view: &mut SaveView,
    text: &str,
    near: &str,
) -> Option<accesskit::Node> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let nodes = panel_nodes(&pairs);
    let anchor = only(
        nodes
            .iter()
            .copied()
            .filter(|node| {
                (node.role() == Role::Label && node.value() == Some(near))
                    || node.label() == Some(near)
            })
            .collect(),
        &format!("the {near:?} cell"),
    );
    let anchor = anchor.bounds().expect("the anchor cell's bounds");
    let matches: Vec<&accesskit::Node> = nodes
        .into_iter()
        .filter(|node| {
            (node.role() == Role::Label && node.value() == Some(text)) || node.label() == Some(text)
        })
        .filter(|node| {
            node.bounds()
                .is_some_and(|b| b.y0 < anchor.y1 && b.y1 > anchor.y0)
        })
        .collect();
    at_most_one(matches, &format!("the {text:?} cell by {near:?}")).cloned()
}

/// `player_id`'s roster slot (0-based) on `team` in the open save.
fn roster_slot(view: &SaveView, team: u32, player_id: u32) -> u8 {
    let slot = view
        .session
        .as_ref()
        .expect("an open save")
        .file()
        .team(team)
        .expect("the team")
        .roster
        .iter()
        .position(|entry| entry.player_id == player_id)
        .expect("the player is on the team's roster");
    u8::try_from(slot).expect("a roster slot fits a u8")
}

// SE-GUI-18
#[test]
fn a_rows_click_selects_its_player() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_row_click");
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![co_block(&view)],
    );
    previewed(&mut window, &mut view, &text);
    let slot = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .team(CO)
        .unwrap()
        .roster
        .iter()
        .position(|entry| entry.player_id == CO_SLOT_3)
        .expect("71403 is on 714's roster");
    let slot = u8::try_from(slot).unwrap();
    view.team = TeamChoice::Team(718);
    view.selected = Some(Selection::Player(718, 0));

    let item = panel_cell(&mut window, &mut view, CO_ROWS[0][0]).expect("the corner kick's item");
    click(&mut window, &item, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(CO, slot)),
        "71403 selected"
    );
    assert_eq!(
        view.team,
        TeamChoice::Team(CO),
        "the selector moved to his team"
    );
}

/// A patch renaming the first player of `held` teams of `view`'s save, the
/// last of them his shirt name too, and of `lacking` teams it has not.
fn many_teams(view: &SaveView, held: u32, lacking: u32) -> String {
    let file = view.session.as_ref().expect("an open save").file();
    let renamed = |shirt_name: bool| {
        let name = "PATCHED".to_owned();
        let player = PatchPlayer {
            shirt_name: shirt_name.then(|| name.clone()),
            name: Some(name),
            ..bare()
        };
        BTreeMap::from([(1, player)])
    };
    let mut teams: Vec<PatchTeam> = (0..lacking)
        .map(|n| team(1000 + n, "/zz/", renamed(false)))
        .collect();
    assert!(
        teams.iter().all(|team| file.team(team.id).is_none()),
        "premise: the save lacks them"
    );
    for id in 701..701 + held {
        let name = &file.team(id).expect("one of the save's teams").name;
        assert!(file.player(id * 100 + 1).is_some(), "premise: {id}'s first");
        teams.push(team(id, name, renamed(id == 700 + held)));
    }
    patch_text(PesVersion::Pes21, ALLOCATION_SCHEME_VERSION, teams)
}

// A whole cup's patch in the shortest pane a member sees (a window at its
// 600-point minimum, the status bar's 24 off): the buttons stay in view,
// and the skipped teams and the rows scroll under them, down to the last.
// Applied, the line that says so stays in view under a long list of skips.
// SE-GUI-18
#[test]
fn a_whole_cups_patch_scrolls_under_its_buttons() {
    let (mut view, _) = open_save(PesVersion::Pes21, "patch_many_teams");
    let height = 600.0 - 24.0;
    let mut window = Headless::sized(DEFAULT_PANE.x, height);
    let text = many_teams(&view, 40, 10);
    previewed(&mut window, &mut view, &text);
    idle_frames(&mut window, &mut view, 3);
    let bounds = |window: &mut Headless, view: &mut SaveView, text: &str| {
        panel_cell(window, view, text)
            .unwrap_or_else(|| panic!("{text:?} is drawn"))
            .bounds()
            .expect("drawn bounds")
    };
    let buttons = |window: &mut Headless, view: &mut SaveView| {
        let found = ["Open patch\u{2026}", "Apply"].map(|label| bounds(window, view, label));
        // The panel grows round a row too wide for it, past the pane's edge.
        let pane = egui::Rect::from_min_size(egui::Pos2::ZERO, window.screen);
        let sides = panel_rect(window).intersect(pane).x_range();
        for button in found {
            assert!(
                button.y0 >= 0.0 && button.y1 <= f64::from(height),
                "{button:?} in the pane"
            );
            assert!(
                button.x0 >= f64::from(sides.min) && button.x1 <= f64::from(sides.max),
                "{button:?} between the panel's sides in the pane, {sides:?}"
            );
        }
        found
    };
    let before = buttons(&mut window, &mut view);
    let counts = "patch.toml: 40 teams, 40 players";
    let summary = bounds(&mut window, &mut view, counts);
    assert!(
        summary.y0 >= before[1].y1,
        "the summary {summary:?} under Apply {:?}",
        before[1]
    );

    let skip = "Team 1000 /zz/ is not in this save: its players are skipped.";
    let last = format!(
        "{} \u{b7} Shirt name",
        display_name(&player_entry(&view, 74001).name)
    );
    assert!(
        panel_cell(&mut window, &mut view, &last).is_none(),
        "premise: the last row is out of view"
    );
    let first = panel_cell(&mut window, &mut view, skip).expect("the first skip");
    assert!(
        first.bounds().expect("drawn bounds").y0 >= summary.y1,
        "the skips start under the summary"
    );
    let at = centre(&first);
    for turn in 0.. {
        assert!(turn < 200, "the last row never came into view");
        notch(&mut window, &mut view, at, false);
        idle_frames(&mut window, &mut view, 2);
        if panel_cell(&mut window, &mut view, &last)
            .and_then(|cell| cell.bounds())
            .is_some_and(|cell| cell.y1 <= f64::from(height))
        {
            break;
        }
    }
    assert!(
        bounds(&mut window, &mut view, skip).y1 < summary.y1,
        "the skips scrolled away with the rows"
    );
    assert_eq!(buttons(&mut window, &mut view), before, "the buttons stay");
    let still = bounds(&mut window, &mut view, counts);
    assert_eq!(still, summary, "the summary stays");

    let text = many_teams(&view, 10, 40);
    let path = write_patch(&view, &text);
    open_patch(&mut window, &mut view, path);
    let players = |view: &SaveView| view.session.as_ref().unwrap().file().players().to_vec();
    let unpatched = players(&view);
    let apply = panel_button(&mut window, &mut view, "Apply").expect("the Apply button");
    click(&mut window, &apply, &mut view);
    idle_frames(&mut window, &mut view, 3);
    buttons(&mut window, &mut view);
    let first = bounds(&mut window, &mut view, skip);
    assert!(first.y0 >= summary.y1, "the first skip still in view");
    let applied = "Applied. The changes stay unsaved until you click Save.";
    let line = bounds(&mut window, &mut view, applied);
    assert!(line.y1 <= f64::from(height), "{line:?} in the pane");
    assert_ne!(players(&view), unpatched, "premise: the patch is applied");
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undo entry");
    assert_eq!(players(&view), unpatched, "one undo takes it all back");
}

// A newly opened patch starts at the top of its list, whose first lines say
// what is left out, however far the last one was scrolled down and sideways;
// the same file picked again is a new one too. The patch then keeps its
// place while the window is drawn again, the save is edited and the patch
// is applied.
#[test]
fn a_newly_opened_patch_starts_at_its_top_and_then_keeps_its_place() {
    let (mut view, _) = open_save(PesVersion::Pes21, "patch_opens_at_top");
    let mut window = Headless::sized(DEFAULT_PANE.x, 600.0 - 24.0);
    // A name long enough for a row wider than the panel.
    let mut wide = player_entry(&view, 70101);
    wide.name = "WARLOCK ROCKIN' IN THE HOUSE TONIGHT".to_owned();
    view.session.as_mut().unwrap().edit_players(vec![wide]);
    let text = many_teams(&view, 3, 40);
    let path = previewed(&mut window, &mut view, &text);
    let place = |window: &mut Headless, view: &mut SaveView| {
        let skip = "Team 1000 /zz/ is not in this save: its players are skipped.";
        let bounds = panel_cell(window, view, skip)
            .and_then(|cell| cell.bounds())
            .expect("the first warning");
        (bounds.x0, bounds.y0)
    };
    let top = place(&mut window, &mut view);
    let at = panel_rect(&window).center();
    // The list scrolled right and down: the first warning's new place.
    let scrolled = |window: &mut Headless, view: &mut SaveView| {
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(-1.0, -3.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Wheel,
            modifiers: egui::Modifiers::default(),
        };
        window.frame(vec![egui::Event::PointerMoved(at), wheel], |ui| {
            show(ui, view, &|| Vec::new())
        });
        idle_frames(window, view, 30);
        let place = place(window, view);
        assert!(
            place.0 < top.0 && place.1 < top.1,
            "premise: scrolled both ways from {top:?}: {place:?}"
        );
        place
    };
    let other = path.with_file_name("other.toml");
    std::fs::copy(&path, &other).unwrap();
    for picked in [&other, &other] {
        scrolled(&mut window, &mut view);
        open_patch(&mut window, &mut view, picked.clone());
        assert_eq!(place(&mut window, &mut view), top, "a new patch's top");
    }

    let kept = scrolled(&mut window, &mut view);
    assert_eq!(place(&mut window, &mut view), kept, "drawn again");
    let mut edited = player_entry(&view, 70102);
    edited.basic.height = if edited.basic.height == 170 { 171 } else { 170 };
    view.session.as_mut().unwrap().edit_players(vec![edited]);
    assert_eq!(place(&mut window, &mut view), kept, "the save edited");
    let apply = panel_button(&mut window, &mut view, "Apply").expect("the Apply button");
    click(&mut window, &apply, &mut view);
    // The wide rows are gone, so the list has nowhere to scroll sideways.
    // egui fits its place to that once it has drawn it.
    idle_frames(&mut window, &mut view, 1);
    let applied = place(&mut window, &mut view);
    assert_eq!(applied, (top.0, kept.1), "applied, as far down as it was");
}

// A row's Item click scrolls the list to the player it selects, `Nearest`:
// under All teams with his row below the clip, his row lands at its
// bottom edge on the next frame.
#[test]
fn an_items_click_scrolls_the_list_to_its_player() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_row_reveal");
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![co_block(&view)],
    );
    previewed(&mut window, &mut view, &text);
    // All teams keeps the selector and the whole list: with the list at
    // its top, 71403's row is below the clip.
    assert_eq!(view.team, TeamChoice::All, "premise: All teams picked");
    let item = panel_cell(&mut window, &mut view, CO_ROWS[0][0]).expect("the corner kick's item");
    click(&mut window, &item, &mut view);
    let slot = roster_slot(&view, CO, CO_SLOT_3);
    assert_eq!(
        view.selected,
        Some(Selection::Player(CO, slot)),
        "premise: the click selected 71403"
    );
    let (bounds, clip) = assert_selected_row_in_clip(&mut window, &mut view);
    assert!(
        (bounds.y1 - f64::from(clip.bottom())).abs() <= 1.0,
        "his row at the clip's bottom edge, `Nearest` ({bounds:?} vs {clip:?})"
    );
}

/// A preview row's Item cell (71403's corner kick) says on hover what its
/// click does.
#[test]
fn an_items_hover_says_its_click_switches_to_the_player() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_item_hover");
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![co_block(&view)],
    );
    previewed(&mut window, &mut view, &text);
    let item = panel_cell(&mut window, &mut view, CO_ROWS[0][0]).expect("the corner kick's item");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(&item), "this player").as_deref(),
        Some("Click to switch to this player")
    );
}

/// A row's Item cell offers the switch only while a roster holds the
/// player: off every roster his rows hover nothing, a rostered
/// teammate's rows hover the switch.
#[test]
fn an_unrostered_rows_item_cell_offers_no_switch() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_unrostered_tip");
    // 71403's slot emptied: no roster holds him; the patch writes him
    // and 71405, whose rows carry the switch.
    let mut co = team_entry(&view, CO);
    let slot = co
        .roster
        .iter()
        .position(|entry| entry.player_id == CO_SLOT_3)
        .expect("71403 is on 714's roster");
    co.roster[slot].player_id = 0;
    view.session.as_mut().unwrap().edit_team(1, co);
    assert!(
        !crate::view::comparator::roster_of(view.session.as_ref().unwrap().file())
            .contains_key(&CO_SLOT_3),
        "premise: no roster holds 71403"
    );
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![team(CO, "/co/", co_two_players(&view))],
    );
    previewed(&mut window, &mut view, &text);

    let unrostered = panel_cell(&mut window, &mut view, TWO_TEAM_ROWS[0][0]).expect("71403's item");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(&unrostered), "this player"),
        None,
        "no roster holds him: no tooltip"
    );
    let rostered = panel_cell(&mut window, &mut view, TWO_TEAM_ROWS[2][0]).expect("71405's item");
    assert_eq!(
        tooltip_containing(&mut window, &mut view, centre(&rostered), "this player").as_deref(),
        Some("Click to switch to this player")
    );
}

// SE-GUI-18
#[test]
fn a_row_of_the_second_player_selects_him() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_second_row");
    let missing = co_missing_slot(&view);
    let text = two_team_patch(&view, missing);
    previewed(&mut window, &mut view, &text);
    let first = roster_slot(&view, CO, CO_SLOT_3);
    let second = roster_slot(&view, CO, CO_SLOT_5);
    assert_ne!(first, second, "premise: two roster slots");
    view.team = TeamChoice::Team(F);
    view.selected = Some(Selection::Player(F, 5));

    let item = panel_cell_near(&mut window, &mut view, TWO_TEAM_ROWS[1][0], "71405")
        .expect("71405's item");
    click(&mut window, &item, &mut view);
    assert_eq!(
        view.selected,
        Some(Selection::Player(CO, second)),
        "71405 selected, not 71403"
    );
    assert_eq!(
        view.team,
        TeamChoice::Team(CO),
        "the selector moved to his team"
    );
}

#[test]
fn the_close_button_closes_the_panel() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_close");
    open_panel(&mut window, &mut view);
    assert_eq!(view.panel, Some(Panel::Patch), "premise: open");
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let close = panel_nodes(&pairs)
        .into_iter()
        .find(|node| node.role() == Role::Button && node.label() == Some("Close window"))
        .expect("the close button")
        .clone();
    click(&mut window, &close, &mut view);
    assert_eq!(view.panel, None, "the panel closes");
}

// SE-GUI-22
#[test]
fn the_savefile_entry_stays_enabled_under_the_aesthetics_lock() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_entry_locked");
    view.aesthetics_from_exports = true;
    assert!(view.aesthetics_locked(), "premise: the lock is on");
    let nodes = open_menu(&mut window, &mut view, "Savefile", "Apply aesthetics patch");
    let entry = node_labeled(&nodes, Role::Button, "Apply aesthetics patch\u{2026}");
    assert!(!entry.is_disabled(), "the patch entry is enabled");
    click(&mut window, entry, &mut view);
    assert!(panel_drawn(&mut window, &mut view), "the panel opens");
}

/// The panel opened from the ownership line's link, the Appearance section open.
fn open_panel_by_link(window: &mut Headless, view: &mut SaveView) {
    let nodes = scroll_into_view(window, view, |node| {
        node.role() == Role::Link && node.label() == Some(TITLE)
    });
    let link = nodes
        .iter()
        .find(|node| node.role() == Role::Link && node.label() == Some(TITLE))
        .expect("the ownership line's link");
    click(window, link, view);
}

// SE-GUI-22
#[test]
fn the_pre_fox_ownership_link_opens_the_panel() {
    let (mut view, mut window) = open_save(PesVersion::Pes17, "patch_ownership_link");
    view.aesthetics_from_exports = true;
    open_appearance(&mut window, &mut view);
    assert!(!panel_drawn(&mut window, &mut view), "premise: closed");
    open_panel_by_link(&mut window, &mut view);
    assert!(
        panel_drawn(&mut window, &mut view),
        "the link opens the panel"
    );
}

// SE-GUI-18
#[test]
fn opening_the_panel_again_reads_its_file_again() {
    let menu: fn(&mut Headless, &mut SaveView) = open_panel;
    for (test, reopen) in [
        ("patch_reread_menu", menu),
        ("patch_reread_link", open_panel_by_link),
    ] {
        let (mut view, mut window) = open_save(PesVersion::Pes17, test);
        view.aesthetics_from_exports = true;
        open_appearance(&mut window, &mut view);
        let renaming = |name: &str| {
            let player = PatchPlayer {
                name: Some(name.to_owned()),
                ..bare()
            };
            patch_text(
                PesVersion::Pes17,
                ALLOCATION_SCHEME_VERSION,
                vec![team(CO, "/co/", BTreeMap::from([(3, player)]))],
            )
        };
        previewed(&mut window, &mut view, &renaming("FIRST"));
        let first = panel_cell(&mut window, &mut view, "FIRST");
        assert!(first.is_some(), "{test}: premise: the first is listed");

        for (text, listed) in [
            (renaming("SECOND"), Some("SECOND")),
            ("no patch".to_owned(), None),
            (renaming("THIRD"), Some("THIRD")),
        ] {
            view.panel = None;
            write_patch(&view, &text);
            reopen(&mut window, &mut view);
            for name in ["FIRST", "SECOND", "THIRD"] {
                let cell = panel_cell(&mut window, &mut view, name);
                let expected = listed == Some(name);
                assert_eq!(cell.is_some(), expected, "{test}: {name}, under {text}");
            }
        }
    }
}

#[test]
fn opening_one_floating_panel_closes_the_other() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_one_panel");
    let nodes = open_menu(&mut window, &mut view, "Savefile", "Comparator");
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Comparator\u{2026}"),
        &mut view,
    );
    assert_eq!(
        view.panel,
        Some(Panel::Comparator),
        "premise: the comparator is open"
    );

    open_panel(&mut window, &mut view);
    assert_eq!(
        view.panel,
        Some(Panel::Patch),
        "the patch panel opens, the comparator closes"
    );

    let nodes = open_menu(&mut window, &mut view, "Savefile", "Comparator");
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Comparator\u{2026}"),
        &mut view,
    );
    assert_eq!(
        view.panel,
        Some(Panel::Comparator),
        "the comparator opens, the patch panel closes"
    );
}

// A file the member picks that cannot be parsed is a step of its own and
// a kept input, like a save that fails to open: `could not read <path>`.
#[test]
fn a_picked_file_that_cannot_be_read_records_the_step_and_keeps_it() {
    let path = fixture(PesVersion::Pes21, "patch_pick_fails");
    let dir = path.parent().unwrap().to_path_buf();
    let recorder = Recorder::default();
    let mut view = SaveView::new();
    view.recorder = recorder.clone();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 800.0);
    let bad = dir.join("patch.toml");
    std::fs::write(&bad, b"not a patch").unwrap();
    open_panel(&mut window, &mut view);
    open_patch(&mut window, &mut view, bad.clone());

    let lines = recorder.step_lines();
    let refused = steps_with(&lines, "could not read ")
        .into_iter()
        .next()
        .expect("the failed pick records its own step");
    assert!(
        refused.contains("patch.toml"),
        "the step names the file that failed: {refused}"
    );
    let bundle = journal_bundle(&recorder, &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/1-patch.toml"),
        b"not a patch",
        "the picked file's bytes are kept as an input"
    );
}

// A picked file that the preview refuses (another version's patch): the
// pick is kept and named, and the refusal is recorded once per pick, not
// once per preview.
#[test]
fn a_wrong_version_patch_is_kept_and_refused_once() {
    let path = fixture(PesVersion::Pes21, "patch_refused_once");
    let dir = path.parent().unwrap().to_path_buf();
    let recorder = Recorder::default();
    let mut view = SaveView::new();
    view.recorder = recorder.clone();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 800.0);
    let text = patch_text(PesVersion::Pes19, ALLOCATION_SCHEME_VERSION, vec![]);
    let bad = dir.join("patch.toml");
    std::fs::write(&bad, &text).unwrap();
    open_panel(&mut window, &mut view);
    open_patch(&mut window, &mut view, bad.clone());

    // A second preview after a model change: the same refusal, which
    // records nothing new.
    let mut edited = view
        .session
        .as_ref()
        .unwrap()
        .file()
        .player(70101)
        .unwrap()
        .clone();
    edited.basic.height = edited.basic.height.wrapping_add(1);
    view.session.as_mut().unwrap().edit_player(1, edited);
    window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let lines = recorder.step_lines();
    assert!(
        lines.contains(&format!("picked {}", bad.display())),
        "the pick is named: {lines:?}"
    );
    let refused = steps_with(&lines, "refused ");
    assert_eq!(refused.len(), 1, "the refusal records once: {lines:?}");
    assert!(
        refused[0].contains("patch.toml"),
        "the refusal names the file: {}",
        refused[0]
    );
    let bundle = journal_bundle(&recorder, &dir);
    assert_eq!(
        zip_entry(&bundle, "inputs/1-patch.toml"),
        text.as_bytes(),
        "the picked file's bytes are kept as an input"
    );
}

// Each column is as wide as its widest cell, whichever row holds it, and
// starts one gap right of the column before; the line under each row but
// the last, and under the head, ends where the widest new value does.
#[test]
fn the_tables_columns_and_lines_fit_each_columns_widest_cell() {
    let (mut view, mut window) = open_save(PesVersion::Pes21, "patch_columns");
    let player = PatchPlayer {
        name: Some("PATCHED".to_owned()),
        appearance: Some(look_of(
            file_player(&view, CO_SLOT_3),
            PesVersion::Pes21,
            &[
                (SettingKey::HunchingDribbling, 1),
                (SettingKey::Undershorts, 3),
            ],
        )),
        ..bare()
    };
    let text = patch_text(
        PesVersion::Pes21,
        ALLOCATION_SCHEME_VERSION,
        vec![team(CO, "/co/", BTreeMap::from([(3, player)]))],
    );
    previewed(&mut window, &mut view, &text);
    let (_, pairs, shapes) = window.frame_ids(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let cells: Vec<(&str, accesskit::Rect)> = panel_nodes(&pairs)
        .into_iter()
        .filter(|node| node.role() == Role::Label)
        .filter_map(|node| Some((node.value()?, node.bounds()?)))
        .collect();
    // The column under `head`: its left edge, its widest cell's text and
    // that cell's right edge.
    let column = |head: &str| {
        let (_, bounds) = cells
            .iter()
            .find(|(text, _)| *text == head)
            .unwrap_or_else(|| panic!("the {head:?} head: {cells:?}"));
        let (widest, end) = cells
            .iter()
            .filter(|(_, cell)| (cell.x0 - bounds.x0).abs() <= 0.1)
            .max_by(|(_, a), (_, b)| a.x1.total_cmp(&b.x1))
            .expect("the head itself");
        (bounds.x0, *widest, end.x1)
    };
    let (item_left, item, item_right) = column("Item");
    let (old_left, old, old_right) = column("Old value");
    let (new_left, new, new_right) = column("New value");
    assert_eq!(
        (item, old, new),
        (
            "PLACEHOLDER \u{b7} Hunching (dribbling)",
            "PLACEHOLDER",
            "Short Winter Long"
        ),
        "premise: the widest cells stand in three rows"
    );
    let gap = f64::from(window.ctx.global_style().spacing.item_spacing.x);
    assert!(
        gap > 3.0,
        "premise: twice the gap is not the gap and two ({gap})"
    );
    assert!(
        (old_left - item_right - gap).abs() <= 0.25,
        "Old value one gap right of the widest item: {old_left}, {item_right}"
    );
    assert!(
        (new_left - old_right - gap).abs() <= 0.25,
        "New value one gap right of the widest old value: {new_left}, {old_right}"
    );
    // The panel shrinks to its rows, while their scroll area's clip runs on
    // to the panel's greatest height.
    let panel = panel_rect(&window).with_max_y(window.screen.y);
    let lines = separator_lines(&window, &shapes, panel);
    let rows = cells.iter().filter(|(text, _)| text.contains(" \u{b7} "));
    assert_eq!(
        lines.len(),
        rows.count(),
        "a line under the head and between each two rows: {lines:?}"
    );
    for (y, left, right) in lines {
        assert!(
            (left - item_left).abs() <= 0.25 && (right - new_right).abs() <= 0.25,
            "the line at {y} runs from {item_left} to {new_right}: {left} to {right}"
        );
    }
}

// In the shortest pane a member sees, a long patch whose first warning is
// wider than the panel: the warning wraps inside it, with the table under
// it and without. Applied, the line that says so stays in view under the
// list, which makes room for it: the panel grows no taller.
// SE-GUI-18
#[test]
fn a_long_warning_wraps_inside_the_panel_and_the_applied_line_stays_under_the_list() {
    let (mut view, _) = open_save(PesVersion::Pes21, "patch_long_warning");
    let height = 600.0 - 24.0;
    let mut window = Headless::sized(DEFAULT_PANE.x, height);
    let name = "a team whose name runs on ".repeat(6);
    let text = many_teams(&view, 3, 40).replacen("/zz/", &name, 1);
    previewed(&mut window, &mut view, &text);
    let bounds = |window: &mut Headless, view: &mut SaveView, text: &str| {
        panel_cell(window, view, text)
            .and_then(|cell| cell.bounds())
            .unwrap_or_else(|| panic!("{text:?} is drawn"))
    };
    let skipped = "is not in this save: its players are skipped.";
    // The long warning's bounds and a short one's height.
    let warnings = |window: &mut Headless, view: &mut SaveView| {
        idle_frames(window, view, 3);
        let long = bounds(window, view, &format!("Team 1000 {name} {skipped}"));
        let short = bounds(window, view, &format!("Team 1001 /zz/ {skipped}"));
        let panel = panel_rect(window);
        assert!(
            long.x0 >= f64::from(panel.left()) && long.x1 <= f64::from(panel.right()),
            "the warning inside the panel: {long:?} in {panel:?}"
        );
        let line = short.y1 - short.y0;
        assert!(
            long.y1 - long.y0 >= 2.0 * line,
            "premise: the warning is wider than the panel: {long:?}"
        );
        (long, line)
    };
    warnings(&mut window, &mut view);
    let bottom = panel_rect(&window).bottom();

    let apply = panel_button(&mut window, &mut view, "Apply").expect("the Apply button");
    click(&mut window, &apply, &mut view);
    let (long, line) = warnings(&mut window, &mut view);
    let applied = "Applied. The changes stay unsaved until you click Save.";
    let applied = bounds(&mut window, &mut view, applied);
    assert_eq!(panel_rect(&window).bottom(), bottom, "the panel's height");
    assert!(
        applied.y1 <= f64::from(bottom) && bottom <= height,
        "{applied:?} inside the panel, which ends at {bottom}"
    );
    assert!(
        applied.y0 - long.y1 >= 10.0 * line,
        "ten more warnings at least between {long:?} and {applied:?}"
    );
}
