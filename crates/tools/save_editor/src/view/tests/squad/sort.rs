use super::*;

/// `gd_named`'s save with /gd/'s players' Speed set to 80, `special`'s
/// `(player_id, value)` pairs their own — saved before it is opened.
fn gd_speeds(test: &str, special: &[(u32, u8)]) -> PathBuf {
    let path = gd_named(test);
    let speed = ABILITY_STATS
        .iter()
        .position(|stat| *stat == "speed")
        .expect("speed is an ability stat");
    let mut file = EditFile::load(&path).unwrap();
    for id in gd_ids(&file) {
        let value = special
            .iter()
            .find(|(player, _)| *player == id)
            .map_or(80, |(_, value)| *value);
        file.player_mut(id).unwrap().stats.set_ability(speed, value);
    }
    file.save(&path).unwrap();
    path
}

/// The triangles painted inside `table` in the column headings' row (`row`'s
/// bounds): whether each points down, and its centre.
fn sort_triangles(
    shapes: &[egui::epaint::ClippedShape],
    table: egui::Rect,
    row: accesskit::Rect,
) -> Vec<(bool, egui::Pos2)> {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Path(path) if path.closed && path.points.len() == 3 => {
                let centre = egui::Rect::from_points(&path.points).center();
                // Two of the three points are the base's: their mean is on its side.
                let mean = path.points.iter().map(|point| point.y).sum::<f32>() / 3.0;
                let in_row = (row.y0..=row.y1).contains(&f64::from(centre.y));
                (table.contains(centre) && in_row).then_some((mean < centre.y, centre))
            }
            _ => None,
        })
        .collect()
}

// A heading's click sorts the table: on /gd/ with 72210's
// Speed 90, 72204's 70 and the other 21 players' 80, the three clicks
// read greatest first (72210 on top, the 21 ties in roster order, then
// 72204), smallest first (the turn about, the ties still in roster
// order) and the roster's order again — the session's roster and its
// dirty flag never move.
// SE-GUI-97
#[test]
fn a_heading_click_sorts_the_table() {
    let path = gd_speeds("squad_sort_speed", &[(72210, 90), (72204, 70)]);
    let saved = gd_ids(&EditFile::load(&path).unwrap());
    let roster: Vec<String> = saved.iter().map(|id| format!("P{id}")).collect();
    assert_eq!(roster.len(), 23, "premise: /gd/ has 23 players");
    let middle: Vec<String> = roster
        .iter()
        .filter(|name| name.as_str() != "P72210" && name.as_str() != "P72204")
        .cloned()
        .collect();
    assert_eq!(middle.len(), 21, "premise: 21 players tie at 80");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that the Speed column is in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let speed = stat_name(PesVersion::Pes21, "speed");
    let shown = |nodes: &[accesskit::Node]| -> Vec<String> {
        squad_rows(nodes)
            .iter()
            .map(|(_, name)| name.clone())
            .collect()
    };

    // The roster's order before a click, then greatest first after one.
    let nodes = draw(&mut window, &mut view);
    assert_eq!(shown(&nodes), roster, "the roster's order before a click");
    click(&mut window, heading_node(&nodes, &speed), &mut view);
    let nodes = draw(&mut window, &mut view);
    let greatest: Vec<String> = ["P72210".to_owned()]
        .into_iter()
        .chain(middle.iter().cloned())
        .chain(["P72204".to_owned()])
        .collect();
    assert_eq!(shown(&nodes), greatest, "greatest first");

    // Smallest first turns it round; the ties keep the roster's order.
    click(&mut window, heading_node(&nodes, &speed), &mut view);
    let nodes = draw(&mut window, &mut view);
    let smallest: Vec<String> = ["P72204".to_owned()]
        .into_iter()
        .chain(middle.iter().cloned())
        .chain(["P72210".to_owned()])
        .collect();
    assert_eq!(shown(&nodes), smallest, "smallest first");

    // A third click is the roster's order again.
    click(&mut window, heading_node(&nodes, &speed), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(shown(&nodes), roster, "the roster's order again");

    // The sort is a look: the session's roster is the save's and no
    // unsaved change stands.
    assert_eq!(
        gd_ids(view.session.as_ref().unwrap().file()),
        saved,
        "the session's roster is the save's"
    );
    assert!(
        !view.session.as_ref().unwrap().is_dirty(),
        "sorting left no unsaved change"
    );
}

// A number sorts as a number: one player's Weight 100 over the rest's
// 99 puts him on top greatest first — ranked as text, "99" would sort
// above "100".
// SE-GUI-97
#[test]
fn a_number_sorts_as_a_number() {
    let path = gd_named("squad_sort_weight");
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            file.player_mut(id).unwrap().basic.weight = if id == 72210 { 100 } else { 99 };
        }
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that the Weight column is in view.
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    click(
        &mut window,
        heading_node(&nodes, info_strip::WEIGHT_LABEL),
        &mut view,
    );
    let nodes = draw(&mut window, &mut view);
    let names: Vec<String> = squad_rows(&nodes)
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    assert_eq!(
        names.first().map(String::as_str),
        Some("P72210"),
        "the 100 over the 99s greatest first"
    );
}

// The columns of texts and the team's own: Playing style in the alphabet's
// order, the shirt numbers as numbers (as text, 9 would sort above 10), and
// the captain over the rest, each the other way round at the second click.
// SE-GUI-97
#[test]
fn texts_shirt_numbers_and_the_captain_sort_their_rows() {
    let path = gd_named("squad_sort_team");
    let style = |label: &str| {
        let mut styles = team_widgets::cards::playing_styles(PesVersion::Pes21).into_iter();
        let found = styles.find(|(_, text)| text == label);
        found.expect("a playing style").0
    };
    let mut file = EditFile::load(&path).unwrap();
    for id in gd_ids(&file) {
        file.player_mut(id).unwrap().positions.playing_style = match id {
            72210 => style("Target Man"),
            72204 => style("Build Up"),
            _ => style("None"),
        };
    }
    let team = file.team_mut(722).unwrap();
    for place in &mut team.roster {
        place.number = match place.player_id {
            72206 => 10,
            72212 => 8,
            _ => 9,
        };
    }
    let captain = team.roster.iter().position(|slot| slot.player_id == 72215);
    team.tactics.set_pieces.captain = captain.expect("72215 is on /gd/") as u8;
    file.save(&path).unwrap();
    let roster = gd_ids(&file);

    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    for (heading, first, last) in [
        (
            crate::view::abilities::PLAYING_STYLE_LABEL,
            72210,
            Some(72204),
        ),
        (info_strip::NUMBER_LABEL, 72206, Some(72212)),
        (info_strip::CAPTAIN_LABEL, 72215, None),
    ] {
        let ties = roster
            .iter()
            .copied()
            .filter(|&id| id != first && Some(id) != last);
        let greatest: Vec<u32> = std::iter::once(first)
            .chain(ties.clone())
            .chain(last)
            .collect();
        let smallest: Vec<u32> = last.into_iter().chain(ties).chain([first]).collect();
        for expected in [greatest, smallest] {
            let nodes = draw(&mut window, &mut view);
            click(&mut window, heading_node(&nodes, heading), &mut view);
            let nodes = draw(&mut window, &mut view);
            let shown: Vec<String> = squad_rows(&nodes).into_iter().map(|row| row.1).collect();
            let expected: Vec<String> = expected.iter().map(|id| format!("P{id}")).collect();
            assert_eq!(shown, expected, "sorted by {heading}");
        }
    }
}

// `#` and `Name` sort nothing, and look it: under the pointer they keep their
// colour, where a heading that sorts brightens. A table sorted by another
// column stays so.
// SE-GUI-97
#[test]
fn the_number_and_name_headings_neither_brighten_nor_sort() {
    let (mut view, mut window) = squad_selection_window("squad_sort_none", 1600.0, DEFAULT_PANE.y);
    let speed = stat_name(PesVersion::Pes21, "speed");
    let unsorting = [("#", false), ("Name", false)];
    for (heading, sorts) in unsorting
        .into_iter()
        .chain([(speed.as_str(), true), ("Pos", true)])
        .chain(unsorting)
    {
        let nodes = draw(&mut window, &mut view);
        let at = centre(heading_node(&nodes, heading));
        let mut color_at = |pointer: egui::Pos2| {
            let mut painted = None;
            for _ in 0..2 {
                let events = vec![egui::Event::PointerMoved(pointer)];
                let (_, nodes, shapes) =
                    window.frame(events, |ui| show(ui, &mut view, &|| Vec::new()));
                let shape = painted_heading(&shapes, heading_bounds(&nodes, "#"), heading);
                painted = Some(shape.galley.job.sections[0].format.color);
            }
            painted
        };
        let rest = color_at(egui::pos2(2.0, 2.0));
        assert_eq!(
            color_at(at) != rest,
            sorts,
            "{heading} brightens under the pointer"
        );
        let (sort, rows) = (view.squad_sort.clone(), squad_rows(&nodes));
        click_at(&mut window, at, &mut view);
        assert_eq!(view.squad_sort != sort, sorts, "{heading} clicked");
        if !sorts {
            assert_eq!(squad_rows(&draw(&mut window, &mut view)), rows);
        }
    }
}

// A long text scrolled under the `Name` heading takes no press through it: a
// drag there would select a text nobody sees, and Ctrl+C would copy it.
#[test]
fn a_text_under_the_name_heading_takes_no_press() {
    let path = gd_named("squad_sort_under");
    let mut file = EditFile::load(&path).unwrap();
    let styles = team_widgets::cards::playing_styles(PesVersion::Pes21);
    let (stored, style) = styles
        .iter()
        .max_by_key(|(_, text)| text.len())
        .expect("a playing style");
    for id in gd_ids(&file) {
        file.player_mut(id).unwrap().positions.playing_style = *stored;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1224.0, 500.0);
    press_squad(&mut window, &mut view);
    // A row more than half under the headings, and the texts' middle under
    // Name's right end.
    let nodes = draw(&mut window, &mut view);
    let name = heading_bounds(&nodes, "Name");
    let text = cell_in_row(&nodes, "P72203", "Playing style", Role::Label);
    let across = centre(text).x - (name.x1 as f32 - 10.0);
    let nodes = wheel_by(&mut window, &mut view, egui::vec2(across, 75.0));
    let name = heading_bounds(&nodes, "Name");
    let hidden = nodes.iter().find(|node| {
        node.value() == Some(style.as_str())
            && node
                .bounds()
                .is_some_and(|text| text.x0 < name.x1 - 20.0 && text.y0 < name.y1 - 8.0)
    });
    assert!(hidden.is_some(), "premise: a text under the heading");
    let y = name.y1 as f32 - 6.0;
    let from = egui::pos2(name.x1 as f32 - 4.0, y);
    let to = egui::pos2(name.x1 as f32 - 18.0, y);
    window.frame(pointer_at(from, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    for x in [to.x + 5.0, to.x] {
        let moved = vec![egui::Event::PointerMoved(egui::pos2(x, y))];
        window.frame(moved, |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let selection = window
        .ctx
        .plugin_or_default::<egui::text_selection::LabelSelectionState>();
    assert!(
        !selection.lock().has_selection(),
        "the drag selected the text under the heading"
    );
}

// Pos sorts in the game's registered-position order, not by code:
// GK (0), CB (1) and AMF (8) on three players read GK, CB, AMF smallest
// first — ranked by code, AMF would lead.
// SE-GUI-97
#[test]
fn pos_sorts_in_the_games_order() {
    let path = gd_named("squad_sort_pos");
    let at = |code: &str| {
        POSITIONS
            .iter()
            .position(|&position| position == code)
            .expect("a position code") as u8
    };
    {
        let mut file = EditFile::load(&path).unwrap();
        for (id, code) in [(72210, "GK"), (72204, "CB"), (72203, "AMF")] {
            file.player_mut(id).unwrap().positions.registered = at(code);
        }
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::new();
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    // Greatest first, then smallest: the heading stands where it stood.
    click(&mut window, heading_node(&nodes, "Pos"), &mut view);
    click(&mut window, heading_node(&nodes, "Pos"), &mut view);
    let nodes = draw(&mut window, &mut view);
    let names: Vec<String> = squad_rows(&nodes)
        .iter()
        .map(|(_, name)| name.clone())
        .collect();
    let row = |name: &str| {
        names
            .iter()
            .position(|shown| shown == name)
            .unwrap_or_else(|| panic!("{name} shown"))
    };
    assert!(
        row("P72210") < row("P72204") && row("P72204") < row("P72203"),
        "GK, CB, AMF in the game's order among them: {names:?}"
    );
}

// A position's ratings sort A over B over C, and a card held over none:
// ranked by its letter, C would lead. The card Heading reads the card,
// not the ability stat of the same name, which orders the rows otherwise.
// SE-GUI-97
#[test]
fn ratings_and_cards_sort_by_what_they_are_worth() {
    let path = gd_named("squad_sort_ranks");
    let at_gk = PLAYABLE_POSITIONS
        .iter()
        .position(|&p| p == 0)
        .expect("GK's playable index");
    let stat = ABILITY_STATS
        .iter()
        .position(|stat| stat_name(PesVersion::Pes21, stat) == "Heading")
        .expect("an ability stat named Heading");
    let card = SKILLS
        .iter()
        .position(|skill| *skill == "heading")
        .expect("a card named Heading");
    {
        let mut file = EditFile::load(&path).unwrap();
        for id in gd_ids(&file) {
            let player = file.player_mut(id).unwrap();
            player.positions.playable[at_gk] = match id {
                72210 => 2,
                72204 => 1,
                _ => 0,
            };
            player.skills.skills[card] = id == 72206;
            player
                .stats
                .set_ability(stat, if id == 72212 { 99 } else { 80 });
        }
        file.save(&path).unwrap();
    }
    // The rows after the ones that lead, in roster order.
    let roster = gd_ids(&EditFile::load(&path).unwrap());
    let first_but = |lead: &[u32]| {
        let id = roster.iter().find(|id| !lead.contains(id)).unwrap();
        format!("P{id}")
    };
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that every column is in view.
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let top = |nodes: &[accesskit::Node], lead: usize| -> Vec<String> {
        let rows = squad_rows(nodes).into_iter();
        rows.map(|(_, name)| name).take(lead).collect()
    };

    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, "GK"), &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        top(&nodes, 3),
        ["P72210", "P72204", &first_but(&[72210, 72204])],
        "A, B, then the Cs"
    );

    // The card's heading stands right of the stat's.
    let row = headings_y(&nodes);
    let headings: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.value() == Some("Heading")
                && node.bounds().is_some_and(|b| (b.y0 - row).abs() < 1.0)
        })
        .collect();
    assert_eq!(headings.len(), 2, "premise: the stat and the card");
    let x = |node: &accesskit::Node| node.bounds().map_or(0.0, |b| b.x0);
    let right = if x(headings[0]) > x(headings[1]) {
        0
    } else {
        1
    };
    click(&mut window, headings[right], &mut view);
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        top(&nodes, 2),
        ["P72206", &first_but(&[72206])],
        "the card's holder"
    );
}

// The sorted column's marks: under the Speed heading the triangle
// points down greatest first, up smallest first and is gone for the
// roster's order, and nowhere else; its body's tint fills under a
// plain cell each sorted draw. Sorted by a position column, an A
// rating keeps its own fill over the tint.
// SE-GUI-97
#[test]
fn the_sorted_column_draws_its_triangle_and_tint() {
    let path = gd_speeds("squad_sort_marks", &[(72210, 90), (72204, 70)]);
    let speed = stat_name(PesVersion::Pes21, "speed");
    let at_gk = PLAYABLE_POSITIONS
        .iter()
        .position(|&p| p == 0)
        .expect("GK's playable index");
    {
        let mut file = EditFile::load(&path).unwrap();
        // An A at GK on 72203, for the sorted position column's fill.
        file.player_mut(72203).unwrap().positions.playable[at_gk] = 2;
        file.save(&path).unwrap();
    }
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that the Speed and GK columns are in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let visuals = window.ctx.global_style().visuals.clone();
    let tint = visuals
        .extreme_bg_color
        .lerp_to_gamma(palette(&visuals).faint_fill, 0.5);
    let tint_at = |shapes: &[egui::epaint::ClippedShape], centre: egui::Pos2| {
        shapes.iter().position(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => shape.fill == tint && shape.rect.contains(centre),
            _ => false,
        })
    };

    // Each click's marks: the triangle's points and the tint's place.
    for (down, tinted) in [(true, true), (false, true), (false, false)] {
        let nodes = draw(&mut window, &mut view);
        click(&mut window, heading_node(&nodes, &speed), &mut view);
        let nodes = draw(&mut window, &mut view);
        let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let table = table_rect(&shapes, visuals.extreme_bg_color);
        let row = heading_bounds(&nodes, "#");
        let marks = sort_triangles(&shapes, table, row);
        if tinted {
            assert_eq!(marks.len(), 1, "one triangle, under {speed} alone");
            let (points_down, centre) = marks[0];
            assert_eq!(points_down, down, "the triangle's points");
            let column = heading_bounds(&nodes, &speed);
            assert!(
                centre.x >= column.x0 as f32 - 0.5 && centre.x <= column.x1 as f32 + 0.5,
                "the triangle centred under {speed}"
            );
        } else {
            assert!(marks.is_empty(), "no triangle for the roster's order");
        }
        // The tint under a plain Speed cell's centre, or nowhere.
        let cell = table_cell_bounds(&nodes, "P72210", &speed);
        let centre = egui::pos2(
            ((cell.x0 + cell.x1) / 2.0) as f32,
            ((cell.y0 + cell.y1) / 2.0) as f32,
        );
        assert_eq!(
            tint_at(&shapes, centre).is_some(),
            tinted,
            "the sorted column's tint under a plain cell"
        );
    }

    // Sorted by the GK column, an A rating keeps its own fill over the
    // tint: the rating's rect paints after the tint's.
    let nodes = draw(&mut window, &mut view);
    click(&mut window, heading_node(&nodes, "GK"), &mut view);
    let nodes = draw(&mut window, &mut view);
    let (_, _, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let a = cell_in_row(&nodes, "P72203", "GK", Role::Label);
    let bounds = a.bounds().expect("bounds");
    let centre = egui::pos2(
        ((bounds.x0 + bounds.x1) / 2.0) as f32,
        ((bounds.y0 + bounds.y1) / 2.0) as f32,
    );
    let palette = studio_core::theme::palette(&visuals);
    let tint_index = tint_at(&shapes, centre).expect("the GK column's tint under the cell");
    let rating_index = shapes
        .iter()
        .position(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape) => {
                shape.fill == palette.rating_a_fill && shape.rect.contains(centre)
            }
            _ => false,
        })
        .expect("the A's own fill over the cell");
    assert!(
        tint_index < rating_index,
        "the tint under the rating's own fill"
    );
}

// The active cell stays on its player through a sort: 72210's Speed
// cell clicked — the edge on his row — then Speed sorted greatest
// first puts him on top and the edged cell is in his row, now the
// first. Kept as an index, the edge would stand on whoever sorted
// into his old row.
// SE-GUI-97
#[test]
fn the_active_cell_follows_its_player_through_a_sort() {
    let path = gd_speeds("squad_sort_active", &[(72210, 95)]);
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    // Wide enough that the Speed column is in view.
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let speed = stat_name(PesVersion::Pes21, "speed");
    let nodes = draw(&mut window, &mut view);
    click_squad_label(&mut window, &mut view, &nodes, "P72210", &speed, false);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    // His cell is the edged one before the sort.
    let cell = table_cell_bounds(&nodes, "P72210", &speed);
    let visuals = window.ctx.global_style().visuals.clone();
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "premise: his Speed cell is the active one"
    );

    // Sorted greatest first he is on top; the edge follows him.
    click(&mut window, heading_node(&nodes, &speed), &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        squad_rows(&nodes).first().map(|(_, name)| name.as_str()),
        Some("P72210"),
        "premise: he sorted to the top"
    );
    let cell = table_cell_bounds(&nodes, "P72210", &speed);
    let (_, edged) = selection_paint(&shapes, &visuals);
    assert!(
        edged.iter().any(|&rect| painted_cell(rect, cell)),
        "the edged cell is in his row, now the first"
    );
}

// Sorted by Stronger hand, the table of a PES 2015 save opened next, which
// has no such column, reads in the roster's order with no triangle.
// SE-GUI-97
#[test]
fn a_sort_by_a_column_the_next_save_lacks_keeps_the_roster() {
    let mut view = SaveView::new();
    view.open(&fixture(PesVersion::Pes21, "squad_sort_hand"));
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(1600.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    let hand = crate::view::abilities::STRONGER_HAND_LABEL;
    click(&mut window, heading_node(&nodes, hand), &mut view);
    assert!(
        view.squad_sort.is_some(),
        "premise: the click sorted the table"
    );

    let path = fixture(PesVersion::Pes15, "squad_sort_missing");
    let mut file = EditFile::load(&path).unwrap();
    let team = cup_teams(&file).next().expect("a cup team").id;
    let ids: Vec<u32> = file
        .team(team)
        .unwrap()
        .roster
        .iter()
        .map(|slot| slot.player_id)
        .filter(|&id| id != 0)
        .collect();
    for &id in &ids {
        file.player_mut(id).unwrap().name = format!("P{id}");
    }
    file.save(&path).unwrap();
    view.open(&path);
    view.selected = Some(Selection::Player(team, 0));
    press_squad(&mut window, &mut view);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let shown: Vec<String> = squad_rows(&nodes)
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let roster: Vec<String> = ids.iter().map(|id| format!("P{id}")).collect();
    assert_eq!(shown, roster, "the roster's order");
    let visuals = window.ctx.global_style().visuals.clone();
    let table = table_rect(&shapes, visuals.extreme_bg_color);
    assert!(
        sort_triangles(&shapes, table, heading_bounds(&nodes, "#")).is_empty(),
        "no triangle"
    );
}

// Each heading sorts its own column: two can read alike, as the ability
// stat Heading and the card do.
// SE-GUI-97
#[test]
fn every_heading_sorts_its_own_column() {
    for version in [PesVersion::Pes15, PesVersion::Pes21] {
        let path = fixture(version, "squad_heading_names");
        let file = EditFile::load(&path).unwrap();
        let team = cup_teams(&file).next().expect("a cup team").id;
        let mut view = SaveView::new();
        view.open(&path);
        view.selected = Some(Selection::Player(team, 0));
        // Wide enough that every column is in view.
        let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
        press_squad(&mut window, &mut view);
        let nodes = draw(&mut window, &mut view);

        // The sortable headings' nodes: the column headings' row's
        // Labels but `#` and `Name`, which do not sort.
        let row = headings_y(&nodes);
        let headings: Vec<&accesskit::Node> = nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && !matches!(node.value(), Some("#") | Some("Name"))
                    && node.bounds().is_some_and(|b| (b.y0 - row).abs() < 1.0)
            })
            .collect();
        assert!(headings.len() > 10, "premise: the table's headings stand");
        let mut sorts = Vec::new();
        for node in headings {
            click(&mut window, node, &mut view);
            let sort = view.squad_sort.clone().expect("a heading's click sorts");
            assert!(
                !sorts.contains(&sort),
                "{version:?}: two headings sort by {sort:?}"
            );
            sorts.push(sort);
        }
    }
}
