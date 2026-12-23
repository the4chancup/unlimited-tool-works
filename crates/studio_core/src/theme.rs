//! The shared look: the fonts, the drafts' style and the `theme` setting's
//! application to the egui context. `install`
//! puts the one font set and the pinned style on a context: `run_gui` calls it
//! at window creation and every view test's harness calls it too, so a size a
//! test measures is the size a member sees. The spacing and both themes'
//! widget states are egui 0.36's, the look the drafts were reviewed in, but
//! for the light fills, each a step lighter than the grey that keeps the dark
//! fill's contrast with the panel, and the light panel itself, a darker grey
//! the boxes stand off. The rest of the presets stays egui's own
//! `Visuals` until the curated one lands, but for the error, warning and link
//! colours, GitHub's pairs in both themes, and the corner radii: one radius,
//! 2 points, on every corner egui or the suite draws.

use crate::settings::Theme;
use crate::status::NoticeKind;

/// Every colour the suite draws beyond egui's `Visuals`, one field each, with a
/// dark and a light instance picked by the theme ([`palette`]). Both instances
/// are this one struct, so a colour added to one and forgotten in the other
/// does not compile. A light value keeps the dark one's contrast against its
/// background; a colour drawn on a surface both themes share (the pitch, a
/// fill under its own text colour) is the same in both.
pub struct Palette {
    /// The success notices' bright green (the draft's `--success`). egui's
    /// `Visuals` has a warning colour and an error colour but no success one,
    /// so the suite carries its own. On the light theme a darker green: the
    /// dark one reads at a contrast of 2.2 on the light panel, where
    /// the darker one reads at 4.5 (the light theme's own link and warning
    /// colours are darker for the same reason).
    pub success: egui::Color32,
    /// The boots/gloves dialog's range end ID (the draft's
    /// `.boglo input.readout`): egui's weak grey on the box is as faded as a
    /// disabled field's text, which is barely readable. Its light value keeps
    /// the dark one's contrast, 6.2, on the light theme's faint box, where the
    /// dark grey itself would read at 2.4.
    pub readout: egui::Color32,
    /// A counted label's count under its limit (the draft's `.gen .count`, a
    /// disabled card label's `#5a5a5a`): quiet, so a count draws the eye only
    /// once the field reaches its limit. Its light value keeps the same quiet
    /// contrast, 2.5, on the light panel, where the dark grey itself would read
    /// at 6.1, as loud as the text.
    pub count_grey: egui::Color32,
    /// The resting text colour of the widgets in a disabled scope, before
    /// egui fades the whole scope to half opacity: a disabled button's,
    /// checkbox label's, combo's or number box's text. Darker than the
    /// resting text, so a disabled widget's text reads dimmer than the fade
    /// alone leaves it.
    pub disabled_text: egui::Color32,
    /// The fill that sets a list's team row apart from its player rows
    /// (the draft's `.trow` backdrop): a mid grey, so it lightens the
    /// dark list and darkens the light one by about the same contrast
    /// (1.2). 48 of 255 makes the dark list's `#0a0a0a` the draft's
    /// `#202020` (`.trow`'s `--faint`), and the light list's white
    /// grey 231.
    pub team_row_fill: egui::Color32,
    /// The positions grid's chosen C rating's fill, and a held side toggle's
    /// (the draft's `.sel.on.rc` `#5a5a5a`): the quiet grey a chosen rating or
    /// side gets where the accent would pull the eye. Its light value,
    /// `#c2c2c2`, stands off the light panel at 1.56, not at the dark grey's
    /// 2.5: at the grey that matched it (`#999999`) a held side read stronger
    /// than the light theme's controls around it. The light theme's text
    /// reads on it at 6.2.
    pub rating_c_fill: egui::Color32,
    /// The positions grid's chosen A rating's fill (the draft's `.sel.on.ra`
    /// `#129648`): a green deep enough to carry a white letter, where the
    /// theme's bright success green needed a dark one.
    pub rating_a_fill: egui::Color32,
    /// The letter on a chosen A rating's fill.
    pub rating_a_text: egui::Color32,
    /// The dark frame drawn inside a player appearance palette entry's square
    /// (the draft's `.swatch`), around the entry's own colour.
    pub swatch_edge: egui::Color32,
    /// The pitch lines' stroke: white at 20% opacity.
    pub pitch_lines: egui::Color32,
    /// A pitch marker's badge fill (`#242b2d`), and the captain mark's outline.
    pub badge_fill: egui::Color32,
    /// A join member's badge fill while join mode is armed (`#005c80`).
    pub join_fill: egui::Color32,
    /// The keeper's position text on the pitch's badges (`#ffde00`).
    pub keeper: egui::Color32,
    /// A defender's position text (`#00d2ff`).
    pub defender: egui::Color32,
    /// A midfielder's position text (`#57e42b`).
    pub midfielder: egui::Color32,
    /// A forward's position text (`#ff2c77`).
    pub forward: egui::Color32,
    /// The keeper's position text in the lineup lists, which sit on the
    /// panel: the pitch's `keeper` on the dark theme, and on the light one
    /// its hue darkened to read at 4.5 on the light panel, where the pitch's
    /// yellow reads at 1.17. The pitch keeps its own on its badges.
    pub lineup_keeper: egui::Color32,
    /// A defender's position text in the lineup lists, as `lineup_keeper`:
    /// the pitch's `defender` on the dark theme, darkened to read at 4.5 on
    /// the light one. The pitch keeps its own on its badges.
    pub lineup_defender: egui::Color32,
    /// A midfielder's position text in the lineup lists, as
    /// `lineup_keeper`: the pitch's `midfielder` on the dark theme, darkened
    /// to read at 4.5 on the light one. The pitch keeps its own on its
    /// badges.
    pub lineup_midfielder: egui::Color32,
    /// A forward's position text in the lineup lists, as `lineup_keeper`:
    /// the pitch's `forward` on the dark theme, darkened to read at 4.5 on
    /// the light one. The pitch keeps its own on its badges.
    pub lineup_forward: egui::Color32,
    /// The corner brackets around the open popover's marker and a swap's
    /// target (`#14fbff`), the screen's selection mark.
    pub selected_corners: egui::Color32,
    /// The corner brackets on every marker an armed assignment mode can take
    /// (`#ff4e7f`).
    pub candidate_corners: egui::Color32,
    /// The pitch's own text: the formation's name and a starter's overall,
    /// white as the game's, a name's colour where its codes give none, and a
    /// position past the table's.
    pub pitch_text: egui::Color32,
    /// The outline under Live AATF's pitch cross, so the cross stays seen over
    /// a portrait of its own colour.
    pub cross_outline: egui::Color32,
    /// Live AATF's pitch cross over a Warning's portrait: the dark theme's
    /// warning amber in both themes, because it sits on the turf and the
    /// badges, which do not follow the theme. The light theme's warning colour,
    /// darkened for the light panel, would read at 1.5 to 1.7 on PES 2021's
    /// turf bands, where this one reads at 2.9 to 3.3.
    pub pitch_warn: egui::Color32,
    /// Live AATF's pitch cross over an Error's portrait: the dark theme's
    /// error red in both themes, because it sits on the turf and the badges,
    /// which do not follow the theme. The light theme's error colour,
    /// darkened for the light panel, would read at 1.4 to 1.6 on PES 2021's
    /// turf bands, where this one reads at 2.2 to 2.5.
    pub pitch_error: egui::Color32,
    /// The captain mark's box over his portrait.
    pub captain_fill: egui::Color32,
    /// The captain mark's `C`.
    pub captain_text: egui::Color32,
    /// The pitch's darkening outside the areas a held starter is rated at:
    /// black at 60%, which leaves the turf at 40%.
    pub lit_dim: egui::Color32,
    /// A gold medal's badge outline, the game's gold name colour.
    pub medal_gold: egui::Color32,
    /// A silver medal's badge outline, its metal's colour.
    pub medal_silver: egui::Color32,
    /// A bronze medal's badge outline, darkened so a thin outline does not
    /// read as gold.
    pub medal_bronze: egui::Color32,
    /// The colour picker's marks on the colour field itself: the ring at the
    /// working colour's point and the bar at its hue.
    pub picker_marker: egui::Color32,
    /// The edge around the colour picker's marks, so they show on a light
    /// colour as on a dark one.
    pub picker_marker_edge: egui::Color32,
    /// The 4cc clover's ring, the rail's logo (`#129648`). The cup's mark is
    /// drawn in its own colours, so its light value is the dark one.
    pub clover_ring: egui::Color32,
    /// The 4cc clover's four leaves inside its ring (`#8cc642`). Like the
    /// ring, they are the cup's mark, so the light value is the dark one.
    pub clover_leaf: egui::Color32,
    /// An export grid cell checked through its files (the draft's
    /// `fullOk`, `#800080`). A fill under its own text colour, so the same
    /// in both themes, as every grid fill is.
    pub grid_full_ok: egui::Color32,
    /// An export grid cell checked from an archive's listing alone (the
    /// draft's `partialOk`, `#3278dc`).
    pub grid_partial_ok: egui::Color32,
    /// An export grid cell compiled (the draft's `done`, `#008000`).
    pub grid_done: egui::Color32,
    /// An export grid cell's Sizes fill at or under a kind's first threshold
    /// (the draft's `SIZE_GREEN`, `#3fb950`). A fill under its own text
    /// colour, so the same in both themes, as every grid fill is.
    pub grid_size_small: egui::Color32,
    /// An export grid cell's Sizes fill at a kind's second threshold (the
    /// draft's `SIZE_AMBER`, `#d29922`), as `grid_size_small`.
    pub grid_size_middle: egui::Color32,
    /// An export grid cell's Sizes fill at or over a kind's third threshold
    /// (the draft's `SIZE_RED`, `#f85149`), as `grid_size_small`.
    pub grid_size_large: egui::Color32,
    /// The text on a light export grid cell (the draft's `labelColour`,
    /// `#1b1b1b`): a soft dark grey, chosen by the cell's own fill, not the
    /// theme.
    pub grid_text_dark: egui::Color32,
    /// The text on a dark export grid cell (`#dcdcdc`), as `grid_text_dark`.
    pub grid_text_light: egui::Color32,
    /// The drafts' `--faint` (`#202020`), a fill barely off the panel: an
    /// export grid position the export leaves empty, the Squad table's
    /// lines. egui's own `faint_bg_color` is added to what it covers, so it
    /// all but vanishes on a black table. Its light value keeps the dark
    /// one's contrast with its panel, 1.06.
    pub faint_fill: egui::Color32,
    /// A blocked export grid cell's dashed edge and text (`#8c2a2a`): its
    /// export will not compile. The draft is dark only and no lighter red
    /// of this hue reaches the dark one's contrast on the light panel, so
    /// the light value is the dark one.
    pub grid_blocked: egui::Color32,
    /// The fill of an export grid row that is off, its label's and its
    /// cells' (the draft's `OFF`, `#333333`). The row fades into the panel,
    /// so each theme has its own value.
    pub grid_off: egui::Color32,
    /// The text on `grid_off`, and an off row's ID (`#6e6e6e`), as
    /// `grid_off`.
    pub grid_off_text: egui::Color32,
    /// An export map's lines and stripes for the players' and the referees'
    /// folders (the draft's `--players`, `#3987e5`). The map's five colours
    /// tell its kinds apart and carry no text, so each is the same in both
    /// themes.
    pub map_players: egui::Color32,
    /// An export map's boots and gloves folders (the draft's `--boots`,
    /// `#d95926`), as `map_players`.
    pub map_items: egui::Color32,
    /// An export map's kits (the draft's `--kits`, `#199e70`), as
    /// `map_players`.
    pub map_kits: egui::Color32,
    /// An export map's team files, the Note among them (the draft's
    /// `--plain`, `#8a8a8a`), as `map_players`.
    pub map_team_files: egui::Color32,
    /// What an upgrade leaves out, in an export map (the draft's `--out`,
    /// `#8c2a2a`), as `map_players`.
    pub map_left_out: egui::Color32,
    /// The fill a search hit gets in the help window (the drafts' `.help-win
    /// .hl` and `tr.highlight` green): the jumped-to paragraph's frame and the
    /// marked catalog row. Not the selection blue, which marks a choice. Its
    /// light value keeps the dark one's contrast with its panel, 1.41.
    pub search_hit: egui::Color32,
}

impl Palette {
    /// The dark theme's colours, the default look.
    pub const DARK: Palette = Palette {
        success: egui::Color32::from_rgb(0x3f, 0xb9, 0x50),
        readout: egui::Color32::from_gray(0xa0),
        count_grey: egui::Color32::from_rgb(0x5a, 0x5a, 0x5a),
        // egui's fade draws the resting text, 180, at a measured `#6c6c6c`
        // over the dark panel's 27; 134 lands at the drafts' measured
        // `#555555` to `#5a5a5a`.
        disabled_text: egui::Color32::from_gray(134),
        team_row_fill: egui::Color32::from_rgba_unmultiplied_const(127, 127, 127, 48),
        rating_c_fill: egui::Color32::from_rgb(0x5a, 0x5a, 0x5a),
        rating_a_fill: egui::Color32::from_rgb(0x12, 0x96, 0x48),
        rating_a_text: egui::Color32::WHITE,
        swatch_edge: egui::Color32::BLACK,
        pitch_lines: egui::Color32::from_rgba_unmultiplied_const(255, 255, 255, 51),
        badge_fill: egui::Color32::from_rgb(0x24, 0x2b, 0x2d),
        join_fill: egui::Color32::from_rgb(0x00, 0x5c, 0x80),
        keeper: egui::Color32::from_rgb(0xff, 0xde, 0x00),
        defender: egui::Color32::from_rgb(0x00, 0xd2, 0xff),
        midfielder: egui::Color32::from_rgb(0x57, 0xe4, 0x2b),
        forward: egui::Color32::from_rgb(0xff, 0x2c, 0x77),
        lineup_keeper: egui::Color32::from_rgb(0xff, 0xde, 0x00),
        lineup_defender: egui::Color32::from_rgb(0x00, 0xd2, 0xff),
        lineup_midfielder: egui::Color32::from_rgb(0x57, 0xe4, 0x2b),
        lineup_forward: egui::Color32::from_rgb(0xff, 0x2c, 0x77),
        selected_corners: egui::Color32::from_rgb(0x14, 0xfb, 0xff),
        candidate_corners: egui::Color32::from_rgb(0xff, 0x4e, 0x7f),
        pitch_text: egui::Color32::WHITE,
        cross_outline: egui::Color32::BLACK,
        pitch_warn: egui::Color32::from_rgb(0xd2, 0x99, 0x22),
        pitch_error: egui::Color32::from_rgb(0xf8, 0x51, 0x49),
        captain_fill: egui::Color32::WHITE,
        captain_text: egui::Color32::BLACK,
        lit_dim: egui::Color32::from_black_alpha(153),
        medal_gold: egui::Color32::from_rgb(0xcc, 0x99, 0x00),
        medal_silver: egui::Color32::from_rgb(0xc0, 0xc0, 0xc0),
        medal_bronze: egui::Color32::from_rgb(0x8c, 0x4a, 0x20),
        picker_marker: egui::Color32::WHITE,
        picker_marker_edge: egui::Color32::BLACK,
        clover_ring: egui::Color32::from_rgb(0x12, 0x96, 0x48),
        clover_leaf: egui::Color32::from_rgb(0x8c, 0xc6, 0x42),
        grid_full_ok: egui::Color32::from_rgb(0x80, 0x00, 0x80),
        grid_partial_ok: egui::Color32::from_rgb(0x32, 0x78, 0xdc),
        grid_done: egui::Color32::from_rgb(0x00, 0x80, 0x00),
        grid_size_small: egui::Color32::from_rgb(0x3f, 0xb9, 0x50),
        grid_size_middle: egui::Color32::from_rgb(0xd2, 0x99, 0x22),
        grid_size_large: egui::Color32::from_rgb(0xf8, 0x51, 0x49),
        grid_text_dark: egui::Color32::from_gray(0x1b),
        grid_text_light: egui::Color32::from_gray(0xdc),
        faint_fill: egui::Color32::from_gray(0x20),
        grid_blocked: egui::Color32::from_rgb(0x8c, 0x2a, 0x2a),
        grid_off: egui::Color32::from_gray(0x33),
        grid_off_text: egui::Color32::from_gray(0x6e),
        map_players: egui::Color32::from_rgb(0x39, 0x87, 0xe5),
        map_items: egui::Color32::from_rgb(0xd9, 0x59, 0x26),
        map_kits: egui::Color32::from_rgb(0x19, 0x9e, 0x70),
        map_team_files: egui::Color32::from_gray(0x8a),
        map_left_out: egui::Color32::from_rgb(0x8c, 0x2a, 0x2a),
        search_hit: egui::Color32::from_rgb(0x2a, 0x3a, 0x1e),
    };

    /// The light theme's colours. Only the ones drawn on the theme's own panel
    /// differ from the dark ones; the rest sit on a surface both themes share.
    /// Each is written out rather than copied from `DARK`, so a colour added
    /// to the struct is a compile error here until it has a light value.
    pub const LIGHT: Palette = Palette {
        success: egui::Color32::from_rgb(0x1a, 0x7e, 0x37),
        readout: egui::Color32::from_gray(0x5b),
        count_grey: egui::Color32::from_gray(0x99),
        // The light resting text unchanged: the drafts are dark only, so the
        // light theme keeps egui's fade.
        disabled_text: egui::Color32::from_gray(60),
        team_row_fill: egui::Color32::from_rgba_unmultiplied_const(127, 127, 127, 48),
        rating_c_fill: egui::Color32::from_gray(0xc2),
        rating_a_fill: egui::Color32::from_rgb(0x12, 0x96, 0x48),
        rating_a_text: egui::Color32::WHITE,
        swatch_edge: egui::Color32::BLACK,
        pitch_lines: egui::Color32::from_rgba_unmultiplied_const(255, 255, 255, 51),
        badge_fill: egui::Color32::from_rgb(0x24, 0x2b, 0x2d),
        join_fill: egui::Color32::from_rgb(0x00, 0x5c, 0x80),
        keeper: egui::Color32::from_rgb(0xff, 0xde, 0x00),
        defender: egui::Color32::from_rgb(0x00, 0xd2, 0xff),
        midfielder: egui::Color32::from_rgb(0x57, 0xe4, 0x2b),
        forward: egui::Color32::from_rgb(0xff, 0x2c, 0x77),
        lineup_keeper: egui::Color32::from_rgb(0x7f, 0x6d, 0x00),
        lineup_defender: egui::Color32::from_rgb(0x00, 0x77, 0x92),
        lineup_midfielder: egui::Color32::from_rgb(0x2c, 0x7d, 0x13),
        lineup_forward: egui::Color32::from_rgb(0xd0, 0x22, 0x60),
        selected_corners: egui::Color32::from_rgb(0x14, 0xfb, 0xff),
        candidate_corners: egui::Color32::from_rgb(0xff, 0x4e, 0x7f),
        pitch_text: egui::Color32::WHITE,
        cross_outline: egui::Color32::BLACK,
        pitch_warn: egui::Color32::from_rgb(0xd2, 0x99, 0x22),
        pitch_error: egui::Color32::from_rgb(0xf8, 0x51, 0x49),
        captain_fill: egui::Color32::WHITE,
        captain_text: egui::Color32::BLACK,
        lit_dim: egui::Color32::from_black_alpha(153),
        medal_gold: egui::Color32::from_rgb(0xcc, 0x99, 0x00),
        medal_silver: egui::Color32::from_rgb(0xc0, 0xc0, 0xc0),
        medal_bronze: egui::Color32::from_rgb(0x8c, 0x4a, 0x20),
        picker_marker: egui::Color32::WHITE,
        picker_marker_edge: egui::Color32::BLACK,
        clover_ring: egui::Color32::from_rgb(0x12, 0x96, 0x48),
        clover_leaf: egui::Color32::from_rgb(0x8c, 0xc6, 0x42),
        grid_full_ok: egui::Color32::from_rgb(0x80, 0x00, 0x80),
        grid_partial_ok: egui::Color32::from_rgb(0x32, 0x78, 0xdc),
        grid_done: egui::Color32::from_rgb(0x00, 0x80, 0x00),
        grid_size_small: egui::Color32::from_rgb(0x3f, 0xb9, 0x50),
        grid_size_middle: egui::Color32::from_rgb(0xd2, 0x99, 0x22),
        grid_size_large: egui::Color32::from_rgb(0xf8, 0x51, 0x49),
        grid_text_dark: egui::Color32::from_gray(0x1b),
        grid_text_light: egui::Color32::from_gray(0xdc),
        faint_fill: egui::Color32::from_gray(234),
        grid_blocked: egui::Color32::from_rgb(0x8c, 0x2a, 0x2a),
        grid_off: egui::Color32::from_gray(0xde),
        grid_off_text: egui::Color32::from_gray(0x8a),
        map_players: egui::Color32::from_rgb(0x39, 0x87, 0xe5),
        map_items: egui::Color32::from_rgb(0xd9, 0x59, 0x26),
        map_kits: egui::Color32::from_rgb(0x19, 0x9e, 0x70),
        map_team_files: egui::Color32::from_gray(0x8a),
        map_left_out: egui::Color32::from_rgb(0x8c, 0x2a, 0x2a),
        search_hit: egui::Color32::from_rgb(0xa7, 0xdb, 0x80),
    };
}

/// The palette of the theme `visuals` draw: [`Palette::LIGHT`] on a light
/// theme, else [`Palette::DARK`].
pub fn palette(visuals: &egui::Visuals) -> &'static Palette {
    if visuals.dark_mode {
        &Palette::DARK
    } else {
        &Palette::LIGHT
    }
}

/// The tint that draws an image in its own colours (egui multiplies an
/// image's texels by it). Not a palette field: it is the same whatever the
/// theme, and nothing is drawn in it.
pub const NO_TINT: egui::Color32 = egui::Color32::WHITE;

/// The text style a modal or floating window's title draws in (the drafts'
/// `.window .title`): proportional 14, where `Heading`, a page's heading
/// (the drafts' `h2`), is 15. `install` registers it on both themes; draw a
/// title with [`window_title_text`].
fn window_title_style() -> egui::TextStyle {
    egui::TextStyle::Name("window_title".into())
}

/// `text` as a window's title, the drafts' `.window .title`: in
/// `window_title_style`'s 14 points, the draft's `var(--strong)` the strong
/// text colour. An `egui::Window` takes it as its title, which its title
/// bar would otherwise draw in `Heading`; a modal draws it through
/// `widgets::modal`, centred over the dialog.
pub fn window_title_text(text: impl Into<egui::RichText>) -> egui::RichText {
    text.into().strong().text_style(window_title_style())
}

/// The colour a notice's text is drawn in: its kind's bright colour, since a
/// notice is seen, not found.
pub fn notice_color(kind: NoticeKind, visuals: &egui::Visuals) -> egui::Color32 {
    match kind {
        NoticeKind::Success => palette(visuals).success,
        NoticeKind::Info => visuals.hyperlink_color,
        NoticeKind::Warning => visuals.warn_fg_color,
        NoticeKind::Error => visuals.error_fg_color,
    }
}

/// `colour` itself when it reads at a contrast of 4.5 or more against
/// `background`. Otherwise `colour` darkened until it does: each
/// channel's linear-light value scaled by one factor toward black,
/// which keeps the hue, and the factor is the largest that passes.
/// Meant for a light `background`, where a colour drawn as it is can
/// vanish (a white name code on the light theme's panel).
pub fn darkened_to_read(colour: egui::Color32, background: egui::Color32) -> egui::Color32 {
    if contrast(colour, background) >= 4.5 {
        return colour;
    }
    // Scaling every channel's linear value by `factor` scales the
    // luminance by it. The colour ends darker than a light background,
    // so the luminance reading at 4.5 against it solves the ratio.
    let target = (luminance(background) + 0.05) / 4.5 - 0.05;
    let mut factor = (target / luminance(colour)).clamp(0.0, 1.0);
    // The round to a channel's step can leave the produced colour a hair
    // under 4.5: ease the factor down until what is drawn passes.
    for _ in 0..16 {
        let darkened = scaled(colour, factor);
        if contrast(darkened, background) >= 4.5 {
            return darkened;
        }
        factor *= 0.99;
    }
    scaled(colour, factor)
}

/// The WCAG contrast ratio of two opaque colours: the lighter one's
/// relative luminance plus 0.05 over the darker one's plus 0.05.
pub fn contrast(a: egui::Color32, b: egui::Color32) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// `colour`'s WCAG relative luminance: the channels in linear light,
/// weighted.
fn luminance(colour: egui::Color32) -> f64 {
    0.2126 * srgb_to_linear(colour.r())
        + 0.7152 * srgb_to_linear(colour.g())
        + 0.0722 * srgb_to_linear(colour.b())
}

/// A channel's sRGB byte in linear light, 0.0 to 1.0.
fn srgb_to_linear(channel: u8) -> f64 {
    let srgb = f64::from(channel) / 255.0;
    if srgb <= 0.04045 {
        srgb / 12.92
    } else {
        ((srgb + 0.055) / 1.055).powf(2.4)
    }
}

/// A channel's linear value back to its sRGB byte, the nearest step.
fn linear_to_srgb(linear: f64) -> u8 {
    let srgb = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (srgb * 255.0).round().clamp(0.0, 255.0) as u8
}

/// `colour` scaled toward black in linear light by `factor`: each
/// channel's linear value times `factor`, back to sRGB.
fn scaled(colour: egui::Color32, factor: f64) -> egui::Color32 {
    egui::Color32::from_rgb(
        linear_to_srgb(srgb_to_linear(colour.r()) * factor),
        linear_to_srgb(srgb_to_linear(colour.g()) * factor),
        linear_to_srgb(srgb_to_linear(colour.b()) * factor),
    )
}

/// The edge a filled control draws inside its box at rest: `fill` with 30
/// on each channel on the dark theme, 30 off on the light one (each
/// saturating; the alpha kept), so an empty box still reads as a control
/// on the panel. The widgets' resting stroke (`inactive.bg_stroke`) is
/// this colour on the resting fill, and a control that paints a fill of
/// its own (the checked box's selection blue, a palette fill) edges it
/// with the same 30. An unheld toggle side has no fill of its own; it
/// takes [`unheld_edge`].
pub fn edge_color(visuals: &egui::Visuals, fill: egui::Color32) -> egui::Color32 {
    let channel = |value: u8| {
        if visuals.dark_mode {
            value.saturating_add(30)
        } else {
            value.saturating_sub(30)
        }
    };
    egui::Color32::from_rgba_unmultiplied(
        channel(fill.r()),
        channel(fill.g()),
        channel(fill.b()),
        fill.a(),
    )
}

/// The edge an unheld toggle side draws at rest: the panel 15 lighter
/// on the dark theme, 15 darker on the light one (each channel
/// saturating, the alpha kept), `#2a2a2a` on the dark `#1b1b1b` panel.
/// An unheld side has no fill of its own, so its edge rises from the
/// panel behind it — the quietest edge — where a held side's rises
/// from its fill ([`edge_color`]).
pub fn unheld_edge(visuals: &egui::Visuals) -> egui::Color32 {
    let channel = |value: u8| {
        if visuals.dark_mode {
            value.saturating_add(15)
        } else {
            value.saturating_sub(15)
        }
    };
    let panel = visuals.panel_fill;
    egui::Color32::from_rgba_unmultiplied(
        channel(panel.r()),
        channel(panel.g()),
        channel(panel.b()),
        panel.a(),
    )
}

/// The one corner radius everything drawn with corners rounds by, the
/// drafts' `border-radius: 2px`: `install` pins it on every radius egui
/// draws (the window's, the menu's and each widget state's), and the
/// suite's own painter and frame calls read the style's value, so a
/// widget added later cannot bring a number of its own.
const CORNER_RADIUS: u8 = 2;

/// Applies the common `theme` setting to `ctx` through `Context::set_theme`: the setting,
/// never the system's theme, decides, so a member on a light desktop still gets the dark
/// default.
pub(crate) fn apply(ctx: &egui::Context, theme: Theme) {
    ctx.set_theme(match theme {
        Theme::Dark => egui::ThemePreference::Dark,
        Theme::Light => egui::ThemePreference::Light,
    });
}

/// Installs the suite's look on `ctx`: the fonts (`install_fonts`), the
/// drafts' style and the passes a frame may lay out in. `run_gui` calls it
/// at window creation and every view test's harness calls it too, so a
/// size a test measures is the size a member sees.
/// The spacing and both themes' widget states are egui 0.36's (the light
/// fills, `widgets_light`, and the dark strong text, `widgets_dark`, aside),
/// the look the drafts the GUI is built from
/// were reviewed in: 0.37 moved them (the button
/// padding to 8 by 2, the controls to 20 high, the dark buttons to grey 50
/// with text at 215), so `install` pins them on both themes itself and an egui
/// upgrade cannot move the approved look.
#[cfg(not(target_arch = "wasm32"))]
pub fn install(ctx: &egui::Context) {
    install_fonts(ctx);
    // Three passes a frame at most, not egui's two: a new `Grid` discards the
    // first for its own sizing, so a view that lays out from the widths a
    // pass measured (the Save editor's player columns) needs a third
    // to discard the second, which was laid out on the sizing pass's widths.
    ctx.options_mut(|options| {
        options.max_passes = std::num::NonZeroUsize::new(3).expect("3 is not zero");
    });
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        ctx.style_mut_of(theme, |style| {
            style.spacing.button_padding = egui::vec2(4.0, 1.0);
            style.spacing.interact_size = egui::vec2(40.0, 18.0);
            // An open dropdown's list scrolls past 300 points (the drafts'
            // `.combo-pop > div`), where egui's 200 cramped a save's 220
            // teams. Not taller: 300 is the tallest list that still opens
            // below or above any dropdown of the default 1280 x 780 window,
            // where egui would otherwise open it beside or over the box.
            style.spacing.combo_height = 300.0;
            // The drafts' text sizes (the stylesheet's `.small`, body, `.mono`,
            // `h2` and `.window .title`), where egui defaults to 9, 13, 13, 13
            // and 18: at those every approved width and row moves.
            for (text_style, font_id) in [
                (egui::TextStyle::Small, egui::FontId::proportional(11.0)),
                (egui::TextStyle::Body, egui::FontId::proportional(12.5)),
                (egui::TextStyle::Button, egui::FontId::proportional(12.5)),
                (egui::TextStyle::Monospace, egui::FontId::monospace(12.0)),
                (egui::TextStyle::Heading, egui::FontId::proportional(15.0)),
                (window_title_style(), egui::FontId::proportional(14.0)),
            ] {
                style.text_styles.insert(text_style, font_id);
            }
            // 0.37 leaves windows and menus at 6 points; the one radius
            // covers them too.
            style.visuals.window_corner_radius = egui::CornerRadius::same(CORNER_RADIUS);
            style.visuals.menu_corner_radius = egui::CornerRadius::same(CORNER_RADIUS);
            match theme {
                egui::Theme::Dark => {
                    style.visuals.widgets = widgets_dark();
                    // GitHub's pairs for both themes (the light values
                    // below): egui's #FF0000, fully saturated, glares on
                    // the dark panel although it reads at only 4.3
                    // there, its orange stands too close to that red,
                    // and its light link blue reads at 2.8 on egui's own
                    // 248 light panel.
                    style.visuals.error_fg_color = egui::Color32::from_rgb(0xF8, 0x51, 0x49);
                    style.visuals.warn_fg_color = egui::Color32::from_rgb(0xD2, 0x99, 0x22);
                    style.visuals.hyperlink_color = egui::Color32::from_rgb(0x58, 0xA6, 0xFF);
                }
                egui::Theme::Light => {
                    // Grey 240, darker than egui's 248, so the boxes
                    // stand off the panel; a text box nearly white.
                    style.visuals.panel_fill = egui::Color32::from_gray(240);
                    style.visuals.window_fill = egui::Color32::from_gray(240);
                    style.visuals.text_edit_bg_color = Some(egui::Color32::from_gray(253));
                    style.visuals.widgets = widgets_light();
                    // The light values of the same three pairs: the
                    // amber and the success green (the palette's) are
                    // GitHub's darkened by `darkened_to_read`'s rule on
                    // this panel, the red and the blue GitHub's as they
                    // are, each reading at 4.5 or more on it, where
                    // egui's light orange and link blue read at 2.8 on
                    // egui's own 248 panel.
                    style.visuals.error_fg_color = egui::Color32::from_rgb(0xD1, 0x24, 0x2F);
                    style.visuals.warn_fg_color = egui::Color32::from_rgb(0x95, 0x63, 0x00);
                    style.visuals.hyperlink_color = egui::Color32::from_rgb(0x09, 0x69, 0xDA);
                }
            }
        });
    }
}

/// egui 0.36.1's `Widgets::dark()`, field for field but for the pressed
/// state's text colour (the strong text colour, below), the resting
/// state's background stroke and the corner radii, `CORNER_RADIUS` on
/// every state (0.36 rounded a hovered widget to 3). The resting stroke,
/// none in egui, is a filled control's edge: its fill 30 lighter, `#5a5a5a`
/// on the resting 60, so an empty box still reads as a control on the
/// panel; an unheld toggle side takes [`unheld_edge`]. The drafts'
/// stylesheet draws widgets in these colors, and 0.37's `Widgets::dark()`
/// moved them (the buttons to grey 50 with text at 215, the radii to 4
/// to 6 points), so it cannot supply them.
#[cfg(not(target_arch = "wasm32"))]
fn widgets_dark() -> egui::style::Widgets {
    egui::style::Widgets {
        noninteractive: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(27),
            bg_fill: egui::Color32::from_gray(27),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
            fg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(140)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        inactive: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(60),
            bg_fill: egui::Color32::from_gray(60),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(90)),
            fg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(180)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        hovered: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(70),
            bg_fill: egui::Color32::from_gray(70),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(150)),
            fg_stroke: egui::Stroke::new(1.5, egui::Color32::from_gray(240)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        active: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(55),
            bg_fill: egui::Color32::from_gray(55),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::WHITE),
            // egui's strong text colour is this colour, so every title and
            // collapsing header's title takes the drafts' `--strong` (220)
            // here, not egui's white. A pressed widget's text, and whatever
            // else egui draws in a pressed widget's foreground, takes it too.
            fg_stroke: egui::Stroke::new(2.0, egui::Color32::from_gray(220)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        open: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(45),
            bg_fill: egui::Color32::from_gray(27),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
            fg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(210)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
    }
}

/// egui 0.36.1's `Widgets::light()`, field for field but for the fills, the
/// resting state's background stroke and the corner radii, `CORNER_RADIUS`
/// on every state, for the same reason as `widgets_dark`: 0.37's
/// `Widgets::light()` rounded every
/// state to 6 points, which is not the look the drafts were reviewed in.
/// The noninteractive fills are the panel's own grey (240). The rest are
/// near the dark states' contrast with their panel instead of
/// 0.36's greys, whose resting 230 reads at 1.10 on the 240 panel, where the
/// dark 60 reads at 1.56 on 27, and left a resting checkbox, radio button or
/// number box all but invisible. The resting, hovered and pressed fills are
/// each a step lighter than the grey of the dark contrast (194, 180 and 201),
/// all three by the same 31 so the states stay as far apart: at the matched
/// contrast the grey boxes read too dark beside the white text boxes.
/// The resting stroke, none in egui, is the light theme's own rule for a
/// control's edge: its fill 30 darker (195 on the resting 225), the dark
/// theme's edge lightened instead.
#[cfg(not(target_arch = "wasm32"))]
fn widgets_light() -> egui::style::Widgets {
    egui::style::Widgets {
        noninteractive: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(240),
            bg_fill: egui::Color32::from_gray(240),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(190)),
            fg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(80)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        inactive: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(225),
            bg_fill: egui::Color32::from_gray(225),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(195)),
            fg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(60)),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        hovered: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(211),
            bg_fill: egui::Color32::from_gray(211),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(105)),
            fg_stroke: egui::Stroke::new(1.5, egui::Color32::BLACK),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        active: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(232),
            bg_fill: egui::Color32::from_gray(232),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::BLACK),
            fg_stroke: egui::Stroke::new(2.0, egui::Color32::BLACK),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
        open: egui::style::WidgetVisuals {
            weak_bg_fill: egui::Color32::from_gray(216),
            bg_fill: egui::Color32::from_gray(220),
            bg_stroke: egui::Stroke::new(1.0, egui::Color32::from_gray(160)),
            fg_stroke: egui::Stroke::new(1.0, egui::Color32::BLACK),
            corner_radius: egui::CornerRadius::same(CORNER_RADIUS),
            expansion: 0.0,
        },
    }
}

/// Registers the suite's fonts on `ctx`: proportional text resolves from
/// Roboto Flex, the symbols font, the icon font, `egui-icons` and egui's two
/// emoji fonts, in that order, and monospace from egui's Hack, then the same
/// six. The body font
/// `"Roboto Flex"` (the file `resources/fonts/RobotoFlex-Regular.ttf`
/// bundles) is first because a member's text must resolve from it before
/// any other font. The symbols font `"symbols"`
/// (`resources/fonts/symbols.ttf`: the →, ✔, ⏷ and the like the views draw
/// that Roboto Flex lacks) follows it, so the body font keeps every
/// character it has. The symbols are a file of their own, not glyphs of the
/// icon font, because that file's vertical metrics are the body font's: egui
/// centres a later font's line height on the body font's, so in the icon
/// font's metrics a symbol would sit off the text's baseline. The icon font
/// `"icons"` (the suite's own, `resources/fonts/icons.ttf`;
/// `crate::icons` names its glyphs) comes ahead of egui's own icons, so the
/// icon codepoints come from it, and is its own `icons` family too. The
/// `label` family is `"Roboto Flex Semibold"`
/// (`resources/fonts/RobotoFlex-Semibold.ttf`), then the proportional chain:
/// the Tactics pitch's formation name and the status bar's notices, the two
/// texts the suite draws in a heavier weight (the name to match the game's
/// stroke, a notice so it is easier to see). Every build that has
/// `studio_core` has egui's default fonts, through its `eframe` dependency's
/// `default_fonts`, and egui's two monochrome emoji fonts,
/// `"NotoEmoji-Regular"` and `"emoji-icon-font"`, through the workspace's
/// `monochrome_emoji_fonts`: they end every chain, after `egui-icons`, so
/// what a member types (a team's or a player's name) falls back to them
/// before the system's fonts. The system fallback finds a font for a letter
/// of another script, but for a symbol of no script it asks only the
/// generic families, and on Windows none of them has `☆`, `！` or `Ｕ`,
/// which cup teams' names hold; `"emoji-icon-font"` has all three, the same
/// glyphs on every machine. Installed fonts resolve
/// before the system fallback eframe registers (`Context::set_fonts` replaces the
/// definitions only, not the context's font providers); `set_fonts` replaces the
/// whole font set, so the definitions start from egui's defaults and add ours.
/// Native only for now: Studio Web's frontend calls it when that exists.
#[cfg(not(target_arch = "wasm32"))]
fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Roboto Flex".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../resources/fonts/RobotoFlex-Regular.ttf"
        ))),
    );
    fonts.font_data.insert(
        "icons".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../resources/fonts/icons.ttf"
        ))),
    );
    fonts.font_data.insert(
        "symbols".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../resources/fonts/symbols.ttf"
        ))),
    );
    // The body font, then the symbols and the icons, take Ubuntu-Light's place
    // in every family, not only the proportional one: monospace falls back to
    // them for what Hack lacks, and a family naming a `font_data` key that is
    // not there panics in `fonts_for_family`.
    fonts.font_data.remove("Ubuntu-Light");
    for names in fonts.families.values_mut() {
        if let Some(light) = names.iter().position(|name| name == "Ubuntu-Light") {
            names.splice(
                light..=light,
                ["Roboto Flex", "symbols", "icons"].map(str::to_owned),
            );
        }
    }
    fonts.families.insert(
        egui::FontFamily::Name("icons".into()),
        vec!["icons".to_owned()],
    );
    fonts.font_data.insert(
        "Roboto Flex Semibold".to_owned(),
        std::sync::Arc::new(egui::FontData::from_static(include_bytes!(
            "../../../resources/fonts/RobotoFlex-Semibold.ttf"
        ))),
    );
    // The semibold first, then the body text's own chain for what it lacks.
    let mut label = vec!["Roboto Flex Semibold".to_owned()];
    label.extend_from_slice(
        fonts
            .families
            .get(&egui::FontFamily::Proportional)
            .expect("egui's default fonts define the proportional family"),
    );
    fonts
        .families
        .insert(egui::FontFamily::Name("label".into()), label);
    ctx.set_fonts(fonts);
}

#[cfg(test)]
mod tests;
