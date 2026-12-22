use super::*;

use super::super::tactics::{medal_colour, medal_outlines, medals_landed};
use team_widgets::tactics::Medal;

/// `slot`'s row top on the drawn table: the centre of his name label
/// less half a row (rows are 20 high). `slot` is his roster slot and
/// `name` his display name; the row of the slot's place pins the name
/// when two players share one.
fn row_top(nodes: &[accesskit::Node], slot: usize, name: &str) -> f64 {
    let place = format!("{:02}", slot + 1);
    let place_y = only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && node.value() == Some(place.as_str())
                    && node.bounds().is_some_and(|bounds| bounds.x0 < 40.0)
            })
            .collect(),
        &format!("place {place}"),
    )
    .bounds()
    .map(|bounds| (bounds.y0 + bounds.y1) / 2.0)
    .unwrap_or_else(|| panic!("no place {place}"));
    only(
        nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && node.value() == Some(name)
                    && node
                        .bounds()
                        .is_some_and(|bounds| ((bounds.y0 + bounds.y1) / 2.0 - place_y).abs() < 1.0)
            })
            .collect(),
        &format!("name label {name:?} on place {place}'s row"),
    )
    .bounds()
    .map(|bounds| (bounds.y0 + bounds.y1) / 2.0 - 10.0)
    .unwrap_or_else(|| panic!("no name label {name:?} on place {place}'s row"))
}

/// Each drawn row's Pos cell carries its roster slot's medal outline —
/// the cell inset 1 at the left, top and right and 2 at the bottom,
/// stroked 1.5 inside in the tier's
/// colour — or none for `None`; `rows` is `(slot, display name, medal)`
/// per drawn row and `when` names the step in the messages.
fn assert_pos_outlines(
    nodes: &[accesskit::Node],
    shapes: &[egui::epaint::ClippedShape],
    rows: &[(usize, String, Option<Medal>)],
    when: &str,
) {
    let pos = heading_bounds(nodes, "Pos");
    for row in rows {
        let (slot, name, medal) = (row.0, row.1.as_str(), row.2);
        let top = row_top(nodes, slot, name);
        let cell = egui::Rect::from_min_max(
            egui::pos2(pos.x0 as f32, top as f32),
            egui::pos2(pos.x1 as f32, (top + 20.0) as f32),
        );
        let outline = egui::Rect::from_min_max(
            cell.min + egui::vec2(1.0, 1.0),
            cell.max - egui::vec2(1.0, 2.0),
        );
        let painted = medal_outlines(shapes, outline);
        match medal {
            Some(medal) => {
                assert_eq!(
                    painted.len(),
                    1,
                    "{when}: slot {slot} ({name}) has one outline"
                );
                let shape = painted[0];
                assert_eq!(
                    shape.stroke.width, 1.5,
                    "{when}: slot {slot}'s outline width"
                );
                assert_eq!(
                    shape.stroke_kind,
                    egui::StrokeKind::Inside,
                    "{when}: slot {slot}'s outline inside the cell's edge"
                );
                assert_eq!(
                    shape.stroke.color,
                    medal_colour(medal),
                    "{when}: slot {slot}'s outline in the tier's colour"
                );
            }
            None => assert!(
                painted.is_empty(),
                "{when}: slot {slot} ({name}) has no outline"
            ),
        }
    }
}

// SE-GUI-113
#[test]
fn the_pos_cells_name_the_players_medal_tiers() {
    let path = fixture(PesVersion::Pes17, "squad_medals");
    let mut view = SaveView::new();
    view.open(&path);
    // From a player's Stats, which reads no medals: the Gameplan would
    // have asked for them already, and the Squad screen draws the same
    // answer.
    view.selected = Some(Selection::Player(734, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    draw(&mut window, &mut view);
    assert!(
        view.medals.result.is_none() && view.medals.pending.is_none(),
        "premise: no medals asked for before the Squad screen"
    );
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);

    // Each roster slot's expected tier, read through the lib as the
    // badges test reads VTL11's: the active ruleset's team reading and
    // `player_tier` per slot, the official one on a fresh view.
    let expected: Vec<Option<Medal>> = {
        let active = view.rules.as_ref().expect("the ruleset resolved");
        let file = view.session.as_ref().expect("a save is open").file();
        let team = file.team(734).expect("team 734");
        let reading = active
            .rules
            .team_reading(aatf::TeamView::new(file, 734).expect("team 734 views"))
            .expect("the official ruleset reads the team");
        (0..team.roster.len())
            .map(|slot| {
                u8::try_from(slot)
                    .ok()
                    .and_then(|slot| reading.team().player(slot))
                    .and_then(|player| {
                        active
                            .rules
                            .player_tier(&reading, player)
                            .expect("the official ruleset reads the player's tier")
                    })
                    .and_then(|tier| Medal::from_tier_id(&tier.id))
            })
            .collect()
    };
    for (tier, want) in [
        (Some(Medal::Gold), "a gold"),
        (Some(Medal::Silver), "a silver"),
        (None, "a slot with no medal"),
    ] {
        assert!(
            expected.contains(&tier),
            "premise: the expected tiers hold {want} ({expected:?})"
        );
    }

    // The drawn rows as `(slot, display name, medal)`, roster order.
    let rows: Vec<(usize, String, Option<Medal>)> = {
        let file = view.session.as_ref().expect("a save is open").file();
        file.team(734)
            .expect("team 734")
            .roster
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.player_id != 0)
            .map(|(slot, roster)| {
                let name = file
                    .player(roster.player_id)
                    .map(|player| display_name(&player.name))
                    .unwrap_or_else(|| "?".to_owned());
                (slot, name, expected[slot])
            })
            .collect()
    };
    assert_eq!(rows.len(), 23, "premise: 23 players on the roster");

    medals_landed(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_pos_outlines(&nodes, &shapes, &rows, "the first draw");

    // The Speed heading clicked, as the sort tests do: greatest first.
    // Each outline stays on its player's row — indexed by roster slot,
    // not by the row's place, which the sort moved.
    let speed = stat_name(PesVersion::Pes17, "speed");
    click(&mut window, heading_node(&nodes, &speed), &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let mut drawn_order: Vec<(f64, usize)> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label && node.bounds().is_some_and(|bounds| bounds.x0 < 40.0)
        })
        .filter_map(|node| {
            let bounds = node.bounds()?;
            let place = node.value()?.parse::<u32>().ok()?;
            Some(((bounds.y0 + bounds.y1) / 2.0, place as usize - 1))
        })
        .collect();
    drawn_order.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("ordered rows"));
    let drawn_order: Vec<usize> = drawn_order.into_iter().map(|(_, slot)| slot).collect();
    let roster_order: Vec<usize> = rows.iter().map(|row| row.0).collect();
    assert!(
        rows.iter().any(|(slot, _, medal)| {
            medal.is_some()
                && drawn_order.iter().position(|&s| s == *slot)
                    != roster_order.iter().position(|&s| s == *slot)
        }),
        "premise: a medal player's row stands at another place than his roster slot's"
    );
    assert_pos_outlines(&nodes, &shapes, &rows, "sorted by Speed");
}
