//! Texts too long for their place: an export's name in its label, a message before the last
//! column.

use super::*;

#[test]
fn a_long_name_is_painted_inside_its_label_and_read_whole() {
    let name = "Spring 2026 Invitational Cup Midcup Exports";
    let row = Row {
        label: Cell::new(name, CellState::FullOk),
        ..team_row()
    };
    let drawn = draw(&COLUMNS, &[row], false);
    let (label, id) = (drawn.one(name), drawn.one("702"));
    assert_eq!(label.width(), LABEL_WIDTH);
    let halves: Vec<(Rect, Rect)> = drawn
        .shapes
        .iter()
        .zip(&drawn.clips)
        .filter_map(|(shape, clip)| match shape {
            egui::Shape::Text(text)
                if text.galley.text().len() > 10 && name.contains(text.galley.text()) =>
            {
                Some((text.galley.rect.translate(text.pos.to_vec2()), *clip))
            }
            _ => None,
        })
        .collect();
    assert_eq!(halves.len(), 2, "its two halves");
    for (text, clip) in halves {
        assert!(text.right() > id.left(), "premise: too wide, {text:?}");
        assert!(clip.right() <= id.left(), "{clip:?} short of {id:?}");
    }
}

#[test]
fn a_message_and_its_button_end_before_the_last_column_and_a_cut_one_is_whole_on_hover() {
    let long = ["The folder exports/co Midcup Map holds no players"; 5].join(", ");
    assert!(long.len() > 200, "premise");
    let short = "Old export format".to_owned();
    // The grid stands beside a sidebar, so its columns don't start at the window's left.
    let sidebar = 100.0;
    // The first cell a row without a second vertical line would hold.
    let end = sidebar + Layout::new(&COLUMNS).rules[1];
    for (text, buttons, cut) in [
        (&long, vec![], true),
        (&long, vec![plain_button("Upgrade")], true),
        (&short, vec![], false),
        (&short, vec![plain_button("Upgrade")], false),
    ] {
        let case = format!("{} characters, {} buttons", text.len(), buttons.len());
        let has_button = !buttons.is_empty();
        let row = Row {
            body: RowBody::Messages(vec![RowMessage {
                text: text.clone(),
                tone: Tone::Error,
                buttons,
            }]),
            actions: vec![plain_button("Disable")],
            ..team_row()
        };
        let rows = [row];
        let mut window = Headless::new();
        window
            .ctx
            .all_styles_mut(|style| style.interaction.tooltip_delay = 0.0);
        let mut frame = |events| {
            window.frame(events, |ui| {
                let mut pane = ui.max_rect();
                pane.min.x += sidebar;
                let pane = egui::UiBuilder::new().max_rect(pane);
                ui.scope_builder(pane, |ui| plain(ui, &COLUMNS, &rows, false))
                    .inner
            })
        };
        let drawn = frame(Vec::new());
        // Its node reads it whole, and stands where it is painted.
        let node = drawn.one(text);
        let painted = text_shape(&drawn, text);
        assert_eq!(painted.galley.elided, cut, "{case}");
        let right = painted.pos.x + painted.galley.rect.right();
        assert_eq!(node.right(), right, "{case}");
        let right = if has_button {
            let button = drawn.one("Upgrade");
            assert!(
                (button.left() - node.right() - MESSAGE_GAP).abs() <= 0.5,
                "{case}: {button:?} after {node:?}"
            );
            button.right()
        } else {
            node.right()
        };
        assert!(end < drawn.one("Disable").left(), "premise");
        assert!(right <= end + 0.5, "{case}: ends at {right}, not {end}");
        if cut {
            assert!(
                end - right < 15.0,
                "{case}: uses its room, {right} of {end}"
            );
        }

        frame(vec![egui::Event::PointerMoved(
            node.left_center() + vec2(10.0, 0.0),
        )]);
        let shown = (0..5).any(|_| frame(Vec::new()).all(text).len() == 2);
        assert_eq!(shown, cut, "{case}: the tooltip");
    }
}
