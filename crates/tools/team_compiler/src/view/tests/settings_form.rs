//! The Compiler's section of the settings menu: a row per `[compiler]` key, each change
//! written to the table as it is made, which the next run reads.

use egui::accesskit::Role;

use super::*;
use crate::settings::{DdsCompression, from_table};
use crate::testing::tool_context_with_requests;
use crate::view::settings_form::{DDS_CHOICES, dds_label};

/// One frame of `tool`'s settings section with `events` as its input; its nodes.
fn section(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    events: Vec<egui::Event>,
) -> Vec<accesskit::Node> {
    window.frame(events, |ui| tool.settings_view(ui, ctx)).1
}

/// A click on `node` in the section: press, release, and the frame after, whose nodes it
/// returns.
fn click_in_section(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    node: &accesskit::Node,
) -> Vec<accesskit::Node> {
    click_on(window, node, |window, events| {
        section(window, tool, ctx, events)
    })
}

/// The `role` widget on the row labelled `label`: right of the label, within its height.
fn widget_on_row<'a>(nodes: &'a [accesskit::Node], label: &str, role: Role) -> &'a accesskit::Node {
    let row = cell_rect(nodes, label);
    nodes
        .iter()
        .find(|node| {
            node.role() == role
                && node_rect(node).is_some_and(|rect| {
                    rect.min.y < row.max.y && rect.max.y > row.min.y && rect.min.x > row.max.x
                })
        })
        .unwrap_or_else(|| panic!("no {role:?} on the {label:?} row"))
}

/// Clicks into the `role` edit on `label`'s row and types `text` over what it held, with
/// no Enter.
fn type_over(
    window: &mut Headless,
    tool: &mut Tool,
    ctx: &ToolContext,
    label: &str,
    role: Role,
    text: &str,
) {
    let nodes = section(window, tool, ctx, Vec::new());
    click_in_section(window, tool, ctx, widget_on_row(&nodes, label, role));
    let select_all = egui::Event::Key {
        key: egui::Key::A,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::COMMAND,
    };
    section(
        window,
        tool,
        ctx,
        vec![select_all, egui::Event::Text(text.to_owned())],
    );
}

/// The table read before a change, with `key` alone made `value`.
fn with(before: &toml::Table, key: &str, value: toml::Value) -> toml::Table {
    let mut expected = before.clone();
    expected.insert(key.to_owned(), value);
    expected
}

// TC-GUI-19
#[test]
fn a_cpk_name_entered_is_written_and_the_next_compile_makes_that_cpk() {
    let temp = sandbox("settings_form_cpk_name");
    let root = temp.path();
    install_pes(root);
    // A name the official list holds, so the run installs its CPK. Its placeholder goes,
    // so only the run can put a file there.
    let name = "4cc_75_midcup";
    let download = root.join("PES/download");
    fs::remove_file(download.join(format!("{name}.cpk"))).unwrap();
    let (ctx, requests) = tool_context_with_requests(root, "");
    let mut tool = Tool::new();
    // The window opens first and checks under the old name, so a run reading what the
    // tool held then would miss the edit.
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let before = ctx.tool_settings(TOOL_ID);
    assert_eq!(before["cpk_name"].as_str(), Some("4cc_99_test"), "premise");

    let mut menu = Headless::new();
    type_over(
        &mut menu,
        &mut tool,
        &ctx,
        "Output CPK name",
        Role::TextInput,
        name,
    );
    assert_eq!(
        ctx.tool_settings(TOOL_ID),
        before,
        "a half-typed name does not reach the table"
    );
    section(&mut menu, &mut tool, &ctx, Vec::new());
    assert!(
        requests
            .try_iter()
            .all(|request| !matches!(request, ShellRequest::SettingsChanged)),
        "typing and an idle frame ask for no save"
    );
    section(&mut menu, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    assert_eq!(
        ctx.tool_settings(TOOL_ID),
        with(&before, "cpk_name", toml::Value::String(name.to_owned())),
        "Enter writes the new name, every other key as it was"
    );
    assert_eq!(
        requests.try_iter().collect::<Vec<_>>(),
        vec![ShellRequest::SettingsChanged],
        "the commit asks for one save"
    );

    let (_, nodes) = window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    finish_search(&mut tool, &ctx);
    let target = centre(button(&nodes, "Compile"));
    window.frame(press(target), |ui| tool.view(ui, &ctx));
    window.frame(release(target), |ui| tool.view(ui, &ctx));
    assert!(
        tool.run_log.is_running(),
        "premise: the click started a run"
    );
    poll_until_done(|| {
        tool.tick(&ctx);
        tool.run_log.is_running()
    });
    finish_check(&mut tool, &ctx);
    assert_eq!(
        tool.run_log.texts().last().map(String::as_str),
        Some("Info - Run finished with exit code 0"),
        "{:#?}",
        tool.run_log.texts()
    );
    assert!(
        download.join(format!("{name}.cpk")).is_file(),
        "the run installs the CPK of the new name"
    );
    assert!(
        !download.join("4cc_99_test.cpk").exists(),
        "and none of the old"
    );
}

// TC-GUI-19
#[test]
fn a_path_typed_is_written_on_enter_and_not_before() {
    let ctx = tool_context(Path::new("exe"), "[compiler]\nsavefile_path = 'auto'\n");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    assert_eq!(
        widget_on_row(&nodes, "Savefile", Role::TextInput).value(),
        Some("auto"),
        "the box holds the setting as the file spells it"
    );
    let before = ctx.tool_settings(TOOL_ID);

    type_over(
        &mut window,
        &mut tool,
        &ctx,
        "Savefile",
        Role::TextInput,
        "save/EDIT00000000",
    );
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    assert_eq!(
        widget_on_row(&nodes, "Savefile", Role::TextInput).value(),
        Some("save/EDIT00000000"),
        "premise: the box holds the typed path"
    );
    assert_eq!(
        ctx.tool_settings(TOOL_ID),
        before,
        "with no Enter and no focus loss, nothing is written"
    );
    section(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    assert_eq!(
        ctx.tool_settings(TOOL_ID),
        with(
            &before,
            "savefile_path",
            toml::Value::String("save/EDIT00000000".to_owned())
        ),
        "Enter writes the path, every other key as it was"
    );
}

// TC-GUI-19
#[test]
fn each_checkbox_turns_its_own_key_over() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    for (label, key) in [
        ("Cup DLC mode", "multicpk_mode"),
        ("Strict file type check", "strict_file_type_check"),
        ("Keep folders with errors", "pass_through"),
        (
            "Close after quick compile",
            "quick_compile_close_on_success",
        ),
        ("Launch PES after compiling", "run_pes"),
    ] {
        let before = ctx.tool_settings(TOOL_ID);
        let on = before[key].as_bool().expect("premise: a bool");
        let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
        click_in_section(
            &mut window,
            &mut tool,
            &ctx,
            widget_on_row(&nodes, label, Role::CheckBox),
        );
        assert_eq!(
            ctx.tool_settings(TOOL_ID),
            with(&before, key, toml::Value::Boolean(!on)),
            "{label} turns {key} over, and nothing else"
        );
    }
}

// A click elsewhere ends an edit in the click's own frame, so one click on a checkbox
// changes two rows at once: both are written, whichever of the two rows comes first.
// TC-GUI-19
#[test]
fn a_click_on_a_checkbox_that_ends_an_edit_writes_both_rows() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    // The teams CPKs' name typed, then Cup DLC mode ticked on the row above; a CPK name
    // typed, then a check ticked on a row below.
    for (edit, edit_key, typed, checkbox, checkbox_key) in [
        (
            "Teams CPK name",
            "teams_cpk_name",
            "midcup",
            "Cup DLC mode",
            "multicpk_mode",
        ),
        (
            "Output CPK name",
            "cpk_name",
            "4cc_75_midcup",
            "Keep folders with errors",
            "pass_through",
        ),
    ] {
        let before = ctx.tool_settings(TOOL_ID);
        let on = before[checkbox_key].as_bool().expect("premise: a bool");
        assert_ne!(
            before[edit_key],
            toml::Value::String(typed.to_owned()),
            "premise: {edit_key} does not already hold {typed}"
        );
        type_over(&mut window, &mut tool, &ctx, edit, Role::TextInput, typed);
        assert_eq!(
            ctx.tool_settings(TOOL_ID),
            before,
            "premise: {edit} is not written before the click"
        );
        let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
        click_in_section(
            &mut window,
            &mut tool,
            &ctx,
            widget_on_row(&nodes, checkbox, Role::CheckBox),
        );
        let typed = toml::Value::String(typed.to_owned());
        assert_eq!(
            ctx.tool_settings(TOOL_ID),
            with(
                &with(&before, edit_key, typed),
                checkbox_key,
                toml::Value::Boolean(!on)
            ),
            "the click on {checkbox} writes it and the {edit} it ended"
        );
    }
}

/// Picks `choice` in the DDS compression combo: opens it, clicks the item.
fn pick_dds(window: &mut Headless, tool: &mut Tool, ctx: &ToolContext, choice: &str) {
    let nodes = section(window, tool, ctx, Vec::new());
    let nodes = click_in_section(
        window,
        tool,
        ctx,
        widget_on_row(&nodes, "DDS compression", Role::ComboBox),
    );
    let items: Vec<&accesskit::Node> = nodes
        .iter()
        .filter(|node| node.role() != Role::ComboBox && node.label() == Some(choice))
        .collect();
    let [item] = items[..] else {
        panic!("one item {choice:?} in the open list: {items:?}");
    };
    click_in_section(window, tool, ctx, item);
}

// TC-GUI-19
#[test]
fn dds_compression_is_written_as_the_settings_file_spells_it() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    assert_eq!(
        ctx.tool_settings(TOOL_ID)["dds_compression"].as_str(),
        Some("auto"),
        "premise"
    );
    for (choice, written, read) in [
        ("On", toml::Value::Boolean(true), DdsCompression::On),
        (
            "Auto",
            toml::Value::String("auto".to_owned()),
            DdsCompression::Auto,
        ),
    ] {
        pick_dds(&mut window, &mut tool, &ctx, choice);
        let table = ctx.tool_settings(TOOL_ID);
        assert_eq!(table["dds_compression"], written, "{choice}");
        assert_eq!(
            from_table(&table).unwrap().dds_compression,
            read,
            "{choice} reads back"
        );
    }
}

// TC-GUI-19
#[test]
fn the_part_size_cap_entered_is_written_as_a_whole_number_of_bytes() {
    let (ctx, requests) = tool_context_with_requests(Path::new("exe"), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let before = ctx.tool_settings(TOOL_ID);
    assert_eq!(
        before["cpk_part_max_size"].as_integer(),
        Some(3_221_225_472),
        "premise"
    );
    type_over(
        &mut window,
        &mut tool,
        &ctx,
        "Teams part size cap",
        Role::SpinButton,
        "2147483648",
    );
    assert_eq!(
        ctx.tool_settings(TOOL_ID),
        before,
        "a half-typed size does not reach the table"
    );
    section(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        requests
            .try_iter()
            .all(|request| !matches!(request, ShellRequest::SettingsChanged)),
        "typing and an idle frame ask for no save"
    );
    section(&mut window, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    assert_eq!(
        ctx.tool_settings(TOOL_ID),
        with(
            &before,
            "cpk_part_max_size",
            toml::Value::Integer(2_147_483_648)
        )
    );
    assert_eq!(
        requests.try_iter().collect::<Vec<_>>(),
        vec![ShellRequest::SettingsChanged],
        "the Enter commit asks for one save"
    );
    // A second size committed by focus loss: typed, then a click on another
    // row's label.
    type_over(
        &mut window,
        &mut tool,
        &ctx,
        "Teams part size cap",
        Role::SpinButton,
        "4294967297",
    );
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    let at = cell_rect(&nodes, "Bins CPK name").center();
    section(&mut window, &mut tool, &ctx, press(at));
    section(&mut window, &mut tool, &ctx, release(at));
    section(&mut window, &mut tool, &ctx, Vec::new());
    assert_eq!(
        ctx.tool_settings(TOOL_ID)["cpk_part_max_size"].as_integer(),
        Some(4_294_967_297),
        "the focus loss writes the typed size"
    );
}

// TC-GUI-19
#[test]
fn a_notch_of_the_wheel_over_dds_compression_takes_the_choice_below_or_above() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    let at = centre(widget_on_row(&nodes, "DDS compression", Role::ComboBox));
    // Auto, On and Off, with no turn round at either end.
    for (notches, chosen) in [
        (1.0, DdsCompression::Auto),
        (-1.0, DdsCompression::On),
        (-1.0, DdsCompression::Off),
        (-1.0, DdsCompression::Off),
        (1.0, DdsCompression::On),
    ] {
        section(&mut window, &mut tool, &ctx, wheel_notches(at, notches));
        let table = ctx.tool_settings(TOOL_ID);
        assert_eq!(from_table(&table).unwrap().dds_compression, chosen);
    }
}

// TC-GUI-19
#[test]
fn the_part_size_cap_takes_the_wheel_and_the_arrow_keys() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    let at = centre(widget_on_row(
        &nodes,
        "Teams part size cap",
        Role::SpinButton,
    ));
    section(&mut window, &mut tool, &ctx, wheel_notches(at, 1.0));
    assert_eq!(
        ctx.tool_settings(TOOL_ID)["cpk_part_max_size"].as_integer(),
        Some(3_221_225_473),
        "a notch up over the box adds one"
    );
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    click_in_section(
        &mut window,
        &mut tool,
        &ctx,
        widget_on_row(&nodes, "Teams part size cap", Role::SpinButton),
    );
    section(&mut window, &mut tool, &ctx, Vec::new());
    assert!(
        window.ctx.egui_wants_keyboard_input(),
        "premise: the box has the keyboard"
    );
    section(&mut window, &mut tool, &ctx, vec![key(egui::Key::ArrowUp)]);
    assert_eq!(
        ctx.tool_settings(TOOL_ID)["cpk_part_max_size"].as_integer(),
        Some(3_221_225_474),
        "ArrowUp over the focused box adds one"
    );
}

// TC-GUI-19
#[test]
fn a_part_size_cap_below_the_range_is_left_as_stored_until_edited() {
    // `-1` is under the box's `0..=i64::MAX` range: drawing the form must not
    // clamp it, or the member's stored value would change without an edit.
    let (ctx, requests) =
        tool_context_with_requests(Path::new("exe"), "[compiler]\ncpk_part_max_size = -1\n");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    for _ in 0..3 {
        section(&mut window, &mut tool, &ctx, Vec::new());
    }
    assert_eq!(
        ctx.tool_settings(TOOL_ID)["cpk_part_max_size"].as_integer(),
        Some(-1),
        "a stored value below the range is not rewritten by drawing it"
    );
    assert!(
        requests
            .try_iter()
            .all(|request| !matches!(request, ShellRequest::SettingsChanged)),
        "drawing the form asks for no save"
    );
}

// TC-GUI-19
#[test]
fn a_teams_list_file_entered_checks_the_grid_again_against_it() {
    let temp = sandbox("settings_form_teams_list");
    list_teams_but_egg(temp.path());
    fs::write(
        temp.path().join("data/other_list.txt"),
        "ID\tName\n702\t/a/\n714\t/co/\n792\t/egg/\n",
    )
    .unwrap();
    let ctx = tool_context(temp.path(), "");
    let mut tool = Tool::new();
    let mut window = Headless::new();
    first_check(&mut tool, &ctx, &mut window);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    assert!(
        shows_text(&nodes, "???"),
        "premise: the egg's ID cell is the unlisted one"
    );
    let mut menu = Headless::new();
    type_over(
        &mut menu,
        &mut tool,
        &ctx,
        "Teams list file",
        Role::TextInput,
        "other_list.txt",
    );
    section(&mut menu, &mut tool, &ctx, vec![key(egui::Key::Enter)]);
    assert_eq!(
        ctx.tool_settings(TOOL_ID)["teams_list_path"].as_str(),
        Some("other_list.txt")
    );
    window.frame(Vec::new(), |ui| tool.view(ui, &ctx));
    finish_check(&mut tool, &ctx);
    let nodes = window.frame(Vec::new(), |ui| tool.view(ui, &ctx)).1;
    cell_rect(&nodes, "792");
    assert!(
        !shows_text(&nodes, "???"),
        "no unlisted team is left against the new list"
    );
}

// TC-GUI-19
#[test]
fn every_row_s_label_tooltip_leads_with_its_settings_key() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    for (label, key) in [
        ("Output CPK name", "cpk_name"),
        ("Output folder", "output_folder_path"),
        ("Savefile", "savefile_path"),
        ("Cup DLC mode", "multicpk_mode"),
        ("Teams CPK name", "teams_cpk_name"),
        ("Teams part size cap", "cpk_part_max_size"),
        ("Bins CPK name", "bins_cpk_name"),
        ("Refs CPK name", "refs_cpk_name"),
        ("DDS compression", "dds_compression"),
        ("Strict file type check", "strict_file_type_check"),
        ("Keep folders with errors", "pass_through"),
        ("Teams list file", "teams_list_path"),
        (
            "Close after quick compile",
            "quick_compile_close_on_success",
        ),
        ("Launch PES after compiling", "run_pes"),
    ] {
        let lead = format!("{key}: ");
        tooltip_where(
            &mut window,
            cell_rect(&nodes, label).center(),
            |text| text.starts_with(&lead),
            &format!("{lead}… over {label}"),
            |window, events| section(window, &mut tool, &ctx, events),
        );
    }
}

// The draft gives the dropdown the width of its longest choice: the DDS
// compression combo is narrower than egui's default combo width and wide
// enough for its longest label between the side padding and the arrow.
#[test]
fn the_dds_compression_combo_is_as_wide_as_its_longest_choice() {
    let ctx = settings_only_context();
    let mut tool = Tool::new();
    let mut window = Headless::new();
    // On picked first: measured with Auto selected, a width fitted to the
    // selected label alone would pass, Auto being the longest.
    pick_dds(&mut window, &mut tool, &ctx, "On");
    let nodes = section(&mut window, &mut tool, &ctx, Vec::new());
    let bounds = node_rect(widget_on_row(&nodes, "DDS compression", Role::ComboBox))
        .expect("the combo has bounds");
    let style = window.ctx.global_style();
    let spacing = &style.spacing;
    assert!(
        bounds.width() < spacing.combo_width,
        "the combo is egui's default width or wider: {}",
        bounds.width()
    );
    let font = egui::TextStyle::Button.resolve(&style);
    let widest = DDS_CHOICES
        .iter()
        .map(|choice| {
            window
                .ctx
                .fonts_mut(|fonts| {
                    fonts.layout_no_wrap(
                        dds_label(*choice).to_owned(),
                        font.clone(),
                        egui::Color32::WHITE,
                    )
                })
                .size()
                .x
        })
        .fold(0.0_f32, f32::max);
    let room =
        bounds.width() - 2.0 * spacing.button_padding.x - spacing.icon_spacing - spacing.icon_width;
    assert!(
        widest <= room + 0.01,
        "the longest choice needs {widest} but only {room} is left \
         between the side padding and the arrow"
    );
    assert!(
        room - widest < 0.5,
        "the button is {room} wide for a longest choice of {widest}: it grew \
         past what the labels need"
    );
}
