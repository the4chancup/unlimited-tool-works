use super::super::live_marks::{checked, live_result_held, violation};
use crate::view::squad::SKILL_SHORT;

use super::*;

/// The three mark glyphs a cell can paint, in `field_marks`' order.
const MARK_GLYPHS: [&str; 3] = ["\u{2716}", "\u{26a0}", "\u{24d8}"];

/// `view`'s held check for `team` holding `violations`, keyed as the
/// frame's own check would be (the revision, the active ruleset and the
/// Show suggestions checkbox).
pub(super) fn held_result(
    view: &SaveView,
    team: u32,
    violations: Vec<aatf::Violation>,
) -> (aatf_check::CheckKey, Vec<crate::session::rules::TeamCheck>) {
    let session = view.session.as_ref().expect("an open save");
    let rules = view.rules.as_ref().expect("the ruleset resolved");
    (
        aatf_check::CheckKey {
            revision: session.revision(),
            ids: vec![team],
            ruleset: rules.key.clone(),
            suggestions: view.live_suggestions,
        },
        vec![checked(violations)],
    )
}

/// `path` open on the Squad screen for `team` with Live AATF on and
/// `violations` held as its check: the frame's nodes and shapes.
fn squad_held(
    path: &std::path::Path,
    team: u32,
    violations: Vec<aatf::Violation>,
) -> (
    SaveView,
    Headless,
    Vec<accesskit::Node>,
    Vec<egui::epaint::ClippedShape>,
) {
    let mut view = SaveView::new();
    view.open(path);
    view.selected = Some(Selection::Player(team, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    view.live_aatf = true;
    let result = held_result(&view, team, violations);
    let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
    (view, window, nodes, shapes)
}

/// The marks painted in `name`'s row, each one's glyph and centre.
fn row_marks(
    shapes: &[egui::epaint::ClippedShape],
    nodes: &[accesskit::Node],
    name: &str,
) -> Vec<(&'static str, egui::Pos2)> {
    let row = label_bounds(nodes, name);
    let row_y = (row.y0 + row.y1) / 2.0;
    MARK_GLYPHS
        .into_iter()
        .flat_map(|glyph| {
            mark_shapes(shapes, glyph)
                .into_iter()
                .map(move |shape| (glyph, shape.pos + shape.galley.size() / 2.0))
        })
        // The rows are 20 high.
        .filter(|(_, centre)| (f64::from(centre.y) - row_y).abs() < 10.0)
        .collect()
}

/// The marks of `name`'s row under `heading`'s column.
fn column_marks(
    shapes: &[egui::epaint::ClippedShape],
    nodes: &[accesskit::Node],
    name: &str,
    heading: &str,
) -> Vec<(&'static str, egui::Pos2)> {
    let column = heading_bounds(nodes, heading);
    let mut marks = row_marks(shapes, nodes, name);
    marks.retain(|(_, centre)| (column.x0..column.x1).contains(&f64::from(centre.x)));
    marks
}

/// Asserts that `name`'s row has one mark under `heading`, in the middle of
/// the column.
#[track_caller]
fn assert_mark_in_the_middle(
    shapes: &[egui::epaint::ClippedShape],
    nodes: &[accesskit::Node],
    name: &str,
    heading: &str,
) {
    let marks = column_marks(shapes, nodes, name, heading);
    let [(_, centre)] = marks[..] else {
        panic!("one mark of {name}'s under {heading}: {marks:?}")
    };
    let column = heading_bounds(nodes, heading);
    let middle = (column.x0 + column.x1) / 2.0;
    assert!(
        (f64::from(centre.x) - middle).abs() < 0.1,
        "{heading}'s mark: {} in {column:?}",
        centre.x
    );
}

// SE-GUI-101
#[test]
fn the_official_rulesets_marks_on_gd() {
    const ERROR: &str = "\u{2716}";
    let path = gd_named("squad_marks_se_gui_101");
    let ids = gd_ids(&EditFile::load(&path).unwrap());
    assert_eq!(ids.len(), 23, "premise: /gd/ rosters 23 players");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, 1200.0);
    press_squad(&mut window, &mut view);
    let columns = |nodes: &[accesskit::Node]| -> Vec<(String, f64, f64)> {
        column_headings(nodes)
            .into_iter()
            .map(|(text, bounds)| (text, bounds.x0, bounds.x1))
            .collect()
    };
    // How far under the headings each player's row stands, in whole points.
    let rows = |nodes: &[accesskit::Node]| -> Vec<i64> {
        let top = heading_bounds(nodes, "Name").y0;
        let place = |id| label_bounds(nodes, &format!("P{id}")).y0 - top;
        ids.iter().map(|id| place(id).round() as i64).collect()
    };
    let nodes = draw(&mut window, &mut view);
    let (off, rows_off) = (columns(&nodes), rows(&nodes));

    view.live_aatf = true;
    live_checked(&mut window, &mut view, &[722]);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert_eq!(
        columns(&nodes),
        off,
        "every column is as wide as with it off"
    );
    assert_eq!(rows(&nodes), rows_off, "every row is as tall");
    for id in &ids {
        let name = format!("P{id}");
        let on_pos = column_marks(&shapes, &nodes, &name, "Pos");
        assert_eq!(on_pos.len(), 1, "{name}'s Pos cell carries one mark");
        assert_eq!(on_pos[0].0, ERROR, "{name}'s Pos mark is the error's");
        let pos = heading_bounds(&nodes, "Pos");
        assert!(
            (f64::from(on_pos[0].1.x) - (pos.x0 + pos.x1) / 2.0).abs() < 2.0,
            "{name}'s Pos mark {:?} is centred in {pos:?}",
            on_pos[0].1
        );
        // The starters' fielded position has no column: the name carries it.
        let on_name = column_marks(&shapes, &nodes, &name, "Name");
        let glyphs: Vec<&str> = on_name.iter().map(|(glyph, _)| *glyph).collect();
        let starter = (72201..=72211).contains(id);
        assert_eq!(
            glyphs,
            if starter { vec![ERROR] } else { Vec::new() },
            "{name}'s name cell"
        );
        for (_, centre) in &on_name {
            let from_right = heading_bounds(&nodes, "Name").x1 - f64::from(centre.x);
            assert!(
                (0.0..20.0).contains(&from_right),
                "{name}'s mark stands {from_right} from its cell's right end"
            );
        }
        assert_eq!(
            row_marks(&shapes, &nodes, &name).len(),
            on_pos.len() + on_name.len(),
            "no other cell of {name}'s row carries a mark"
        );
    }
    let line_y = |start: &str| {
        nodes
            .iter()
            .filter(|node| {
                node.label()
                    .or(node.value())
                    .is_some_and(|line| line.starts_with(start))
            })
            .filter_map(|node| node.bounds().map(|bounds| bounds.y0))
            .fold(f64::INFINITY, f64::min)
    };
    let players = line_y("Registered position");
    assert!(
        players.is_finite(),
        "premise: the dock lists the players' issues"
    );
    for team_wide in ["Tier count", "Height quota", "Goalkeepers"] {
        assert!(
            line_y(team_wide) < players,
            "the dock lists {team_wide} before the players' issues"
        );
    }
    let pos = column_marks(&shapes, &nodes, "P72203", "Pos")[0].1;
    assert!(
        tooltip_containing(&mut window, &mut view, pos, "Registered position").is_some(),
        "the Pos cell's tooltip names the rule"
    );

    let (_, at_cb) = crate::view::abilities::playable_index("CB");
    crate::view::edit_player(view.session.as_mut().unwrap(), 72215, 1, |player| {
        player.positions.playable[at_cb] = 2;
    });
    live_checked(&mut window, &mut view, &[722]);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        column_marks(&shapes, &nodes, "P72215", "Pos").is_empty(),
        "72215's Pos cell carries no mark once CB is rated A"
    );
    assert_eq!(column_marks(&shapes, &nodes, "P72214", "Pos").len(), 1);
}

// A positions rule marks the A and B rating cells alone: 72203 rated A
// at GK and B at CB, C everywhere else — CF's C cell carries no mark.
#[test]
fn only_a_and_b_ratings_carry_a_positions_rule() {
    let path = gd_named("squad_marks_positions");
    let at_gk = PLAYABLE_POSITIONS
        .iter()
        .position(|&p| p == 0)
        .expect("GK's playable index");
    let at_cb = PLAYABLE_POSITIONS
        .iter()
        .position(|&p| p == 1)
        .expect("CB's playable index");
    let mut file = EditFile::load(&path).unwrap();
    {
        let player = file.player_mut(72203).unwrap();
        player.positions.playable = [0; 13];
        player.positions.playable[at_gk] = 2;
        player.positions.playable[at_cb] = 1;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let slot = slot_of(&view, 722, 72203);
    let rated_b = aatf::Position::try_from("CB".to_owned()).expect("a position");
    let (_, _, nodes, shapes) = squad_held(
        &path,
        722,
        vec![violation(
            Some(slot),
            aatf::Severity::Error,
            aatf::ViolationKind::BRating {
                rated_b: vec![rated_b],
            },
        )],
    );
    for heading in ["GK", "CB"] {
        assert_mark_in_the_middle(&shapes, &nodes, "P72203", heading);
    }
    assert!(
        column_marks(&shapes, &nodes, "P72203", "CF").is_empty(),
        "the C-rated CF cell carries none"
    );
}

// Each card rule marks, of the skill, the trick and the COM style a player
// holds, those it counts or is about, and never his empty boxes. A rule that
// asks for a card he lacks has none to mark, so his name carries it.
#[test]
fn card_rules_mark_the_cards_they_name() {
    use aatf::ViolationKind as K;
    let path = gd_named("squad_marks_cards");
    let aside = crate::view::abilities::shared_aside_cards(aatf::Rules::official().ruleset())
        .map(|(_, cards)| cards)
        .unwrap_or_default();
    let scissors = SKILLS
        .iter()
        .position(|skill| *skill == "scissors_feint")
        .expect("scissors_feint is a skill");
    assert!(
        aside.contains(&(scissors as u8)),
        "premise: the official ruleset makes Scissors Feint a trick"
    );
    let skill = SKILLS
        .iter()
        .position(|skill| *skill == "pinpoint_crossing")
        .expect("pinpoint_crossing is a skill");
    assert!(
        !aside.contains(&(skill as u8)),
        "premise: Pinpoint Crossing is a skill, not a trick"
    );
    let com = 0;
    let mut file = EditFile::load(&path).unwrap();
    {
        let player = file.player_mut(72203).unwrap();
        player.skills = pes_savefile::model::PlayerSkills::default();
        player.skills.skills[skill] = true;
        player.skills.skills[scissors] = true;
        player.skills.com_styles[com] = true;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let slot = slot_of(&view, 722, 72203);
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    view.selected = Some(Selection::Player(722, slot));
    press_squad(&mut window, &mut view);
    view.live_aatf = true;

    let skill_heading = card_name(SKILLS[skill]);
    let trick_heading = card_name(SKILLS[scissors]);
    let com_heading = card_name(COM_STYLES[com]);
    let malicia = SKILLS
        .iter()
        .position(|skill| *skill == "malicia")
        .expect("malicia is a skill");
    let unused = |allowance: &str| K::Unused {
        allowance: allowance.to_owned(),
        used: 1,
        allowed: 2,
    };
    // Whether each rule marks the skill, the trick and the COM style.
    let cases = [
        (K::SkillCardCap { count: 2, max: 1 }, [true, true, false]),
        (
            K::MinCards {
                non_free: 2,
                min: 3,
            },
            [true, true, false],
        ),
        (
            K::Cards {
                non_free: 3,
                limit: 2,
            },
            [true, true, true],
        ),
        (unused("cards"), [true, true, true]),
        (K::ComStyleCap { count: 2, max: 1 }, [false, false, true]),
        (unused("com"), [false, false, true]),
        (unused("tricks"), [false, true, false]),
        // A card group of the ruleset's own.
        (unused("passes"), [true, false, false]),
        (
            K::RequiredCard {
                card: aatf::Card::Skill(malicia as u8),
            },
            [false, false, false],
        ),
    ];
    for (kind, expected) in cases {
        let rule = format!("{kind:?}");
        let result = held_result(
            &view,
            722,
            vec![violation(Some(slot), aatf::Severity::Error, kind)],
        );
        let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
        let marks = |heading: &str| column_marks(&shapes, &nodes, "P72203", heading).len();
        let marked = [&skill_heading, &trick_heading, &com_heading].map(|card| marks(card) == 1);
        assert_eq!(marked, expected, "{rule} on the skill, trick and COM style");
        let on_name = usize::from(expected == [false; 3]);
        assert_eq!(marks("Name"), on_name, "{rule} on the name");
        assert_eq!(
            row_marks(&shapes, &nodes, "P72203").len(),
            expected.iter().filter(|&&marked| marked).count() + on_name,
            "{rule} marks nothing else in the row"
        );
    }
}

// The free cards' suggestion marks the free cards a player holds, skills
// and COM styles alike, whatever group they stand in, and his name when he
// holds none. VGL 26's free cards, Heading and the captain's Captaincy,
// stand under Skills beside a Tricks group. VTL 11's stand under Free cards,
// No Look Pass among them, but for Long Ranger, a COM style; of the trick
// skills it leaves Sombrero out, which stands under Skills.
#[test]
fn the_free_cards_suggestion_marks_the_free_cards_held() {
    let path = gd_named("squad_marks_free_cards");
    let mut view = SaveView::new();
    view.open(&path);
    let slot = slot_of(&view, 722, 72203);
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    view.selected = Some(Selection::Player(722, slot));
    press_squad(&mut window, &mut view);
    view.live_suggestions = true;
    // The cards he holds under each ruleset, and those of them marked.
    let cases: [(&str, &[&str], &[&str]); 6] = [
        ("vgl26", &["scissors_feint"], &[]),
        ("vgl26", &["scissors_feint", "heading"], &["heading"]),
        ("vtl11", &["sombrero"], &[]),
        ("vtl11", &["sombrero", "no_look_pass"], &["no_look_pass"]),
        ("vtl11", &["sombrero", "long_ranger"], &["long_ranger"]),
        (
            "vtl11",
            &["no_look_pass", "long_ranger", "trickster"],
            &["no_look_pass", "long_ranger"],
        ),
    ];
    for (ruleset, held, free) in cases {
        let what = format!("{ruleset}, holding {held:?}");
        crate::view::edit_player(view.session.as_mut().unwrap(), 72203, 1, |player| {
            player.skills = pes_savefile::model::PlayerSkills::default();
            for card in held {
                match aatf::Card::try_from((*card).to_owned()).expect("a card") {
                    aatf::Card::Skill(at) => player.skills.skills[usize::from(at)] = true,
                    aatf::Card::ComStyle(at) => player.skills.com_styles[usize::from(at)] = true,
                }
            }
        });
        // Live AATF off while the ruleset is picked, so no real check starts.
        view.live_aatf = false;
        view.aatf_ruleset = ruleset.to_owned();
        for shown in [CardsShown::All, CardsShown::Owned] {
            view.squad_cards = shown;
            draw(&mut window, &mut view);
            view.live_aatf = true;
            let kind = aatf::ViolationKind::Unused {
                allowance: "free_cards".to_owned(),
                used: 0,
                allowed: 1,
            };
            let suggestion = violation(Some(slot), aatf::Severity::Suggestion, kind);
            let result = held_result(&view, 722, vec![suggestion]);
            let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
            // The middles of the cards he holds: their columns', or the chips'
            // of the cards-held columns.
            let cells = row_cells(&nodes, "P72203");
            let at = |card: &str| {
                let name = card_name(card);
                let bounds = match shown {
                    // Heading is an ability's column too, left of the cards'.
                    CardsShown::All => {
                        column_headings(&nodes)
                            .into_iter()
                            .rfind(|(heading, _)| *heading == name)
                            .unwrap_or_else(|| panic!("premise: {what}: {name}'s column"))
                            .1
                    }
                    CardsShown::Owned | CardsShown::Short => cells
                        .iter()
                        .find(|node| node.value() == Some(name.as_str()))
                        .and_then(|node| node.bounds())
                        .unwrap_or_else(|| panic!("premise: {what}: {name}'s chip")),
                };
                (bounds.x0 + bounds.x1) / 2.0
            };
            let marks = row_marks(&shapes, &nodes, "P72203");
            let on_name = column_marks(&shapes, &nodes, "P72203", "Name").len();
            assert_eq!(
                on_name,
                usize::from(free.is_empty()),
                "{what}, {shown:?}: the name's mark"
            );
            // Each other mark's card: the one whose middle is nearest.
            let mut marked: Vec<&str> = marks
                .iter()
                .filter(|(_, centre)| f64::from(centre.x) > heading_bounds(&nodes, "Pos").x0)
                .map(|(_, centre)| {
                    let away = |card: &str| (at(card) - f64::from(centre.x)).abs();
                    *held
                        .iter()
                        .min_by(|a, b| away(a).total_cmp(&away(b)))
                        .expect("a card held")
                })
                .collect();
            marked.sort_by_key(|marked| held.iter().position(|card| card == marked));
            assert_eq!(marked, free, "{what}, {shown:?}: the cards marked");
        }
    }
}

// A rule on one field marks that field's column, and a rule no column
// carries marks the name.
#[test]
fn each_field_rule_marks_its_own_column() {
    use aatf::ViolationKind as K;
    let path = gd_named("squad_marks_fields");
    let mut view = SaveView::new();
    view.open(&path);
    let slot = slot_of(&view, 722, 72203);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    view.live_aatf = true;
    let speed = aatf::Stat::try_from("speed".to_owned()).expect("a stat");
    let cases = [
        (
            K::Age {
                age: 60,
                min: 15,
                max: 50,
            },
            Some("Age"),
        ),
        (
            K::Height {
                height: 250,
                fits: vec![],
                room: false,
            },
            Some("Height"),
        ),
        (
            K::Weight {
                weight: 200,
                min: 30,
                max: 100,
            },
            Some("Weight"),
        ),
        (
            K::Form {
                value: 2,
                target: 4,
            },
            Some("Conditioning"),
        ),
        (
            K::InjuryResistance { value: 2, max: 1 },
            Some("Injury Resistance"),
        ),
        (
            K::WeakFootUsage { value: 3, max: 2 },
            Some("Weak Foot Usage"),
        ),
        (
            K::WeakFootAccuracy { value: 3, max: 2 },
            Some("Weak Foot Accuracy"),
        ),
        (K::PlayingStyleRange, Some("Playing style")),
        (
            K::Stat {
                stat: speed,
                value: 99,
                target: 77,
                at_most: false,
            },
            Some("Speed"),
        ),
        (
            K::StatTotal {
                total: 800,
                limit: 700,
            },
            None,
        ),
        (K::NoTier { heights: vec![] }, None),
    ];
    for (kind, heading) in cases {
        let rule = format!("{kind:?}");
        let result = held_result(
            &view,
            722,
            vec![violation(Some(slot), aatf::Severity::Error, kind)],
        );
        let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
        let marks = row_marks(&shapes, &nodes, "P72203");
        assert_eq!(marks.len(), 1, "{rule} marks one cell: {marks:?}");
        match heading {
            Some(heading) => assert_mark_in_the_middle(&shapes, &nodes, "P72203", heading),
            None => assert!(
                f64::from(marks[0].1.x) < heading_bounds(&nodes, "Pos").x0,
                "{rule} marks the name"
            ),
        }
    }
}

// A stat rule whose group is unticked has no shown cell: the name cell
// carries it.
#[test]
fn a_hidden_groups_rule_marks_the_name() {
    let path = gd_named("squad_marks_hidden");
    let mut view = SaveView::new();
    view.open(&path);
    view.squad_groups.retain(|group| group != "abilities");
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    view.live_aatf = true;
    let slot = slot_of(&view, 722, 72203);
    let stat = aatf::Stat::try_from("speed".to_owned()).expect("a stat");
    let result = held_result(
        &view,
        722,
        vec![violation(
            Some(slot),
            aatf::Severity::Error,
            aatf::ViolationKind::Stat {
                stat,
                value: 99,
                target: 1,
                at_most: false,
            },
        )],
    );
    let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
    let stat_heading = stat_name(PesVersion::Pes21, "speed");
    assert!(
        !has_heading(&nodes, &stat_heading),
        "premise: the stat's column is unticked"
    );
    assert_eq!(
        column_marks(&shapes, &nodes, "P72203", "Name").len(),
        1,
        "the name cell carries the hidden group's rule alone"
    );
}

// A cell's tooltip lists its own rules in the dock's order, and the
// next cell's lists none of them.
#[test]
fn the_tooltip_lists_the_cells_rules_alone() {
    let path = gd_named("squad_marks_tooltip");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    view.live_aatf = true;
    let slot = slot_of(&view, 722, 72203);
    let stat = aatf::Stat::try_from("speed".to_owned()).expect("a stat");
    let result = held_result(
        &view,
        722,
        vec![
            violation(
                Some(slot),
                aatf::Severity::Error,
                aatf::ViolationKind::Stat {
                    stat,
                    value: 99,
                    target: 1,
                    at_most: false,
                },
            ),
            violation(
                Some(slot),
                aatf::Severity::Warning,
                aatf::ViolationKind::Stat {
                    stat,
                    value: 98,
                    target: 1,
                    at_most: false,
                },
            ),
        ],
    );
    let (nodes, _shapes) = live_result_held(&mut window, &mut view, result);
    let speed_heading = stat_name(PesVersion::Pes21, "speed");
    let headings = column_headings(&nodes);
    let at = headings
        .iter()
        .position(|(text, _)| text == &speed_heading)
        .expect("the Speed column");
    let row_y = {
        let bounds = label_bounds(&nodes, "P72203");
        (bounds.y0 + bounds.y1) / 2.0
    };
    let at_pos =
        |rect: accesskit::Rect| egui::pos2(((rect.x0 + rect.x1) / 2.0) as f32, row_y as f32);
    let tip = tooltip_containing(
        &mut window,
        &mut view,
        at_pos(heading_bounds(&nodes, &speed_heading)),
        &speed_heading,
    )
    .expect("the Speed cell's tooltip");
    let speed_lines = tip
        .lines()
        .filter(|line| line.contains(&speed_heading))
        .count();
    assert_eq!(speed_lines, 2, "both Speed rules, in order: {tip:?}");
    let next = headings[at + 1].1;
    assert!(
        tooltip_containing(&mut window, &mut view, at_pos(next), &speed_heading).is_none(),
        "the next cell lists none of Speed's rules"
    );
    let tooltips = window.ctx.memory(|memory| {
        memory
            .areas()
            .visible_layer_ids()
            .into_iter()
            .filter(|layer| layer.order == egui::Order::Tooltip)
            .count()
    });
    assert_eq!(tooltips, 0, "a cell with no rule opens no empty tooltip");
}

// In the cards-held columns the card budget and the skill-card cap both
// mark the held skill's chip, and under Short its hover names the full
// card then both rules' lines.
#[test]
fn cards_held_marks_the_held_cards_chip() {
    let path = gd_named("squad_marks_held");
    let aside = crate::view::abilities::shared_aside_cards(aatf::Rules::official().ruleset())
        .map(|(_, cards)| cards)
        .unwrap_or_default();
    let scissors = SKILLS
        .iter()
        .position(|skill| *skill == "scissors_feint")
        .expect("scissors_feint is a skill");
    let skill = SKILLS
        .iter()
        .position(|skill| *skill == "pinpoint_crossing")
        .expect("pinpoint_crossing is a skill");
    assert!(
        !aside.contains(&(skill as u8)),
        "premise: Pinpoint Crossing is a skill, not a trick"
    );
    let com = 0;
    let mut file = EditFile::load(&path).unwrap();
    let ids = gd_ids(&file);
    for id in &ids {
        file.player_mut(*id).unwrap().skills = pes_savefile::model::PlayerSkills::default();
    }
    {
        let player = file.player_mut(72203).unwrap();
        player.skills.skills[skill] = true;
        player.skills.skills[scissors] = true;
        player.skills.com_styles[com] = true;
    }
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    view.squad_cards = CardsShown::Owned;
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    press_squad(&mut window, &mut view);
    view.live_aatf = true;
    let slot = slot_of(&view, 722, 72203);
    let result = held_result(
        &view,
        722,
        vec![
            violation(
                Some(slot),
                aatf::Severity::Error,
                aatf::ViolationKind::Cards {
                    non_free: 3,
                    limit: 2,
                },
            ),
            violation(
                Some(slot),
                aatf::Severity::Error,
                aatf::ViolationKind::SkillCardCap { count: 2, max: 1 },
            ),
        ],
    );
    let (nodes, shapes) = live_result_held(&mut window, &mut view, result);
    assert!(
        has_heading(&nodes, "Cards held"),
        "premise: the cards-held columns show"
    );
    let cells = row_cells(&nodes, "P72203");
    let chip = |text: &str| {
        cells
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(text))
            .and_then(|node| node.bounds())
            .map(|bounds| ((bounds.x0 + bounds.x1) / 2.0, (bounds.y0 + bounds.y1) / 2.0))
            .unwrap_or_else(|| panic!("premise: the row holds {text}"))
    };
    let skill_chip = chip(&card_name(SKILLS[skill]));
    let trick_chip = chip(&card_name(SKILLS[scissors]));
    let com_chip = chip(&card_name(COM_STYLES[com]));
    let marks = row_marks(&shapes, &nodes, "P72203");
    assert_eq!(
        marks.len(),
        3,
        "the budget marks every held chip, the cap the skill's: {marks:?}"
    );
    let (glyph_text, centre) = *marks
        .iter()
        .min_by(|(_, a), (_, b)| {
            (a.x - skill_chip.0 as f32)
                .abs()
                .total_cmp(&(b.x - skill_chip.0 as f32).abs())
        })
        .expect("a mark on the row");
    let painted = |found: &dyn Fn(&egui::Shape) -> bool| {
        shapes
            .iter()
            .rposition(|clipped| found(&clipped.shape))
            .expect("painted")
    };
    let chip_fill = painted(&|shape| {
        matches!(shape, egui::Shape::Rect(rect)
            if rect.rect.contains(centre) && rect.rect.height() < 18.0
                && rect.fill != egui::Color32::TRANSPARENT)
    });
    let glyph = painted(&|shape| {
        matches!(shape, egui::Shape::Text(text) if text.galley.job.text == glyph_text
            && text.pos + text.galley.size() / 2.0 == centre)
    });
    assert!(
        glyph > chip_fill,
        "the mark is painted over the chip's fill"
    );
    let chip_rect = shapes[chip_fill].shape.visual_bounding_rect();
    assert!(
        (centre.x - chip_rect.center().x).abs() < 0.1,
        "the mark stands in the chip's middle: {centre:?} in {chip_rect:?}"
    );
    let mark_x = f64::from(centre.x);
    let near = |chip: (f64, f64)| (mark_x - chip.0).abs();
    assert!(
        near(skill_chip) < near(trick_chip) && near(skill_chip) < near(com_chip),
        "the mark is the skill's chip's, not the run's every chip"
    );

    // Under Short the marked chip's hover names the full card first and
    // the mark's rule under it.
    view.squad_cards = CardsShown::Short;
    let nodes = draw(&mut window, &mut view);
    let full = card_name(SKILLS[skill]);
    let short = row_cells(&nodes, "P72203")
        .into_iter()
        .find(|node| node.value() == Some(SKILL_SHORT[skill]))
        .expect("premise: the skill's short chip");
    let tip = tooltip_containing(&mut window, &mut view, super::centre(short), &full)
        .expect("the short chip's tooltip");
    let lines: Vec<&str> = tip.lines().collect();
    assert_eq!(lines.len(), 3, "the full name and both rules: {tip:?}");
    assert_eq!(lines[0], full, "the full name first: {tip:?}");
    assert!(
        lines[1].starts_with("Cards:"),
        "the budget's line second: {tip:?}"
    );
    assert!(
        lines[2].starts_with("Skill cards:"),
        "the cap's line third: {tip:?}"
    );
}

// Marks paint under the text: no column's width and no row's top moves
// with Live AATF on.
#[test]
fn the_marks_move_nothing() {
    let path = gd_named("squad_marks_layout");
    let names: Vec<String> = {
        let file = EditFile::load(&path).unwrap();
        gd_ids(&file)
            .into_iter()
            .map(|id| format!("P{id}"))
            .collect()
    };
    let layout = |nodes: &[accesskit::Node]| {
        let mut tops: Vec<(f64, String)> = nodes
            .iter()
            .filter(|node| {
                node.role() == Role::Label
                    && names.iter().any(|name| node.value() == Some(name.as_str()))
            })
            .filter_map(|node| {
                node.bounds()
                    .map(|b| (b.y0, node.value().unwrap().to_owned()))
            })
            .collect();
        tops.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("ordered"));
        (
            column_headings(nodes)
                .into_iter()
                .map(|(text, b)| (text, b.x0, b.x1, b.y0, b.y1))
                .collect::<Vec<_>>(),
            tops.into_iter().map(|(y, _)| y).collect::<Vec<_>>(),
        )
    };
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, 1200.0);
    press_squad(&mut window, &mut view);
    draw(&mut window, &mut view);
    let nodes = draw(&mut window, &mut view);
    let off = layout(&nodes);

    view.live_aatf = true;
    let slot = slot_of(&view, 722, 72202);
    let result = held_result(
        &view,
        722,
        vec![violation(
            Some(slot),
            aatf::Severity::Error,
            aatf::ViolationKind::Age {
                age: 99,
                min: 15,
                max: 50,
            },
        )],
    );
    let (_nodes, _shapes) = live_result_held(&mut window, &mut view, result);
    let nodes = draw(&mut window, &mut view);
    let (headings_on, tops_on) = layout(&nodes);
    let (headings_off, tops_off) = off;
    assert_eq!(
        headings_on, headings_off,
        "Live AATF's marks move no column"
    );
    assert!(
        tops_on.len() >= tops_off.len() && tops_on[..tops_off.len()] == tops_off[..],
        "Live AATF's marks move no row: {tops_on:?} vs {tops_off:?}"
    );
}

// Another team's held result marks nothing on this team's table.
#[test]
fn another_teams_result_marks_nothing() {
    let path = gd_named("squad_marks_other_team");
    let mut view = SaveView::new();
    view.open(&path);
    view.selected = Some(Selection::Player(722, 0));
    let mut window = Headless::sized(12000.0, DEFAULT_PANE.y);
    // One pass a frame: the first starts 722's own check, whose reply a
    // second pass could already draw.
    window
        .ctx
        .options_mut(|options| options.max_passes = std::num::NonZeroUsize::MIN);
    press_squad(&mut window, &mut view);
    view.live_aatf = true;
    view.live.check.result = Some(held_result(
        &view,
        717,
        vec![violation(
            Some(0),
            aatf::Severity::Error,
            aatf::ViolationKind::Age {
                age: 99,
                min: 15,
                max: 50,
            },
        )],
    ));
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let extreme = window.ctx.global_style().visuals.extreme_bg_color;
    let table = table_rect(&shapes, extreme);
    let marks: Vec<_> = MARK_GLYPHS
        .iter()
        .flat_map(|text| mark_shapes(&shapes, text))
        .filter(|shape| {
            let (x, y) = (f64::from(shape.pos.x), f64::from(shape.pos.y));
            x >= f64::from(table.min.x)
                && x <= f64::from(table.max.x)
                && y >= f64::from(table.min.y)
                && y <= f64::from(table.max.y)
        })
        .collect();
    assert!(
        marks.is_empty(),
        "another team's result marks no cell: {marks:?}"
    );
    assert!(
        nodes.iter().any(|node| node.value() == Some("P72202")),
        "premise: /gd/'s table is shown"
    );
}
