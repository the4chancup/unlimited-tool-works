//! `PlayerSettings::apply_fpc_preset` and `strip_style`: the marker presets
//! on a `settings.toml`'s model (`fpc_strip_conflict`'s keys, the values the
//! row writes) and the `::fpc::check` inputs they give.

use super::*;

/// The hide preset over an authored `sleeves` of short: the preset's long
/// wins and the key is reported.
#[test]
fn the_hide_preset_overrides_an_authored_sleeves_and_reports_it() {
    let mut settings =
        PlayerSettings::parse("[appearance.strip]\nsleeves = \"short\"\n").expect("parses");
    assert_eq!(settings.get(SettingKey::Sleeves), Some(1), "authored short");
    let overridden = settings.apply_fpc_preset(&::fpc::preset(
        ::fpc::Preset::Hide,
        ::fpc::HideIds::CONVENTION,
    ));
    assert_eq!(overridden, ["appearance.strip.sleeves"]);
    assert_eq!(settings.get(SettingKey::Sleeves), Some(2), "preset long");
    assert_eq!(settings.get(SettingKey::Socks), Some(2), "preset short");
    assert_eq!(settings.get(SettingKey::Untucked), Some(0), "preset tucked");
    // The boots and gloves keys are the resolution's, not the preset's.
    assert_eq!(settings.boots_id, None);
    assert_eq!(settings.gloves_id, None);
}

/// An authored `socks` equal to the preset's is kept and not reported.
#[test]
fn an_authored_value_equal_to_the_preset_s_is_kept_and_unreported() {
    let mut settings =
        PlayerSettings::parse("[appearance.strip]\nsocks = \"short\"\n").expect("parses");
    let overridden = settings.apply_fpc_preset(&::fpc::preset(
        ::fpc::Preset::Hide,
        ::fpc::HideIds::CONVENTION,
    ));
    assert_eq!(overridden, Vec::<String>::new());
    assert_eq!(settings.get(SettingKey::Socks), Some(2));
}

/// A custom skin under the hide preset resets to 1 and is reported; any
/// other authored skin is left alone.
#[test]
fn a_custom_skin_resets_and_reports_where_another_skin_is_left_alone() {
    let mut settings =
        PlayerSettings::parse("[appearance]\nskin_color = \"custom\"\n").expect("parses");
    let overridden = settings.apply_fpc_preset(&::fpc::preset(
        ::fpc::Preset::Hide,
        ::fpc::HideIds::CONVENTION,
    ));
    assert_eq!(overridden, ["appearance.skin_color"]);
    assert_eq!(settings.get(SettingKey::SkinColor), Some(1));

    let mut settings =
        PlayerSettings::parse("[appearance]\nskin_color = \"medium\"\n").expect("parses");
    assert_eq!(
        settings.apply_fpc_preset(&::fpc::preset(
            ::fpc::Preset::Hide,
            ::fpc::HideIds::CONVENTION
        )),
        Vec::<String>::new(),
        "a preset skin is no conflict"
    );
    assert_eq!(settings.get(SettingKey::SkinColor), Some(3));
}

/// The partial-hide preset writes a custom skin (7): an authored preset skin is reported
/// and set to 7, an authored custom skin kept and not reported.
#[test]
fn a_partial_hide_preset_reports_a_preset_skin_and_keeps_a_custom_one() {
    let mut settings =
        PlayerSettings::parse("[appearance]\nskin_color = \"medium\"\n").expect("parses");
    let overridden = settings.apply_fpc_preset(&::fpc::preset(
        ::fpc::Preset::PartialHide,
        ::fpc::HideIds::CONVENTION,
    ));
    assert_eq!(overridden, ["appearance.skin_color"]);
    assert_eq!(settings.get(SettingKey::SkinColor), Some(7));

    let mut settings =
        PlayerSettings::parse("[appearance]\nskin_color = \"custom\"\n").expect("parses");
    assert_eq!(
        settings.apply_fpc_preset(&::fpc::preset(
            ::fpc::Preset::PartialHide,
            ::fpc::HideIds::CONVENTION
        )),
        Vec::<String>::new(),
        "an authored custom skin is the preset's own"
    );
    assert_eq!(settings.get(SettingKey::SkinColor), Some(7));
}

/// A default settings' strip style: every flag false — each absent key
/// takes its `KeySpec` default — and the given gloves ID carried.
#[test]
fn the_strip_style_of_a_default_settings_is_every_flag_off() {
    let style = PlayerSettings::default().strip_style(11);
    assert!(!style.inners_worn);
    assert!(!style.undershorts_worn);
    assert!(!style.wrist_taping);
    assert!(!style.ankle_taping);
    assert!(!style.gloves_checkbox);
    assert_eq!(style.gloves_id, 11);
    assert_eq!(style.skin_color, ::fpc::SkinColor::Preset);
}

/// Each key set alone turns on its own flag and no other: a hard-coded or
/// swapped flag fails here.
#[test]
fn the_strip_style_reads_each_flag_from_its_key() {
    // [inners, undershorts, wrist taping, ankle taping, gloves]
    for (line, flags) in [
        ("inners = \"normal\"", [true, false, false, false, false]),
        (
            "undershorts = \"short\"",
            [false, true, false, false, false],
        ),
        (
            "undershorts = \"short_winter_long\"",
            [false, true, false, false, false],
        ),
        (
            "wrist_taping = \"right\"",
            [false, false, true, false, false],
        ),
        (
            "wrist_taping = \"both\"",
            [false, false, true, false, false],
        ),
        ("ankle_taping = true", [false, false, false, true, false]),
        ("gloves = true", [false, false, false, false, true]),
    ] {
        let settings =
            PlayerSettings::parse(&format!("[appearance.strip]\n{line}\n")).expect("parses");
        let style = settings.strip_style(0);
        let read = [
            style.inners_worn,
            style.undershorts_worn,
            style.wrist_taping,
            style.ankle_taping,
            style.gloves_checkbox,
        ];
        assert_eq!(read, flags, "{line}");
    }
}

/// The hide preset's `socks` (short) and `untucked` (tucked) conflicts are
/// reported like `sleeves`'s: a file holding another value is named and
/// overwritten, the preset's own value kept and unreported.
#[test]
fn the_hide_preset_reports_socks_and_untucked_conflicts() {
    let mut settings =
        PlayerSettings::parse("[appearance.strip]\nsocks = \"standard\"\nuntucked = true\n")
            .expect("parses");
    let overridden = settings.apply_fpc_preset(&::fpc::preset(
        ::fpc::Preset::Hide,
        ::fpc::HideIds::CONVENTION,
    ));
    assert_eq!(
        overridden,
        ["appearance.strip.socks", "appearance.strip.untucked"]
    );
    assert_eq!(settings.get(SettingKey::Socks), Some(2), "preset short");
    assert_eq!(settings.get(SettingKey::Untucked), Some(0), "preset tucked");

    let mut settings =
        PlayerSettings::parse("[appearance.strip]\nsocks = \"short\"\nuntucked = false\n")
            .expect("parses");
    assert_eq!(
        settings.apply_fpc_preset(&::fpc::preset(
            ::fpc::Preset::Hide,
            ::fpc::HideIds::CONVENTION
        )),
        Vec::<String>::new(),
        "the preset's own values are no conflict"
    );
}

/// The show preset, which the compiler applies to an `fpc_off` folder,
/// writes its own strip (short sleeves, standard socks, untucked), not the
/// hide preset's, and reports a file holding the hide preset's values.
#[test]
fn the_show_preset_writes_its_own_strip_and_reports_the_hide_one() {
    let mut settings = PlayerSettings::parse(
        "[appearance.strip]\nsleeves = \"long\"\nsocks = \"short\"\nuntucked = false\n",
    )
    .expect("parses");
    let overridden = settings.apply_fpc_preset(&::fpc::preset(
        ::fpc::Preset::Unhide,
        ::fpc::HideIds::CONVENTION,
    ));
    assert_eq!(
        overridden,
        [
            "appearance.strip.sleeves",
            "appearance.strip.socks",
            "appearance.strip.untucked"
        ]
    );
    assert_eq!(settings.get(SettingKey::Sleeves), Some(1), "short");
    assert_eq!(settings.get(SettingKey::Socks), Some(0), "standard");
    assert_eq!(settings.get(SettingKey::Untucked), Some(1), "untucked");
}

/// The strip style of a file setting inners and wrist taping, the absent
/// keys at their defaults and the given gloves ID carried.
#[test]
fn the_strip_style_reads_the_file_s_keys_and_their_defaults() {
    let settings = PlayerSettings::parse(
        "[appearance.strip]\ninners = \"turtleneck\"\nwrist_taping = \"left\"\n",
    )
    .expect("parses");
    let style = settings.strip_style(11);
    assert!(style.inners_worn);
    assert!(style.wrist_taping);
    assert!(!style.undershorts_worn, "absent is off");
    assert!(!style.ankle_taping);
    assert!(!style.gloves_checkbox);
    assert_eq!(style.gloves_id, 11);
    assert_eq!(style.skin_color, ::fpc::SkinColor::Preset);

    let settings =
        PlayerSettings::parse("[appearance]\nskin_color = \"custom\"\n").expect("parses");
    assert_eq!(settings.strip_style(0).skin_color, ::fpc::SkinColor::Custom);
}
