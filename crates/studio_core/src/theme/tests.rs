use super::*;

#[test]
fn each_notice_kind_gets_its_own_bright_colour() {
    for (visuals, success) in [
        (egui::Visuals::dark(), Palette::DARK.success),
        (egui::Visuals::light(), Palette::LIGHT.success),
    ] {
        assert_eq!(notice_color(NoticeKind::Success, &visuals), success);
        assert_eq!(
            notice_color(NoticeKind::Info, &visuals),
            visuals.hyperlink_color
        );
        assert_eq!(
            notice_color(NoticeKind::Warning, &visuals),
            visuals.warn_fg_color
        );
        assert_eq!(
            notice_color(NoticeKind::Error, &visuals),
            visuals.error_fg_color
        );
    }
}

// Compared field by field, not by address: two references to one constant
// need not point at the same place.
#[test]
fn the_palette_follows_the_visuals_theme() {
    assert_eq!(
        named_fields(palette(&egui::Visuals::light())),
        named_fields(&Palette::LIGHT),
        "the light visuals draw the light palette"
    );
    assert_eq!(
        named_fields(palette(&egui::Visuals::dark())),
        named_fields(&Palette::DARK),
        "the dark visuals draw the dark palette"
    );
}

/// `palette`'s fields by name. The destructuring names every field, so a
/// field added to the struct does not compile here until it is listed.
fn named_fields(palette: &Palette) -> Vec<(&'static str, egui::Color32)> {
    let Palette {
        success,
        readout,
        count_grey,
        disabled_text,
        team_row_fill,
        rating_c_fill,
        rating_a_fill,
        rating_a_text,
        swatch_edge,
        pitch_lines,
        badge_fill,
        join_fill,
        keeper,
        defender,
        midfielder,
        forward,
        lineup_keeper,
        lineup_defender,
        lineup_midfielder,
        lineup_forward,
        selected_corners,
        candidate_corners,
        pitch_text,
        cross_outline,
        pitch_warn,
        pitch_error,
        captain_fill,
        captain_text,
        lit_dim,
        medal_gold,
        medal_silver,
        medal_bronze,
        picker_marker,
        picker_marker_edge,
        clover_ring,
        clover_leaf,
        grid_full_ok,
        grid_partial_ok,
        grid_done,
        grid_size_small,
        grid_size_middle,
        grid_size_large,
        grid_text_dark,
        grid_text_light,
        faint_fill,
        grid_blocked,
        grid_off,
        grid_off_text,
        map_players,
        map_items,
        map_kits,
        map_team_files,
        map_left_out,
        search_hit,
    } = palette;
    vec![
        ("success", *success),
        ("readout", *readout),
        ("count_grey", *count_grey),
        ("disabled_text", *disabled_text),
        ("team_row_fill", *team_row_fill),
        ("rating_c_fill", *rating_c_fill),
        ("rating_a_fill", *rating_a_fill),
        ("rating_a_text", *rating_a_text),
        ("swatch_edge", *swatch_edge),
        ("pitch_lines", *pitch_lines),
        ("badge_fill", *badge_fill),
        ("join_fill", *join_fill),
        ("keeper", *keeper),
        ("defender", *defender),
        ("midfielder", *midfielder),
        ("forward", *forward),
        ("lineup_keeper", *lineup_keeper),
        ("lineup_defender", *lineup_defender),
        ("lineup_midfielder", *lineup_midfielder),
        ("lineup_forward", *lineup_forward),
        ("selected_corners", *selected_corners),
        ("candidate_corners", *candidate_corners),
        ("pitch_text", *pitch_text),
        ("cross_outline", *cross_outline),
        ("pitch_warn", *pitch_warn),
        ("pitch_error", *pitch_error),
        ("captain_fill", *captain_fill),
        ("captain_text", *captain_text),
        ("lit_dim", *lit_dim),
        ("medal_gold", *medal_gold),
        ("medal_silver", *medal_silver),
        ("medal_bronze", *medal_bronze),
        ("picker_marker", *picker_marker),
        ("picker_marker_edge", *picker_marker_edge),
        ("clover_ring", *clover_ring),
        ("clover_leaf", *clover_leaf),
        ("grid_full_ok", *grid_full_ok),
        ("grid_partial_ok", *grid_partial_ok),
        ("grid_done", *grid_done),
        ("grid_size_small", *grid_size_small),
        ("grid_size_middle", *grid_size_middle),
        ("grid_size_large", *grid_size_large),
        ("grid_text_dark", *grid_text_dark),
        ("grid_text_light", *grid_text_light),
        ("faint_fill", *faint_fill),
        ("grid_blocked", *grid_blocked),
        ("grid_off", *grid_off),
        ("grid_off_text", *grid_off_text),
        ("map_players", *map_players),
        ("map_items", *map_items),
        ("map_kits", *map_kits),
        ("map_team_files", *map_team_files),
        ("map_left_out", *map_left_out),
        ("search_hit", *search_hit),
    ]
}

// Only the colours drawn on the theme's own panel have a light value of
// their own; every other is on a surface both themes share.
#[test]
fn only_the_panel_colours_differ_between_the_themes() {
    const THEMED: [&str; 13] = [
        "faint_fill",
        "success",
        "readout",
        "count_grey",
        "disabled_text",
        "rating_c_fill",
        "lineup_keeper",
        "lineup_defender",
        "lineup_midfielder",
        "lineup_forward",
        "grid_off",
        "grid_off_text",
        "search_hit",
    ];
    for ((name, dark), (_, light)) in named_fields(&Palette::DARK)
        .into_iter()
        .zip(named_fields(&Palette::LIGHT))
    {
        if THEMED.contains(&name) {
            assert_ne!(dark, light, "{name} has a light value of its own");
        } else {
            assert_eq!(dark, light, "{name} is the same in both themes");
        }
    }
}

// A team row's fill blended over its theme's list colour lands on the
// draft's team row grey: `#202020` over the dark list's `#0a0a0a`,
// grey 231 over the light one's white.
#[test]
fn the_team_row_fill_composites_to_the_drafts_grey_on_each_list() {
    for (visuals, expected) in [(egui::Visuals::dark(), 32), (egui::Visuals::light(), 231)] {
        let shown = visuals
            .extreme_bg_color
            .blend(palette(&visuals).team_row_fill);
        for channel in [shown.r(), shown.g(), shown.b()] {
            assert!(
                channel.abs_diff(expected) <= 1,
                "{shown:?} lands within a channel step of grey {expected}"
            );
        }
    }
}

// ST-CORNER-01
#[test]
fn install_pins_egui_0_36s_spacing_and_widget_states() {
    let ctx = egui::Context::default();
    install(&ctx);
    for (theme, inactive_fill, inactive_text) in
        [(egui::Theme::Dark, 60, 180), (egui::Theme::Light, 225, 60)]
    {
        let style = ctx.style_of(theme);
        assert_eq!(style.spacing.button_padding, egui::vec2(4.0, 1.0));
        assert_eq!(style.spacing.interact_size, egui::vec2(40.0, 18.0));
        assert_eq!(style.spacing.combo_height, 300.0);
        let widgets = &style.visuals.widgets;
        assert_eq!(
            widgets.inactive.weak_bg_fill,
            egui::Color32::from_gray(inactive_fill)
        );
        assert_eq!(
            widgets.inactive.fg_stroke.color,
            egui::Color32::from_gray(inactive_text)
        );
        for (name, radius) in [
            ("window", style.visuals.window_corner_radius),
            ("menu", style.visuals.menu_corner_radius),
            ("noninteractive", widgets.noninteractive.corner_radius),
            ("inactive", widgets.inactive.corner_radius),
            ("hovered", widgets.hovered.corner_radius),
            ("active", widgets.active.corner_radius),
            ("open", widgets.open.corner_radius),
        ] {
            assert_eq!(radius, egui::CornerRadius::same(2), "{theme:?} {name}");
        }
    }
}

// A frame may lay out in three passes, not egui's two: a view that
// reads the widths a pass measured (the Save editor's player columns)
// discards a `Grid`'s first sizing pass, and the third is the one it
// trusts.
#[test]
fn install_allows_three_passes_a_frame() {
    let ctx = egui::Context::default();
    assert_eq!(
        ctx.options(|options| options.max_passes.get()),
        2,
        "premise: a fresh context allows egui's two passes"
    );
    install(&ctx);
    assert_eq!(
        ctx.options(|options| options.max_passes.get()),
        3,
        "the installed context allows three"
    );
}

// A live control's edge is its fill 30 lighter on the dark theme, 30
// darker on the light one: the installed style's resting stroke is the
// rule on the resting fill, and `edge_color` gives it on every fill a
// control paints (the selection blue, the palette's quiet grey and
// green).
#[test]
fn the_resting_edge_is_its_fill_thirty_lighter_or_darker() {
    let ctx = egui::Context::default();
    install(&ctx);
    let dark = ctx.style_of(egui::Theme::Dark).visuals.clone();
    let widgets = &dark.widgets;
    assert_eq!(
        widgets.inactive.bg_fill,
        egui::Color32::from_gray(60),
        "premise: the dark resting fill"
    );
    assert_eq!(
        widgets.inactive.bg_stroke,
        egui::Stroke::new(1.0, egui::Color32::from_gray(90)),
        "premise: the dark resting stroke"
    );
    assert_eq!(
        dark.selection.bg_fill,
        egui::Color32::from_rgb(0x00, 0x5c, 0x80),
        "premise: the selection blue"
    );
    for (fill, expected) in [
        (widgets.inactive.bg_fill, widgets.inactive.bg_stroke.color),
        (
            dark.selection.bg_fill,
            egui::Color32::from_rgb(0x1e, 0x7a, 0x9e),
        ),
        (
            egui::Color32::from_rgb(0x5a, 0x5a, 0x5a),
            egui::Color32::from_rgb(0x78, 0x78, 0x78),
        ),
        (
            egui::Color32::from_rgb(0x12, 0x96, 0x48),
            egui::Color32::from_rgb(0x30, 0xb4, 0x66),
        ),
    ] {
        assert_eq!(edge_color(&dark, fill), expected, "{fill:?}'s edge");
    }

    let light = ctx.style_of(egui::Theme::Light).visuals.clone();
    let widgets = &light.widgets;
    assert_eq!(
        widgets.inactive.bg_fill,
        egui::Color32::from_gray(225),
        "premise: the light resting fill"
    );
    assert_eq!(
        widgets.inactive.bg_stroke,
        egui::Stroke::new(1.0, egui::Color32::from_gray(195)),
        "premise: the light resting stroke"
    );
    for (fill, expected) in [
        (widgets.inactive.bg_fill, widgets.inactive.bg_stroke.color),
        (widgets.inactive.bg_fill, egui::Color32::from_gray(195)),
    ] {
        assert_eq!(edge_color(&light, fill), expected, "light {fill:?}'s edge");
    }
}

// An unheld toggle side has no fill of its own, so its edge rises
// from the panel: 15 lighter on the dark theme (`#2a2a2a` on
// `#1b1b1b`), 15 darker on the light one.
#[test]
fn the_unheld_sides_edge_is_the_panel_fifteen_lighter_or_darker() {
    let ctx = egui::Context::default();
    install(&ctx);
    let dark = ctx.style_of(egui::Theme::Dark).visuals.clone();
    assert_eq!(
        dark.panel_fill,
        egui::Color32::from_gray(27),
        "premise: the dark panel"
    );
    assert_eq!(
        unheld_edge(&dark),
        egui::Color32::from_gray(0x2a),
        "the dark theme's unheld edge"
    );
    let light = ctx.style_of(egui::Theme::Light).visuals.clone();
    let panel = light.panel_fill;
    assert_eq!(
        unheld_edge(&light),
        egui::Color32::from_rgb(panel.r() - 15, panel.g() - 15, panel.b() - 15,),
        "the light theme's unheld edge is its panel 15 darker"
    );
}

// The dark theme's strong text is the drafts' `--strong`, grey 220, not
// egui's white; the light theme keeps egui's black.
#[test]
fn install_sets_the_dark_strong_text_to_the_drafts_grey() {
    let ctx = egui::Context::default();
    install(&ctx);
    assert_eq!(
        ctx.style_of(egui::Theme::Dark).visuals.strong_text_color(),
        egui::Color32::from_gray(220)
    );
    assert_eq!(
        ctx.style_of(egui::Theme::Light).visuals.strong_text_color(),
        egui::Color32::BLACK
    );
}

/// Each widget state's fills by name. The open state's `bg_fill` is left
/// out: the open combo box and menu button draw as buttons, which fill
/// with `weak_bg_fill`, so it keeps egui's light grey.
fn state_fills(widgets: &egui::style::Widgets) -> Vec<(&'static str, egui::Color32)> {
    vec![
        ("noninteractive weak", widgets.noninteractive.weak_bg_fill),
        ("noninteractive", widgets.noninteractive.bg_fill),
        ("inactive weak", widgets.inactive.weak_bg_fill),
        ("inactive", widgets.inactive.bg_fill),
        ("hovered weak", widgets.hovered.weak_bg_fill),
        ("hovered", widgets.hovered.bg_fill),
        ("active weak", widgets.active.weak_bg_fill),
        ("active", widgets.active.bg_fill),
        ("open weak", widgets.open.weak_bg_fill),
    ]
}

/// The grey whose contrast with the grey `panel` comes closest to `ratio`.
fn grey_at_contrast(ratio: f64, panel: egui::Color32) -> u8 {
    let off = |grey: u8| (contrast(egui::Color32::from_gray(grey), panel) - ratio).abs();
    (0..=panel.r())
        .min_by(|&a, &b| off(a).total_cmp(&off(b)))
        .expect("the range holds at least 0")
}

// The light panel and windows are grey 240, darker than egui's 248, so
// the boxes stand off them; a text box's fill is 253, nearly white.
#[test]
fn the_light_panel_is_240_and_a_text_box_253() {
    let ctx = egui::Context::default();
    install(&ctx);
    let visuals = &ctx.style_of(egui::Theme::Light).visuals;
    assert_eq!(
        visuals.panel_fill,
        egui::Color32::from_gray(240),
        "the light panel"
    );
    assert_eq!(
        visuals.window_fill,
        egui::Color32::from_gray(240),
        "a light window's fill"
    );
    assert_eq!(
        visuals.text_edit_bg_color(),
        egui::Color32::from_gray(253),
        "a text box's fill"
    );
}

// A resting, hovered or pressed light fill is the grey that stands out
// from the light panel as the dark state's fill does from the dark panel,
// made 31 lighter: at the matched contrast the grey boxes read too dark
// beside the white text boxes, and one step for all three keeps the
// states as far apart. The panel's own fill and an open menu's button
// keep the matched contrast.
#[test]
fn the_light_widget_fills_are_a_step_lighter_than_the_dark_ones_contrast() {
    const STEPPED: [&str; 6] = [
        "inactive weak",
        "inactive",
        "hovered weak",
        "hovered",
        "active weak",
        "active",
    ];
    let ctx = egui::Context::default();
    install(&ctx);
    let (dark, light) = (
        ctx.style_of(egui::Theme::Dark),
        ctx.style_of(egui::Theme::Light),
    );
    assert_eq!(
        light.visuals.panel_fill,
        egui::Color32::from_gray(240),
        "premise: the light panel"
    );
    for ((name, dark_fill), (_, light_fill)) in state_fills(&dark.visuals.widgets)
        .into_iter()
        .zip(state_fills(&light.visuals.widgets))
    {
        let dark_contrast = contrast(dark_fill, dark.visuals.panel_fill);
        let light_contrast = contrast(light_fill, light.visuals.panel_fill);
        if STEPPED.contains(&name) {
            let matched = grey_at_contrast(dark_contrast, light.visuals.panel_fill);
            assert_eq!(
                light_fill,
                egui::Color32::from_gray(matched + 31),
                "{name}: the dark fill reads at {dark_contrast:.2} on the dark panel, as \
                     grey {matched} does on the light one"
            );
        } else {
            assert!(
                (light_contrast - dark_contrast).abs() <= 0.05,
                "{name}: the light fill {light_fill:?} reads at {light_contrast:.2} on the \
                     light panel, the dark one at {dark_contrast:.2} on the dark panel"
            );
        }
    }
    let widgets = &light.visuals.widgets;
    for (name, state, grey) in [
        ("inactive", &widgets.inactive, 225),
        ("hovered", &widgets.hovered, 211),
        ("active", &widgets.active, 232),
    ] {
        assert_eq!(
            state.weak_bg_fill,
            egui::Color32::from_gray(grey),
            "{name} weak"
        );
        assert_eq!(state.bg_fill, egui::Color32::from_gray(grey), "{name}");
    }
}

// The warning colours are GitHub's attention amber pair, replacing
// egui's oranges, which stood too close to the error red; the light
// one reads at 4.5 on the light panel, where egui's `#FF6400` read
// at 2.8 on egui's own 248 panel.
#[test]
fn install_sets_githubs_attention_amber_for_warnings() {
    let ctx = egui::Context::default();
    install(&ctx);
    for (theme, warning) in [
        (egui::Theme::Dark, egui::Color32::from_rgb(0xD2, 0x99, 0x22)),
        (
            egui::Theme::Light,
            egui::Color32::from_rgb(0x95, 0x63, 0x00),
        ),
    ] {
        let style = ctx.style_of(theme);
        assert_eq!(style.visuals.warn_fg_color, warning, "{theme:?}");
        let on_panel = contrast(warning, style.visuals.panel_fill);
        assert!(
            on_panel >= 4.5,
            "the {theme:?} warning colour reads at {on_panel:.3} on its panel"
        );
    }
}

// The error colours are GitHub's danger red pair, in place of egui's
// `#FF0000` in both themes: fully saturated, it glared on the dark
// panel although it reads at only 4.3 there.
#[test]
fn install_sets_githubs_danger_red_for_errors() {
    let ctx = egui::Context::default();
    install(&ctx);
    for (theme, error) in [
        (egui::Theme::Dark, egui::Color32::from_rgb(0xF8, 0x51, 0x49)),
        (
            egui::Theme::Light,
            egui::Color32::from_rgb(0xD1, 0x24, 0x2F),
        ),
    ] {
        let style = ctx.style_of(theme);
        assert_eq!(style.visuals.error_fg_color, error, "{theme:?}");
        let on_panel = contrast(error, style.visuals.panel_fill);
        assert!(
            on_panel >= 4.5,
            "the {theme:?} error colour reads at {on_panel:.3} on its panel"
        );
    }
}

// The link blue is GitHub's pair too, so the four notice kinds'
// colours come from one set: egui's light `#009BFF` reads at 2.8 on
// egui's own 248 light panel.
#[test]
fn install_sets_githubs_link_blue() {
    let ctx = egui::Context::default();
    install(&ctx);
    for (theme, link) in [
        (egui::Theme::Dark, egui::Color32::from_rgb(0x58, 0xA6, 0xFF)),
        (
            egui::Theme::Light,
            egui::Color32::from_rgb(0x09, 0x69, 0xDA),
        ),
    ] {
        let style = ctx.style_of(theme);
        assert_eq!(style.visuals.hyperlink_color, link, "{theme:?}");
        let on_panel = contrast(link, style.visuals.panel_fill);
        assert!(
            on_panel >= 4.5,
            "the {theme:?} link colour reads at {on_panel:.3} on its panel"
        );
    }
}

// The palette's success green is GitHub's pair from the same set:
// the light one reads at 4.5 on the light panel, where the dark
// green itself reads at 2.2.
#[test]
fn the_palettes_success_green_is_githubs() {
    let ctx = egui::Context::default();
    install(&ctx);
    let light_panel = ctx.style_of(egui::Theme::Light).visuals.panel_fill;
    assert_eq!(
        light_panel,
        egui::Color32::from_gray(240),
        "premise: the light panel"
    );
    for (name, success, expected, panel) in [
        (
            "dark",
            Palette::DARK.success,
            egui::Color32::from_rgb(0x3F, 0xB9, 0x50),
            egui::Visuals::dark().panel_fill,
        ),
        (
            "light",
            Palette::LIGHT.success,
            egui::Color32::from_rgb(0x1A, 0x7E, 0x37),
            light_panel,
        ),
    ] {
        assert_eq!(success, expected, "{name}");
        let on_panel = contrast(success, panel);
        assert!(
            on_panel >= 4.5,
            "the {name} success green reads at {on_panel:.3} on its panel"
        );
    }
}

// `darkened_to_read` is the light theme's rule for a text colour as a
// function: white on the light panel comes back a grey reading at 4.5
// to 4.6, a colour already at 4.5 comes back unchanged, and the rule
// gives the lineup lists' hand-made light values (the pitch's
// position colours darkened until they read on the panel).
#[test]
fn darkened_to_read_darkens_until_the_colour_reads_at_4_5() {
    let ctx = egui::Context::default();
    install(&ctx);
    let panel = ctx.style_of(egui::Theme::Light).visuals.panel_fill;
    assert_eq!(
        panel,
        egui::Color32::from_gray(240),
        "premise: the light panel"
    );
    let white = darkened_to_read(egui::Color32::WHITE, panel);
    assert_eq!([white.r(), white.g()], [white.g(), white.b()], "a grey");
    let on_panel = contrast(white, panel);
    assert!(
        (4.5..4.6).contains(&on_panel),
        "white darkened to {white:?}, reading at {on_panel:.3} on the light panel"
    );
    let error = egui::Color32::from_rgb(0xD1, 0x24, 0x2F);
    assert!(
        contrast(error, panel) >= 4.5,
        "premise: the light theme's error colour already reads at 4.5"
    );
    assert_eq!(
        darkened_to_read(error, panel),
        error,
        "a colour already at 4.5 comes back unchanged"
    );
    let (dark, light) = (&Palette::DARK, &Palette::LIGHT);
    for (name, pitch, lineup) in [
        ("keeper", dark.keeper, light.lineup_keeper),
        ("defender", dark.defender, light.lineup_defender),
        ("midfielder", dark.midfielder, light.lineup_midfielder),
        ("forward", dark.forward, light.lineup_forward),
    ] {
        assert_eq!(
            darkened_to_read(pitch, panel),
            lineup,
            "the rule gives the hand-made light {name}"
        );
    }
}

// A channel's linear-light value converts back to the sRGB byte the
// member's colour is: 0.002 lies in the linear segment, below
// 0.0031308, and back it is the byte 7 (0.002 x 12.92 x 255 ≈ 6.6,
// rounded).
#[test]
fn a_dark_channel_comes_back_from_linear_light_as_its_byte() {
    assert_eq!(linear_to_srgb(0.002), 7);
}

// The quiet greys (a count under its limit, the boots range's
// readout) keep the dark grey's contrast with its background on the
// light theme's, so they stay as quiet when the theme moves: the count
// sits on the panel, the readout on the faint box the panel blended
// with `faint_bg_color` gives. The chosen C rating's fill is lighter
// than that on purpose (`Palette::rating_c_fill`).
#[test]
fn the_quiet_greys_keep_the_dark_contrast_on_the_light_theme() {
    let ctx = egui::Context::default();
    install(&ctx);
    let (dark, light) = (
        ctx.style_of(egui::Theme::Dark).visuals.clone(),
        ctx.style_of(egui::Theme::Light).visuals.clone(),
    );
    assert_eq!(
        light.panel_fill,
        egui::Color32::from_gray(240),
        "premise: the light panel"
    );
    let (dark_box, light_box) = (
        dark.panel_fill.blend(dark.faint_bg_color),
        light.panel_fill.blend(light.faint_bg_color),
    );
    for (name, dark_grey, light_grey, dark_on, light_on) in [
        (
            "count_grey",
            Palette::DARK.count_grey,
            Palette::LIGHT.count_grey,
            dark.panel_fill,
            light.panel_fill,
        ),
        (
            "readout",
            Palette::DARK.readout,
            Palette::LIGHT.readout,
            dark_box,
            light_box,
        ),
    ] {
        let (want, got) = (contrast(dark_grey, dark_on), contrast(light_grey, light_on));
        assert!(
            (want - got).abs() < 0.05,
            "{name}: {got:.2} on its light background, {want:.2} on the dark"
        );
    }
    // The light readout is not only near: it is the grey whose
    // contrast on the light faint box is nearest the dark's.
    assert_eq!(
        Palette::LIGHT.readout,
        egui::Color32::from_gray(grey_at_contrast(
            contrast(Palette::DARK.readout, dark_box),
            light_box
        )),
    );
}

// The help window's search-hit green: the light value keeps the dark
// one's contrast with its panel (the drafts' highlight, drawn on the
// panel of each theme).
#[test]
fn the_search_hits_light_value_keeps_the_dark_ones_contrast_on_its_panel() {
    let ctx = egui::Context::default();
    install(&ctx);
    let (dark, light) = (
        ctx.style_of(egui::Theme::Dark).visuals.clone(),
        ctx.style_of(egui::Theme::Light).visuals.clone(),
    );
    let want = contrast(Palette::DARK.search_hit, dark.panel_fill);
    let got = contrast(Palette::LIGHT.search_hit, light.panel_fill);
    assert!(
        (want - got).abs() <= 0.05,
        "search_hit: {got:.2} on the light panel, {want:.2} on the dark"
    );
}

// The lineup lists' position colours: the pitch's on the dark theme; on
// the light one each reads at 4.5 on the light panel (grey 240) and no
// darker than it needs to, so it keeps its hue.
#[test]
fn the_lineup_colours_read_at_4_5_on_the_light_panel() {
    let ctx = egui::Context::default();
    install(&ctx);
    let panel = ctx.style_of(egui::Theme::Light).visuals.panel_fill;
    assert_eq!(
        panel,
        egui::Color32::from_gray(240),
        "premise: the light panel"
    );
    let (dark, light) = (&Palette::DARK, &Palette::LIGHT);
    for (name, dark_lineup, pitch, light_lineup) in [
        (
            "keeper",
            dark.lineup_keeper,
            dark.keeper,
            light.lineup_keeper,
        ),
        (
            "defender",
            dark.lineup_defender,
            dark.defender,
            light.lineup_defender,
        ),
        (
            "midfielder",
            dark.lineup_midfielder,
            dark.midfielder,
            light.lineup_midfielder,
        ),
        (
            "forward",
            dark.lineup_forward,
            dark.forward,
            light.lineup_forward,
        ),
    ] {
        assert_eq!(dark_lineup, pitch, "the dark {name} is the pitch's");
        let light_contrast = contrast(light_lineup, panel);
        assert!(
            (4.5..4.7).contains(&light_contrast),
            "the light {name} {light_lineup:?} reads at {light_contrast:.3} on the light panel"
        );
    }
}

#[test]
fn install_pins_the_drafts_text_sizes() {
    let ctx = egui::Context::default();
    install(&ctx);
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let style = ctx.style_of(theme);
        for (text_style, font_id) in [
            (egui::TextStyle::Small, egui::FontId::proportional(11.0)),
            (egui::TextStyle::Body, egui::FontId::proportional(12.5)),
            (egui::TextStyle::Button, egui::FontId::proportional(12.5)),
            (egui::TextStyle::Monospace, egui::FontId::monospace(12.0)),
            (egui::TextStyle::Heading, egui::FontId::proportional(15.0)),
            (
                egui::TextStyle::Name("window_title".into()),
                egui::FontId::proportional(14.0),
            ),
        ] {
            assert_eq!(
                style.text_styles.get(&text_style),
                Some(&font_id),
                "{theme:?} {text_style:?}"
            );
        }
    }
}

#[test]
fn installing_fonts_chains_roboto_flex_the_symbols_and_the_icons() {
    let ctx = egui::Context::default();
    install(&ctx);
    // `Context::fonts` is populated by the first pass.
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    ctx.fonts(|fonts| {
        let definitions = fonts.definitions();
        for name in ["Roboto Flex", "symbols", "icons"] {
            assert!(definitions.font_data.contains_key(name), "{name} bundled");
        }
        for name in ["Ubuntu-Light", "Ubuntu-Regular"] {
            assert!(
                !definitions.font_data.contains_key(name),
                "{name} is out: the body font is Roboto Flex"
            );
        }
        let proportional = definitions
            .families
            .get(&egui::FontFamily::Proportional)
            .expect("the proportional family exists");
        assert_eq!(
            proportional,
            &[
                "Roboto Flex",
                "symbols",
                "icons",
                "egui-icons",
                "NotoEmoji-Regular",
                "emoji-icon-font"
            ],
            "the body font resolves text first, then the symbols, the icons, egui's own, \
                 egui's emoji fonts"
        );
        let monospace = definitions
            .families
            .get(&egui::FontFamily::Monospace)
            .expect("the monospace family exists");
        assert_eq!(
            monospace,
            &[
                "Hack",
                "Roboto Flex",
                "symbols",
                "icons",
                "egui-icons",
                "NotoEmoji-Regular",
                "emoji-icon-font"
            ],
            "monospace keeps Hack first, then the proportional chain"
        );
        assert_eq!(
            definitions
                .families
                .get(&egui::FontFamily::Name("icons".into())),
            Some(&vec!["icons".to_owned()]),
            "icons is its own family too"
        );
        assert!(
            definitions.font_data.contains_key("Roboto Flex Semibold"),
            "Roboto Flex Semibold bundled"
        );
        assert_eq!(
            definitions
                .families
                .get(&egui::FontFamily::Name("label".into())),
            Some(&vec![
                "Roboto Flex Semibold".to_owned(),
                "Roboto Flex".to_owned(),
                "symbols".to_owned(),
                "icons".to_owned(),
                "egui-icons".to_owned(),
                "NotoEmoji-Regular".to_owned(),
                "emoji-icon-font".to_owned(),
            ]),
            "the label family is the semibold, then the proportional chain"
        );
    });
}

#[test]
fn every_icon_constant_resolves_a_glyph_after_install() {
    const ALL: &[&str] = &[
        crate::icons::TEAM_COMPILER,
        crate::icons::SAVE_EDITOR,
        crate::icons::STADIUM_COMPILER,
        crate::icons::EXPORT_UPGRADER,
        crate::icons::MUSIC_PLAYER,
        crate::icons::MUSIC_EXPORT_EDITOR,
        crate::icons::MATCH_TRACKER,
        crate::icons::KIT_CONFIG_EDITOR,
        crate::icons::REFS_ARRANGER,
        crate::icons::BALLS_COMPILER,
        crate::icons::PLAYER_AESTHETICS_EDITOR,
        crate::icons::TEAM_CREATOR,
        crate::icons::RULESET_EDITOR,
        crate::icons::DB_GENERATOR,
        crate::icons::GEAR,
        crate::icons::QUESTION,
        crate::icons::X,
        crate::icons::WARNING,
        crate::icons::DOWNLOAD_SIMPLE,
        crate::icons::POP_OUT,
        crate::icons::DOCK,
    ];
    let ctx = egui::Context::default();
    install(&ctx);
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    ctx.fonts_mut(|fonts| {
        for name in ALL {
            let glyph = name.chars().next().expect("a constant is one glyph");
            assert!(
                fonts.has_glyph(&egui::FontId::proportional(14.0), glyph),
                "no font has U+{:04X}",
                u32::from(glyph)
            );
        }
    });
}

/// Symbols a member types in a name that no font of the suite has and
/// no Windows generic family does either: DBC6's save holds all three,
/// a cup team's `/cookie☆/` among them.
#[test]
fn a_names_symbols_of_no_script_resolve_a_glyph_after_install() {
    const TYPED: &str = "\u{2606}\u{ff01}\u{ff35}";
    let ctx = egui::Context::default();
    install(&ctx);
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    ctx.fonts_mut(|fonts| {
        for glyph in TYPED.chars() {
            assert!(
                fonts.has_glyph(&egui::FontId::proportional(14.0), glyph),
                "no font has U+{:04X} ({glyph})",
                u32::from(glyph)
            );
        }
    });
}

#[test]
fn every_symbol_the_views_draw_resolves_a_glyph_after_install() {
    const SYMBOLS: &str = "→↓↳↻∉−≠≡≤ⓘ⏴⏵⏷▶▸▾●⚠✔✕✖⠇…›•\u{F100}\u{F101}";
    let ctx = egui::Context::default();
    install(&ctx);
    ctx.run_ui(egui::RawInput::default(), |_| {})
        .drop_without_applying_deltas();
    ctx.fonts_mut(|fonts| {
        for font_id in [
            egui::FontId::proportional(14.0),
            egui::FontId::monospace(14.0),
        ] {
            let missing: Vec<char> = SYMBOLS
                .chars()
                .filter(|&glyph| !fonts.has_glyph(&font_id, glyph))
                .collect();
            assert!(
                missing.is_empty(),
                "no bundled {:?} font has {}",
                font_id.family,
                missing
                    .iter()
                    .map(|glyph| format!("U+{:04X} ({glyph})", u32::from(*glyph)))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    });
}
