//! Each page read whole: every text it draws, row by row, and the
//! horizontal separators between them. The lists follow the draft's pages;
//! the values in them are the shipped templates'.

use super::start::separator_ys;
use super::tiers::{click_role, section_fill};
use super::*;

/// A horizontal separator among a page's rows.
const SEPARATOR: &str = "--------";

/// A tier's expander header.
const EXPANDER: &str = "Stat targets, free cards and conditions";

/// The rows `frame` draws inside `area`, top to bottom: a row's texts from
/// left to right, joined by ` | `, or `SEPARATOR`. A text field and a number
/// read as their value, a picture and a color field as the name a screen
/// reader gives them, and a checkbox with no text beside it as `☐`.
fn rows(window: &Headless, frame: &Frame, area: egui::Rect) -> Vec<String> {
    let texts = frame
        .nodes
        .iter()
        .filter(|node| node.role() != Role::TextRun)
        .filter_map(|node| {
            let bounds = node.bounds()?;
            let text = if node.role() == Role::CheckBox && bounds.x1 - bounds.x0 < 20.0 {
                "☐"
            } else {
                node.value().or_else(|| node.label())?
            };
            Some((bounds, first_sentence(text).trim_start()))
        });
    let lines = separator_ys(window, frame).into_iter().map(|y| {
        let y = f64::from(y);
        let bounds = accesskit::Rect::new(f64::from(area.left()), y, f64::from(area.right()), y);
        (bounds, SEPARATOR)
    });
    let mut found: Vec<(accesskit::Rect, &str)> = texts
        .chain(lines)
        .filter(|(bounds, _)| {
            bounds.x0 >= f64::from(area.left())
                && bounds.y0 > f64::from(area.top())
                && bounds.y1 < f64::from(area.bottom())
        })
        .collect();
    found.sort_by(|a, b| a.0.y0.total_cmp(&b.0.y0));
    // Texts beside each other overlap in height. Two rows touch at most: a
    // checklist's heading and the line under it stand without a gap.
    found
        .chunk_by_mut(|a, b| b.0.y0 < a.0.y1 - 1.0)
        .map(|row| {
            row.sort_by(|a, b| a.0.x0.total_cmp(&b.0.x0));
            let texts: Vec<&str> = row.iter().map(|(_, text)| *text).collect();
            texts.join(" | ")
        })
        .collect()
}

/// `text`'s first line, cut after its first sentence when it holds several.
fn first_sentence(text: &str) -> &str {
    let line = text.lines().next().unwrap_or_default();
    match line.find(". ") {
        Some(end) if line.ends_with('.') => &line[..=end],
        _ => line,
    }
}

/// The rows of `section`'s page over the start page's template `name`, or
/// over Blank for "New ruleset", with the first tier's expander open when
/// `expanded`. The window is tall enough to draw the whole page.
fn page_rows(name: &str, section: Section, expanded: bool) -> Vec<String> {
    let (ctx, _events, _window, mut view) = fresh();
    let mut window = Headless::sized(1600.0, 1200.0);
    if name == "New ruleset" {
        open_document(&mut view, crate::document::blank());
    } else {
        let template = template_named(name);
        let mut document = Document::new(template.ruleset.clone());
        document.custom_checks = template.custom_checks.clone();
        view.set_document(document);
    }
    view.section = section;
    let mut frame = settled(&mut window, &mut view, &ctx);
    if expanded {
        click_nth(&mut window, &frame.nodes, EXPANDER, 0, &mut view, &ctx);
        frame = settled(&mut window, &mut view, &ctx);
    }
    assert_eq!(view.section, section, "premise: the page is drawn");
    rows(&window, &frame, section_fill(&window, &frame))
}

/// The top edge of `section`'s heading: only a page's own texts hold
/// theirs as a value, the rail's entries as a label.
fn heading_top(frame: &Frame, section: Section) -> f64 {
    frame
        .nodes
        .iter()
        .find(|node| node.value() == Some(section.label()))
        .and_then(|node| node.bounds())
        .unwrap_or_else(|| panic!("the heading of {section:?}"))
        .y0
}

// A section opened after another was scrolled starts at its top, the
// first is found where it was left, and another file opens at its top.
#[test]
fn each_section_of_each_file_keeps_its_own_scroll_place() {
    let (ctx, _events, _window, mut view) = fresh();
    // Low enough that both pages have room to scroll.
    let mut window = Headless::sized(960.0, 400.0);
    open_document(&mut view, template("4cc Autumn 26"));
    let top = heading_top(&settled(&mut window, &mut view, &ctx), Section::General);
    let scroll = |window: &mut Headless, view: &mut RulesetView, section: Section, by: f64| {
        scroll_until(
            window,
            view,
            &ctx,
            egui::pos2(480.0, 200.0),
            egui::vec2(0.0, -20.0),
            |frame| heading_top(frame, section) < top - by,
        )
        .expect("the wheel scrolls the page");
        heading_top(&at_rest(window, view, &ctx), section)
    };
    let general = scroll(&mut window, &mut view, Section::General, 40.0);

    click_role(&mut window, &mut view, &ctx, Role::Button, "Tiers");
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(
        heading_top(&frame, Section::Tiers),
        top,
        "Tiers opens at its top"
    );
    let tiers = scroll(&mut window, &mut view, Section::Tiers, 100.0);
    assert_ne!(tiers, general, "premise: the two stand at two places");

    click_role(&mut window, &mut view, &ctx, Role::Button, "General");
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(
        heading_top(&frame, Section::General),
        general,
        "where it was left"
    );

    open_document(&mut view, template("4cc Autumn 26"));
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(
        heading_top(&frame, Section::General),
        top,
        "another file's top"
    );
}

/// General names its fields, says where the logo shows and heads each of
/// its two checklists, a separator before each. Autumn 26 has an event page
/// and a logo, and Blank neither.
#[test]
fn the_general_page_reads_whole() {
    for (template, name, page, logo) in [
        (
            "4cc Autumn 26",
            "Name | 4cc Autumn 26",
            "Event page (optional) | https://implyingrigged.info/wiki/2026_4chan_Autumn_Babby_Cup",
            "Event logo (optional) | Event logo | Choose picture… | Remove",
        ),
        (
            "New ruleset",
            "Name | New ruleset",
            "Event page (optional) | ",
            "Event logo (optional) | None | Choose picture…",
        ),
    ] {
        assert_eq!(
            page_rows(template, Section::General, false),
            [
                "General",
                name,
                page,
                logo,
                "The Save editor shows the logo on its top right while this ruleset is picked; a \
                 click on it opens the event page.",
                SEPARATOR,
                "Rating stats",
                "A player's rating is the highest of these stats, and it picks his tier.",
                "Attacking Prowess | Ball Control | Dribbling | Low Pass | Lofted Pass",
                "Finishing | Place Kicking | Swerve | Heading | Defensive Prowess",
                "Ball Winning | Kicking Power | Speed | Explosive Power | Body Control",
                "Physical Contact | Jump | Goalkeeping | Catching | Clearing",
                "Reflexes | Coverage | Stamina | Tight Possession | Aggression",
                SEPARATOR,
                "May sit below the target",
                "Every other stat must equal its target exactly.",
                "Attacking Prowess | Ball Control | Dribbling | Low Pass | Lofted Pass",
                "Finishing | Place Kicking | Swerve | Heading | Defensive Prowess",
                "Ball Winning | Kicking Power | Speed | Explosive Power | Body Control",
                "Physical Contact | Jump | Goalkeeping | Catching | Clearing",
                "Reflexes | Coverage | Stamina | Tight Possession | Aggression",
                "Form | Injury Resistance | Weak Foot Usage | Weak Foot Accuracy",
            ],
            "{template}"
        );
    }
}

/// The Tiers page's rows above its first tier.
const TIERS_TOP: [&str; 3] = [
    "Tiers",
    "Highest first: a player gets the first tier whose conditions he meets and whose rating he \
     reaches.",
    "Label | Id | Count | Counts as | Rate | Form | Injury res. | Weak foot | Non-free cards | \
     Min. cards | A positions | Name color | Warn band | Stats ≤ targets",
];

/// The Tiers page's rows between its tiers and its medal systems.
const TIERS_MIDDLE: [&str; 4] = [
    "+ Add tier",
    SEPARATOR,
    "Medal systems",
    "Alternative medal counts: the team's counts of the ticked tiers must equal one system's.",
];

/// Tiers heads its table, each open expander's three parts and the medal
/// systems, a separator before each part but the first. Autumn 26 has a tier
/// that counts as another, tiers with no name colour and no medal system,
/// DBC7 has medal systems, and VTL11 has name colours.
#[test]
fn the_tiers_page_reads_whole() {
    let autumn26 = [
        &TIERS_TOP[..],
        &[
            "⠇ | Gold | gold | 1 | rest | — | 99 | 8 | 3 | 4 | 4 | 6 | 0 | 1 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
            "Per-stat targets | (unticked: the rate)",
            "Attacking Prowess | Ball Control | Dribbling | Low Pass | Lofted Pass",
            "Finishing | Place Kicking | Swerve | Heading | Defensive Prowess",
            "Ball Winning | Kicking Power | Speed | Explosive Power | Body Control",
            "Physical Contact | Jump | Goalkeeping | Catching | Clearing",
            "Reflexes | Coverage | Stamina | Tight Possession | Aggression",
            SEPARATOR,
            "Free cards",
            "COM styles | 0 | Tricks | 3",
            SEPARATOR,
            "Conditions | (what a player must also meet to be this tier)",
            "The condition editor comes in a later build.",
            "⠇ | Silver | silver | 2 | rest | — | 92 | 8 | 3 | 4 | 4 | 5 | 0 | 1 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Bronze | bronze | 2 | rest | — | 86 | 8 | 3 | 4 | 4 | 4 | 0 | 1 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Goalkeeper | goalkeeper | — | Regular | 77 | 4 | 1 | 2 | 2 | 2 | 0 | 1 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Regular | regular | the rest | rest | — | 77 | 4 | 1 | 2 | 2 | 3 | 0 | 1 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
        ],
        &TIERS_MIDDLE[..],
        &[
            "Gold | Silver | Bronze | Goalkeeper | Regular",
            "+ Add medal system",
        ],
    ]
    .concat();
    assert_eq!(page_rows("4cc Autumn 26", Section::Tiers, true), autumn26);

    let dbc7 = [
        &TIERS_TOP[..],
        &[
            "⠇ | Gold | gold | by medal system | — | 99 | 8 | 3 | 4 | 4 | 48 | 0 | 13 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Silver | silver | by medal system | — | 88 | 8 | 3 | 4 | 4 | 48 | 0 | 13 | ☐ | none | 5 | ☐ | ✕",
            EXPANDER,
            "⠇ | Regular | regular | the rest | rest | — | 77 | 8 | 3 | 4 | 4 | 48 | 0 | 13 | ☐ | none | 7 | ☐ | ✕",
            EXPANDER,
        ],
        &TIERS_MIDDLE[..],
        &[
            "Gold | Silver | Regular",
            "GGG | ✕ | 3 | 0 | —",
            "GGSS | ✕ | 2 | 2 | —",
            "GSSSS | ✕ | 1 | 4 | —",
            "SSSSSS | ✕ | 0 | 6 | —",
            "+ Add medal system",
        ],
    ]
    .concat();
    assert_eq!(
        page_rows("Divegrass Before Christmas 7", Section::Tiers, false),
        dbc7
    );

    let vtl11 = [
        &TIERS_TOP[..],
        &[
            "⠇ | Gold | gold | 2 | rest | — | 99 | 8 | 1 | 4 | 4 | 7 | 3 | 2 | ☐ | color field #CC9900 | cc9900ff | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Silver | silver | 3 | rest | — | 89 | 8 | 1 | 4 | 4 | 7 | 3 | 3 | ☐ | color field #51BBC4 | 51bbc4ff | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Regular | regular | 10 | rest | — | 77 | 4 | 1 | 4 | 4 | 7 | 3 | 2 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
            "⠇ | Buffed | buffed | 8 | rest | — | 77 | 4 | 1 | 4 | 4 | 7 | 3 | 1 | ☐ | none | 0 | ☐ | ✕",
            EXPANDER,
        ],
        &TIERS_MIDDLE[..],
        &["Gold | Silver | Regular | Buffed", "+ Add medal system"],
    ]
    .concat();
    assert_eq!(page_rows("/vt/ League 11", Section::Tiers, false), vtl11);
}

/// Universal rules puts each number among the words that say what it is:
/// VTL11 sets the age, the weight and the COM styles cap, and Blank none.
#[test]
fn the_universal_page_reads_whole() {
    for (name, age, weight, goalkeepers, cards, com_styles) in [
        (
            "/vt/ League 11",
            "Age | 15 | to | 50",
            "Weight | between height − | 129 | (at least | 30 | kg) and height − | 81",
            "At least | 2 | goalkeepers",
            "At most | 11 | skill cards per player | (the official rules use 10)",
            "At most | 5 | COM styles per player",
        ),
        (
            "New ruleset",
            "Age | any",
            "Weight | any",
            "At least | 1 | goalkeepers",
            "At most | 10 | skill cards per player | (the official rules use 10)",
            "At most | COM styles per player",
        ),
    ] {
        assert_eq!(
            page_rows(name, Section::Universal, false),
            [
                "Universal rules",
                "Every player is rated A at his registered position",
                "Starters play only where rated A, in preset: | 1 | 2 | 3",
                "No B ratings",
                "B ratings count toward the A-position allowance",
                "GK is never a second A",
                age,
                weight,
                "A captain is required",
                goalkeepers,
                cards,
                com_styles,
                "Illegal formations allowed (Whack Patch)",
                SEPARATOR,
                "Team settings can't be edited here yet: Summary shows them, and saving leaves \
                 them unchanged.",
            ],
            "{name}"
        );
    }
}

/// Custom checks and Summary each say what the text under them is.
#[test]
fn the_read_only_pages_read_whole() {
    assert_eq!(
        page_rows("/vt/ League 11", Section::CustomChecks, false),
        [
            "Custom checks",
            "This code runs after the ruleset's own checks, and is kept as it is when you save.",
            "// What the schema cannot carry: the goalkeeper maximum (min_goalkeepers is a floor), and the",
        ]
    );
    assert_eq!(
        page_rows("4cc Autumn 26", Section::Summary, false),
        [
            "Summary",
            "Copy | The ruleset as rules text, written from the data.",
            "# 4cc Autumn 26",
        ]
    );
}

/// The start page's rows above its recent files.
const START_TOP: [&str; 16] = [
    "Ruleset editor",
    "New from template",
    "4cc Autumn 26 (the official rules)",
    "4cc Spring 26",
    "/vg/ League 27",
    "/vg/ League 26",
    "/vt/ League 12 Friendlies",
    "/vt/ League 11",
    "Tag Team Cup 7",
    "Divegrass Before Christmas 7",
    "Blank: one tier, no height brackets, universal rules set",
    SEPARATOR,
    "Random | Sensible | Weird | Crazy",
    SEPARATOR,
    "Open file…",
    SEPARATOR,
];

/// The start page parts its templates, the generator, Open file… and the
/// recent files. With no recent file it says "none"; with some it lists them,
/// and a file it could not open stands under a separator of its own.
#[test]
fn the_start_page_reads_whole() {
    let (ctx, _events, _window, mut view) = fresh();
    let mut window = Headless::sized(1224.0, 756.0);
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(
        rows(&window, &frame, start_card(&window.ctx)),
        [&START_TOP[..], &["Recent files", "none"]].concat()
    );

    let (dir, recent) = scratch_file("start_page_rows", "recent.4ccrules");
    let broken = write_file(
        &dir,
        "broken.4ccrules",
        &crate::test_support::parse_error_file(),
    );
    seed_settings(&ctx, &dir, vec![recent.to_string_lossy().into_owned()]);
    open_path(&mut view, &ctx, &broken);
    // The card on screen grows for them: only what stands inside it is read.
    let frame = settled(&mut window, &mut view, &ctx);
    assert_eq!(
        rows(&window, &frame, start_card(&window.ctx)),
        [
            &START_TOP[..],
            &[
                "Recent files",
                "recent.4ccrules",
                SEPARATOR,
                "Could not open broken.4ccrules:",
                "Line 12, column 39: Expecting ',' to separate the items of this array literal",
            ]
        ]
        .concat()
    );
}
