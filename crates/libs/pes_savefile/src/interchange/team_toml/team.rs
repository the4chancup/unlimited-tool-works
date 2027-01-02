//! `team.toml`'s team half and the `TeamToml` entry points (the tactics half is
//! `tactics.rs`, the shared item helpers `items.rs`): `from_team` dumps a `TeamEntry`,
//! `to_toml` emits the TOML block of `spec/pes_savefile/operations.md` "Team TOML"
//! (one key per line, comments at column 33,
//! an unset key as its commented neutral line, a table only when its section
//! carries data), `parse` accepts partial documents (absent = untouched on
//! import) and `apply` writes the present keys back, gated by the target
//! schema's field tables rather than by matching on `PesVersion`.

use pes_version::PesVersion;
use toml_edit::{DocumentMut, Item, Value};

use crate::codec::text_max;
use crate::interchange::team_toml::{
    AutoSection, ImportNote, InstructionEntry, InstructionsSection, PresetSection,
    SetPiecesSection, SlidersSection, StyleSection, TacticsSection, TeamEditFlagsSection,
    TeamSection, TeamToml, TeamTomlError,
};
use crate::model::instruction::Instruction;
use crate::model::names::display_name;
use crate::model::player::PlayerEntry;
use crate::model::tactics::AdvancedInstruction;
use crate::model::team::{KitSlot, RIVAL_OFF, TeamColor, TeamEntry};
use crate::schema::fields::{PlayerText, TeamField, TeamText};
use crate::schema::instruction;
use crate::schema::schema_for;
use crate::settings_toml::document::padded;

use super::items::{
    as_table, banners, boolean, check_text, check_width, color, emit, gated, gated_flag, integer,
    kit_slots, opt, reject, rivals, text, u16_val, u32_val,
};
use super::player;
use super::tactics::{apply_tactics, emit_tactics, parse_tactics};

impl TeamToml {
    /// Reads a `team.toml` text. Every key is optional; anything the format
    /// does not know is `UnknownKey`.
    pub fn parse(text: &str) -> Result<Self, TeamTomlError> {
        let document: DocumentMut = text
            .parse()
            .map_err(|e: toml_edit::TomlError| TeamTomlError::Toml(e.to_string()))?;
        let mut parsed = TeamToml::default();
        for (name, item) in document.iter() {
            match name {
                "pes_version" => parsed.pes_version = Some(version(item)?),
                "team" => parsed.team = parse_team(item)?,
                "tactics" => parsed.tactics = parse_tactics(item)?,
                "players" => parsed.players = player::parse_players(item)?,
                _ => {
                    return Err(TeamTomlError::UnknownKey {
                        key: name.to_string(),
                    });
                }
            }
        }
        Ok(parsed)
    }

    /// The document for one team of `version`'s save. Every field that has a
    /// key is `Some`; version-gated model `Option`s stay `None` and emit
    /// commented lines. `players` is the pool to dump from: an empty slice is
    /// a team/tactics-only document, while a non-empty pool that lacks a
    /// rostered id is `PlayerMissing`.
    pub fn from_team(
        version: PesVersion,
        team: &TeamEntry,
        players: &[&PlayerEntry],
    ) -> Result<Self, TeamTomlError> {
        let player_sections = player::players_from(version, team, players)?;
        let edit = &team.edit_flags;
        let tactics = &team.tactics;
        let mut presets = [PresetSection::default(); 3];
        for (section, preset) in presets.iter_mut().zip(tactics.presets.iter()) {
            let style = &preset.style;
            let sliders = &preset.sliders;
            section.man_marking = Some(preset.man_marking);
            section.style = StyleSection {
                attacking_style: Some(style.attacking_style),
                attacking_zone: Some(style.attacking_zone),
                buildup: Some(style.buildup),
                positioning: Some(style.positioning),
                defensive_style: Some(style.defensive_style),
                containment_area: Some(style.containment_area),
                pressure: Some(style.pressure),
                fluid: style.fluid,
            };
            section.sliders = SlidersSection {
                support_range: Some(sliders.support_range),
                defensive_line: Some(sliders.defensive_line),
                compactness: Some(sliders.compactness),
                numbers_in_attack: Some(sliders.numbers_in_attack),
                numbers_in_defence: Some(sliders.numbers_in_defence),
            };
            section.formations = [
                Some(preset.formations[0].players),
                Some(preset.formations[1].players),
                Some(preset.formations[2].players),
            ];
            section.instructions = match (&preset.attack_instructions, &preset.defence_instructions)
            {
                (Some(attack), Some(defence)) => Some(InstructionsSection {
                    attack: entries(version, attack)?,
                    defence: entries(version, defence)?,
                }),
                // The codec sets both sides together; a lone side is
                // unreachable from a decoded save.
                (None, None) | (Some(_), None) | (None, Some(_)) => None,
            };
        }
        Ok(TeamToml {
            pes_version: Some(version),
            roster_breaks: team.roster_order_breaks(),
            team: TeamSection {
                id: Some(team.id),
                name: Some(team.name.clone()),
                short_name: Some(team.short_name.clone()),
                manager_id: team.manager_id,
                stadium_id: team.stadium_id,
                color_1: team.colors.map(|c| c[0]),
                color_2: team.colors.map(|c| c[1]),
                rivals: Some(team.rivals),
                banners: Some(team.banners.clone().map(|banner| banner.text)),
                kit_slots: team.kit_slots,
                edit_flags: TeamEditFlagsSection {
                    name: Some(edit.name),
                    short_name: edit.short_name,
                    stadium: edit.stadium,
                    strip: edit.strip,
                },
            },
            tactics: TacticsSection {
                starting_eleven: Some(tactics.starting_eleven),
                bench_order: Some(
                    tactics.bench_order[..12]
                        .try_into()
                        .expect("the first twelve of twenty-one"),
                ),
                set_pieces: SetPiecesSection {
                    free_kick_long: Some(tactics.set_pieces.free_kick_long),
                    free_kick_short: Some(tactics.set_pieces.free_kick_short),
                    free_kick_second: Some(tactics.set_pieces.free_kick_second),
                    corner_left: Some(tactics.set_pieces.corner_left),
                    corner_right: Some(tactics.set_pieces.corner_right),
                    penalty: Some(tactics.set_pieces.penalty),
                    captain: Some(tactics.set_pieces.captain),
                },
                players_to_join_attack: Some(tactics.players_to_join_attack),
                switch_preset_tactics: tactics.switch_presets,
                auto_lineup_select: tactics.auto_lineup,
                auto: AutoSection {
                    substitution: tactics.auto.substitution,
                    offside_trap: tactics.auto.offside_trap,
                    preset_change: tactics.auto.preset_change,
                    attack_defence_levels: tactics.auto.attack_defence_levels,
                },
                presets,
            },
            players: player_sections,
        })
    }

    /// The document's text, in the TOML block's order. A `None` key emits its
    /// commented neutral line. `[team]`, `[tactics]` and its `set_pieces`,
    /// `auto` and preset `style`/`sliders` tables, and every `[players.NN]`
    /// block are emitted whole, every key shown or commented; the tables
    /// emitted only when they hold a `Some` member are `[team.edit_flags]`,
    /// a preset's `formation_M` and `instructions`, and `[players.NN]` itself
    /// exists per entry in `players`.
    pub fn to_toml(&self) -> Result<String, TeamTomlError> {
        let mut out = String::new();
        out.push_str(
            "# One team of one save. A key left out is left untouched on import, at every level.\n",
        );
        let version = self
            .pes_version
            .map(|v| u16::from(v).to_string())
            .unwrap_or_else(|| "19".to_string());
        let body = format!("pes_version = {version}");
        let line = padded(
            &body,
            "the PES version of the save this was exported from; importing into another \
             version converts the values",
        );
        match self.pes_version {
            Some(_) => out.push_str(&line),
            None => out.push_str(&format!("# {line}")),
        }
        out.push('\n');
        emit_team(&mut out, &self.team);
        emit_tactics(&mut out, &self.tactics)?;
        player::emit_players(&mut out, &self.players, self.team.id, &self.roster_breaks)?;
        Ok(out)
    }

    /// Writes the document's present keys into `team`, all-or-nothing: a
    /// cloned team is patched and swapped in only when every key applied (or
    /// was noted and skipped). `team.id` and which player fills each roster
    /// slot are never written: `id` only tells which team the file came from
    /// (`TeamSection::id`), and a player section's `shirt_number` is written
    /// to his slot's number.
    ///
    /// A key the target's schema lacks is a `NotInThisVersion` note when the
    /// document's `pes_version` differs from `to`, and a
    /// `TeamTomlError::NotInThisVersion` when it matches or is absent. Two
    /// exceptions, in a foreign document. A skill or COM style the document's
    /// own version cannot store is dropped silently, the target's value
    /// standing note-free — the document's array says nothing about it. And
    /// an edit flag the target's version lacks is noted only when set: a flag
    /// set to false marks nothing edited, so leaving it out loses nothing.
    /// The instructions table is dropped silently on versions with no
    /// instruction block; an instruction the target cannot store becomes
    /// `Off` with a `NotEncodable` note.
    pub fn apply(
        &self,
        to: PesVersion,
        team: &mut TeamEntry,
        players: &mut [PlayerEntry],
    ) -> Result<Vec<ImportNote>, TeamTomlError> {
        // Only the players the roster names can be written, so only they are
        // staged: cloning the whole save's players would copy thousands to
        // patch at most forty. They keep their save order, so a lookup by id
        // finds the same player it would in `players`.
        let rostered: Vec<usize> = players
            .iter()
            .enumerate()
            .filter(|(_, player)| {
                player.id != 0 && team.roster.iter().any(|slot| slot.player_id == player.id)
            })
            .map(|(index, _)| index)
            .collect();
        let mut next_players: Vec<PlayerEntry> = rostered
            .iter()
            .map(|&index| players[index].clone())
            .collect();
        let from = self.pes_version.unwrap_or(to);
        let foreign = from != to;
        let schema = schema_for(to);
        let mut notes = Vec::new();
        let mut next = team.clone();
        apply_team(&self.team, schema.team, foreign, &mut next, &mut notes)?;
        apply_tactics(
            &self.tactics,
            schema.tactic,
            to,
            foreign,
            &mut next,
            &mut notes,
        )?;
        player::apply_players(
            &self.players,
            self.team.id,
            from,
            to,
            &mut next,
            &mut next_players,
            &mut notes,
        )?;
        *team = next;
        for (index, player) in rostered.into_iter().zip(next_players) {
            players[index] = player;
        }
        Ok(notes)
    }
}

/// The shirt name a display name produces: colour codes stripped, uppercased,
/// cut to the version's shirt-name field minus one byte. A generated name keeps
/// one byte free for a NUL because it is new text, and no in-game check has
/// shown a full-field shirt name displaying whole.
pub fn shirt_name_from(name: &str, version: PesVersion) -> String {
    let len = schema_for(version)
        .player
        .texts
        .iter()
        .find(|spec| spec.text == PlayerText::ShirtName)
        .map(|spec| spec.len)
        .expect("every player schema stores a shirt name");
    let take = usize::try_from(len - 1).expect("the field length minus its terminator fits usize");
    display_name(name)
        .to_uppercase()
        .chars()
        .take(take)
        .collect()
}

/// One instruction side's two entries, decoded through the version's table.
fn entries(
    version: PesVersion,
    stored: &[AdvancedInstruction; 2],
) -> Result<[InstructionEntry; 2], TeamTomlError> {
    let mut out = [InstructionEntry::default(); 2];
    for (entry, stored) in out.iter_mut().zip(stored.iter()) {
        *entry = InstructionEntry {
            instruction: match instruction::decode(version, stored.instruction)? {
                Some(instruction) => instruction,
                None => Instruction::Off,
            },
            player: stored.player,
        };
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Emit

fn emit_team(out: &mut String, team: &TeamSection) {
    out.push_str("\n[team]\n");
    emit(
        out,
        "id",
        team.id.map(|v| v.to_string()),
        "0",
        "the team this was exported from; the command line imports onto it, the Save editor onto the open team",
    );
    emit(
        out,
        "name",
        team.name
            .as_ref()
            .map(|n| Value::from(n.as_str()).to_string()),
        "\"\"",
        "",
    );
    emit(
        out,
        "short_name",
        team.short_name
            .as_ref()
            .map(|n| Value::from(n.as_str()).to_string()),
        "\"\"",
        "",
    );
    emit(
        out,
        "manager_id",
        team.manager_id.map(|v| v.to_string()),
        "0",
        "PES 17 and later",
    );
    emit(
        out,
        "stadium_id",
        team.stadium_id.map(|v| v.to_string()),
        "0",
        "",
    );
    for (key, color) in [("color_1", team.color_1), ("color_2", team.color_2)] {
        emit(
            out,
            key,
            color.map(color_text),
            "[0, 0, 0]",
            "PES 17 and later; red, green, blue: 0 to 63 each, as the game shows them",
        );
    }
    emit(
        out,
        "rivals",
        team.rivals.map(rivals_text),
        "[0, 0, 0]",
        "the team IDs of its three rival clubs; 0 = Off",
    );
    emit(
        out,
        "banners",
        team.banners.as_ref().map(banners_text),
        "[\"\", \"\", \"\", \"\"]",
        "the texts on its supporters' four banners, 15 characters each at most; PES 2021 draws a black square for an accented letter such as É; \"\" = no text",
    );
    emit(
        out,
        "kit_slots",
        team.kit_slots.map(kit_slots_text),
        "[{ number = 0, binding = 0 }]",
        "PES 17 only; as the game stores them",
    );
    let flags = &team.edit_flags;
    if flags.name.is_none()
        && flags.short_name.is_none()
        && flags.stadium.is_none()
        && flags.strip.is_none()
    {
        return;
    }
    out.push_str("\n[team.edit_flags]\n");
    emit(out, "name", flags.name.map(|v| v.to_string()), "false", "");
    emit(
        out,
        "short_name",
        flags.short_name.map(|v| v.to_string()),
        "false",
        "PES 15 only",
    );
    emit(
        out,
        "stadium",
        flags.stadium.map(|v| v.to_string()),
        "false",
        "PES 20 and later",
    );
    emit(
        out,
        "strip",
        flags.strip.map(|v| v.to_string()),
        "false",
        "PES 17 only",
    );
}

fn color_text(c: TeamColor) -> String {
    format!("[{}, {}, {}]", c.red, c.green, c.blue)
}

fn rivals_text(rivals: [u32; 3]) -> String {
    let ids = rivals.map(|id| if id == RIVAL_OFF { 0 } else { id });
    format!("[{}, {}, {}]", ids[0], ids[1], ids[2])
}

fn banners_text(banners: &[String; 4]) -> String {
    let texts: Vec<String> = banners
        .iter()
        .map(|text| Value::from(text.as_str()).to_string())
        .collect();
    format!("[{}]", texts.join(", "))
}

fn kit_slots_text(slots: [KitSlot; 10]) -> String {
    let entries: Vec<String> = slots
        .iter()
        .map(|s| format!("{{ number = {}, binding = {} }}", s.number, s.binding))
        .collect();
    format!("[{}]", entries.join(", "))
}

// ---------------------------------------------------------------------------
// Parse

fn version(item: &Item) -> Result<PesVersion, TeamTomlError> {
    let value = integer(item, "pes_version")?;
    let number = u16::try_from(value).map_err(|_| TeamTomlError::OutOfRange {
        key: "pes_version".to_string(),
        value,
        range: "15 to 21".to_string(),
    })?;
    PesVersion::from_number(number).ok_or_else(|| TeamTomlError::OutOfRange {
        key: "pes_version".to_string(),
        value,
        range: "15 to 21".to_string(),
    })
}

fn parse_team(item: &Item) -> Result<TeamSection, TeamTomlError> {
    let table = as_table(item, "team")?;
    let mut team = TeamSection {
        id: opt(table, "team", "id", u32_val)?,
        name: opt(table, "team", "name", text)?,
        short_name: opt(table, "team", "short_name", text)?,
        manager_id: opt(table, "team", "manager_id", u32_val)?,
        stadium_id: opt(table, "team", "stadium_id", u16_val)?,
        color_1: opt(table, "team", "color_1", color)?,
        color_2: opt(table, "team", "color_2", color)?,
        rivals: opt(table, "team", "rivals", rivals)?,
        banners: opt(table, "team", "banners", banners)?,
        kit_slots: opt(table, "team", "kit_slots", kit_slots)?,
        edit_flags: TeamEditFlagsSection::default(),
    };
    if let Some(item) = table.get("edit_flags") {
        let flags = as_table(item, "team.edit_flags")?;
        team.edit_flags = TeamEditFlagsSection {
            name: opt(flags, "team.edit_flags", "name", boolean)?,
            short_name: opt(flags, "team.edit_flags", "short_name", boolean)?,
            stadium: opt(flags, "team.edit_flags", "stadium", boolean)?,
            strip: opt(flags, "team.edit_flags", "strip", boolean)?,
        };
        reject(
            flags,
            "team.edit_flags",
            &["name", "short_name", "stadium", "strip"],
        )?;
    }
    reject(
        table,
        "team",
        &[
            "id",
            "name",
            "short_name",
            "manager_id",
            "stadium_id",
            "color_1",
            "color_2",
            "rivals",
            "banners",
            "kit_slots",
            "edit_flags",
        ],
    )?;
    Ok(team)
}

fn apply_team(
    section: &TeamSection,
    schema: &crate::schema::RecordSchema<TeamField, crate::schema::fields::TeamText>,
    foreign: bool,
    next: &mut TeamEntry,
    notes: &mut Vec<ImportNote>,
) -> Result<(), TeamTomlError> {
    let mut renamed = false;
    if let Some(name) = &section.name {
        check_text(
            "team.name",
            name,
            text_max(schema.texts, TeamText::Name),
            false,
        )?;
        renamed = next.name != *name;
        next.name = name.clone();
    }
    if let Some(short_name) = &section.short_name {
        check_text(
            "team.short_name",
            short_name,
            text_max(schema.texts, TeamText::ShortName),
            true,
        )?;
        next.short_name = short_name.clone();
    }
    if let Some(manager_id) = section.manager_id
        && gated(
            notes,
            foreign,
            schema.has(TeamField::ManagerId),
            "team.manager_id",
        )?
    {
        // The file's own-id convention, `base_copy_id`'s for the team:
        // a `manager_id` equal to `[team] id` names the source team's
        // own coach record, so the target's own id stands in.
        next.manager_id = Some(if section.id == Some(manager_id) {
            next.id
        } else {
            manager_id
        });
    }
    if let Some(stadium_id) = section.stadium_id
        && gated(
            notes,
            foreign,
            schema.has(TeamField::StadiumId),
            "team.stadium_id",
        )?
    {
        next.stadium_id = Some(stadium_id);
    }
    for (index, color, field) in [
        (0usize, section.color_1, TeamField::Color1Red),
        (1, section.color_2, TeamField::Color2Red),
    ] {
        let Some(color) = color else { continue };
        if gated(
            notes,
            foreign,
            schema.has(field),
            &format!("team.color_{}", index + 1),
        )? {
            next.colors.get_or_insert_default()[index] = color;
        }
    }
    // The game sets its edited flag, where the version has one, with the first
    // rival or banner a member changes, and writes a banner's place beside its
    // text. An import that changes nothing leaves the flags and the numbers as
    // the save holds them.
    if let Some(rivals) = section.rivals
        && rivals != next.rivals
    {
        next.rivals = rivals;
        if schema.has(TeamField::EditedRivals) {
            next.edit_flags.rivals = Some(true);
        }
    }
    if let Some(banners) = &section.banners {
        for (place, (text, banner)) in (0u8..).zip(banners.iter().zip(&mut next.banners)) {
            check_text(
                &format!("team.banners.{}", place + 1),
                text,
                text_max(schema.texts, TeamText::Banner(place)),
                true,
            )?;
            if banner.text != *text {
                banner.text = text.clone();
                banner.number = if text.is_empty() { 0 } else { place };
                if schema.has(TeamField::EditedBanners) {
                    next.edit_flags.banners = Some(true);
                }
            }
        }
    }
    if let Some(kit_slots) = section.kit_slots
        && gated(
            notes,
            foreign,
            schema.has(TeamField::KitSlotNumber(0)),
            "team.kit_slots",
        )?
    {
        // `binding` is a u32 in the document but the field is narrower (24
        // bits on PES 17); refuse before `write_team` would have to.
        let width = schema
            .bit_width(TeamField::KitSlotTeam(0))
            .expect("a record with kit slot numbers stores their team bindings");
        for (i, slot) in (1..).zip(&kit_slots) {
            check_width(&format!("team.kit_slots.{i}.binding"), slot.binding, width)?;
        }
        next.kit_slots = Some(kit_slots);
    }
    let flags = &section.edit_flags;
    // A `name` key is the name to show, so the file's own `name` flag,
    // which describes the save it came from, applies only when `name`
    // is left out.
    if section.name.is_none()
        && let Some(name) = flags.name
        && gated_flag(
            notes,
            foreign,
            schema.has(TeamField::EditedName),
            "team.edit_flags.name",
            name,
        )?
    {
        next.edit_flags.name = name;
    }
    // The game shows a team's stored name only with the name flag set,
    // so a `name` that renames the team sets it.
    if renamed && schema.has(TeamField::EditedName) {
        next.edit_flags.name = true;
    }
    if let Some(short_name) = flags.short_name
        && gated_flag(
            notes,
            foreign,
            schema.has(TeamField::EditedShortName),
            "team.edit_flags.short_name",
            short_name,
        )?
    {
        next.edit_flags.short_name = Some(short_name);
    }
    if let Some(stadium) = flags.stadium
        && gated_flag(
            notes,
            foreign,
            schema.has(TeamField::EditedStadium),
            "team.edit_flags.stadium",
            stadium,
        )?
    {
        next.edit_flags.stadium = Some(stadium);
    }
    if let Some(strip) = flags.strip
        && gated_flag(
            notes,
            foreign,
            schema.has(TeamField::EditedStrip),
            "team.edit_flags.strip",
            strip,
        )?
    {
        next.edit_flags.strip = Some(strip);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use pes_version::PesVersion;

    use super::*;
    use crate::interchange::team_toml::{ImportNote, TeamToml, TeamTomlError};
    use crate::model::tactics::bench_fill;
    use crate::model::team::Banner;
    use crate::test_support::{FIXTURES, open, test_salt};

    /// `team` with every field defaulted except `id` and `roster`, since an
    /// import writes neither the team's id nor which player fills a slot.
    fn blank_slate(team: &TeamEntry) -> TeamEntry {
        TeamEntry {
            id: team.id,
            roster: team.roster.clone(),
            ..TeamEntry::default()
        }
    }

    /// (a) Every fixture team's document applied onto a blank team gives the
    /// original back, but for what the import sets itself: the bench's other
    /// nine, the edited flags and the banners' numbers. For a sample of them,
    /// document -> text -> parse is identity.
    #[test]
    fn every_fixture_team_round_trips_through_the_document() {
        for version in FIXTURES {
            let (file, _) = open(version);
            let refs: Vec<&PlayerEntry> = file.players().iter().collect();
            // Same split as the player test: the model pass (from_team ->
            // apply -> field-for-field) stays exhaustive; the text pass
            // (to_toml -> parse == document, ~60 ms a team in toml_edit) runs
            // on a sample: the first team, the last, and the team whose
            // players carry the most `Some` keys.
            let docs: Vec<TeamToml> = file
                .teams()
                .iter()
                .map(|team| TeamToml::from_team(version, team, &refs).expect("from_team"))
                .collect();
            let fullest = docs
                .iter()
                .enumerate()
                .max_by_key(|(_, doc)| doc.players.values().map(player::some_keys).sum::<usize>())
                .map(|(n, _)| n)
                .expect("a team exists");
            for (n, (team, doc)) in file.teams().iter().zip(&docs).enumerate() {
                if n == 0 || n + 1 == docs.len() || n == fullest {
                    let text = doc.to_toml().expect("to_toml");
                    let parsed = TeamToml::parse(&text).unwrap_or_else(|e| {
                        panic!(
                            "{version:?} team {} reparse: {e}
{text}",
                            team.id
                        )
                    });
                    // Identity holds for a team keeping the roster order
                    // only: `roster_breaks` is written as a header comment,
                    // never a key, so it does not parse back (every fixture
                    // team keeps the order).
                    assert_eq!(parsed, *doc, "{version:?} team {}", team.id);
                }
                let mut target = blank_slate(team);
                // `apply` only looks the rostered ids up; cloning the whole
                // save's players per team was the model pass's cost.
                let mut players: Vec<PlayerEntry> = file
                    .players()
                    .iter()
                    .filter(|player| team.roster.iter().any(|slot| slot.player_id == player.id))
                    .cloned()
                    .collect();
                let notes = doc
                    .apply(version, &mut target, &mut players)
                    .expect("same-version apply");
                assert!(notes.is_empty(), "{version:?} team {}: {notes:?}", team.id);
                // `apply` refills the bench's other nine as the game
                // does (the blank slate's eleven and twelve differ from
                // the document's, so the fill runs), so the
                // field-for-field check expects them computed, not carried.
                let mut expected = team.clone();
                let bench: [u8; 12] = expected.tactics.bench_order[..12]
                    .try_into()
                    .expect("the first twelve of twenty-one");
                expected.tactics.bench_order[12..]
                    .copy_from_slice(&bench_fill(&expected.tactics.starting_eleven, &bench));
                // The blank slate's empty name differs from every
                // team's, so the document's `name` renames it and the
                // name flag comes out set where the version stores one.
                expected.edit_flags.name = schema_for(version).team.has(TeamField::EditedName);
                // Its rivals differ from every team's too, and its banners
                // from any text the team has: both are written as edits, and
                // PES 15 has no flag for either.
                let flagged = version != PesVersion::Pes15;
                let mut texts = false;
                for (place, banner) in (0u8..).zip(&mut expected.banners) {
                    let filled = !banner.text.is_empty();
                    banner.number = if filled { place } else { 0 };
                    texts |= filled;
                }
                expected.edit_flags.rivals = flagged.then_some(true);
                expected.edit_flags.banners = (flagged && texts).then_some(true);
                assert_eq!(&target, &expected, "{version:?} team {}", team.id);
            }
        }
    }

    /// Every table header opens its own block: a line starting with `[`
    /// follows a blank line or a `#` comment line (the comment-led one is
    /// `[tactics.preset_1.formation_1]`'s). The document is a PES 17
    /// fixture team's: `from_team` emits every preset's three formations
    /// and the version stores instructions, so with the roster passed the
    /// text walks each blank-line site of the emit path.
    #[test]
    fn every_table_header_opens_its_own_block() {
        let (file, _) = open(PesVersion::Pes17);
        let team = file.teams().first().expect("a team");
        let refs: Vec<&PlayerEntry> = file.players().iter().collect();
        let doc = TeamToml::from_team(PesVersion::Pes17, team, &refs).expect("from_team");
        let text = doc.to_toml().expect("to_toml");
        // The tables the blank-line pushes open: each `[players.NN]`, its
        // `stats`, the set pieces, the non-first formations, the instructions.
        for header in [
            "[players.01]",
            "[players.01.stats]",
            "[tactics.set_pieces]",
            "[tactics.preset_1.formation_2]",
            "[tactics.preset_1.instructions]",
        ] {
            assert!(text.contains(header), "{header} missing:\n{text}");
        }
        let mut previous = "";
        for line in text.lines() {
            if line.starts_with('[') {
                assert!(
                    previous.is_empty() || previous.starts_with('#'),
                    "header {line:?} follows {previous:?}"
                );
            }
            previous = line;
        }
    }

    /// (b) A one-key document changes exactly that key.
    #[test]
    fn a_one_key_document_changes_exactly_that_key() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let doc = TeamToml::parse("[tactics.set_pieces]\npenalty = 4\n").expect("parses");
        let mut target = team.clone();
        let notes = doc
            .apply(PesVersion::Pes19, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty());
        let mut expected = team.clone();
        expected.tactics.set_pieces.penalty = 3;
        assert_eq!(target, expected);
    }

    /// A document carries each preset's man-marking assignments: a PES 17
    /// export of team 737 (whose preset 1 and 2 mark slot 6's man onto 10).
    #[test]
    fn an_export_carries_man_marking() {
        let (file, _) = open(PesVersion::Pes17);
        let team = file.team(737).expect("team 737");
        let doc = TeamToml::from_team(PesVersion::Pes17, team, &[]).expect("from_team");
        let expected = [255, 255, 255, 255, 255, 255, 10, 255, 255, 255, 255];
        assert_eq!(doc.tactics.presets[0].man_marking, Some(expected));
        assert_eq!(doc.tactics.presets[1].man_marking, Some(expected));
        assert_eq!(doc.tactics.presets[2].man_marking, Some([255; 11]));
        let text = doc.to_toml().expect("to_toml");
        assert!(
            text.contains("[tactics.preset_1]\nman_marking = [0, 0, 0, 0, 0, 0, 11, 0, 0, 0, 0]"),
            "{text}"
        );
    }

    /// `man_marking` takes eleven integers, each 0 (nobody) or 1 to 11:
    /// anything else is refused at its key path.
    #[test]
    fn a_man_marking_value_past_the_formation_slots_is_refused() {
        let err = TeamToml::parse(
            "[tactics.preset_1]\nman_marking = [12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n",
        )
        .expect_err("12 is no starter");
        assert!(
            matches!(
                &err,
                TeamTomlError::OutOfRange { key, .. }
                    if key == "tactics.preset_1.man_marking"
            ),
            "{err:?}"
        );
        // 11, the last starter, is a marking: stored as formation slot 10.
        let doc = TeamToml::parse(
            "[tactics.preset_1]\nman_marking = [11, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n",
        )
        .expect("11 is a starter");
        assert_eq!(doc.tactics.presets[0].man_marking.map(|m| m[0]), Some(10));
    }

    /// An absent `man_marking` key leaves the team's bytes as they are, like
    /// every other optional key.
    #[test]
    fn an_absent_man_marking_key_leaves_the_teams_bytes() {
        let (file, _) = open(PesVersion::Pes17);
        let team = file.team(737).expect("team 737");
        let doc =
            TeamToml::parse("[tactics.preset_1.sliders]\nsupport_range = 5\n").expect("parses");
        let mut target = team.clone();
        let notes = doc
            .apply(PesVersion::Pes17, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(target.tactics.presets[0].sliders.support_range, 5);
        assert_eq!(
            target.tactics.presets[0].man_marking,
            team.tactics.presets[0].man_marking
        );
    }

    /// `substitution` is written as the file's name of the Gameplan
    /// screen's choice for the stored byte (`SUBSTITUTION_CHOICES`' first
    /// column), and a byte past the four as its number; each parses back
    /// to the byte.
    #[test]
    fn substitution_is_written_by_its_file_name() {
        const COMMENT: &str = "\"off\", \"very_late\", \"flexible\" or \"very_early\"";
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        for (stored, body) in [
            (0, "substitution = \"off\""),
            (1, "substitution = \"very_late\""),
            (2, "substitution = \"flexible\""),
            (3, "substitution = \"very_early\""),
            (7, "substitution = 7"),
        ] {
            let mut team = team.clone();
            team.tactics.auto.substitution = Some(stored);
            let text = TeamToml::from_team(PesVersion::Pes19, &team, &[])
                .expect("from_team")
                .to_toml()
                .expect("to_toml");
            let line = text
                .lines()
                .find(|line| line.starts_with("substitution"))
                .expect("the emitted line");
            assert_eq!(
                line,
                format!("{body}{}# {COMMENT}", " ".repeat(32 - body.len())).as_str(),
                "stored {stored}"
            );
            let parsed = TeamToml::parse(&text).expect("the text parses back");
            assert_eq!(
                parsed.tactics.auto.substitution,
                Some(stored),
                "stored {stored}"
            );
        }
    }

    /// A `substitution` string that is none of the file's four names is
    /// `UnknownLabel` listing them: the screen's words ("Very Late",
    /// "OFF") too, since the file takes its own column exactly as
    /// written; a value that is neither a string nor an integer is
    /// `WrongType`.
    #[test]
    fn a_substitution_name_not_in_the_file_is_refused() {
        for name in ["Very Late", "OFF", "sometimes"] {
            let err = TeamToml::parse(&format!("[tactics.auto]\nsubstitution = \"{name}\"\n"))
                .expect_err("not a file name");
            assert!(
                matches!(
                    &err,
                    TeamTomlError::UnknownLabel { key, label, allowed }
                        if key == "tactics.auto.substitution"
                            && label == name
                            && allowed == "\"off\", \"very_late\", \"flexible\", \"very_early\""
                ),
                "{name}: {err:?}"
            );
        }
        let err = TeamToml::parse("[tactics.auto]\nsubstitution = true\n")
            .expect_err("a boolean is no name or number");
        assert!(
            matches!(
                &err,
                TeamTomlError::WrongType { key, expected }
                    if key == "tactics.auto.substitution"
                        && *expected
                            == "one of \"off\", \"very_late\", \"flexible\", \"very_early\", \
                               or an integer"
            ),
            "{err:?}"
        );
    }

    /// `tactics.auto.substitution` is the stored setting byte, not a slot
    /// number: a non-zero value parses to exactly that value.
    #[test]
    fn a_non_zero_substitution_parses() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let value = if team.tactics.auto.substitution == Some(7) {
            8
        } else {
            7
        };
        let text = TeamToml::from_team(PesVersion::Pes19, team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        // The emitted `substitution` line (commented or not) becomes a live
        // `substitution = {value}`.
        let at = text.find("substitution").expect("the emitted line");
        let start = text[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = text[at..].find('\n').map_or(text.len(), |i| at + i + 1);
        let text = format!("{}substitution = {value}\n{}", &text[..start], &text[end..]);
        let parsed = TeamToml::parse(&text).expect("parses");
        assert_eq!(parsed.tactics.auto.substitution, Some(value));
    }

    /// A file written before `substitution` took names holds the stored
    /// number, 0 to 3: it reads back as that number, not shifted.
    #[test]
    fn an_old_files_substitution_number_reads_as_stored() {
        for stored in [0, 2] {
            let parsed = TeamToml::parse(&format!("[tactics.auto]\nsubstitution = {stored}\n"))
                .expect("parses");
            assert_eq!(parsed.tactics.auto.substitution, Some(stored));
        }
    }

    /// A document with no `substitution` writes the commented example
    /// `# substitution = "off"`, the file's name and not the screen's.
    #[test]
    fn an_absent_substitution_writes_the_commented_example() {
        let text = TeamToml::parse("[team]\n")
            .expect("parses")
            .to_toml()
            .expect("to_toml");
        let body = "substitution = \"off\"";
        let line = format!(
            "# {body}{}# \"off\", \"very_late\", \"flexible\" or \"very_early\"",
            " ".repeat(32 - body.len())
        );
        assert!(text.lines().any(|l| l == line), "{line}\n{text}");
    }

    /// The Team TOML text of `team` without its players.
    fn text_of(version: PesVersion, team: &TeamEntry) -> String {
        TeamToml::from_team(version, team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml")
    }

    /// `text` applied onto a copy of `team`, with no note.
    fn imported(version: PesVersion, text: &str, team: &TeamEntry) -> TeamEntry {
        let mut target = team.clone();
        let notes = TeamToml::parse(text)
            .expect("parses")
            .apply(version, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        target
    }

    /// `switch_preset_tactics` and `auto_lineup_select` are written right after
    /// `players_to_join_attack` and import on and off alike; without the key
    /// the team keeps its own value. A version that does not store one writes
    /// its commented example.
    #[test]
    fn a_tactics_switch_is_carried_and_left_alone_when_absent() {
        type Switch = fn(&TeamEntry) -> Option<bool>;
        let cases: [(&str, &str, &str, Switch, PesVersion, PesVersion); 2] = [
            (
                "switch_preset_tactics",
                "PES 19 and later; true = all three presets can be used in a match",
                "players_to_join_attack = ",
                |team| team.tactics.switch_presets,
                PesVersion::Pes19,
                PesVersion::Pes17,
            ),
            (
                "auto_lineup_select",
                "PES 17 and later; true = By Ability, the game picks the lineup itself; false = Unedited",
                "# switch_preset_tactics = ",
                |team| team.tactics.auto_lineup,
                PesVersion::Pes17,
                PesVersion::Pes16,
            ),
        ];
        for (key, comment, above_it, switch, version, without) in cases {
            let line = |on: bool| {
                let body = format!("{key} = {on}");
                let gap = " ".repeat(32 - body.len());
                format!("{body}{gap}# {comment}\n")
            };
            let (file, _) = open(version);
            let team_with = |on: bool| {
                file.teams()
                    .iter()
                    .find(|team| switch(team) == Some(on))
                    .expect("premise: the fixture has teams with it on and with it off")
            };
            for on in [true, false] {
                let text = text_of(version, team_with(on));
                let (above, below) = text.split_once(&line(on)).expect("the emitted line");
                assert!(
                    above
                        .lines()
                        .last()
                        .is_some_and(|line| line.starts_with(above_it)),
                    "{above}"
                );
                for (text, expected) in [(text.clone(), on), (format!("{above}{below}"), !on)] {
                    let target = imported(version, &text, team_with(!on));
                    assert_eq!(switch(&target), Some(expected), "{text}");
                }
            }

            let (file, _) = open(without);
            let text = text_of(without, file.teams().first().expect("a team"));
            assert!(text.contains(&format!("\n# {}", line(false))), "{text}");
        }
    }

    /// The first line of `text` that sets `key`, whole.
    fn line_of<'a>(text: &'a str, key: &str) -> &'a str {
        text.lines()
            .find(|line| line.starts_with(&format!("{key} = ")))
            .unwrap_or_else(|| panic!("no {key} line in:\n{text}"))
    }

    /// `rivals` and `banners` follow the colours in `[team]`, each with its
    /// comment, a rival slot at Off written 0. A document with neither writes
    /// the commented examples.
    #[test]
    fn the_rivals_and_the_banners_are_written_after_the_colours() {
        let (file, _) = open(PesVersion::Pes15);
        let text = text_of(PesVersion::Pes15, file.team(701).expect("team 701"));
        let rivals =
            "rivals = [722, 728, 0]          # the team IDs of its three rival clubs; 0 = Off";
        assert_eq!(line_of(&text, "rivals"), rivals);
        let text = text_of(PesVersion::Pes15, file.team(756).expect("team 756"));
        let comment = "# the texts on its supporters' four banners, 15 characters each at most; PES 2021 draws a black square for an accented letter such as É; \"\" = no text";
        assert_eq!(
            line_of(&text, "banners"),
            format!("banners = [\"YURI\", \"PURE LOVE\", \"HOMU HOMU\", \"MACARONS\"] {comment}")
        );
        let team = text.split_once("[team]\n").expect("the team table").1;
        let keys: Vec<&str> = team
            .lines()
            .map_while(|line| line.trim_start_matches("# ").split_once(" = "))
            .map(|(key, _)| key)
            .collect();
        assert_eq!(
            keys[5..],
            ["color_1", "color_2", "rivals", "banners", "kit_slots"]
        );

        let text = TeamToml::default().to_toml().expect("to_toml");
        for line in [
            "# rivals = [0, 0, 0]              # the team IDs of its three rival clubs; 0 = Off",
            &format!("# banners = [\"\", \"\", \"\", \"\"]      {comment}"),
        ] {
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }
    }

    /// Each of the two keys, alone in a document, takes a team's rivals or
    /// banners onto another, and a team without any clears them. Every other
    /// field stays the target's, and a document without the keys changes
    /// nothing. PES 15 has no edited flag for them.
    #[test]
    fn the_rivals_and_the_banners_are_carried_and_left_alone_when_absent() {
        for (version, with_rivals, with_banners, without, clear, set) in [
            (PesVersion::Pes15, 707, 756, 702, None, None),
            (PesVersion::Pes16, 702, 756, 703, Some(false), Some(true)),
            (PesVersion::Pes21, 785, 813, 703, Some(false), Some(true)),
        ] {
            let (file, _) = open(version);
            let team = |id| file.team(id).expect("in the fixture");
            let (rivals, banners, none) = (team(with_rivals), team(with_banners), team(without));
            assert!(rivals.rivals.iter().all(|id| *id != RIVAL_OFF), "premise");
            assert!(
                banners.banners.iter().all(|b| !b.text.is_empty()),
                "premise"
            );
            assert_eq!(none.rivals, [RIVAL_OFF; 3], "premise");
            assert_eq!(none.banners, <[Banner; 4]>::default(), "premise");
            assert_eq!(
                (none.edit_flags.rivals, none.edit_flags.banners),
                (clear, clear),
                "premise"
            );

            for (from, onto) in [(rivals, none), (none, rivals)] {
                let line = line_of(&text_of(version, from), "rivals").to_owned();
                let mut expected = onto.clone();
                expected.rivals = from.rivals;
                expected.edit_flags.rivals = set;
                let target = imported(version, &format!("[team]\n{line}\n"), onto);
                assert_eq!(target, expected, "{version:?} {line}");
            }
            for (from, onto) in [(banners, none), (none, banners)] {
                let line = line_of(&text_of(version, from), "banners").to_owned();
                let mut expected = onto.clone();
                expected.banners = from.banners.clone();
                expected.edit_flags.banners = set;
                let target = imported(version, &format!("[team]\n{line}\n"), onto);
                assert_eq!(target, expected, "{version:?} {line}");
            }
            for team in [rivals, banners] {
                assert_eq!(&imported(version, "[team]\nid = 1\n", team), team);
            }
        }
    }

    /// The edited flags and the banner numbers follow what an import changes:
    /// the team's own values leave them as they are, whatever they hold.
    #[test]
    fn an_import_marks_the_rivals_and_banners_it_changes_and_no_other() {
        let (file, _) = open(PesVersion::Pes21);
        let mut team = file.team(701).expect("team 701").clone();
        team.rivals = [702, RIVAL_OFF, 714];
        // Numbers that do not match their texts, as some saves hold.
        for (banner, (text, number)) in
            team.banners
                .iter_mut()
                .zip([("ALPHA", 0), ("BRAVO", 0), ("", 2), ("DELTA", 0)])
        {
            banner.text = text.to_owned();
            banner.number = number;
        }
        (team.edit_flags.rivals, team.edit_flags.banners) = (Some(false), Some(false));

        type Change = fn(&mut TeamEntry);
        let cases: [(&str, Change); 6] = [
            ("rivals = [702, 0, 714]", |_| {}),
            ("rivals = [702, 703, 714]", |team| {
                team.rivals[1] = 703;
                team.edit_flags.rivals = Some(true);
            }),
            ("banners = [\"ALPHA\", \"BRAVO\", \"\", \"DELTA\"]", |_| {}),
            ("banners = [\"ALPHA\", \"BRAVO\", \"\", \"ECHO\"]", |team| {
                team.banners[3].text = "ECHO".to_owned();
                team.banners[3].number = 3;
                team.edit_flags.banners = Some(true);
            }),
            (
                "banners = [\"ALPHA\", \"BRAVO\", \"CHARLIE\", \"DELTA\"]",
                |team| {
                    team.banners[2].text = "CHARLIE".to_owned();
                    team.edit_flags.banners = Some(true);
                },
            ),
            ("banners = [\"ALPHA\", \"\", \"\", \"DELTA\"]", |team| {
                team.banners[1].text = String::new();
                team.edit_flags.banners = Some(true);
            }),
        ];
        for (line, change) in cases {
            let mut expected = team.clone();
            change(&mut expected);
            let target = imported(PesVersion::Pes21, &format!("[team]\n{line}\n"), &team);
            assert_eq!(target, expected, "{line}");
        }

        // A numbered banner emptied goes back to 0.
        team.banners[3].number = 3;
        let line = "[team]\nbanners = [\"ALPHA\", \"BRAVO\", \"\", \"\"]\n";
        let target = imported(PesVersion::Pes21, line, &team);
        assert_eq!(target.banners[3], Banner::default());
        assert_eq!(target.banners[2].number, 2, "an unchanged text's number");
    }

    /// A rival is a team id of 18 bits at most: 262143, the highest, is the
    /// value the save stores for Off; one more, or less than 0, is refused.
    #[test]
    fn a_rival_past_18_bits_is_refused() {
        let doc = TeamToml::parse("[team]\nrivals = [701, 262143, 0]\n").expect("the edge parses");
        assert_eq!(doc.team.rivals, Some([701, RIVAL_OFF, RIVAL_OFF]));
        for past in [262_144, -1] {
            let err = TeamToml::parse(&format!("[team]\nrivals = [701, {past}, 0]\n"))
                .expect_err("out of range");
            assert!(
                matches!(
                    &err,
                    TeamTomlError::OutOfRange { key, value, range }
                        if key == "team.rivals" && *value == past && range == "0 to 262143"
                ),
                "{err:?}"
            );
        }
    }

    /// A banner holds 15 single-byte characters: a sixteenth, or a character
    /// above U+00FF, is refused at its place with nothing written.
    #[test]
    fn a_banner_that_does_not_fit_its_field_is_refused() {
        let (file, _) = open(PesVersion::Pes19);
        let mut team = file.team(712).expect("team 712").clone();
        // The file empties the first banner, so a refusal that came after
        // that write would show.
        team.banners[0].text = "FIRST".to_owned();
        let team = &team;
        let line = |text: &str| format!("[team]\nbanners = [\"\", \"\", \"{text}\", \"\"]\n");
        let fits = "FIFTEEN LETTERS";
        assert_ne!(team.banners[2].text, fits, "premise");
        let target = imported(PesVersion::Pes19, &line(fits), team);
        assert_eq!(target.banners[2].text, fits);
        for text in ["SIXTEEN LETTERS!", "Ā"] {
            let mut target = team.clone();
            let err = TeamToml::parse(&line(text))
                .expect("parses")
                .apply(PesVersion::Pes19, &mut target, &mut [])
                .expect_err("does not fit");
            let key = match &err {
                TeamTomlError::TextTooLong { path, max: 15 } => path,
                TeamTomlError::WrongType { key, .. } => key,
                other => panic!("{text}: {other:?}"),
            };
            assert_eq!(key, "team.banners.3", "{err:?}");
            assert_eq!(&target, team, "nothing was written");
        }
    }

    /// A banner's quotes and backslashes come back from the file as the team
    /// holds them.
    #[test]
    fn a_banners_quotes_survive_the_document() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.team(712).expect("team 712");
        let mut quoted = team.clone();
        quoted.banners[1] = Banner {
            text: r#""W" \ 'L'"#.to_owned(),
            number: 1,
        };
        assert_ne!(team.banners, quoted.banners, "premise");
        let text = text_of(PesVersion::Pes19, &quoted);
        let target = imported(PesVersion::Pes19, &text, team);
        assert_eq!(target.banners, quoted.banners, "{text}");
    }

    /// The manager id follows the team, as the base copy id follows the
    /// player: a `manager_id` equal to the file's `[team] id` names the
    /// source team's own coach record, so the import writes the target's
    /// own id; any other value names a coach the member chose and applies
    /// as written, and so does every value of a file with no `[team] id`.
    /// Team 714 (/co/)'s file onto team 701 (/3/).
    #[test]
    fn an_own_team_manager_id_imports_as_the_targets_own_id() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.team(701).expect("team 701 is in the fixture");
        for (id, manager_id, expected) in [
            ("id = 714\n", 714, 701),
            ("id = 714\n", 790, 790),
            ("", 714, 714),
        ] {
            let doc = TeamToml::parse(&format!("[team]\n{id}manager_id = {manager_id}\n"))
                .expect("parses");
            let mut target = team.clone();
            // Neither outcome the target already holds, so a skipped write
            // would show.
            target.manager_id = Some(5);
            doc.apply(PesVersion::Pes19, &mut target, &mut [])
                .expect("applies");
            assert_eq!(
                target.manager_id,
                Some(expected),
                "{id:?}, manager_id = {manager_id}"
            );
            assert_eq!(target.id, 701, "{id:?}");
        }
    }

    /// A same-version document's unsupported edit flag is an error even
    /// set to false: PES 18 stores no team strip flag, so its own document
    /// cannot write one. The error leaves the team unchanged.
    #[test]
    fn a_same_version_unsupported_edit_flag_set_false_is_an_error() {
        let (file, _) = open(PesVersion::Pes18);
        let team = file.teams().first().expect("a team");
        let doc = TeamToml::parse("pes_version = 18\n\n[team.edit_flags]\nstrip = false\n")
            .expect("parses");
        let mut target = team.clone();
        let err = doc
            .apply(PesVersion::Pes18, &mut target, &mut [])
            .expect_err("a same-version unsupported flag is an error");
        assert!(
            matches!(
                err,
                TeamTomlError::NotInThisVersion { ref path } if path == "team.edit_flags.strip"
            ),
            "{err:?}"
        );
        assert_eq!(&target, team);
    }

    /// An edit flag a foreign document's target version lacks is noted only
    /// when set: `false` is dropped note-free, `true` with a
    /// `NotInThisVersion` note. PES 17 alone stores `strip`, PES 15
    /// `short_name`, and PES 20 and 21 `stadium`. A same-version document
    /// still writes the `false` flag the save stores.
    #[test]
    fn a_foreign_edit_flag_is_noted_only_when_set() {
        for (version, from, flag) in [
            (PesVersion::Pes21, 17, "strip"),
            (PesVersion::Pes17, 15, "short_name"),
            (PesVersion::Pes17, 21, "stadium"),
        ] {
            let (file, _) = open(version);
            let team = file.teams().first().expect("a team");
            for set in [false, true] {
                let doc = TeamToml::parse(&format!(
                    "pes_version = {from}\n\n[team.edit_flags]\n{flag} = {set}\n"
                ))
                .expect("parses");
                let mut target = team.clone();
                let notes = doc.apply(version, &mut target, &mut []).expect("applies");
                let expected: Vec<ImportNote> = set
                    .then(|| ImportNote::NotInThisVersion {
                        path: format!("team.edit_flags.{flag}"),
                    })
                    .into_iter()
                    .collect();
                assert_eq!(notes, expected, "{flag} = {set}");
                assert_eq!(&target, team, "{flag} = {set} writes nothing");
            }
        }

        // A flag that the save stores is written when `false` too, whichever
        // version the document is from.
        let (file17, _) = open(PesVersion::Pes17);
        let team17 = file17.teams().first().expect("a team");
        for from in [17, 15] {
            let doc = TeamToml::parse(&format!(
                "pes_version = {from}\n\n[team.edit_flags]\nstrip = false\n"
            ))
            .expect("parses");
            let mut target = team17.clone();
            target.edit_flags.strip = Some(true);
            let notes = doc
                .apply(PesVersion::Pes17, &mut target, &mut [])
                .expect("applies");
            assert!(notes.is_empty(), "from {from}: {notes:?}");
            assert_eq!(target.edit_flags.strip, Some(false), "from {from}");
        }
    }

    /// (c) A foreign document's unsupported key is a note; the target's own
    /// version (or no version) makes it an error. Either way nothing applied.
    #[test]
    fn a_version_gated_team_field_is_a_note_across_versions_and_an_error_within() {
        let kit_slots = format!(
            "kit_slots = [{}]",
            ["{ number = 1, binding = 5 }"; 10].join(", ")
        );
        for (version, from, key, line) in [
            (PesVersion::Pes16, 21, "manager_id", "manager_id = 5"),
            (PesVersion::Pes16, 21, "color_1", "color_1 = [9, 8, 7]"),
            (PesVersion::Pes16, 21, "color_2", "color_2 = [9, 8, 7]"),
            (PesVersion::Pes21, 17, "kit_slots", kit_slots.as_str()),
            (
                PesVersion::Pes17,
                15,
                "edit_flags.short_name",
                "edit_flags = { short_name = true }",
            ),
            (
                PesVersion::Pes17,
                21,
                "edit_flags.stadium",
                "edit_flags = { stadium = true }",
            ),
        ] {
            let path = format!("team.{key}");
            let (file, _) = open(version);
            let team = file.teams().first().expect("a team");
            let own = version.number();

            let foreign = TeamToml::parse(&format!("pes_version = {from}\n\n[team]\n{line}\n"))
                .expect("parses");
            let mut target = team.clone();
            let notes = foreign
                .apply(version, &mut target, &mut [])
                .expect("note, not error");
            assert_eq!(
                notes,
                vec![ImportNote::NotInThisVersion { path: path.clone() }],
                "{key}"
            );
            assert_eq!(&target, team, "{key}");

            for head in [String::new(), format!("pes_version = {own}\n\n")] {
                let doc = TeamToml::parse(&format!("{head}[team]\n{line}\n")).expect("parses");
                let mut target = team.clone();
                let err = doc
                    .apply(version, &mut target, &mut [])
                    .expect_err("hard error");
                assert!(
                    matches!(&err, TeamTomlError::NotInThisVersion { path: at } if *at == path),
                    "{key}: {err:?}"
                );
                assert_eq!(&target, team, "{key}");
            }
        }
    }

    /// (d) An instruction the target cannot store degrades to Off with a note;
    /// a version with no instruction table drops the table silently.
    #[test]
    fn an_unencodable_instruction_is_a_note_and_no_table_is_silent() {
        let text = "pes_version = 19\n\n[tactics.preset_1.instructions]\n\
            attack = [{ instruction = \"defensive\", player = 3 }, { instruction = \"off\", player = 2 }]\n\
            defence = [{ instruction = \"wing_back\", player = 1 }, { instruction = \"off\", player = 2 }]\n";
        let doc = TeamToml::parse(text).expect("parses");

        let (file17, _) = open(PesVersion::Pes17);
        let team17 = file17.teams().first().expect("a team");
        let mut target = team17.clone();
        // Neither side's stored entry 1 may already hold what the document
        // writes (`off` on roster slot 2), or a skipped second entry would
        // pass.
        for side in [
            target.tactics.presets[0].attack_instructions,
            target.tactics.presets[0].defence_instructions,
        ]
        .into_iter()
        .flatten()
        {
            assert_ne!(
                side[1],
                AdvancedInstruction {
                    instruction: 0,
                    player: 1
                },
                "the fixture's entry 1 is not already the written one"
            );
        }
        let notes = doc
            .apply(PesVersion::Pes17, &mut target, &mut [])
            .expect("applies");
        assert_eq!(
            notes,
            vec![
                ImportNote::NotEncodable {
                    path: "tactics.preset_1.instructions.attack".to_string(),
                    label: "defensive".to_string()
                },
                ImportNote::NotEncodable {
                    path: "tactics.preset_1.instructions.defence".to_string(),
                    label: "wing_back".to_string()
                }
            ]
        );
        let off = AdvancedInstruction {
            instruction: 0,
            player: 255,
        };
        let stored = target.tactics.presets[0]
            .attack_instructions
            .expect("PES 17 has instructions");
        assert_eq!(stored[0], off, "defensive fell back to Off, with nobody");
        assert_eq!(
            stored[1],
            AdvancedInstruction {
                instruction: 0,
                player: 1
            },
            "the second entry wrote too"
        );
        let stored = target.tactics.presets[0]
            .defence_instructions
            .expect("PES 17 has instructions");
        assert_eq!(stored[0], off, "wing_back fell back to Off, with nobody");
        assert_eq!(
            stored[1],
            AdvancedInstruction {
                instruction: 0,
                player: 1
            },
            "the second entry wrote too"
        );

        let (file16, _) = open(PesVersion::Pes16);
        let team16 = file16.teams().first().expect("a team");
        let mut target = team16.clone();
        let notes = doc
            .apply(PesVersion::Pes16, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        assert!(target.tactics.presets[0].attack_instructions.is_none());
    }

    /// (e) Parse errors carry the dotted path, the expected shape and the
    /// allowed range/labels.
    #[test]
    fn parse_errors_are_typed() {
        let err = TeamToml::parse("[team]\nbogus = 1\n").expect_err("unknown key");
        assert!(
            matches!(&err, TeamTomlError::UnknownKey { key } if key == "team.bogus"),
            "{err:?}"
        );
        let err = TeamToml::parse("[tactics]\nbench_order = \"x\"\n").expect_err("wrong type");
        assert!(matches!(err, TeamTomlError::WrongType { .. }), "{err:?}");
        for (slider, highest) in [
            ("support_range", 10),
            ("defensive_line", 10),
            ("compactness", 10),
            ("numbers_in_attack", 3),
            ("numbers_in_defence", 3),
        ] {
            for typed in [0, highest + 1] {
                let err =
                    TeamToml::parse(&format!("[tactics.preset_1.sliders]\n{slider} = {typed}\n"))
                        .expect_err("out of range");
                assert!(
                    matches!(
                        &err,
                        TeamTomlError::OutOfRange { key, value, range }
                            if *key == format!("tactics.preset_1.sliders.{slider}")
                                && *value == typed
                                && *range == format!("1 to {highest}")
                    ),
                    "{err:?}"
                );
            }
        }
        for typed in [14, 22, -1] {
            let err = TeamToml::parse(&format!("pes_version = {typed}\n")).expect_err("no PES");
            assert!(
                matches!(
                    &err,
                    TeamTomlError::OutOfRange { key, value, range }
                        if key == "pes_version" && *value == typed && range == "15 to 21"
                ),
                "{err:?}"
            );
        }
        let err = TeamToml::parse("pes_version = \"19\"\n").expect_err("a string");
        assert!(
            matches!(&err, TeamTomlError::WrongType { key, .. } if key == "pes_version"),
            "{err:?}"
        );
        let err = TeamToml::parse("[tactics.preset_1.style]\nattacking_styles = \"posession\"\n")
            .expect_err("unknown label");
        assert!(
            matches!(
                &err,
                TeamTomlError::UnknownLabel { key, label, allowed }
                    if key == "tactics.preset_1.style.attacking_styles"
                        && label == "posession"
                        && allowed == "\"counter_attack\", \"possession\""
            ),
            "{err:?}"
        );
        let ten = (0..10)
            .map(|_| "{ position = \"GK\", x = 0, y = 0 }")
            .collect::<Vec<_>>()
            .join(", ");
        let err = TeamToml::parse(&format!(
            "[tactics.preset_1.formation_1]\nplayers = [{ten}]\n"
        ))
        .expect_err("ten entries");
        assert!(matches!(err, TeamTomlError::WrongType { .. }), "{err:?}");
    }

    /// A present `[instructions]` or `[formation_N]` table requires its keys;
    /// a missing one is `MissingKey`, not a defaulted section that `apply`
    /// would then write over the target's real instructions.
    #[test]
    fn a_present_table_missing_a_required_key_is_an_error() {
        let err = TeamToml::parse(
            "[tactics.preset_1.instructions]\n\
             defence = [{ instruction = \"off\", player = 0 }, { instruction = \"off\", player = 0 }]\n",
        )
        .expect_err("attack is required once the table exists");
        assert!(
            matches!(&err, TeamTomlError::MissingKey { key }
                if key == "tactics.preset_1.instructions.attack"),
            "{err:?}"
        );
        let err = TeamToml::parse("[tactics.preset_1.formation_1]\n")
            .expect_err("players is required once the table exists");
        assert!(
            matches!(&err, TeamTomlError::MissingKey { key }
                if key == "tactics.preset_1.formation_1.players"),
            "{err:?}"
        );
    }

    /// Every version's player schema stores a shirt-name text field, so
    /// `shirt_name_from`'s lookup `expect` is provably unreachable.
    #[test]
    fn every_version_stores_a_shirt_name() {
        for version in PesVersion::ALL {
            assert!(
                schema_for(version)
                    .player
                    .texts
                    .iter()
                    .any(|spec| spec.text == PlayerText::ShirtName),
                "{version:?}"
            );
        }
        assert_eq!(shirt_name_from("lord fulp", PesVersion::Pes19), "LORD FULP");
    }

    /// The formation note sits before the first formation table alone:
    /// how a formation's `players` read, said once.
    #[test]
    fn the_formation_note_sits_before_preset_1s_first_formation_only() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let text = TeamToml::from_team(PesVersion::Pes19, team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        let note = "# players: where each starting_eleven player stands, in its order";
        assert!(text.contains(&format!("{note}\n[tactics.preset_1.formation_1]")));
        assert_eq!(text.matches(note).count(), 1, "the note once");
    }

    /// A formation emits as a multi-line array, one entry per line.
    #[test]
    fn formations_emit_one_entry_per_line() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let text = TeamToml::from_team(PesVersion::Pes19, team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        let lines: Vec<&str> = text.lines().collect();
        let at = lines
            .iter()
            .position(|l| *l == "players = [")
            .expect("a formation's players array");
        for (i, line) in lines[at + 1..at + 12].iter().enumerate() {
            assert!(
                line.starts_with("    { position = \"") && line.ends_with(" },"),
                "line {i}: {line:?}"
            );
        }
        assert_eq!(lines[at + 12], "]");
        // The multi-line form still parses back to the same document.
        let doc = TeamToml::from_team(PesVersion::Pes19, team, &[]).expect("from_team");
        assert_eq!(TeamToml::parse(&text).expect("reparse"), doc);
    }

    /// (f) The emitted text opens with the spec's TOML block's lines.
    #[test]
    fn the_emitted_text_follows_the_plan_block() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let text = TeamToml::from_team(PesVersion::Pes19, team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(
            lines[0],
            "# One team of one save. A key left out is left untouched on import, at every level."
        );
        let version_body = "pes_version = 19";
        assert_eq!(
            lines[1],
            format!(
                "{version_body}{}# the PES version of the save this was exported from; importing into another version converts the values",
                " ".repeat(32 - version_body.len())
            )
        );
        assert_eq!(lines[2], "");
        assert_eq!(lines[3], "[team]");
        assert!(lines[4].starts_with("id = "), "{:?}", lines[4]);
        let manager = lines
            .iter()
            .find(|l| l.starts_with("manager_id"))
            .expect("a manager_id line");
        let body = format!("manager_id = {}", team.manager_id.expect("PES 19 has it"));
        let expected = format!("{body}{}# PES 17 and later", " ".repeat(32 - body.len()));
        assert_eq!(*manager, expected, "the comment sits at column 33");
        // Every version stores the stadium id, so its line names none.
        let stadium = lines
            .iter()
            .find(|l| l.starts_with("stadium_id"))
            .expect("a stadium_id line");
        let expected = format!("stadium_id = {}", team.stadium_id.expect("PES 19 has it"));
        assert_eq!(*stadium, expected, "no version comment");
    }

    /// The block's comments are the writer's: every comment line and
    /// `#`-tail the spec block shows appears in a real save's text, so a
    /// comment added to the block without the writer (or dropped from the
    /// writer) fails here. PES 19 is the block's `pes_version`.
    #[test]
    fn every_comment_of_the_spec_block_is_emitted() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file
            .teams()
            .iter()
            .find(|team| team.roster.iter().any(|slot| slot.player_id != 0))
            .expect("a team with rostered players");
        let players: Vec<&PlayerEntry> = file.players().iter().collect();
        let text = TeamToml::from_team(PesVersion::Pes19, team, &players)
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        for comment in crate::test_support::spec_block_comments(
            "docs/spec/pes_savefile/operations.md",
            "starting_eleven = [1, 11, 4, 2, 6, 5, 10, 3, 7, 8, 9]",
        ) {
            assert!(
                text.contains(&comment),
                "a comment the writer does not emit: {comment}"
            );
        }
    }

    /// A tactics key the target's schema lacks is a `NotInThisVersion` note
    /// across versions and an error within, on or off — `has` and `has_preset` both.
    #[test]
    fn a_version_gated_tactics_field_is_a_note_across_versions_and_an_error_within() {
        for (version, table, key, from) in [
            (
                PesVersion::Pes15,
                "tactics.auto",
                "attack_defence_levels",
                19,
            ),
            (PesVersion::Pes15, "tactics.preset_1.style", "fluid", 19),
            (PesVersion::Pes17, "tactics", "switch_preset_tactics", 19),
            (PesVersion::Pes16, "tactics", "auto_lineup_select", 17),
        ] {
            let (file, _) = open(version);
            let team = file.teams().first().expect("a team");
            let path = format!("{table}.{key}");
            let own = u16::from(version);
            let import = |text: &str| {
                let doc = TeamToml::parse(text).expect("parses");
                let mut target = team.clone();
                let outcome = doc.apply(version, &mut target, &mut []);
                assert_eq!(&target, team, "{text:?}");
                outcome
            };

            for value in [true, false] {
                let keys = format!("[{table}]\n{key} = {value}\n");
                let notes = import(&format!("pes_version = {from}\n\n{keys}"))
                    .expect("a foreign gated key is a note");
                assert_eq!(
                    notes,
                    vec![ImportNote::NotInThisVersion { path: path.clone() }],
                    "{keys:?}"
                );
                for text in [keys.clone(), format!("pes_version = {own}\n\n{keys}")] {
                    let err = import(&text).expect_err("a same-version gated key is an error");
                    assert!(
                        matches!(&err, TeamTomlError::NotInThisVersion { path: at } if *at == path),
                        "{text:?}: {err:?}"
                    );
                }
            }
        }
    }

    /// `shirt_name_from`: upper-case, colour codes stripped, cut to the
    /// field's `len - 1` by characters: 18 bytes on PES 15 and 17 to 19
    /// (17 chars), 16 on PES 16 (15), 61 on PES 20 and 21 (60).
    #[test]
    fn shirt_name_from_uppercases_strips_and_cuts_by_chars() {
        assert_eq!(shirt_name_from("Snuffy", PesVersion::Pes19), "SNUFFY");
        // A `\x11c` colour code and its eight payload bytes are stripped.
        assert_eq!(
            shirt_name_from(
                "\x11c\x00\x00\x00\x00\x00\x00\x00\x00Snuffy",
                PesVersion::Pes19
            ),
            "SNUFFY"
        );
        // The field's length less its terminator, per version.
        let long = "a".repeat(80);
        assert_eq!(shirt_name_from(&long, PesVersion::Pes19), "A".repeat(17));
        assert_eq!(shirt_name_from(&long, PesVersion::Pes15), "A".repeat(17));
        assert_eq!(shirt_name_from(&long, PesVersion::Pes16), "A".repeat(15));
        assert_eq!(shirt_name_from(&long, PesVersion::Pes21), "A".repeat(60));
        // Accented chars upper-case and count once, not per UTF-8 byte.
        assert_eq!(shirt_name_from("aéü", PesVersion::Pes19), "AÉÜ");
        let accented = "é".repeat(30);
        assert_eq!(
            shirt_name_from(&accented, PesVersion::Pes19)
                .chars()
                .count(),
            17
        );
    }

    /// A team text of exactly the field's capacity applies; one byte over
    /// is `TextTooLong` and writes nothing.
    #[test]
    fn a_team_text_at_the_fields_capacity_applies_and_one_more_is_refused() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let texts = schema_for(PesVersion::Pes19).team.texts;
        let name_max = text_max(texts, TeamText::Name);
        let short_max = text_max(texts, TeamText::ShortName);
        let doc = |name: &str, short: &str| {
            TeamToml::parse(&format!(
                "[team]\nname = \"{name}\"\nshort_name = \"{short}\"\n"
            ))
            .expect("parses")
        };

        let mut target = team.clone();
        doc(&"N".repeat(name_max), &"S".repeat(short_max))
            .apply(PesVersion::Pes19, &mut target, &mut [])
            .expect("at capacity applies");
        assert_eq!(target.name, "N".repeat(name_max));
        assert_eq!(target.short_name, "S".repeat(short_max));

        for (name_over, short_over, key, max) in [
            (true, false, "team.name", name_max),
            (false, true, "team.short_name", short_max),
        ] {
            let name = "N".repeat(name_max + usize::from(name_over));
            let short = "S".repeat(short_max + usize::from(short_over));
            let mut target = team.clone();
            let err = doc(&name, &short)
                .apply(PesVersion::Pes19, &mut target, &mut [])
                .expect_err("one byte over");
            assert!(
                matches!(
                    err,
                    TeamTomlError::TextTooLong { ref path, max: m }
                        if path == key && m == max
                ),
                "{err:?}"
            );
            assert_eq!(&target, team, "nothing was written");
        }
    }

    /// An embedded NUL would reload as a truncated string at the codec's
    /// terminator, so it is refused at parse, like a NUL in settings.toml's name.
    #[test]
    fn a_nul_inside_a_text_is_refused_at_parse() {
        for (key, doc) in [
            ("team.name", "[team]\nname = \"A\\u0000B\"\n"),
            ("team.short_name", "[team]\nshort_name = \"A\\u0000B\"\n"),
            ("players.01.name", "[players.01]\nname = \"A\\u0000B\"\n"),
            (
                "players.01.shirt_name",
                "[players.01]\nshirt_name = \"A\\u0000B\"\n",
            ),
            (
                "team.banners.2",
                "[team]\nbanners = [\"\", \"A\\u0000B\", \"\", \"\"]\n",
            ),
        ] {
            match TeamToml::parse(doc) {
                Err(TeamTomlError::WrongType {
                    key: found,
                    expected,
                }) => {
                    assert_eq!(found, key);
                    assert_eq!(expected, "a string without NUL");
                }
                other => panic!("{key}: expected WrongType, got {other:?}"),
            }
        }
    }

    /// An unknown member inside an inline record is `UnknownKey`, the same
    /// rule as top-level keys: a dropped member would not survive emission.
    #[test]
    fn an_unknown_member_of_an_inline_record_is_rejected() {
        let kit_slot = "{ number = 0, binding = 0 }";
        let formation_player = "{ position = \"CF\", x = 1, y = 1 }";
        let instruction = "{ instruction = \"off\", player = 0 }";
        for (key, doc) in [
            (
                "team.kit_slots.1.extra",
                format!(
                    "[team]\nkit_slots = [{{ number = 0, binding = 0, extra = 3 }}, {}]\n",
                    (0..9).map(|_| kit_slot).collect::<Vec<_>>().join(", ")
                ),
            ),
            (
                "tactics.preset_1.formation_1.players.1.extra",
                format!(
                    "[tactics.preset_1.formation_1]\nplayers = [{{ position = \"CF\", x = 1, y = 1, extra = 2 }}, {}]\n",
                    (0..10)
                        .map(|_| formation_player)
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            ),
            (
                "tactics.preset_1.instructions.attack.1.extra",
                format!(
                    "[tactics.preset_1.instructions]\nattack = [{{ instruction = \"off\", player = 0, extra = 1 }}, {instruction}]\ndefence = [{instruction}, {instruction}]\n"
                ),
            ),
        ] {
            match TeamToml::parse(&doc) {
                Err(TeamTomlError::UnknownKey { key: found }) => assert_eq!(found, key),
                other => panic!("{key}: expected UnknownKey, got {other:?}"),
            }
        }
    }

    /// Roster slots and marked opponents read as the screens count them: from
    /// 1, `[players.05]` being slot 5, and 0 for nobody, over the stored slots
    /// counting from 0 and 255. Written back the same, and a marked opponent
    /// past the eleventh refused.
    #[test]
    fn slots_count_from_one_and_zero_is_nobody() {
        let (file, _) = open(PesVersion::Pes17);
        let mut target = file.team(701).expect("team 701").clone();
        let doc = TeamToml::parse(
            "[tactics.set_pieces]\ncaptain = 5\npenalty = 0\n\n\
             [tactics.preset_1]\nman_marking = [0, 0, 0, 0, 11, 0, 0, 3, 0, 0, 1]\n",
        )
        .expect("parses");
        doc.apply(PesVersion::Pes17, &mut target, &mut [])
            .expect("applies");
        assert_eq!(target.tactics.set_pieces.captain, 4);
        assert_eq!(target.tactics.set_pieces.penalty, 255);
        assert_eq!(
            target.tactics.presets[0].man_marking,
            [255, 255, 255, 255, 10, 255, 255, 2, 255, 255, 0]
        );

        let players: Vec<&PlayerEntry> = file.players().iter().collect();
        let text = TeamToml::from_team(PesVersion::Pes17, &target, &players)
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        for line in [
            "captain = 5",
            "penalty = 0",
            "man_marking = [0, 0, 0, 0, 11, 0, 0, 3, 0, 0, 1]",
        ] {
            assert!(text.contains(line), "{line} missing from:\n{text}");
        }

        let past = TeamToml::parse(
            "[tactics.preset_1]\nman_marking = [12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]\n",
        );
        assert!(
            matches!(past, Err(TeamTomlError::OutOfRange { value: 12, .. })),
            "{past:?}"
        );
    }

    /// A document with no team colours (a PES 15 or 16 export) writes
    /// each as the three-number example, commented out, with its
    /// comment: both lines whole, so a stale copy of either fails.
    #[test]
    fn absent_team_colours_write_the_commented_example() {
        let text = TeamToml::parse("[team]\n")
            .expect("parses")
            .to_toml()
            .expect("to_toml");
        for key in ["color_1", "color_2"] {
            let line = format!(
                "# {key} = [0, 0, 0]             # PES 17 and later; red, green, blue: \
                 0 to 63 each, as the game shows them"
            );
            assert!(text.lines().any(|l| l == line), "{line}\n{text}");
        }
    }

    /// A team colour is the save's three channels, 0 to 63 each as the
    /// game's sliders show them: written `[10, 20, 30]`, parsed back to
    /// both colours unchanged.
    #[test]
    fn team_colours_are_the_stored_numbers() {
        let colors = [
            TeamColor {
                red: 10,
                green: 20,
                blue: 30,
            },
            TeamColor {
                red: 63,
                green: 0,
                blue: 63,
            },
        ];
        let (file, _) = open(PesVersion::Pes17);
        let mut team = file.teams().first().expect("a team").clone();
        team.colors = Some(colors);
        let text = TeamToml::from_team(PesVersion::Pes17, &team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        assert!(text.contains("color_1 = [10, 20, 30]"), "{text}");
        assert!(text.contains("color_2 = [63, 0, 63]"), "{text}");
        let parsed = TeamToml::parse(&text).expect("the emitted text reparses");
        assert_eq!(parsed.team.color_1, Some(colors[0]));
        assert_eq!(parsed.team.color_2, Some(colors[1]));
    }

    /// A colour in any other form is `WrongType` at its key: a string (a
    /// hex colour too), a four-element array, a non-integer element.
    #[test]
    fn a_colour_not_three_numbers_is_the_wrong_type() {
        let array = "an array of three integers from 0 to 63";
        for (doc, expected) in [
            ("[team]\ncolor_1 = \"#285179\"\n", array),
            ("[team]\ncolor_1 = \"10, 20, 30\"\n", array),
            ("[team]\ncolor_1 = [10, 20, 30, 40]\n", array),
            // A non-integer element fails inside `ranged`, with its own text.
            ("[team]\ncolor_1 = [10, \"20\", 30]\n", "an integer"),
        ] {
            match TeamToml::parse(doc) {
                Err(TeamTomlError::WrongType {
                    key,
                    expected: found,
                }) => {
                    assert_eq!(key, "team.color_1", "{doc}");
                    assert_eq!(found, expected, "{doc}");
                }
                other => panic!("{doc}: expected WrongType, got {other:?}"),
            }
        }
    }

    /// A channel past the save's 6 bits is `OutOfRange` at its key, with
    /// the colour's own range ("0 to 63", not the arrays' "0 to 255");
    /// 63, the edge, parses.
    #[test]
    fn a_colour_channel_past_63_is_out_of_range() {
        let err = TeamToml::parse("[team]\ncolor_1 = [10, 64, 30]\n").expect_err("64 is past 63");
        assert!(
            matches!(
                &err,
                TeamTomlError::OutOfRange { key, value: 64, range }
                    if key == "team.color_1" && range == "0 to 63"
            ),
            "{err:?}"
        );
        let doc = TeamToml::parse("[team]\ncolor_1 = [10, 63, 30]\n").expect("63 is the edge");
        assert_eq!(
            doc.team.color_1,
            Some(TeamColor {
                red: 10,
                green: 63,
                blue: 30,
            })
        );
    }

    /// An array of another length (of roster slots, rivals or banners) is
    /// refused naming its count, so a member who left a starter out reads what
    /// is wrong; a wrong-typed element is refused with its own error, not the
    /// array's.
    #[test]
    fn an_arrays_error_names_its_count_and_an_elements_its_own() {
        for (doc, key, expected) in [
            (
                "[tactics]\nstarting_eleven = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9]\n",
                "tactics.starting_eleven",
                "an array of eleven integers",
            ),
            (
                "[tactics]\nbench_order = [1, 2, 3]\n",
                "tactics.bench_order",
                "an array of twelve integers",
            ),
            // The record's whole bench of twenty-one, which the file no
            // longer carries.
            (
                "[tactics]\nbench_order = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20]\n",
                "tactics.bench_order",
                "an array of twelve integers",
            ),
            (
                "[tactics]\nbench_order = [1, \"2\", 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]\n",
                "tactics.bench_order",
                "an integer",
            ),
            (
                "[tactics.preset_1]\nman_marking = [0, 0, 0]\n",
                "tactics.preset_1.man_marking",
                "an array of eleven integers",
            ),
            (
                "[tactics.preset_1]\nman_marking = [0, \"1\", 0, 0, 0, 0, 0, 0, 0, 0, 0]\n",
                "tactics.preset_1.man_marking",
                "an integer",
            ),
            (
                "[tactics]\nplayers_to_join_attack = [1, 2]\n",
                "tactics.players_to_join_attack",
                "an array of three integers",
            ),
            (
                "[team]\nrivals = [701, 702]\n",
                "team.rivals",
                "an array of three team IDs",
            ),
            (
                "[team]\nrivals = [701, 702, 703, 704]\n",
                "team.rivals",
                "an array of three team IDs",
            ),
            (
                "[team]\nrivals = [701, \"/a/\", 0]\n",
                "team.rivals",
                "an integer",
            ),
            (
                "[team]\nbanners = [\"A\", \"B\", \"C\"]\n",
                "team.banners",
                "an array of four strings",
            ),
            (
                "[team]\nbanners = [\"A\", \"B\", 3, \"D\"]\n",
                "team.banners.3",
                "a string",
            ),
        ] {
            match TeamToml::parse(doc) {
                Err(TeamTomlError::WrongType {
                    key: found,
                    expected: text,
                }) => assert_eq!((found.as_str(), text), (key, expected), "{doc}"),
                other => panic!("{doc}: expected WrongType, got {other:?}"),
            }
        }
    }

    /// An array one element short of its fixed length is `WrongType` at its
    /// key, never read with the missing element defaulted: a team colour,
    /// the kit slots and an instruction pair (the slot arrays' rows, with
    /// their texts, are in the table above).
    #[test]
    fn an_array_one_element_short_is_the_wrong_type() {
        let kit_slot = "{ number = 0, binding = 0 }";
        let instruction = "{ instruction = \"off\", player = 0 }";
        for (key, doc) in [
            ("team.color_1", "[team]\ncolor_1 = [1, 2]\n".to_string()),
            (
                "team.kit_slots",
                format!(
                    "[team]\nkit_slots = [{}]\n",
                    (0..9).map(|_| kit_slot).collect::<Vec<_>>().join(", ")
                ),
            ),
            (
                "tactics.preset_1.instructions.attack",
                format!(
                    "[tactics.preset_1.instructions]\nattack = [{instruction}]\ndefence = [{instruction}, {instruction}]\n"
                ),
            ),
        ] {
            match TeamToml::parse(&doc) {
                Err(TeamTomlError::WrongType { key: found, .. }) => assert_eq!(found, key),
                other => panic!("{key}: expected WrongType, got {other:?}"),
            }
        }
    }

    /// A wrong entry of a list of tables is named with its place, from 1, and
    /// with the key at fault where the entry has it.
    #[test]
    fn a_wrong_entry_of_a_list_is_named_by_its_place_and_key() {
        let kit_slots = |second: &str| {
            let rest = ", { number = 0, binding = 0 }".repeat(8);
            format!("[team]\nkit_slots = [{{ number = 0, binding = 0 }}, {second}{rest}]\n")
        };
        let formation = |second: &str| {
            let rest = ", { position = \"CB\", x = 0, y = 0 }".repeat(9);
            format!(
                "[tactics.preset_1.formation_1]\nplayers = [{{ position = \"GK\", x = 0, y = 0 }}, {second}{rest}]\n"
            )
        };
        let instructions = |second: &str| {
            let off = "{ instruction = \"off\", player = 1 }";
            format!(
                "[tactics.preset_1.instructions]\nattack = [{off}, {second}]\ndefence = [{off}, {off}]\n"
            )
        };
        let slot = "team.kit_slots.2";
        let player = "tactics.preset_1.formation_1.players.2";
        let attack = "tactics.preset_1.instructions.attack.2";
        for (doc, entry, key) in [
            (kit_slots("7"), slot, ""),
            (kit_slots("{ number = 256, binding = 0 }"), slot, ".number"),
            (kit_slots("{ number = 0, binding = -1 }"), slot, ".binding"),
            (formation("7"), player, ""),
            (
                formation("{ position = \"XX\", x = 0, y = 0 }"),
                player,
                ".position",
            ),
            (
                formation("{ position = \"CB\", x = 256, y = 0 }"),
                player,
                ".x",
            ),
            (
                formation("{ position = \"CB\", x = 0, y = 256 }"),
                player,
                ".y",
            ),
            (instructions("7"), attack, ""),
            (
                instructions("{ instruction = \"of\", player = 1 }"),
                attack,
                ".instruction",
            ),
            (
                instructions("{ instruction = \"off\", player = 256 }"),
                attack,
                ".player",
            ),
        ] {
            match TeamToml::parse(&doc) {
                Err(
                    TeamTomlError::WrongType { key: found, .. }
                    | TeamTomlError::OutOfRange { key: found, .. }
                    | TeamTomlError::UnknownLabel { key: found, .. },
                ) => assert_eq!(found, format!("{entry}{key}"), "{doc}"),
                other => panic!("{doc}: expected a wrong value, got {other:?}"),
            }
        }
        for (doc, entry, missing) in [
            (kit_slots("{ binding = 0 }"), slot, "number"),
            (kit_slots("{ number = 0 }"), slot, "binding"),
            (formation("{ x = 0, y = 0 }"), player, "position"),
            (formation("{ position = \"CB\", y = 0 }"), player, "x"),
            (formation("{ position = \"CB\", x = 0 }"), player, "y"),
            (instructions("{ player = 1 }"), attack, "instruction"),
            (instructions("{ instruction = \"off\" }"), attack, "player"),
        ] {
            match TeamToml::parse(&doc) {
                Err(TeamTomlError::MissingKey { key }) => {
                    assert_eq!(key, format!("{entry}.{missing}"), "{doc}");
                }
                other => panic!("{doc}: expected a missing key, got {other:?}"),
            }
        }
        for (doc, key) in [
            (
                formation("{ position = 0, x = 0, y = 0 }"),
                format!("{player}.position"),
            ),
            (
                instructions("{ instruction = 0, player = 1 }"),
                format!("{attack}.instruction"),
            ),
        ] {
            match TeamToml::parse(&doc) {
                Err(TeamTomlError::WrongType {
                    key: found,
                    expected,
                }) => assert_eq!((found, expected), (key, "a string"), "{doc}"),
                other => panic!("{doc}: expected WrongType, got {other:?}"),
            }
        }
    }

    /// The kit slot's bound team id is a 24-bit field: `binding` past
    /// 2^24 - 1 is refused at apply, not left for `write_team` to reject.
    #[test]
    fn a_kit_slot_binding_past_the_field_width_is_refused() {
        let (file, _) = open(PesVersion::Pes17);
        let team = file.teams().first().expect("a team");
        let slot = "{ number = 0, binding = 0 }";
        let doc = |binding: u32| {
            TeamToml::parse(&format!(
                "pes_version = 17\n\n[team]\nkit_slots = [{{ number = 0, binding = {binding} }}, {}]\n",
                (0..9).map(|_| slot).collect::<Vec<_>>().join(", ")
            ))
            .expect("parses")
        };

        let mut target = team.clone();
        doc(16777215)
            .apply(PesVersion::Pes17, &mut target, &mut [])
            .expect("2^24 - 1 fits");

        let mut target = team.clone();
        let err = doc(16777216)
            .apply(PesVersion::Pes17, &mut target, &mut [])
            .expect_err("2^24 does not fit 24 bits");
        assert!(
            matches!(
                err,
                TeamTomlError::OutOfRange {
                    ref key,
                    value: 16777216,
                    ..
                } if key == "team.kit_slots.1.binding"
            ),
            "{err:?}"
        );
        assert_eq!(&target, team, "nothing was written");
    }

    /// `short_name` is the codec's single-byte field: a char above U+00FF is
    /// refused at apply with nothing written.
    #[test]
    fn an_unencodable_short_name_is_refused_at_apply() {
        let (file, _) = open(PesVersion::Pes19);
        let team = file.teams().first().expect("a team");
        let doc =
            TeamToml::parse("pes_version = 19\n\n[team]\nshort_name = \"Ā\"\n").expect("parses");
        let mut target = team.clone();
        let err = doc
            .apply(PesVersion::Pes19, &mut target, &mut [])
            .expect_err("Ā is above U+00FF");
        assert!(
            matches!(
                err,
                TeamTomlError::WrongType {
                    ref key,
                    ..
                } if key == "team.short_name"
            ),
            "{err:?}"
        );
        assert_eq!(&target, team, "nothing was written");
    }

    /// A team exported and its text imported into a fresh copy of the save
    /// writes the original payload back byte for byte.
    #[test]
    fn an_exported_team_imported_back_writes_byte_identical() {
        let (file, _) = open(PesVersion::Pes21);
        let refs: Vec<&PlayerEntry> = file.players().iter().collect();
        let team = file.teams().first().expect("a team");
        let text = TeamToml::from_team(PesVersion::Pes21, team, &refs)
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        let doc = TeamToml::parse(&text).expect("the emitted text reparses");
        let (mut copy, bytes) = open(PesVersion::Pes21);
        // `apply` takes the team and the players: the team's writes go back
        // through its entry.
        let mut target = copy.team(team.id).expect("the team").clone();
        doc.apply(PesVersion::Pes21, &mut target, copy.players_mut())
            .expect("applies");
        *copy.team_mut(team.id).expect("the team") = target;
        assert_eq!(
            copy.to_bytes(&test_salt()).expect("the save writes"),
            bytes,
            "the payload is the original's, byte for byte"
        );
    }

    /// Every team of the save exports naming its team, and the text of the
    /// first, /co/ (714) and the last parses as a Team TOML naming it. The
    /// text pass on all 220 took 49 s in a test build;
    /// `every_fixture_team_round_trips_through_the_document` samples it too.
    #[test]
    fn every_team_exports_and_parses_naming_it() {
        let (file, _) = open(PesVersion::Pes21);
        let refs: Vec<&PlayerEntry> = file.players().iter().collect();
        let teams = file.teams();
        for team in teams {
            let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
            assert_eq!(doc.team.id, Some(team.id), "names its team");
        }
        for id in [teams[0].id, 714, teams[teams.len() - 1].id] {
            let team = file.team(id).expect("the fixture holds the team");
            let doc = TeamToml::from_team(PesVersion::Pes21, team, &refs).expect("from_team");
            let parsed = TeamToml::parse(&doc.to_toml().expect("to_toml"))
                .expect("the emitted text reparses");
            assert_eq!(parsed.team.id, Some(id));
        }
    }

    /// An export or an import naming a team the save lacks rests on
    /// `EditFile::team` answering `None`: the lookup the CLI's refusal is
    /// built on.
    #[test]
    fn a_team_the_save_lacks_is_none() {
        let (file, _) = open(PesVersion::Pes21);
        assert!(
            file.team(999).is_none(),
            "the referee id is not in the save"
        );
    }

    /// `bench_order` is the bench alone: the record's first twelve bench
    /// entries, the nine past them being the game's own fill. A record
    /// holding a real game's order (the bench, then 23 to 31) exports
    /// the twelve.
    #[test]
    fn an_export_writes_the_twelve_of_the_bench() {
        let (file, _) = open(PesVersion::Pes17);
        let mut team = file.team(701).expect("team 701").clone();
        team.tactics.bench_order = [
            18, 16, 22, 14, 6, 15, 1, 17, 4, 13, 20, 12, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        ];
        let text = TeamToml::from_team(PesVersion::Pes17, &team, &[])
            .expect("from_team")
            .to_toml()
            .expect("to_toml");
        assert!(
            text.contains("bench_order = [19, 17, 23, 15, 7, 16, 2, 18, 5, 14, 21, 13]"),
            "{text}"
        );
    }

    /// An import of the twelve writes them and fills the record's other
    /// nine as the game does: the roster slots from 0 that neither
    /// `starting_eleven` nor the twelve name, ascending, so a real
    /// file's import reproduces the game's own 23 to 31. The eleven is
    /// the document's, or the record's when the document has none; the
    /// third case's target eleven differs, so only a fill from the
    /// document's own gives 23 to 31. The fourth's target already holds
    /// the document's twelve (255 in the nine), so the changed eleven
    /// alone is what starts the refill.
    #[test]
    fn an_imported_bench_fills_the_nine_as_the_game_does() {
        let (file, _) = open(PesVersion::Pes17);
        let bench12: [u8; 12] = [18, 16, 22, 14, 6, 15, 1, 17, 4, 13, 20, 12];
        let real_eleven = [0, 3, 2, 5, 11, 7, 9, 19, 21, 8, 10];
        let expected: [u8; 21] = [
            18, 16, 22, 14, 6, 15, 1, 17, 4, 13, 20, 12, 23, 24, 25, 26, 27, 28, 29, 30, 31,
        ];
        // The third case's premise: a fill from the target's eleven
        // would differ, so the case separates the two. The fourth's
        // target holds the document's twelve already (255 in the nine),
        // so a refill gated on the twelve alone never runs — the
        // document's eleven must be what starts it, and the target's
        // own (a reserve swapped for a starter) would fill differently.
        let swapped_eleven = [23, 3, 2, 5, 11, 7, 9, 19, 21, 8, 10];
        let mut held_bench = [255; 21];
        held_bench[..12].copy_from_slice(&bench12);
        assert_ne!(
            bench_fill(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10], &bench12),
            expected[12..],
            "the two elevens give different fills"
        );
        assert_ne!(
            bench_fill(&swapped_eleven, &bench12),
            expected[12..],
            "a reserve swapped for a starter gives another fill"
        );
        for (document, target_eleven, target_bench) in [
            (
                "[tactics]\nstarting_eleven = [1, 4, 3, 6, 12, 8, 10, 20, 22, 9, 11]\nbench_order = [19, 17, 23, 15, 7, 16, 2, 18, 5, 14, 21, 13]\n",
                real_eleven,
                [255; 21],
            ),
            (
                "[tactics]\nbench_order = [19, 17, 23, 15, 7, 16, 2, 18, 5, 14, 21, 13]\n",
                real_eleven,
                [255; 21],
            ),
            (
                "[tactics]\nstarting_eleven = [1, 4, 3, 6, 12, 8, 10, 20, 22, 9, 11]\nbench_order = [19, 17, 23, 15, 7, 16, 2, 18, 5, 14, 21, 13]\n",
                [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10],
                [255; 21],
            ),
            (
                "[tactics]\nstarting_eleven = [1, 4, 3, 6, 12, 8, 10, 20, 22, 9, 11]\nbench_order = [19, 17, 23, 15, 7, 16, 2, 18, 5, 14, 21, 13]\n",
                swapped_eleven,
                held_bench,
            ),
        ] {
            let mut target = file.team(701).expect("team 701").clone();
            target.tactics.starting_eleven = target_eleven;
            target.tactics.bench_order = target_bench;
            let doc = TeamToml::parse(document).expect("parses");
            doc.apply(PesVersion::Pes17, &mut target, &mut [])
                .expect("applies");
            assert_eq!(
                target.tactics.bench_order, expected,
                "{document} target eleven {target_eleven:?}"
            );
        }
    }

    /// A team's own document imported back onto it writes nothing, the
    /// bench's last nine included: the eleven and the twelve it carries
    /// are the record's own, so no fill runs and the nine keep what the
    /// record held (255 on the found team, not the game's order).
    #[test]
    fn a_teams_own_document_imported_onto_itself_changes_nothing() {
        let (file, _) = open(PesVersion::Pes17);
        let team = file
            .teams()
            .iter()
            .find(|team| {
                team.tactics.bench_order[12..]
                    .iter()
                    .all(|slot| *slot == 255)
            })
            .expect("a fixture team whose bench's last nine hold 255");
        let mut target = team.clone();
        let notes = TeamToml::from_team(PesVersion::Pes17, team, &[])
            .expect("from_team")
            .apply(PesVersion::Pes17, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(&target, team, "team {}", team.id);
    }

    /// The game shows a team's stored name only with the flag set, so an
    /// imported `name` that renames the team sets it whatever the file's
    /// `name` flag carried:
    /// the flag described the save the file came from, where the name was
    /// the slot's own label.
    #[test]
    fn an_imported_name_sets_the_name_flag() {
        let (file, _) = open(PesVersion::Pes21);
        let team = file.team(701).expect("team 701");
        assert!(!team.edit_flags.name, "premise: team 701's flag is clear");
        let doc = TeamToml::parse("[team]\nname = \"/gd/\"\n\n[team.edit_flags]\nname = false\n")
            .expect("parses");
        let mut target = team.clone();
        let notes = doc
            .apply(PesVersion::Pes21, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(target.name, "/gd/");
        assert!(target.edit_flags.name);
    }

    /// The same holds without an `[team.edit_flags]` table: a `name` key
    /// alone sets the flag.
    #[test]
    fn a_name_key_alone_sets_the_name_flag() {
        let (file, _) = open(PesVersion::Pes21);
        let team = file.team(701).expect("team 701");
        assert!(!team.edit_flags.name, "premise: team 701's flag is clear");
        let doc = TeamToml::parse("[team]\nname = \"/gd/\"\n").expect("parses");
        let mut target = team.clone();
        let notes = doc
            .apply(PesVersion::Pes21, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        assert_eq!(target.name, "/gd/");
        assert!(target.edit_flags.name);
    }

    /// Without a `name` key the flag still writes what the file's
    /// `[team.edit_flags] name` says: `false` onto a team whose flag is
    /// set clears it.
    #[test]
    fn a_name_flag_without_a_name_key_writes_its_value() {
        let (file, _) = open(PesVersion::Pes21);
        let mut target = file.team(701).expect("team 701").clone();
        target.edit_flags.name = true;
        let doc = TeamToml::parse("[team.edit_flags]\nname = false\n").expect("parses");
        let notes = doc
            .apply(PesVersion::Pes21, &mut target, &mut [])
            .expect("applies");
        assert!(notes.is_empty(), "{notes:?}");
        assert!(!target.edit_flags.name);
    }

    /// A `name` equal to the team's renames nothing, so the flag is left
    /// alone: a `false` the file carries does not clear a set one, nor a
    /// `true` set a clear one.
    #[test]
    fn a_name_equal_to_the_teams_leaves_the_flag_alone() {
        let (file, _) = open(PesVersion::Pes21);
        let team = file.team(701).expect("team 701");
        assert_eq!(
            team.name, "/3/",
            "premise: the document's name is the team's"
        );
        for (held, file_flag, expected) in [(true, false, true), (false, true, false)] {
            let mut target = team.clone();
            target.edit_flags.name = held;
            let doc = TeamToml::parse(&format!(
                "[team]\nname = \"/3/\"\n\n[team.edit_flags]\nname = {file_flag}\n"
            ))
            .expect("parses");
            let notes = doc
                .apply(PesVersion::Pes21, &mut target, &mut [])
                .expect("applies");
            assert!(notes.is_empty(), "{notes:?}");
            assert_eq!(
                target.edit_flags.name, expected,
                "held {held}, file {file_flag}"
            );
        }
    }
}
