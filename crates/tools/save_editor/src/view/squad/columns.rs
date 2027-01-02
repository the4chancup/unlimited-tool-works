//! The Squad table's column model (the draft's `squadColumns`): the
//! groups the Stats screen's panels map to, in their order — General
//! info, Main stats, Playable positions, Ability stats, Skills, the
//! ruleset's Tricks or Free cards and COM playing styles — and what a
//! row's cell under one column reads. `grid` draws from it.

use std::ops::RangeInclusive;
use std::str::FromStr;
use std::sync::Arc;

use pes_savefile::EditFile;
use pes_savefile::interchange::team_toml::labels::{
    ABILITY_STATS, COM_STYLES, POSITIONS, RATINGS, SKILLS, card_name, stat_name,
};
use pes_savefile::model::{PlayerEntry, RosterSlot, TeamEntry};
use pes_savefile::schema::fields::{ABILITY_FIELDS, PlayerField};
use pes_savefile::schema::schema_for;
use pes_version::PesVersion;
use team_widgets::cards::{playing_style_text, playing_styles};

use crate::nations::nations;
use crate::view::{ActiveRules, abilities, info_strip, live_marks};

use super::sort::SortBy;

/// A column group, the group row's headings in the Stats screen's
/// panels' order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Group {
    /// The `info_strip::general` panel's fields.
    General,
    /// The `info_strip::main_stats` panel's, Captain first (the panel
    /// draws it in its title's row).
    Main,
    /// The playable positions, a column per `POSITIONS` code.
    Positions,
    /// The ability stats, a column per `ABILITY_STATS` stat.
    Abilities,
    /// The player skills the ruleset sets no cards apart for.
    Skills,
    /// The ruleset's cards set apart for every player alike, since the
    /// rows share the columns, under the title
    /// `abilities::shared_aside_cards` names its group (`Tricks` or
    /// `Free cards`).
    Aside(&'static str),
    /// The COM playing styles.
    Com,
    /// The cards-held columns the Cards toggle's Owned and Short put in
    /// the card groups' place: one per place in the team's longest list
    /// of held cards, at least one while a card group is shown.
    Held,
}

impl Group {
    /// The group heading's text: the panel's title, or the aside
    /// group's own.
    pub(super) fn title(self) -> &'static str {
        match self {
            Group::General => "General info",
            Group::Main => "Main stats",
            Group::Positions => abilities::PLAYABLE_POSITIONS_LABEL,
            Group::Abilities => "Ability stats",
            Group::Skills => "Skills",
            Group::Aside(title) => title,
            Group::Com => "COM playing styles",
            Group::Held => "Cards",
        }
    }

    /// The group's `squad_groups` setting key.
    pub(super) fn key(self) -> &'static str {
        match self {
            Group::General => "general",
            Group::Main => "main",
            Group::Positions => "positions",
            Group::Abilities => "abilities",
            Group::Skills => "skills",
            Group::Aside(_) => "aside",
            Group::Com => "com",
            Group::Held => "held",
        }
    }
}

/// One column of the table's scrollable part (the draft's
/// `squadColumns` entries): its group, its heading, the schema field
/// gating it and how a player's cell reads.
#[derive(Clone)]
pub(super) struct Column {
    /// The group row's heading the column stands under.
    pub(super) group: Group,
    /// The column heading's text.
    pub(super) heading: String,
    /// The heading's tooltip: the column's full name (a position's
    /// code spelled out, `POSITIONS_FULL`; any other's the heading itself).
    pub(super) name: String,
    /// The player field whose schema entry keeps the column: a version
    /// that does not store it gets no column (`None` for values every
    /// save holds — the roster's shirt number, the team's captain).
    field: Option<PlayerField>,
    /// The column's selection key (the draft's `col.key`): one string
    /// per column, the same under every Show choice, so a cell selected
    /// apart keeps its column when the groups or the Cards word change
    /// which columns are drawn.
    key: String,
    /// The cell's read (the draft's `kind` and `get`).
    pub(super) cell: CellRead,
    /// The active ruleset's free cards (`abilities::free_cards`), one list
    /// for the table's columns: the free cards' suggestion marks these.
    free: Arc<[aatf::Card]>,
}

/// The frozen Pos column's selection key (the draft's `registered`).
const POS_KEY: &str = "registered";

/// The cards-held run's one heading, shared by its columns and the grid.
pub(super) const HELD_HEADING: &str = "Cards held";

/// The key `at` names in the selection's column space — Pos is column
/// 0, the scrollable `columns` after it — or `None` past them (the
/// draft's `cols[c].key`).
pub(super) fn key_at(columns: &[Column], at: usize) -> Option<&str> {
    if at == 0 {
        return Some(POS_KEY);
    }
    columns.get(at - 1).map(|column| column.key.as_str())
}

/// The selection column `key` names among the scrollable `columns`
/// drawn, Pos's `registered` being column 0 — the draft's
/// `cols.findIndex(col => col.key === a.key)`, `None` where no drawn
/// column carries it.
pub(super) fn key_index(columns: &[Column], key: &str) -> Option<usize> {
    if key == POS_KEY {
        return Some(0);
    }
    columns
        .iter()
        .position(|column| column.key == key)
        .map(|at| at + 1)
}

/// How a row's cell reads its player (the draft's `squadCellContent`).
#[derive(Clone)]
pub(super) enum CellRead {
    /// `get`'s text: a number, a code, a side's `L`/`R` or a pick's name.
    Text(fn(&RowRead) -> String),
    /// One of `abilities::SMALL_STATS`' shown number — stored + shift,
    /// the game's numbers the Main stats panel shows — its index there.
    Small(usize),
    /// The captain's radio: on in the team's captain's row alone.
    Captain,
    /// A playable position's rating letter, read at the position's
    /// `playable` index (which is not its `POSITIONS` index).
    Rating(usize),
    /// An ability stat's stored number, its `ABILITY_STATS` index.
    Ability(usize),
    /// A skill's check, its `labels::SKILLS` index.
    Skill(usize),
    /// A COM playing style's check, its `labels::COM_STYLES` index.
    ComStyle(usize),
    /// A cards-held column: the `place`-th card the player holds, in the
    /// replaced card columns' order (`cards`, shared by the run's
    /// columns); `short` is the Cards Short toggle, whose chips read
    /// `HeldCard::short_name`.
    Held {
        /// Every card the replaced columns would have shown, in their
        /// order.
        cards: Arc<[HeldCard]>,
        /// Which place this column reads.
        place: usize,
        /// The Cards Short toggle: chips show the short name, the full
        /// name on hover.
        short: bool,
    },
}

/// A `SKILLS` card's short name, index-aligned with `SKILLS`: the game
/// has no short names, so these are the editor's own, one word in the
/// name's capitals, for the Cards Short toggle's narrower chips.
pub(in crate::view) const SKILL_SHORT: [&str; 41] = [
    "Scissors",
    "FlipFlap",
    "Marseille",
    "Sombrero",
    "CutBehind",
    "Scotch",
    "Heading",
    "LongDrive",
    "Knuckle",
    "AcroFinish",
    "HeelTrick",
    "FirstTime",
    "OneTouch",
    "Weighted",
    "Pinpoint",
    "OutCurler",
    "Rabona",
    "LowLofted",
    "LowPunt",
    "LongThrow",
    "GKThrow",
    "Malicia",
    "ManMark",
    "TrackBack",
    "AcroClear",
    "Captaincy",
    "SuperSub",
    "Fighting",
    "DblTouch",
    "Crossover",
    "StepOn",
    "ChipShot",
    "Dipping",
    "Rising",
    "NoLook",
    "GKPunt",
    "PenSpec",
    "GKPenSpec",
    "Intercept",
    "LongShoot",
    "ThruPass",
];

/// A `COM_STYLES` card's short name, index-aligned with `COM_STYLES`, on
/// `SKILL_SHORT`'s terms.
pub(in crate::view) const COM_STYLE_SHORT: [&str; 7] = [
    "Trickster",
    "MazingRun",
    "Speeding",
    "Incisive",
    "LongBall",
    "EarlyCross",
    "LongRanger",
];

/// A card a cards-held column can list: a skill (the Skills and aside
/// groups share `skills`) or a COM playing style, by its index. The two
/// skill variants keep the group the card's own column stood in, which
/// the card rules' marks read.
#[derive(Clone, Copy)]
pub(super) enum HeldCard {
    /// A `SKILLS` card under the Skills group; the player holds it when
    /// `skills.skills[i]`.
    Skill(usize),
    /// A `SKILLS` card under the aside group; held as `Skill` is.
    Aside(usize),
    /// A `COM_STYLES` card under COM playing styles; `skills.com_styles[i]`.
    ComStyle(usize),
}

impl HeldCard {
    /// Whether `player` holds the card.
    fn held(self, player: &PlayerEntry) -> bool {
        match self {
            HeldCard::Skill(index) | HeldCard::Aside(index) => player.skills.skills[index],
            HeldCard::ComStyle(index) => player.skills.com_styles[index],
        }
    }

    /// The card's name, its hidden column's heading text.
    fn name(self) -> String {
        match self {
            HeldCard::Skill(index) | HeldCard::Aside(index) => card_name(SKILLS[index]),
            HeldCard::ComStyle(index) => card_name(COM_STYLES[index]),
        }
    }

    /// The card's short name, the Cards Short toggle's chip text.
    fn short_name(self) -> &'static str {
        match self {
            HeldCard::Skill(index) | HeldCard::Aside(index) => SKILL_SHORT[index],
            HeldCard::ComStyle(index) => COM_STYLE_SHORT[index],
        }
    }

    /// The card as the ruleset's `Card` names it.
    fn card(self) -> aatf::Card {
        match self {
            HeldCard::Skill(index) | HeldCard::Aside(index) => {
                aatf::Card::Skill(u8::try_from(index).expect("a label table is byte-indexed"))
            }
            HeldCard::ComStyle(index) => {
                aatf::Card::ComStyle(u8::try_from(index).expect("a label table is byte-indexed"))
            }
        }
    }
}

/// `cards`' `place`-th card `player` holds, in the columns' order — the
/// card a cards-held cell shows, read once for its text and its mark.
fn held_card(cards: &[HeldCard], player: &PlayerEntry, place: usize) -> Option<HeldCard> {
    cards
        .iter()
        .copied()
        .filter(|card| card.held(player))
        .nth(place)
}

/// How many of `cards` `player` holds.
fn held_count(cards: &[HeldCard], player: &PlayerEntry) -> usize {
    cards.iter().filter(|card| card.held(player)).count()
}

/// A cell's content as the grid draws it.
pub(super) enum Cell {
    /// A text cell (the draft's `num`, `side` and `pick` contents).
    Text(String),
    /// The captain's radio, `on` in his row.
    Radio(bool),
    /// A rating letter, its stored value (0 C, 1 B, 2 A).
    Rating(u8),
    /// A card's check, `on` when the player holds it.
    Check(bool),
    /// A cards-held column's cell: the `place`-th held card's name for
    /// the chip (`None` on an empty place) and how many cards the player
    /// holds — the count every held column sorts by.
    Held {
        /// The card's name as its chip shows it, `None` for an empty
        /// place: the short name under the Cards Short toggle.
        card: Option<String>,
        /// The card's full name, `Some` only under Cards Short: the
        /// chip's hover text, the mark's lines under it as ever.
        full: Option<String>,
        /// The player's held cards' count.
        count: usize,
    },
}

/// What a cell's read looks at (the draft's `get(p)` widened: the shirt
/// number and the captain sit on the team's record, a pick's name on
/// the save's version).
pub(super) struct RowRead<'a> {
    /// The open save's version.
    pub(super) version: PesVersion,
    /// The shown team's record.
    pub(super) team: &'a TeamEntry,
    /// The row's player entry; `None` for a slot's dangling id.
    pub(super) player: Option<&'a PlayerEntry>,
    /// The row's roster slot.
    pub(super) slot: u8,
}

/// `team`'s rows, its filled roster slots in order.
pub(super) fn team_rows<'a>(file: &'a EditFile, team: &'a TeamEntry) -> Vec<RowRead<'a>> {
    team.roster
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot.player_id != 0)
        .map(|(at, slot)| RowRead {
            version: file.version(),
            team,
            player: file.player(slot.player_id),
            slot: u8::try_from(at).expect("a roster is at most 40 slots"),
        })
        .collect()
}

/// `read`'s text for the row's player, `?` for a slot's dangling id.
fn read(row: &RowRead, read: impl Fn(&PlayerEntry) -> String) -> String {
    row.player.map_or_else(|| "?".to_owned(), read)
}

/// A stronger side's letter as the cell draws it (the draft's `side`
/// kind): `L` for stored 1, `R` for 0.
fn side(stored: u8) -> String {
    if stored == 1 { "L" } else { "R" }.to_owned()
}

/// The stored side a typed `L` or `R` names, `side`'s inverse.
fn typed_side(text: &str) -> Option<u8> {
    match text {
        "L" | "l" => Some(1),
        "R" | "r" => Some(0),
        _ => None,
    }
}

/// The code of `row`'s registered position.
pub(super) fn position(row: &RowRead) -> &'static str {
    row.player
        .and_then(|player| POSITIONS.get(usize::from(player.positions.registered)))
        .map_or("?", |code| *code)
}

/// The rating cell's letter for `stored` (0 C, 1 B, 2 A): a value past
/// the game's scale is spelled as its number, as `RATINGS` spells 3.
pub(super) fn rating_letter(stored: u8) -> String {
    RATINGS
        .get(usize::from(stored))
        .map_or_else(|| stored.to_string(), |letter| (*letter).to_owned())
}

/// The number `text` spells, when it is one `range` holds.
fn typed_number<T: FromStr + PartialOrd>(text: &str, range: RangeInclusive<T>) -> Option<T> {
    text.parse().ok().filter(|number| range.contains(number))
}

/// What the Show row's Cards toggle leaves shown (the draft's
/// `SQUAD_SHOW.cards`): a column per card, each player's own cards, or
/// the same under short names. Kept as the `squad_cards` setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardsShown {
    /// A column per card, as the card groups' own columns.
    All,
    /// Each player's own cards side by side, the card groups' columns
    /// giving way to one per place in the team's longest held list, at
    /// least one while a card group is shown.
    Owned,
    /// `Owned` with each card under a short name (`SKILL_SHORT`,
    /// `COM_STYLE_SHORT`), its full name on hover.
    Short,
}

impl CardsShown {
    /// The modes in the toggle's order.
    pub(super) const CHOICES: [CardsShown; 3] =
        [CardsShown::All, CardsShown::Owned, CardsShown::Short];

    /// The segment's text.
    pub(super) fn label(self) -> &'static str {
        match self {
            CardsShown::All => "All",
            CardsShown::Owned => "Owned",
            CardsShown::Short => "Short",
        }
    }

    /// The `squad_cards` setting's spelling of the mode.
    pub(crate) fn setting(self) -> &'static str {
        match self {
            CardsShown::All => "all",
            CardsShown::Owned => "owned",
            CardsShown::Short => "short",
        }
    }

    /// The mode `setting` spells; an unknown spelling reads as `All`.
    pub(crate) fn from_setting(setting: &str) -> CardsShown {
        match setting {
            "owned" => CardsShown::Owned,
            "short" => CardsShown::Short,
            _ => CardsShown::All,
        }
    }
}

/// What the Show row leaves shown: the ruleset (the aside group's title
/// and cards), the `squad_groups` keys ticked and the Cards toggle's
/// mode — `columns`, `grid::show` and `widths` all read it.
pub(super) struct Shown<'a> {
    /// The active ruleset, for the aside group and the free cards.
    pub(super) rules: Option<&'a ActiveRules>,
    /// The `squad_groups` setting: the group keys shown.
    pub(super) groups: &'a [String],
    /// The `squad_cards` setting.
    pub(super) cards: CardsShown,
}

/// The scrollable columns the table draws for `version` under `shown`
/// (the draft's `squadColumns`), in the Stats screen's order: General
/// info's fields in the panel's order, then Main stats' — Captain
/// first, then Height and Weight, the four `SMALL_STATS` in the panel's
/// pair order (Injury Resistance with Form, the two weak foot's), the
/// foot and hand, the playing style — then the thirteen playable
/// positions' ratings in `POSITIONS` order, the `ABILITY_STATS` stats
/// in PES 2017's Edit screen's order, PES 2020's Tight Possession and
/// Aggression last, the skills, the ruleset's apart cards under
/// their own group when it names them (every skill under Skills when
/// not), and the COM playing styles — a field the schema says the
/// version does not store left out entirely, as the Stats screen's
/// gating reads it.
#[expect(clippy::too_many_lines, reason = "older than the 200-line limit")]
pub(super) fn columns(version: PesVersion, shown: &Shown, rows: &[RowRead]) -> Vec<Column> {
    let stored = schema_for(version).player_field_set();
    let free: Arc<[aatf::Card]> = shown
        .rules
        .into_iter()
        .flat_map(|active| abilities::free_cards(active.rules.ruleset()))
        .copied()
        .collect();
    let text =
        |group, key: &str, heading: &'static str, field, cell: fn(&RowRead) -> String| Column {
            group,
            heading: heading.to_owned(),
            name: heading.to_owned(),
            field,
            key: key.to_owned(),
            cell: CellRead::Text(cell),
            free: free.clone(),
        };
    let mut columns = vec![
        text(
            Group::General,
            "number",
            info_strip::NUMBER_LABEL,
            None,
            |row| {
                row.team
                    .roster
                    .get(usize::from(row.slot))
                    .map_or(0, |slot| slot.number)
                    .to_string()
            },
        ),
        text(
            Group::General,
            "age",
            info_strip::AGE_LABEL,
            Some(PlayerField::Age),
            |row| read(row, |p| p.basic.age.to_string()),
        ),
        text(
            Group::General,
            "nation",
            info_strip::NATION_LABEL,
            Some(PlayerField::Nationality),
            |row| read(row, |p| p.basic.nationality.to_string()),
        ),
        Column {
            group: Group::Main,
            heading: info_strip::CAPTAIN_LABEL.to_owned(),
            name: info_strip::CAPTAIN_LABEL.to_owned(),
            field: None,
            key: "captain".to_owned(),
            cell: CellRead::Captain,
            free: free.clone(),
        },
        text(
            Group::Main,
            "height",
            info_strip::HEIGHT_LABEL,
            Some(PlayerField::Height),
            |row| read(row, |p| p.basic.height.to_string()),
        ),
        text(
            Group::Main,
            "weight",
            info_strip::WEIGHT_LABEL,
            Some(PlayerField::Weight),
            |row| read(row, |p| p.basic.weight.to_string()),
        ),
    ];
    // The panel's pair rows read Injury Resistance | Form, then Weak
    // Foot Usage | Accuracy: `SMALL_STATS` lists Form first.
    for index in [1, 0, 2, 3] {
        let small = &abilities::SMALL_STATS[index];
        let key = match small.field {
            PlayerField::Form => "form",
            PlayerField::InjuryResistance => "injury_resistance",
            PlayerField::WeakFootUsage => "weak_foot_usage",
            PlayerField::WeakFootAccuracy => "weak_foot_accuracy",
            _ => unreachable!("SMALL_STATS holds only the four main stats"),
        };
        columns.push(Column {
            group: Group::Main,
            heading: small.label_on(version),
            name: small.label_on(version),
            field: Some(small.field),
            key: key.to_owned(),
            cell: CellRead::Small(index),
            free: free.clone(),
        });
    }
    columns.push(text(
        Group::Main,
        "foot",
        abilities::STRONGER_FOOT_LABEL,
        Some(PlayerField::StrongerFoot),
        |row| read(row, |p| side(p.positions.stronger_foot)),
    ));
    columns.push(text(
        Group::Main,
        "hand",
        abilities::STRONGER_HAND_LABEL,
        Some(PlayerField::StrongerHand),
        |row| read(row, |p| side(p.positions.stronger_hand.unwrap_or(0))),
    ));
    columns.push(text(
        Group::Main,
        "style",
        abilities::PLAYING_STYLE_LABEL,
        Some(PlayerField::PlayingStyle),
        |row| {
            read(row, |p| {
                playing_style_text(row.version, p.positions.playing_style)
            })
        },
    ));
    // A column a position, in `POSITIONS` order, the rating read at its
    // `playable` index (`playable_index`: the two orders differ).
    for (position, &code) in POSITIONS.iter().enumerate() {
        let (_, at) = abilities::playable_index(code);
        columns.push(Column {
            group: Group::Positions,
            heading: code.to_owned(),
            name: abilities::POSITIONS_FULL[position].to_owned(),
            field: Some(PlayerField::PlayablePosition(at as u8)),
            key: format!("pos:{code}"),
            cell: CellRead::Rating(at),
            free: free.clone(),
        });
    }
    for (index, stat) in ABILITY_STATS.iter().enumerate() {
        columns.push(Column {
            group: Group::Abilities,
            heading: stat_name(version, stat),
            name: stat_name(version, stat),
            field: Some(ABILITY_FIELDS[index]),
            key: format!("stat:{stat}"),
            cell: CellRead::Ability(index),
            free: free.clone(),
        });
    }
    // The cards the ruleset keeps apart stand under their own group; a
    // ruleset naming none leaves every skill under Skills.
    let aside = shown
        .rules
        .and_then(|active| abilities::shared_aside_cards(active.rules.ruleset()));
    let apart: &[u8] = aside.as_ref().map_or(&[], |(_, cards)| cards.as_slice());
    for (index, skill) in SKILLS.iter().enumerate() {
        if apart.contains(&(index as u8)) {
            continue;
        }
        columns.push(Column {
            group: Group::Skills,
            heading: card_name(skill),
            name: card_name(skill),
            field: Some(PlayerField::Skill(index as u8)),
            key: format!("{}:{skill}", Group::Skills.key()),
            cell: CellRead::Skill(index),
            free: free.clone(),
        });
    }
    if let Some((title, cards)) = &aside {
        for &index in cards {
            columns.push(Column {
                group: Group::Aside(title),
                heading: card_name(SKILLS[usize::from(index)]),
                name: card_name(SKILLS[usize::from(index)]),
                field: Some(PlayerField::Skill(index)),
                key: format!(
                    "{}:{}",
                    Group::Aside(title).key(),
                    SKILLS[usize::from(index)]
                ),
                cell: CellRead::Skill(usize::from(index)),
                free: free.clone(),
            });
        }
    }
    for (index, style) in COM_STYLES.iter().enumerate() {
        columns.push(Column {
            group: Group::Com,
            heading: card_name(style),
            name: card_name(style),
            field: Some(PlayerField::ComStyle(index as u8)),
            key: format!("{}:{style}", Group::Com.key()),
            cell: CellRead::ComStyle(index),
            free: free.clone(),
        });
    }
    columns.retain(|column| column.field.is_none_or(|field| stored.contains(&field)));
    // A group the Show row leaves unticked gets no column.
    columns.retain(|column| shown.groups.iter().any(|key| key == column.group.key()));
    // The Cards toggle's All: a column per card, the card groups'
    // own columns kept.
    if shown.cards == CardsShown::All {
        return columns;
    }
    // Owned and Short: the shown card groups' columns give way to one
    // column per place in the team's longest list of held cards, at
    // least one; with none of the three groups shown there is none.
    let is_cards = |group: Group| matches!(group, Group::Skills | Group::Aside(_) | Group::Com);
    if !columns.iter().any(|column| is_cards(column.group)) {
        return columns;
    }
    let cards: Vec<HeldCard> = columns
        .iter()
        .filter(|column| is_cards(column.group))
        .filter_map(Column::card)
        .collect();
    columns.retain(|column| !is_cards(column.group));
    let cards = Arc::from(cards);
    let most = rows
        .iter()
        .filter_map(|row| row.player)
        .map(|player| held_count(&cards, player))
        .max()
        .unwrap_or(0)
        .max(1);
    for place in 0..most {
        columns.push(Column {
            group: Group::Held,
            heading: HELD_HEADING.to_owned(),
            name: HELD_HEADING.to_owned(),
            field: None,
            key: format!("{}:{place}", Group::Held.key()),
            cell: CellRead::Held {
                cards: cards.clone(),
                place,
                short: shown.cards == CardsShown::Short,
            },
            free: free.clone(),
        });
    }
    columns
}

/// The column the selection counts as `at`: Pos, which the table draws
/// itself, then the scrollable `columns`.
pub(super) fn at(columns: &[Column], at: usize) -> Option<Column> {
    let Some(at) = at.checked_sub(1) else {
        return Some(Column {
            group: Group::Main,
            heading: "Pos".to_owned(),
            name: "Registered position".to_owned(),
            field: Some(PlayerField::RegisteredPosition),
            key: POS_KEY.to_owned(),
            cell: CellRead::Text(|row| position(row).to_owned()),
            free: Arc::default(),
        });
    };
    columns.get(at).cloned()
}

/// The player field a marked field's own column gates on; `None` for the
/// fields no scrollable column reads (the frozen Pos and Name, the pitch,
/// the card groups).
fn player_field(field: live_marks::MarkedField) -> Option<PlayerField> {
    use live_marks::MarkedField as F;
    match field {
        F::Height => Some(PlayerField::Height),
        F::Age => Some(PlayerField::Age),
        F::Weight => Some(PlayerField::Weight),
        F::Form => Some(PlayerField::Form),
        F::InjuryResistance => Some(PlayerField::InjuryResistance),
        F::WeakFootUsage => Some(PlayerField::WeakFootUsage),
        F::WeakFootAccuracy => Some(PlayerField::WeakFootAccuracy),
        F::PlayingStyle => Some(PlayerField::PlayingStyle),
        F::Stat(_)
        | F::Name
        | F::RegisteredPosition
        | F::PlayablePositions
        | F::Pitch
        | F::Skills
        | F::ComStyles
        | F::AsideCards => None,
    }
}

/// Whether `kind` marks `card`, which the player holds: a rule that
/// counts cards marks those it counts (the skill cap and the minimum count
/// the cards set apart as skills, and no COM playing style), a required
/// card the one it names, the free cards' suggestion the ruleset's `free`
/// cards, any other rule the cards of the group it is about.
fn marks_card(kind: &aatf::ViolationKind, card: HeldCard, free: &[aatf::Card]) -> bool {
    use aatf::ViolationKind as K;
    use live_marks::MarkedField as F;
    match kind {
        K::Cards { .. } => true,
        K::MinCards { .. } | K::SkillCardCap { .. } => !matches!(card, HeldCard::ComStyle(_)),
        K::Unused { allowance, .. } if allowance == "cards" => true,
        K::Unused { allowance, .. } if allowance == "free_cards" => free.contains(&card.card()),
        K::RequiredCard { card: required } => card.card() == *required,
        _ => match live_marks::marked_field(kind) {
            Some(F::Skills) => matches!(card, HeldCard::Skill(_)),
            Some(F::AsideCards) => matches!(card, HeldCard::Aside(_)),
            Some(F::ComStyles) => matches!(card, HeldCard::ComStyle(_)),
            _ => false,
        },
    }
}

/// Whether the frozen Pos cell carries `kind`.
pub(super) fn pos_carries(kind: &aatf::ViolationKind) -> bool {
    live_marks::marked_field(kind) == Some(live_marks::MarkedField::RegisteredPosition)
}

/// Whether the name cell carries `kind`: every violation no shown cell
/// carries — a hidden group's, a kind with no field, the pitch's and the
/// name's own. The frozen Pos column carries the registered position's,
/// so it is never the name's.
pub(super) fn name_carries(kind: &aatf::ViolationKind, row: &RowRead, columns: &[Column]) -> bool {
    !pos_carries(kind) && !columns.iter().any(|column| column.carries(kind, row))
}

impl Column {
    /// The card the column ticks; `None` for any other column.
    fn card(&self) -> Option<HeldCard> {
        match self.cell {
            CellRead::Skill(index) => Some(match self.group {
                Group::Aside(_) => HeldCard::Aside(index),
                _ => HeldCard::Skill(index),
            }),
            CellRead::ComStyle(index) => Some(HeldCard::ComStyle(index)),
            _ => None,
        }
    }

    /// Whether this column's cell carries `kind` for `row`: the field's
    /// own column, the A and B ratings for a positions rule, the held
    /// cards a card rule names.
    pub(super) fn carries(&self, kind: &aatf::ViolationKind, row: &RowRead) -> bool {
        let Some(player) = row.player else {
            return false;
        };
        match &self.cell {
            CellRead::Skill(_) | CellRead::ComStyle(_) => self
                .card()
                .is_some_and(|card| card.held(player) && marks_card(kind, card, &self.free)),
            CellRead::Held { cards, place, .. } => held_card(cards, player, *place)
                .is_some_and(|card| marks_card(kind, card, &self.free)),
            CellRead::Rating(at) => {
                matches!(
                    live_marks::marked_field(kind),
                    Some(live_marks::MarkedField::PlayablePositions)
                ) && player
                    .positions
                    .playable
                    .get(*at)
                    .is_some_and(|rating| matches!(*rating, 1 | 2))
            }
            CellRead::Ability(index) => matches!(
                live_marks::marked_field(kind),
                Some(live_marks::MarkedField::Stat(stat))
                    if stat.label() == ABILITY_STATS[*index]
            ),
            _ => matches!(
                live_marks::marked_field(kind),
                Some(field) if self.field.is_some() && self.field == player_field(field)
            ),
        }
    }

    /// Whether the heading reads upwards (the draft's `.rot`): a
    /// position's code reads across. Not asked of the cards-held run, whose
    /// one heading its callers draw and measure by themselves.
    pub(super) fn reads_up(&self) -> bool {
        !matches!(self.group, Group::Positions)
    }

    /// The values the column's list offers, each as the save stores it and
    /// as the cells show it; none for a column without a list.
    pub(super) fn choices(&self, version: PesVersion) -> Vec<(u8, String)> {
        match self.field {
            Some(PlayerField::RegisteredPosition) => {
                let codes = POSITIONS.iter().map(|code| (*code).to_owned());
                (0..).zip(codes).collect()
            }
            Some(PlayerField::PlayingStyle) => playing_styles(version),
            _ => Vec::new(),
        }
    }

    /// The texts the column has room for whichever team is shown, so that
    /// picking another team moves no column: the playing styles of every
    /// version, and the three digits that a shirt number, a nation, a height
    /// or a weight can have. The other columns' values are no wider than their
    /// heading, but for the held cards', each as wide as its widest card.
    pub(super) fn room_for(&self) -> Vec<String> {
        match self.field {
            Some(PlayerField::PlayingStyle) => PesVersion::ALL
                .iter()
                .flat_map(|&version| self.choices(version))
                .map(|(_, style)| style)
                .collect(),
            Some(PlayerField::Nationality | PlayerField::Height | PlayerField::Weight) => {
                vec!["000".to_owned()]
            }
            // The shirt number, the one text the roster holds.
            None if matches!(self.cell, CellRead::Text(_)) => vec!["000".to_owned()],
            _ => Vec::new(),
        }
    }

    /// The choice `text` names, in either case.
    fn typed_choice(&self, version: PesVersion, text: &str) -> Option<u8> {
        let choices = self.choices(version);
        let named = |(_, choice): &&(u8, String)| choice.eq_ignore_ascii_case(text);
        choices.iter().find(named).map(|(stored, _)| *stored)
    }

    /// The column as a sort names it; every cards-held column sorts by
    /// the count of cards a player holds.
    pub(super) fn sort_by(&self) -> SortBy {
        if matches!(self.cell, CellRead::Held { .. }) {
            return SortBy::Held;
        }
        match self.field {
            Some(field) => SortBy::Field(field),
            None => SortBy::Team(self.name.clone()),
        }
    }

    /// The row's cell under this column, `?` under a slot's dangling id
    /// for a read that needs the player.
    pub(super) fn cell(&self, row: &RowRead) -> Cell {
        match self.cell {
            CellRead::Text(get) => Cell::Text(get(row)),
            CellRead::Small(index) => {
                let small = &abilities::SMALL_STATS[index];
                Cell::Text(read(row, |p| {
                    // `get` answers `None` only on a version the field's
                    // gate already dropped the column for.
                    (small.get)(&p.stats)
                        .map_or_else(|| "?".to_owned(), |v| (v + small.shift).to_string())
                }))
            }
            CellRead::Captain => Cell::Radio(row.team.tactics.set_pieces.captain == row.slot),
            CellRead::Rating(at) => match row.player {
                Some(player) => Cell::Rating(player.positions.playable[at]),
                None => Cell::Text("?".to_owned()),
            },
            CellRead::Ability(index) => Cell::Text(read(row, |p| {
                // `abilities` answers `None` only on a version the field's
                // gate already dropped the column for.
                p.stats.abilities()[index].map_or_else(|| "?".to_owned(), |v| v.to_string())
            })),
            CellRead::Skill(index) => match row.player {
                Some(player) => Cell::Check(player.skills.skills[index]),
                None => Cell::Text("?".to_owned()),
            },
            CellRead::ComStyle(index) => match row.player {
                Some(player) => Cell::Check(player.skills.com_styles[index]),
                None => Cell::Text("?".to_owned()),
            },
            CellRead::Held {
                ref cards,
                place,
                short,
            } => {
                let held = row
                    .player
                    .and_then(|player| held_card(cards, player, place));
                Cell::Held {
                    card: held.map(|card| {
                        if short {
                            card.short_name().to_owned()
                        } else {
                            card.name()
                        }
                    }),
                    full: held.filter(|_| short).map(|card| card.name()),
                    count: row.player.map_or(0, |player| held_count(cards, player)),
                }
            }
        }
    }

    /// Writes `text`, typed over a row's cell, into the row's roster `place` or its `player`
    /// (`None` where the save lacks the player), when it is a value the column's control on the
    /// Stats screen can set; a card takes `1` or `0` alone, as its box does. The captain takes no
    /// typed text. Returns `None` when nothing is written.
    pub(super) fn write_typed(
        &self,
        version: PesVersion,
        text: &str,
        place: &mut RosterSlot,
        player: Option<&mut PlayerEntry>,
    ) -> Option<()> {
        let (text, schema) = (text.trim(), schema_for(version));
        if matches!(self.cell, CellRead::Text(_)) && self.field.is_none() {
            place.number = typed_number(text, 0..=info_strip::roster_number_max(schema))?;
            return Some(());
        }
        let player = player?;
        match self.cell {
            CellRead::Text(_) => match self.field? {
                field @ (PlayerField::Age | PlayerField::Height | PlayerField::Weight) => {
                    let number = typed_number(text, 0..=info_strip::max(schema, field))?;
                    let number = u8::try_from(number).expect("the field's bound fits u8");
                    match field {
                        PlayerField::Age => player.basic.age = number,
                        PlayerField::Height => player.basic.height = number,
                        _ => player.basic.weight = number,
                    }
                }
                PlayerField::Nationality => {
                    let id = text.parse().ok()?;
                    nations(version).iter().find(|(listed, _)| *listed == id)?;
                    player.basic.nationality = id;
                }
                PlayerField::StrongerFoot => player.positions.stronger_foot = typed_side(text)?,
                PlayerField::StrongerHand => {
                    player.positions.stronger_hand = Some(typed_side(text)?);
                }
                PlayerField::RegisteredPosition => {
                    player.positions.registered = self.typed_choice(version, text)?;
                }
                PlayerField::PlayingStyle => {
                    player.positions.playing_style = self.typed_choice(version, text)?;
                }
                _ => return None,
            },
            CellRead::Small(index) => {
                let small = &abilities::SMALL_STATS[index];
                let shown = typed_number(text, small.min..=small.max)?;
                (small.set)(&mut player.stats, shown - small.shift);
            }
            CellRead::Rating(at) => {
                player.positions.playable[at] = match text {
                    "C" | "c" => 0,
                    "B" | "b" => 1,
                    "A" | "a" => 2,
                    _ => return None,
                };
            }
            CellRead::Ability(index) => {
                let number = typed_number(text, abilities::ABILITY_STAT_RANGE)?;
                player.stats.set_ability(index, number);
            }
            CellRead::Skill(_) | CellRead::ComStyle(_) => {
                // `1` sets the card and `0` clears it, as the cell's box
                // does; any other text leaves it alone.
                let on = match text {
                    "1" => true,
                    "0" => false,
                    _ => return None,
                };
                return self.write_card(on, Some(player));
            }
            CellRead::Captain | CellRead::Held { .. } => return None,
        }
        Some(())
    }

    /// Writes `on` into the row's card, `player` `None` where the save
    /// lacks him; `None` on a column that is no card, where nothing is
    /// written.
    pub(super) fn write_card(&self, on: bool, player: Option<&mut PlayerEntry>) -> Option<()> {
        let player = player?;
        match self.cell {
            CellRead::Skill(index) => player.skills.skills[index] = on,
            CellRead::ComStyle(index) => player.skills.com_styles[index] = on,
            _ => return None,
        }
        Some(())
    }
}
