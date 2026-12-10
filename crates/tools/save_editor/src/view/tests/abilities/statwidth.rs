use super::*;
use pes_savefile::interchange::team_toml::labels::{ABILITY_STATS, stat_name};

/// Player 701's slot 0's Stats screen on `version`'s fixture, the badge's
/// run landed and the columns' widths settled.
fn stats_view(test: &str, version: PesVersion) -> (SaveView, Headless) {
    positions_view_on(test, version, DEFAULT_PANE.x)
}

/// The Ability stats number boxes' left edge on `version`'s save: the
/// first stat's box, every box sharing the grid's column.
fn stats_box_left(nodes: &[accesskit::Node], version: PesVersion) -> (f64, f64) {
    let first = stat_name(version, ABILITY_STATS[0]);
    let label = label_bounds(nodes, &first);
    let field = right_of_label(nodes, &first, Role::SpinButton)
        .first()
        .and_then(|node| node.bounds())
        .unwrap_or_else(|| panic!("{first}'s number box"));
    (label.x0, field.x0)
}

// The labels' column is as wide as the widest name any version gives a
// stat: the number boxes' left edge is the same on a PES 2017 save and a
// PES 2020 save, each the widest name's width plus the cell's 20 points
// of padding and gap — sized by the open version's names, PES 2017's
// narrower column would move it.
#[test]
fn the_labels_column_is_the_widest_name_on_every_version() {
    let (mut pes17, mut window17) = stats_view("statwidth_pes17", PesVersion::Pes17);
    let (mut pes20, mut window20) = stats_view("statwidth_pes20", PesVersion::Pes20);
    let widest = widest_stat_name(&mut window17);

    let mut lefts = Vec::new();
    for (view, window, version, name) in [
        (&mut pes17, &mut window17, PesVersion::Pes17, "pes17"),
        (&mut pes20, &mut window20, PesVersion::Pes20, "pes20"),
    ] {
        let (_, nodes, _) = window.frame(Vec::new(), |ui| show(ui, view, &|| Vec::new()));
        let (label_x, box_x) = stats_box_left(&nodes, version);
        assert!(
            (box_x - label_x - f64::from(widest) - 20.0).abs() <= 1.0,
            "{name}: the box {box_x} stands the widest name's {widest} + 20 after the label cell's {label_x}"
        );
        lefts.push(box_x);
    }
    assert!(
        (lefts[0] - lefts[1]).abs() <= 0.5,
        "the boxes' left edge the same on both saves: {lefts:?}"
    );
}
