use pes_savefile::schema::fields::TeamText;
use pes_savefile::schema::schema_for;

use super::*;

/// The registered position's full name, GK 0 to CF 12 (`session::team_ops`'
/// table, pinned here so a wrong spelling fails against a literal).
const POSITION_NAMES: [&str; 13] = [
    "Goalkeeper",
    "Center Back",
    "Left Back",
    "Right Back",
    "Defensive Midfielder",
    "Center Midfielder",
    "Left Midfielder",
    "Right Midfielder",
    "Attacking Midfielder",
    "Left Wing Forward",
    "Right Wing Forward",
    "Second Striker",
    "Centre Forward",
];

/// Replaces the focused text control's contents with `text`: End moves the
/// caret past the text, the backspaces clear it, then the characters land
/// (`color_tools`' `type_text`).
fn type_text(window: &mut Headless, view: &mut SaveView, text: &str) {
    let mut events = vec![key(egui::Key::End, egui::Modifiers::NONE, true)];
    for _ in 0..16 {
        events.push(key(egui::Key::Backspace, egui::Modifiers::NONE, true));
    }
    events.push(egui::Event::Text(text.to_owned()));
    window.frame(events, |ui| show(ui, view, &|| Vec::new()));
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, view, &|| Vec::new()),
    );
}

/// Whether `value` is a team colour's three stored channels as the view
/// shows them (`format_rgb`'s `63 32  0`): three fields two places wide,
/// parted by single spaces, each a number from 0 to 63 aligned right.
fn rgb_numbers(value: &str) -> bool {
    let slot = |range: std::ops::Range<usize>| {
        value.get(range).is_some_and(|text| {
            text.trim_start()
                .parse::<u8>()
                .is_ok_and(|n| n <= 63 && format!("{n:>2}") == text)
        })
    };
    value.len() == 8
        && value.as_bytes()[2] == b' '
        && value.as_bytes()[5] == b' '
        && slot(0..2)
        && slot(3..5)
        && slot(6..8)
}

/// The numbers beside the colour field labelled `label` (`Color 1`): every
/// field's numbers sit on the one row, so the next field label's left edge
/// closes `label`'s span.
fn colour_numbers<'a>(nodes: &'a [accesskit::Node], label: &str) -> &'a accesskit::Node {
    const FIELDS: [&str; 4] = ["Color 1", "Color 2", "Manager ID", "Stadium ID"];
    let label_node = only(
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(label))
            .collect(),
        &format!("label {label:?}"),
    );
    let bounds = label_node.bounds().expect("the label's bounds");
    let right = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::Label
                && node
                    .value()
                    .is_some_and(|value| value != label && FIELDS.contains(&value))
        })
        .filter_map(|node| node.bounds())
        .filter(|other| (other.y0 - bounds.y0).abs() < 4.0 && other.x0 > bounds.x1)
        .map(|other| other.x0)
        .fold(f64::INFINITY, f64::min);
    only(
        right_of_label(nodes, label, Role::Label)
            .into_iter()
            .filter(|node| {
                node.value().is_some_and(rgb_numbers)
                    && node.bounds().is_some_and(|numbers| numbers.x0 < right)
            })
            .collect(),
        &format!("{label}'s numbers"),
    )
}

/// The team view's colour fields, left to right: Colour 1, then Colour 2
/// (both stand on the fields' row).
fn colour_fields(nodes: &[accesskit::Node]) -> Vec<&accesskit::Node> {
    let mut fields: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::ColorWell
                && node
                    .label()
                    .is_some_and(|label| label.starts_with("color field"))
        })
        .collect();
    fields.sort_by(|a, b| {
        a.bounds()
            .expect("bounds")
            .x0
            .partial_cmp(&b.bounds().expect("bounds").x0)
            .expect("ordered bounds")
    });
    fields
}

/// The rostered `(slot, player_id)` pairs of `team_id`, in slot order.
fn rostered(view: &SaveView, team_id: u32) -> Vec<(usize, u32)> {
    team_entry(view, team_id)
        .roster
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.player_id != 0)
        .map(|(slot, roster_slot)| (slot, roster_slot.player_id))
        .collect()
}

/// The team view's name field: the TextInput right of the topmost "Name"
/// label.
fn bar_name_field(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let label = nodes
        .iter()
        .filter(|node| node.role() == Role::Label && node.value() == Some("Name"))
        .min_by(|a, b| {
            let y = |node: &&accesskit::Node| node.bounds().map(|b| b.y0).unwrap_or(f64::MAX);
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .expect("the view's Name label");
    right_of(nodes, label, Role::TextInput)
}

/// The `TextShape` painted inside the Label node `value`'s bounds (the
/// team view's title).
fn label_shape<'a>(
    nodes: &[accesskit::Node],
    shapes: &'a [egui::epaint::ClippedShape],
    value: &str,
) -> &'a egui::epaint::TextShape {
    label_shape_in(shapes, value, label_bounds(nodes, value))
}

/// `label_shape` at `bounds` — for a value two Labels share (both colour
/// fields' ` 0  0  0`).
fn label_shape_in<'a>(
    shapes: &'a [egui::epaint::ClippedShape],
    value: &str,
    bounds: accesskit::Rect,
) -> &'a egui::epaint::TextShape {
    shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Text(shape)
                if shape.galley.job.text == value
                    && f64::from(shape.pos.x) >= bounds.x0 - 1.0
                    && f64::from(shape.pos.x) <= bounds.x1 + 1.0
                    && f64::from(shape.pos.y) >= bounds.y0 - 1.0
                    && f64::from(shape.pos.y) <= bounds.y1 + 1.0 =>
            {
                Some(shape)
            }
            _ => None,
        })
        .next()
        .unwrap_or_else(|| panic!("no painted {value:?} inside {bounds:?}"))
}

/// The Team menu button (the toolbar's, not the view's "Team" label):
/// the topmost button with the label.
fn team_menu_button(nodes: &[accesskit::Node]) -> &accesskit::Node {
    let label = menu_label("Team");
    nodes
        .iter()
        .filter(|node| node.role() == Role::Button && node.label() == Some(label.as_str()))
        .min_by(|a, b| {
            let y = |node: &&accesskit::Node| node.bounds().map(|r| r.y0).unwrap_or(f64::MAX);
            y(a).partial_cmp(&y(b)).expect("ordered bounds")
        })
        .expect("the Team menu button")
}

/// The Team menu's popup open for one frame: a click on the Team button
/// (skipped when a previous call left it open), then the frame's nodes.
fn open_team_menu(window: &mut Headless, view: &mut SaveView) -> Vec<accesskit::Node> {
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    if nodes
        .iter()
        .any(|node| node.role() == Role::Button && node.label() == Some("Set edited flag"))
    {
        return nodes;
    }
    click(window, team_menu_button(&nodes), view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    nodes
}

/// The Kit slots dialog open over `team_id`'s view: the view open, the
/// `Kit slots…` button clicked, then two frames (the modal re-centres
/// once its content's size is known, so the first frame's bounds are
/// not the steady ones). The last frame's nodes and shapes.
fn open_kit_slots(
    window: &mut Headless,
    view: &mut SaveView,
    team_id: u32,
) -> (Vec<accesskit::Node>, Vec<egui::epaint::ClippedShape>) {
    open_team_view(window, view, team_id);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    click(
        window,
        node_labeled(&nodes, Role::Button, "Kit slots\u{2026}"),
        view,
    );
    window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
    (nodes, shapes)
}

// SE-GUI-10
#[test]
fn the_team_fields_edit_and_save_and_the_colour_is_the_nearest_the_save_holds() {
    let path = fixture(PesVersion::Pes21, "team_view_edit");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    assert_eq!(
        team_entry(&view, 701).name,
        "/3/",
        "premise: team 701's name"
    );
    assert_eq!(
        team_entry(&view, 701).manager_id,
        Some(701),
        "premise: the manager ID"
    );

    // The Name field: the team bar's text input holding the team name
    // (the header's own Name field holds the player's).
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let name_field = nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some("/3/"))
        .expect("the team's Name field");
    click(&mut window, name_field, &mut view);
    type_text(&mut window, &mut view, "MY TEAM");
    assert_eq!(team_entry(&view, 701).name, "MY TEAM");
    assert!(
        team_entry(&view, 701).edit_flags.name,
        "a name edit sets the name flag"
    );

    // The Manager ID control: a typed value lands.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let manager = control_right_of(&nodes, "Manager ID");
    click(&mut window, manager, &mut view);
    window.frame(vec![egui::Event::Text("777".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(team_entry(&view, 701).manager_id, Some(777));
    // Team 777 takes 701's manager in exchange: a save with a shared one is refused.
    let mut other = team_entry(&view, 777);
    assert_eq!(other.manager_id, Some(777), "premise: 777's own manager");
    other.manager_id = Some(701);
    view.session.as_mut().unwrap().edit_team(1, other);

    // Colour 1: the picker's hex field takes #FF8000; the save keeps 6
    // bits a channel, so the stored colour is the nearest the save holds.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = colour_fields(&nodes)[0];
    click(&mut window, field, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let hex = nodes
        .iter()
        .find(|node| {
            node.role() == Role::TextInput
                && node.value().is_some_and(|value| value.starts_with('#'))
        })
        .expect("the picker's hex field");
    click(&mut window, hex, &mut view);
    type_text(&mut window, &mut view, "#FF8000");
    let color = team_entry(&view, 701)
        .colors
        .expect("PES 21 stores colours")[0];
    assert_eq!(
        (color.red, color.green, color.blue),
        (63, 32, 0),
        "#FF8000 stores as the nearest 6-bit colour"
    );
    // The numbers beside the field are the stored channels, each padded
    // to two places.
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == Role::Label && node.value() == Some("63 32  0")),
        "the team bar shows 63 32  0"
    );
    // The team's row in the list draws the stored colour, not the pick.
    let shown = egui::Color32::from_rgb(
        pes_savefile::model::channel_to_show(63),
        pes_savefile::model::channel_to_show(32),
        pes_savefile::model::channel_to_show(0),
    );
    assert_ne!(
        shown,
        egui::Color32::from_rgb(0xFF, 0x80, 0x00),
        "premise: the stored colour is not the pick"
    );
    // Colour 1's swatch is the row's first of two, left to right.
    let row = team_row(&nodes, &view, 701)
        .bounds()
        .expect("the row's bounds");
    let mut swatches: Vec<&egui::epaint::RectShape> = shapes
        .iter()
        .filter_map(|clipped| match &clipped.shape {
            egui::Shape::Rect(rect)
                if rect.rect.size() == egui::vec2(10.0, 10.0)
                    && (row.y0..=row.y1).contains(&f64::from(rect.rect.center().y))
                    && (row.x0..=row.x1).contains(&f64::from(rect.rect.center().x)) =>
            {
                Some(rect)
            }
            _ => None,
        })
        .collect();
    swatches.sort_by(|a, b| a.rect.min.x.total_cmp(&b.rect.min.x));
    let fills: Vec<egui::Color32> = swatches.iter().map(|rect| rect.fill).collect();
    let second = team_entry(&view, 701).colors.expect("colours")[1];
    let second = egui::Color32::from_rgb(
        pes_savefile::model::channel_to_show(second.red),
        pes_savefile::model::channel_to_show(second.green),
        pes_savefile::model::channel_to_show(second.blue),
    );
    assert_ne!(second, shown, "premise: Colour 2 is another colour");
    assert_eq!(
        fills,
        [shown, second],
        "team 701's row draws Colour 1, then Colour 2"
    );

    // Save; the reopened file holds the three values.
    window.frame(vec![key(egui::Key::S, egui::Modifiers::CTRL, true)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let reopened = EditFile::load(&path).unwrap();
    let team = reopened.team(701).expect("team 701");
    assert_eq!(team.name, "MY TEAM");
    assert_eq!(team.manager_id, Some(777));
    let color = team.colors.expect("colours")[0];
    assert_eq!((color.red, color.green, color.blue), (63, 32, 0));
}

// The picker's R, G and B fields read and take the stored channels, 0 to
// 63, as the game's Create Colour editor shows them: a number read off
// the game is typed as it reads. The picker's hex field stays 8-bit.
// SE-GUI-10
#[test]
fn the_pickers_rgb_fields_read_and_take_the_stored_channels() {
    let path = fixture(PesVersion::Pes21, "picker_stored_channels");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let mut team = team_entry(&view, 701);
    // Red 32 and up: a top of 64 reads below 32 as a top of 63 does, and
    // parts from it from 32 on (32 reads 33 there); blue's 30 reads 29 on
    // a top of 62.
    team.colors.as_mut().expect("PES 21 stores colours")[0] = pes_savefile::model::TeamColor {
        red: 32,
        green: 20,
        blue: 30,
    };
    view.session.as_mut().unwrap().edit_team(1, team);
    let before = [32, 20, 30];
    assert_eq!(
        team_entry(&view, 701).colors.map(|colors| [
            colors[0].red,
            colors[0].green,
            colors[0].blue
        ]),
        Some(before),
        "premise: Colour 1 is the stored (32, 20, 30)"
    );

    // Colour 1's popup open: its R, G and B fields read the stored channels.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = colour_fields(&nodes)[0];
    click(&mut window, field, &mut view);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let spin = |label: &str| {
        nodes
            .iter()
            .find(|node| node.role() == Role::SpinButton && node.label() == Some(label))
            .unwrap_or_else(|| panic!("the picker's {label} field"))
    };
    for (label, expected) in [("R", "R 32"), ("G", "G 20"), ("B", "B 30")] {
        assert_eq!(
            spin(label).value(),
            Some(expected),
            "the {label} field reads the stored channel"
        );
    }

    // Click R, type 33, Enter: the stored red is 33, green and blue
    // unchanged.
    let red = spin("R");
    click(&mut window, red, &mut view);
    type_text(&mut window, &mut view, "33");
    let color = team_entry(&view, 701).colors.expect("colours")[0];
    assert_eq!(
        (color.red, color.green, color.blue),
        (33, before[1], before[2]),
        "33 stored, the other channels unchanged"
    );
}

// While a colour is dragged in the picker, the numbers beside it are the
// colour under the pointer, as its swatch is; the save takes it at the
// release.
// SE-GUI-10
#[test]
fn the_numbers_beside_a_colour_follow_a_drag_in_the_picker() {
    let path = fixture(PesVersion::Pes21, "team_colour_drag");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let nodes = draw(&mut window, &mut view);
    click(&mut window, colour_fields(&nodes)[0], &mut view);
    let nodes = draw(&mut window, &mut view);
    let before = colour_numbers(&nodes, "Color 1").value().map(str::to_owned);
    let stored = team_entry(&view, 701).colors;
    let square = node_labeled(&nodes, Role::Slider, "saturation and value")
        .bounds()
        .expect("the square's bounds");
    // The square's top right corner: the full colour.
    let press = centre(node_labeled(&nodes, Role::Slider, "saturation and value"));
    let held = egui::pos2(square.x1 as f32 - 1.0, square.y0 as f32 + 1.0);
    window.frame(pointer_at(press, true), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(vec![egui::Event::PointerMoved(held)], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let nodes = draw(&mut window, &mut view);
    assert_eq!(
        team_entry(&view, 701).colors,
        stored,
        "premise: nothing is stored before the release"
    );
    let dragged = colour_numbers(&nodes, "Color 1").value().map(str::to_owned);
    assert_ne!(dragged, before, "the numbers follow the drag");

    window.frame(pointer_at(held, false), |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    let color = team_entry(&view, 701).colors.expect("colours")[0];
    assert_eq!(
        dragged.as_deref(),
        Some(format!("{:>2} {:>2} {:>2}", color.red, color.green, color.blue).as_str()),
        "they were the colour the release stored"
    );
}

// A team's name shows its colour codes as typed text, `\x11` and the
// digits, as a player's does, so a member can read and edit them; the
// save holds the code's own byte.
// SE-GUI-10
#[test]
fn a_team_names_colour_code_reads_and_edits_as_typed_text() {
    let path = crate::test_support::scratch("team_name_code").join("EDIT00000000");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.team_mut(701).unwrap().name = "\u{11}cb7bec5ff/3/".to_owned();
    file.save(&path).unwrap();
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let nodes = draw(&mut window, &mut view);
    let field = bar_name_field(&nodes);
    assert_eq!(
        field.value(),
        Some("\\x11cb7bec5ff/3/"),
        "the code shows as typed text"
    );
    click(&mut window, field, &mut view);
    // The field filled to its last byte. The byte 0x11 that starts each
    // code is four characters in the box, so the text there is longer than
    // the limit.
    let limit = schema_for(PesVersion::Pes21)
        .team
        .texts
        .iter()
        .find(|spec| spec.text == TeamText::Name)
        .expect("every version stores the team name")
        .len;
    let rest = "A".repeat(usize::try_from(limit).unwrap() - "\u{11}cb7bec5ff/3/\u{11}d".len());
    window.frame(
        vec![
            key(egui::Key::End, egui::Modifiers::NONE, true),
            egui::Event::Text(format!("\\x11d{rest}")),
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        team_entry(&view, 701).name,
        format!("\u{11}cb7bec5ff/3/\u{11}d{rest}"),
        "both codes are stored with their own byte"
    );
}

// The kit slots' grid spaces its rows by the gap between their boxes, as
// the draft's does: each slot's two number boxes stand 6 under the slot
// above's, 24 apart top to top.
#[test]
fn the_kit_slot_rows_stand_24_apart() {
    let path = fixture(PesVersion::Pes17, "team_kit_slot_gaps");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let (nodes, _) = open_kit_slots(&mut window, &mut view, 701);
    let tops = |slot: &str| -> Vec<f64> {
        let boxes = right_of_label(&nodes, slot, Role::SpinButton);
        assert_eq!(boxes.len(), 2, "{slot}: Number and Bound team ID");
        boxes
            .iter()
            .map(|node| node.bounds().expect("a box's bounds").y0)
            .collect()
    };
    for (upper, lower) in [("Slot 1", "Slot 2"), ("Slot 2", "Slot 3")] {
        for (above, below) in tops(upper).into_iter().zip(tops(lower)) {
            assert!(
                (below - above - 24.0).abs() <= 0.5,
                "{lower}'s boxes stand {} under {upper}'s, not 24",
                below - above
            );
        }
    }
}

// Every box of the Kit slots dialog is one width, Number and Bound team ID
// alike, wide enough for six digits: a six-digit bound id shows whole in
// a box as wide as a three-digit one's, so the rows line up.
#[test]
fn every_kit_slots_box_is_one_width_that_shows_six_digits() {
    let path = fixture(PesVersion::Pes17, "kit_slot_box_width");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    let slots = file
        .team_mut(701)
        .unwrap()
        .kit_slots
        .as_mut()
        .expect("PES 17 kit slots");
    // PES 17's largest bound id (its 24-bit binding over 64), and a
    // three-digit one under it.
    slots[0].binding = 262143 * 64;
    slots[1].binding = 701 * 64;
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    let (nodes, shapes) = open_kit_slots(&mut window, &mut view, 701);
    // A slot's boxes share its label's centre line, as a grid row centres
    // its cells: the team view's own boxes behind the dialog do not.
    let centre_y = |bounds: accesskit::Rect| (bounds.y0 + bounds.y1) / 2.0;
    let mut boxes: Vec<accesskit::Rect> = (1..=10)
        .flat_map(|slot| {
            let row = centre_y(label_bounds(&nodes, &format!("Slot {slot}")));
            right_of_label(&nodes, &format!("Slot {slot}"), Role::SpinButton)
                .into_iter()
                .map(|node| node.bounds().expect("a box's bounds"))
                .filter(move |bounds| (centre_y(*bounds) - row).abs() <= 1.0)
        })
        .collect();
    // A control on the view behind can share a slot row's centre: the
    // dialog's two box columns share one left edge each, so only the
    // groups standing on a shared left edge are the dialog's.
    let mut columns: Vec<Vec<accesskit::Rect>> = Vec::new();
    for bounds in boxes.drain(..) {
        match columns
            .iter_mut()
            .find(|group: &&mut Vec<accesskit::Rect>| (group[0].x0 - bounds.x0).abs() <= 0.5)
        {
            Some(group) => group.push(bounds),
            None => columns.push(vec![bounds]),
        }
    }
    let boxes: Vec<accesskit::Rect> = columns
        .into_iter()
        .filter(|group| group.len() >= 2)
        .flatten()
        .collect();
    assert_eq!(boxes.len(), 20, "a Number and a Bound team ID a slot");
    let widths: Vec<f64> = boxes.iter().map(accesskit::Rect::width).collect();
    assert!(
        widths.iter().all(|width| (width - widths[0]).abs() <= 0.01),
        "every box one width: {widths:?}"
    );
    // Any six digits fit, not only these: each digit's run of six in the
    // boxes' font, and a box's padding either side.
    let style = window.ctx.global_style();
    let font = style.drag_value_text_style.resolve(&style);
    let widest = window.ctx.fonts_mut(|fonts| {
        (0..=9)
            .map(|digit| {
                fonts
                    .layout_no_wrap(
                        digit.to_string().repeat(6),
                        font.clone(),
                        egui::Color32::WHITE,
                    )
                    .size()
                    .x
            })
            .fold(0.0_f32, f32::max)
    });
    let needed = f64::from(widest + 2.0 * style.spacing.button_padding.x);
    assert!(
        widths[0] >= needed - 0.01,
        "a box {} wide, six digits need {needed}",
        widths[0]
    );
    let six = right_of_label(&nodes, "Slot 1", Role::SpinButton)[1];
    assert_eq!(six.value(), Some("262143"), "premise: slot 1's six digits");
    let bounds = six.bounds().expect("bounds");
    let ink = ink(text_shape(&shapes, "262143"));
    assert!(
        f64::from(ink.min.x) >= bounds.x0 && f64::from(ink.max.x) <= bounds.x1,
        "the six digits inside their box ({ink:?} in {bounds:?})"
    );
}

#[test]
fn the_bound_team_id_shows_binding_over_64_and_an_edit_keeps_the_low_bits() {
    let path = fixture(PesVersion::Pes17, "team_kit_slots");
    // Give slot 2 a binding with low bits set: the edit must keep them.
    // Slot 1's differs in both parts, so an edit written to the first
    // slot, or one keeping the first slot's low bits, shows. The strip
    // flag clear, so a kit-slot edit's setting it shows.
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes17)).unwrap();
    let slots = file
        .team_mut(701)
        .unwrap()
        .kit_slots
        .as_mut()
        .expect("PES 17 kit slots");
    slots[0].binding = 702 * 64 + 2;
    slots[1].binding = 701 * 64 + 5;
    let binding = slots[1].binding;
    file.team_mut(701).unwrap().edit_flags.strip = Some(false);
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    // The Kit slots… button opens the dialog over the view; a second frame
    // before reading nodes: the modal re-centres once its content's size
    // is known, so the first frame's bounds are not the steady ones.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Kit slots\u{2026}"),
        &mut view,
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        label_value(&nodes, "Kit slot assignments"),
        "the dialog's title"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // Slot 2's row: the weak "Slot 2" label's row holds Number and Bound
    // team ID, in x order.
    let slot_label = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some("Slot 2"))
        .expect("the Slot 2 row");
    let row_y = slot_label.bounds().expect("bounds").y0;
    let mut controls: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| {
            node.role() == Role::SpinButton
                && node.bounds().is_some_and(|b| (b.y0 - row_y).abs() < 4.0)
        })
        .collect();
    controls.sort_by(|a, b| {
        a.bounds()
            .expect("bounds")
            .x0
            .partial_cmp(&b.bounds().expect("bounds").x0)
            .expect("ordered bounds")
    });
    assert_eq!(controls.len(), 2, "Number and Bound team ID on the row");
    let bound = controls[1];
    assert_eq!(
        bound.value(),
        Some((binding / 64).to_string()).as_deref(),
        "Bound team ID shows binding / 64"
    );

    // A Number edit sets the team's strip flag, as the stadium edit sets
    // its own (PES 17 is the version with kit slots, so the flag is Some).
    click(&mut window, controls[0], &mut view);
    window.frame(vec![egui::Event::Text("9".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        team_entry(&view, 701).kit_slots.expect("kit slots")[1].number,
        9
    );
    assert_eq!(
        team_entry(&view, 701).edit_flags.strip,
        Some(true),
        "a kit-slot edit sets the strip flag"
    );
    // The one undo restores the edit whole, the flag back to clear. The
    // open dialog holds Ctrl+Z, so the undo is the session's own.
    assert!(view.session.as_mut().unwrap().undo(), "an entry to undo");
    assert_eq!(
        team_entry(&view, 701).edit_flags.strip,
        Some(false),
        "the undo restores the flag too"
    );

    // An edit writes `id * 64 + binding % 64`: the low 5 stays.
    click(&mut window, bound, &mut view);
    window.frame(vec![egui::Event::Text("702".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let slots = team_entry(&view, 701).kit_slots.expect("kit slots");
    assert_eq!(
        slots[1].binding,
        702 * 64 + binding % 64,
        "the low bits are kept as stored"
    );
    assert_eq!(slots[0].binding, 702 * 64 + 2, "slot 1 untouched");
    assert_eq!(
        team_entry(&view, 701).edit_flags.strip,
        Some(true),
        "the bound edit sets the strip flag too"
    );

    // The shown id's top is the binding field's own top / 64 (PES 17's
    // binding is 24 bits, so 262143): typing 262144 stops there.
    click(&mut window, bound, &mut view);
    window.frame(vec![egui::Event::Text("262144".to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let slots = team_entry(&view, 701).kit_slots.expect("kit slots");
    assert_eq!(
        slots[1].binding,
        262143 * 64 + binding % 64,
        "past the top the id is 262143, the low bits still kept"
    );
}

// The short name's box takes three characters, so a fourth never lands:
// the game shows a three-letter abbreviation.
#[test]
fn the_short_name_box_takes_three_characters() {
    let path = fixture(PesVersion::Pes21, "short_box_three");
    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(
        team_entry(&view, 701).short_name,
        "3",
        "premise: team 701's short name"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some("3"))
        .expect("the Short field");
    click(&mut window, field, &mut view);
    // Clearing the field and typing four letters leaves three in the box:
    // the field's own limit, not the store's refusal.
    let (_, nodes, _) = window.frame(
        vec![
            key(egui::Key::End, egui::Modifiers::NONE, true),
            key(egui::Key::Backspace, egui::Modifiers::NONE, true),
            egui::Event::Text("abcd".to_owned()),
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    let field = nodes
        .iter()
        .find(|node| {
            node.role() == Role::TextInput && node.value().is_some_and(|v| v.contains("abc"))
        })
        .expect("the Short field after typing");
    assert_eq!(field.value(), Some("abc"), "the fourth letter never lands");
    assert_eq!(team_entry(&view, 701).short_name, "ABC");
}

// A stored short name longer than three characters (a hand-edited save)
// shows whole and is kept until edited.
#[test]
fn a_stored_short_name_past_three_shows_whole_until_edited() {
    let path = fixture(PesVersion::Pes21, "short_stored_long");
    let mut file = EditFile::from_bytes(&fixture_save(PesVersion::Pes21)).unwrap();
    file.team_mut(701).unwrap().short_name = "ABCD".to_owned();
    file.save(&path).unwrap();

    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(
        team_entry(&view, 701).short_name,
        "ABCD",
        "premise: the stored short name"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some("ABCD"))
        .expect("the Short field shows the stored name whole");
    click(&mut window, field, &mut view);
    // A keystroke at the cap lands nothing: the stored name is kept.
    let (_, nodes, _) = window.frame(
        vec![
            key(egui::Key::End, egui::Modifiers::NONE, true),
            egui::Event::Text("x".to_owned()),
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert!(
        nodes
            .iter()
            .any(|node| node.role() == Role::TextInput && node.value() == Some("ABCD")),
        "the field still shows the stored name"
    );
    assert_eq!(team_entry(&view, 701).short_name, "ABCD");
    // Deleting edits it as usual: the field takes the three letters.
    window.frame(
        vec![key(egui::Key::Backspace, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(team_entry(&view, 701).short_name, "ABC");
}

// The same refusal as the name field's, on the short name's own rule:
// `€` is a char the single-byte field never stores, so the keystroke
// changes nothing and no undo entry lands.
#[test]
fn a_char_the_short_name_field_cannot_store_is_not_taken() {
    let path = fixture(PesVersion::Pes21, "short_name_refused_char");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    assert_eq!(
        team_entry(&view, 701).short_name,
        "3",
        "premise: team 701's short name"
    );

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some("3"))
        .expect("the Short name field");
    click(&mut window, field, &mut view);
    type_text(&mut window, &mut view, "€");

    let session = view.session.as_ref().unwrap();
    assert!(!session.can_undo(), "the refused keystroke pushed no edit");
    assert_eq!(
        team_entry(&view, 701).short_name,
        "3",
        "the stored short name stands"
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let field = right_of_label(&nodes, "Short name", Role::TextInput)
        .first()
        .copied()
        .expect("the Short name field");
    assert_eq!(field.value(), Some("3"), "the field shows the stored name");
}

// `TEAM_ROW`'s claims: each unit's drawn span — measured on the one
// row the default pane gives — is covered by its claim, so no unit draws
// past the row's right edge (a stale claim under-measures and a widget
// that grew shows here).
#[test]
fn the_header_units_draw_inside_their_claims() {
    let path = fixture(PesVersion::Pes21, "team_header_claims");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, DEFAULT_PANE.y);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    let label_node = |value: &str| {
        nodes
            .iter()
            .filter(|node| node.role() == Role::Label && node.value() == Some(value))
            .min_by(|a, b| {
                let y = |node: &&accesskit::Node| node.bounds().expect("bounds").y0;
                y(a).partial_cmp(&y(b)).expect("ordered bounds")
            })
            .unwrap_or_else(|| panic!("no {value:?}"))
    };
    let right_x = |node: &accesskit::Node| node.bounds().expect("bounds").x1;
    let span = |value: &str, right: f64| right - label_node(value).bounds().expect("bounds").x0;
    let spans = [
        span("Name", right_x(bar_name_field(&nodes))),
        span(
            "Short name",
            right_x(
                right_of_label(&nodes, "Short name", Role::TextInput)
                    .first()
                    .copied()
                    .expect("the Short name field"),
            ),
        ),
        span("Color 1", right_x(colour_numbers(&nodes, "Color 1"))),
        span("Color 2", right_x(colour_numbers(&nodes, "Color 2"))),
        span(
            "Manager ID",
            right_x(
                right_of_label(&nodes, "Manager ID", Role::SpinButton)
                    .first()
                    .copied()
                    .expect("the manager control"),
            ),
        ),
        span(
            "Stadium ID",
            right_x(
                right_of_label(&nodes, "Stadium ID", Role::SpinButton)
                    .first()
                    .copied()
                    .expect("the stadium control"),
            ),
        ),
        {
            let b = node_labeled(&nodes, Role::Button, "Kit slots\u{2026}")
                .bounds()
                .expect("button bounds");
            b.x1 - b.x0
        },
    ];
    for ((unit, claim), &span) in crate::view::team::TEAM_ROW.iter().zip(spans.iter()) {
        assert!(
            span <= f64::from(*claim) && f64::from(*claim) <= span + 1.5,
            "{unit:?}: claim {claim} vs drawn {span}"
        );
    }
}

// `names_row`'s `changed() && team_text_fits` guard is what keeps drawing
// from being an edit: frames of the view with no input leave the flag and
// the session as they were.
#[test]
fn drawing_the_team_view_edits_nothing() {
    let path = fixture(PesVersion::Pes21, "team_view_no_input");
    let mut view = SaveView::new();
    view.open(&path);
    assert!(
        !team_entry(&view, 701).edit_flags.name,
        "premise: the name flag is clear"
    );
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    for _ in 0..3 {
        window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    }
    let session = view.session.as_ref().unwrap();
    assert!(!session.is_dirty(), "three frames left the session clean");
    assert!(!session.can_undo(), "and pushed no undo entry");
    assert!(
        !team_entry(&view, 701).edit_flags.name,
        "the name flag stayed clear"
    );
}

// The same guard's other arm: a keystroke `team_text_fits` refuses is not
// taken — the field shows the stored text again next frame (the info
// strip's Name field's rule).
#[test]
fn a_team_name_keystroke_past_the_fields_limit_is_not_taken() {
    let path = fixture(PesVersion::Pes21, "team_name_overlong");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    // The version's own field length in bytes, read from the schema —
    // never a typed constant.
    let limit = usize::try_from(
        schema_for(PesVersion::Pes21)
            .team
            .texts
            .iter()
            .find(|spec| spec.text == TeamText::Name)
            .expect("every version stores the team name")
            .len,
    )
    .expect("a text field's length fits usize");
    let full = "A".repeat(limit);

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let name_field = nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some("/3/"))
        .expect("the team's Name field");
    click(&mut window, name_field, &mut view);
    type_text(&mut window, &mut view, &full);
    assert_eq!(
        team_entry(&view, 701).name,
        full,
        "a name at the limit lands"
    );

    // One more letter past it: refused, the stored name stands.
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let name_field = nodes
        .iter()
        .find(|node| node.role() == Role::TextInput && node.value() == Some(full.as_str()))
        .expect("the team's Name field");
    click(&mut window, name_field, &mut view);
    window.frame(
        vec![
            key(egui::Key::End, egui::Modifiers::NONE, true),
            egui::Event::Text("B".to_owned()),
        ],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );
    assert_eq!(
        team_entry(&view, 701).name,
        full,
        "the past-limit keystroke is not taken"
    );
}

// On the team view, fields the version does not store draw disabled in
// the same place with the gate tooltip naming the first version that has
// them.
#[test]
fn on_pes16_the_colours_manager_id_and_kit_slots_draw_disabled_with_their_versions() {
    let path = fixture(PesVersion::Pes16, "team_view_gated");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The two colour fields, disabled with "PES 17+": no edge either, as
    // a disabled control draws none.
    let colours = colour_fields(&nodes);
    assert_eq!(colours.len(), 2, "two colour fields");
    for field in &colours {
        assert!(field.is_disabled(), "the colour field is disabled");
        assert!(
            strokes_over(&shapes, field.bounds().expect("bounds")).is_empty(),
            "a disabled colour field draws no edge"
        );
        assert_eq!(
            tooltip_after_hover(&mut window, &mut view, centre(field)),
            Some("PES 17+".to_string()),
            "the colour field's tooltip"
        );
    }
    // The Manager ID, its disabled stand-in with "PES 17+".
    let dash = disabled_dash(&nodes, "Manager ID");
    assert_eq!(
        tooltip_after_hover(&mut window, &mut view, centre(dash)),
        Some("PES 17+".to_string()),
        "the Manager ID's tooltip"
    );
    // The labels dim with their controls and answer the same hover.
    let visuals = window.ctx.style_of(window.ctx.theme()).visuals.clone();
    let text_color = visuals.text_color();
    let dimmed = dimmed_text_color(&visuals);
    assert_ne!(
        dimmed, text_color,
        "premise: the disabled grey is not the normal text colour"
    );
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for label in ["Color 1", "Color 2", "Manager ID"] {
        assert_eq!(
            painted_label_color(&nodes, &shapes, label),
            dimmed,
            "{label}'s label dimmed with its control"
        );
        let node = nodes
            .iter()
            .find(|node| node.role() == Role::Label && node.value() == Some(label))
            .expect("the gated label");
        assert_eq!(
            tooltip_after_hover(&mut window, &mut view, centre(node)),
            Some("PES 17+".to_string()),
            "{label}'s label answers a hover with the same version"
        );
    }
    // The numbers beside a gated colour field are dimmed with it and
    // answer the same hover.
    let texts: Vec<accesskit::Rect> = nodes
        .iter()
        .filter(|node| node.role() == Role::Label && node.value() == Some(" 0  0  0"))
        .filter_map(accesskit::Node::bounds)
        .collect();
    assert_eq!(texts.len(), 2, "the two colour fields' numbers");
    for bounds in texts {
        assert_eq!(
            painted_text_color(&shapes, " 0  0  0", bounds),
            dimmed,
            "the gated colour's numbers dimmed with its field"
        );
    }
    let text = nodes
        .iter()
        .find(|node| node.role() == Role::Label && node.value() == Some(" 0  0  0"))
        .expect("a gated colour's numbers");
    assert_eq!(
        tooltip_after_hover(&mut window, &mut view, centre(text)),
        Some("PES 17+".to_string()),
        "the numbers answer a hover with the same version"
    );
    // The Stadium ID, which every version stores: a live number showing
    // the team's own.
    let stadium = team_entry(&view, 701)
        .stadium_id
        .expect("PES 16 stores the stadium ID");
    let control = right_of_label(&nodes, "Stadium ID", Role::SpinButton)
        .first()
        .copied()
        .expect("the Stadium ID control");
    assert!(!control.is_disabled(), "the Stadium ID is live");
    assert_eq!(control.value(), Some(stadium.to_string().as_str()));
    // The kit slots' no-records line names PES 17, inside the dialog.
    click(
        &mut window,
        node_labeled(&nodes, Role::Button, "Kit slots\u{2026}"),
        &mut view,
    );
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    assert!(
        label_value(&nodes, "(this version does not store kit slots)"),
        "the no-records line"
    );

    // On a version that stores them, the same labels paint the normal colour.
    let path = fixture(PesVersion::Pes21, "team_view_gated_21");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    for label in ["Color 1", "Color 2", "Manager ID"] {
        assert_eq!(
            painted_label_color(&nodes, &shapes, label),
            text_color,
            "{label} stored on PES 21 paints the normal text colour"
        );
    }
}

// On the light theme the Manager ID's `-` stand-in reads as the disabled
// number box a stored ID's field draws, as a gated stat's does on the
// Stats screen: the box's fill, and no border.
#[test]
fn the_manager_ids_gated_dash_fills_as_a_disabled_number_box_on_the_light_theme() {
    let path = fixture(PesVersion::Pes16, "team_gated_dash_light");
    let mut view = SaveView::new();
    view.open(&path);
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    window.ctx.set_theme(egui::Theme::Light);
    open_team_view(&mut window, &mut view, 701);
    let (_, nodes, shapes) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let dash = disabled_dash(&nodes, "Manager ID")
        .bounds()
        .expect("bounds");
    assert_eq!(
        fill_at(&shapes, dash),
        Some(disabled_number_box_fill(&mut window)),
        "the Manager ID's stand-in fills as a disabled number box"
    );
    assert!(
        strokes_over(&shapes, dash).is_empty(),
        "the stand-in draws no border"
    );
}

#[test]
fn the_short_name_upper_cases_caps_at_three_and_sets_the_flags() {
    for (version, test) in [
        (PesVersion::Pes15, "short_name_15"),
        (PesVersion::Pes21, "short_name_21"),
    ] {
        let path = fixture(version, test);
        let mut view = SaveView::new();
        view.open(&path);
        assert_eq!(
            team_entry(&view, 701).short_name,
            "3",
            "premise: team 701's short name"
        );
        let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
        open_team_view(&mut window, &mut view, 701);
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let field = nodes
            .iter()
            .find(|node| node.role() == Role::TextInput && node.value() == Some("3"))
            .expect("the Short name field");
        click(&mut window, field, &mut view);
        type_text(&mut window, &mut view, "abc");
        let team = team_entry(&view, 701);
        assert_eq!(team.short_name, "ABC", "upper-cased as typed");
        assert!(team.edit_flags.name, "the name flag is set");

        // A fourth letter is not taken: the field shows the stored text again.
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
        let field = nodes
            .iter()
            .find(|node| node.role() == Role::TextInput && node.value() == Some("ABC"))
            .expect("the Short name field");
        click(&mut window, field, &mut view);
        type_text(&mut window, &mut view, "abcd");
        assert_eq!(team_entry(&view, 701).short_name, "ABC");
        assert_eq!(
            team_entry(&view, 701).edit_flags.short_name,
            (version == PesVersion::Pes15).then_some(true),
            "the short-name flag on {version}"
        );
    }
}

// A stadium ID edit sets the version's stadium flag (PES 20/21 store
// it), the way a name edit sets the name flag. A wheel notch over the box
// edits it as typing does.
#[test]
fn a_stadium_id_edit_sets_the_stadium_flag() {
    let path = fixture(PesVersion::Pes21, "stadium_id_flag");
    let mut view = SaveView::new();
    view.open(&path);
    assert_eq!(
        team_entry(&view, 701).edit_flags.stadium,
        Some(false),
        "premise: the stadium flag starts clear"
    );
    let stored = team_entry(&view, 701)
        .stadium_id
        .expect("PES 21 stores the stadium ID");
    let typed = if stored == 9 { "8" } else { "9" };
    let mut window = Headless::sized(DEFAULT_PANE.x, 700.0);
    open_team_view(&mut window, &mut view, 701);

    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));
    let control = right_of_label(&nodes, "Stadium ID", Role::SpinButton)
        .first()
        .copied()
        .expect("the Stadium ID control");
    click(&mut window, control, &mut view);
    window.frame(vec![egui::Event::Text(typed.to_owned())], |ui| {
        show(ui, &mut view, &|| Vec::new())
    });
    window.frame(
        vec![key(egui::Key::Enter, egui::Modifiers::NONE, true)],
        |ui| show(ui, &mut view, &|| Vec::new()),
    );

    let team = team_entry(&view, 701);
    assert_eq!(
        team.stadium_id,
        Some(typed.parse().expect("a digit")),
        "the typed id stores"
    );
    assert_eq!(
        team.edit_flags.stadium,
        Some(true),
        "the edit sets the stadium flag"
    );

    notch(&mut window, &mut view, centre(control), true);
    assert_eq!(
        team_entry(&view, 701).stadium_id.map(|id| id.to_string()),
        Some((typed.parse::<u16>().expect("a digit") + 1).to_string()),
        "a notch up over the box"
    );
}

// The team view's fields:
// the team's name as the title, its name, short name and colours, the
// manager and stadium IDs, the `Kit slots…` button, then the Tactics.
// SE-GUI-10
#[test]
fn the_team_view_draws_its_fields_and_edits_them_undoable() {
    let (mut view, mut window) = open_734_with("team_view_fields", &[], 0);
    open_team_view(&mut window, &mut view, 734);
    let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, &mut view, &|| Vec::new()));

    // The title, the fields, the ids and the button; the kit slot rows are
    // behind the dialog, not in the view.
    assert!(
        label_value(&nodes, "734 /lit/"),
        "the title is the team's id and name"
    );
    assert_eq!(
        bar_name_field(&nodes).value(),
        Some("/lit/"),
        "the name field"
    );
    control_right_of(&nodes, "Manager ID");
    control_right_of(&nodes, "Stadium ID");
    node_labeled(&nodes, Role::Button, "Kit slots\u{2026}");
    assert!(
        !label_value(&nodes, "Slot 1"),
        "the kit slot rows stay behind the dialog"
    );
    // Both Tactics bars carry a Copy/swap menu, so the check is that one
    // draws, not which.
    let copy_swap = menu_label("Copy/swap");
    assert!(
        nodes.iter().any(|node| {
            node.role() == Role::Button && node.label() == Some(copy_swap.as_str())
        }),
        "a Copy/swap menu"
    );

    // A short-name edit lands in the team's entry as one undoable edit.
    let before = team_entry(&view, 734).short_name;
    assert_ne!(before, "LTZ", "premise: a real change");
    let short = right_of_label(&nodes, "Short name", Role::TextInput)
        .first()
        .copied()
        .expect("the view's Short name field");
    click(&mut window, short, &mut view);
    type_text(&mut window, &mut view, "ltz");
    assert_eq!(
        team_entry(&view, 734).short_name,
        "LTZ",
        "upper-cased as typed"
    );
    assert_eq!(undo_entries(&mut window, &mut view), 1, "one undoable edit");
}

mod boglo;
mod kit_slots;
mod layout;
mod menu;
