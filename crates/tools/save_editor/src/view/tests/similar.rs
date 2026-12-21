use pes_savefile::interchange::team_toml::labels::{ABILITY_STATS, stat_name};
use pes_savefile::schema::playstyle;

use super::copy_stats::pick_option;
use super::list::top_list_row;
use super::*;
use crate::view::abilities::{PositionsLayout, SMALL_STATS, position_label};
use crate::view::group_locks::GroupLocks;
use crate::view::player_list::roster_place;
use crate::view::similar;

/// The fixture's /gd/ team's id; its roster places 10, 12, 13 and 19
/// (slots 9, 11, 12 and 18) are the players the scenarios select
/// together.
const GD: u32 = 722;

/// The fixture save open on /gd/'s list, `slot`'s player selected: the
/// selector names the team so its rows are drawn.
fn gd_view(test: &str, slot: u8) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes21, test);
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, slot));
    (view, Headless::sized(DEFAULT_PANE.x, 1000.0))
}

/// The player row whose label starts `place` ("10 " is roster slot 9).
fn row_at<'a>(nodes: &'a [accesskit::Node], place: &str) -> &'a accesskit::Node {
    only(
        nodes
            .iter()
            .filter(|node| player_row(node) && node.label().is_some_and(|l| l.starts_with(place)))
            .collect(),
        &format!("player row at place {place:?}"),
    )
}

/// The player row whose label's name is `name` (the label's third word:
/// `{place} {position} {name}`, a dirty row's `●` after it). A row's
/// label carries no team, so a name unique in the list names the row.
fn row_named<'a>(nodes: &'a [accesskit::Node], name: &str) -> &'a accesskit::Node {
    only(
        nodes
            .iter()
            .filter(|node| {
                player_row(node)
                    && node
                        .label()
                        .is_some_and(|label| label.split_whitespace().nth(2) == Some(name))
            })
            .collect(),
        &format!("player row named {name:?}"),
    )
}

/// The labels of the player rows reporting selected (`toggled`), in
/// draw order (the update's nodes are unordered, so sorted by top).
fn selected_labels(nodes: &[accesskit::Node]) -> Vec<String> {
    let mut rows: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| player_row(node) && node.toggled() == Some(accesskit::Toggled::True))
        .collect();
    rows.sort_by(|a, b| {
        let y = |node: &&accesskit::Node| node.bounds().map(|b| b.y0).unwrap_or(0.0);
        y(a).partial_cmp(&y(b)).expect("ordered bounds")
    });
    rows.iter()
        .map(|node| node.label().expect("a player row's label").to_owned())
        .collect()
}

/// The names of the selected rows, in draw order (each label's third
/// word, as `row_named` reads it).
fn selected_names(nodes: &[accesskit::Node]) -> Vec<String> {
    selected_labels(nodes)
        .iter()
        .map(|label| label.split_whitespace().nth(2).expect("a name").to_owned())
        .collect()
}

/// The places of the player rows reporting selected (`toggled`), in
/// draw order (each label's first word).
fn selected_places(nodes: &[accesskit::Node]) -> Vec<String> {
    selected_labels(nodes)
        .iter()
        .map(|label| label.split_whitespace().next().expect("a place").to_owned())
        .collect()
}

/// The heading the title row reads: the Label right of the toggle's
/// Gameplan segment (`<id> <name>` for one player, `N players` for a
/// group).
fn heading(nodes: &[accesskit::Node]) -> Option<&str> {
    let matches: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some("Gameplan"))
        .collect();
    let segment = at_most_one(matches, "the Gameplan segment")?;
    first_right_of(nodes, segment, |node| node.role() == Role::Label).and_then(|node| node.value())
}

/// The heading `<id> <name>` `slot`'s rostered player gets: his id by
/// the slot rule (`team × 100 + place`) and his display name.
fn own_heading(view: &SaveView, slot: u8) -> String {
    let session = view.session.as_ref().expect("the save opened");
    let id = session.slot_player(GD, slot).expect("a rostered player");
    let name = display_name(&player_entry(view, id).name);
    format!("{id} {name}")
}

/// The group {10, 12} formed through its Ctrl+click; the frame that
/// shows it, the premise checked.
fn form_group(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    let nodes = draw(window, view);
    ctrl_click(window, row_at(&nodes, "12 "), view);
    let nodes = draw(window, view);
    assert_eq!(
        selected_places(&nodes),
        ["10", "12"],
        "premise: the group is on"
    );
    nodes
}

/// Asserts `label`'s field is the blank choice: enabled and carrying no
/// value — not the shared one, not a disabled stand-in.
fn assert_blank(nodes: &[accesskit::Node], label: &str) {
    let field = control_right_of(nodes, label);
    assert!(!field.is_disabled(), "{label}: the blank field is enabled");
    assert!(
        field.label().is_none_or(|text| text.is_empty())
            && field.value().is_none_or(|value| value.is_empty()),
        "{label}: the blank field shows nothing (label {:?}, value {:?})",
        field.label(),
        field.value()
    );
}

/// Asserts `label`'s field is the locked stand-in: a disabled control
/// carrying no value — not the shared one disabled.
fn assert_locked(nodes: &[accesskit::Node], label: &str) {
    let field = control_right_of(nodes, label);
    assert!(field.is_disabled(), "{label}: the locked field is disabled");
    assert!(
        field.label().is_none_or(|text| text.is_empty())
            && field.value().is_none_or(|value| value.is_empty()),
        "{label}: the locked field is empty (label {:?}, value {:?})",
        field.label(),
        field.value()
    );
}

/// Asserts `label`'s field draws `value` and is editable.
fn assert_editable(nodes: &[accesskit::Node], label: &str, value: &str) {
    let field = control_right_of(nodes, label);
    assert!(
        !field.is_disabled() && field.value() == Some(value),
        "{label}: editable, showing {value}"
    );
}

/// Asserts the stand-in box `after` stands where the enabled box
/// `before` stood — a locked number box or a blank combo alike: the
/// same width and the same right edge, within half a point.
fn assert_box_kept(before: &accesskit::Rect, after: &accesskit::Rect, label: &str) {
    assert!(
        (after.x1 - after.x0 - (before.x1 - before.x0)).abs() <= 0.5
            && (after.x1 - before.x1).abs() <= 0.5,
        "{label}: the stand-in box keeps the enabled one's width and right edge"
    );
}

/// The badge texts a frame's Skills header drew (`"<tier>: <non-free>
/// of <limit>"`): the Label nodes of that shape.
fn badge_labels(nodes: &[accesskit::Node]) -> Vec<&str> {
    nodes
        .iter()
        .filter(|node| node.role() == Role::Label)
        .filter_map(accesskit::Node::value)
        .filter(|value| {
            value.rsplit_once(": ").is_some_and(|(_, count)| {
                count.split_once(" of ").is_some_and(|(non_free, limit)| {
                    non_free.parse::<i32>().is_ok() && limit.parse::<u8>().is_ok()
                })
            })
        })
        .collect()
}

/// The Select all similar players button's node (the quick actions'
/// head, under the list).
fn similar_button(nodes: &[accesskit::Node]) -> &accesskit::Node {
    node_labeled(nodes, Role::Button, "Select all similar players")
}

/// The window's nodes: `dialog_nodes` for its title, `pairs` a
/// `frame_ids` frame's.
fn similar_nodes(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> Vec<&accesskit::Node> {
    prompt::dialog_nodes(pairs, "Select all similar players")
}

/// The window's CheckBox whose label starts with `label` (`Position`,
/// `Cards`, `Stats`).
fn similar_checkbox<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> &'a accesskit::Node {
    only(
        similar_nodes(pairs)
            .into_iter()
            .filter(|node| {
                node.role() == Role::CheckBox
                    && node.label().is_some_and(|text| text.starts_with(label))
            })
            .collect(),
        &format!("box {label:?} in the window"),
    )
}

/// The window's RadioButton labeled `label` (the team's name, `Every
/// team`).
fn similar_radio<'a>(
    pairs: &'a [(accesskit::NodeId, accesskit::Node)],
    label: &str,
) -> &'a accesskit::Node {
    only(
        similar_nodes(pairs)
            .into_iter()
            .filter(|node| node.role() == Role::RadioButton && node.label() == Some(label))
            .collect(),
        &format!("radio {label:?} in the window"),
    )
}

/// The window's action button: `Select N players`, or the disabled `No
/// other player matches` when he alone matches.
fn select_button(pairs: &[(accesskit::NodeId, accesskit::Node)]) -> &accesskit::Node {
    only(
        similar_nodes(pairs)
            .into_iter()
            .filter(|node| {
                node.role() == Role::Button
                    && node.label().is_some_and(|label| {
                        label.starts_with("Select ") || label == "No other player matches"
                    })
            })
            .collect(),
        "the window's Select button",
    )
}

/// One `frame_ids` frame's pairs (the window's nodes are looked up in
/// them).
fn draw_pairs(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let (_, pairs, _) = window.frame_ids(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    pairs
}

/// The button clicked: the window open on the selected player, its
/// frame's pairs returned.
fn open_similar(
    window: &mut Headless,
    view: &mut SaveView,
) -> Vec<(accesskit::NodeId, accesskit::Node)> {
    let nodes = draw(window, view);
    click(window, similar_button(&nodes), view);
    assert!(view.similar.is_some(), "the window opened");
    draw_pairs(window, view)
}

/// `team`'s rostered rows as `(team id, slot)`, in roster order: the
/// slots holding a player id other than 0.
fn rostered(team: &TeamEntry) -> Vec<(u32, u8)> {
    team.roster
        .iter()
        .enumerate()
        .filter(|(_, roster)| roster.player_id != 0)
        .map(|(slot, _)| (team.id, u8::try_from(slot).unwrap()))
        .collect()
}

/// Premise: `team`'s roster holds `id` at each of `slots`' `(slot, id)`
/// pairs.
fn assert_slots_hold(file: &EditFile, team: u32, slots: &[(u8, u32)]) {
    for &(slot, id) in slots {
        assert_eq!(
            file.team(team).unwrap().roster[usize::from(slot)].player_id,
            id,
            "premise: slot {slot} holds player {id}"
        );
    }
}

/// The cup rows matching `player` on the named boxes, as a test's own
/// loop counts them: `position` the registered position, `cards` the
/// skills and COM styles both, `stats` the ability stats. Every cup
/// team's roster (a player on two teams is two rows).
fn own_matches(
    file: &EditFile,
    player: &PlayerEntry,
    position: bool,
    cards: bool,
    stats: bool,
) -> Vec<(u32, u8)> {
    let players: HashMap<u32, &PlayerEntry> = file
        .players()
        .iter()
        .map(|entry| (entry.id, entry))
        .collect();
    crate::session::cup::cup_teams(file)
        .flat_map(|team| {
            rostered(team).into_iter().filter_map(|(team_id, slot)| {
                players
                    .get(&team.roster[usize::from(slot)].player_id)
                    .map(|entry| (team_id, slot, entry))
            })
        })
        .filter(|(_, _, entry)| {
            (!position || entry.positions.registered == player.positions.registered)
                && (!cards
                    || entry.skills.skills == player.skills.skills
                        && entry.skills.com_styles == player.skills.com_styles)
                && (!stats || entry.stats.abilities() == player.stats.abilities())
        })
        .map(|(team_id, slot, _)| (team_id, slot))
        .collect()
}

/// `anchor` first, then `rows` without it: the order `matching` answers
/// in — his row leads the scope's, the rest in list order.
fn anchor_first(anchor: (u32, u8), rows: impl IntoIterator<Item = (u32, u8)>) -> Vec<(u32, u8)> {
    std::iter::once(anchor)
        .chain(rows.into_iter().filter(|&row| row != anchor))
        .collect()
}

/// The SE-GUI-91 save's view, opened on /gd/'s player 10: /gd/'s and
/// 835's players are clones (all CB, all stats 77, no cards) with the
/// scenario's premise written in — 10 and 19 alike on the three boxes as
/// LBs, 12 and 17 on the stats and cards as RBs, 13 on the stats alone,
/// and three of 835's on the stats, so Every team's count reaches a team
/// outside the 4cc category.
fn similar_91_view(test: &str) -> (SaveView, Headless) {
    let path = fixture(PesVersion::Pes21, test);
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    let position =
        |name: &str| u8::try_from(POSITIONS.iter().position(|&p| p == name).unwrap()).unwrap();
    for (id, byte) in [(72210, "LB"), (72219, "LB"), (72212, "RB"), (72217, "RB")] {
        file.player_mut(id).unwrap().positions.registered = position(byte);
    }
    for id in [72210, 72212, 72217, 72219] {
        let player = file.player_mut(id).unwrap();
        player.skills.skills[0] = true;
        player.skills.com_styles[0] = true;
    }
    for id in [72210, 72212, 72213, 72217, 72219] {
        file.player_mut(id).unwrap().stats.speed = 82;
    }
    for slot in 0..3 {
        let id = file.team(835).unwrap().roster[slot].player_id;
        file.player_mut(id).unwrap().stats.speed = 82;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.team = TeamChoice::Team(GD);
    view.selected = Some(Selection::Player(GD, 9));
    (view, Headless::sized(DEFAULT_PANE.x, 1000.0))
}

mod batch;
mod cards;
mod choices;
mod group;
mod group_edits;
mod locks;
mod matching;
mod members;
mod window;
