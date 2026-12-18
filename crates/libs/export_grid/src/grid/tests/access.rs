use super::*;

// A member using a screen reader hears every cell of the row announced as disabled, as
// if none of them could be used.
#[test]
fn every_node_the_grid_draws_reads_as_enabled() {
    let rows = [team_row()];
    let drawn = draw(&COLUMNS, &rows, false);
    for text in ["/a/", "702", "01", "03", "1/2", "GK"] {
        drawn.one(text);
    }
    let disabled: Vec<_> = drawn
        .nodes
        .iter()
        .filter(|node| node.is_disabled())
        .collect();
    assert!(
        disabled.is_empty(),
        "{} nodes read as disabled: {disabled:?}",
        disabled.len()
    );
}
