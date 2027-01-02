//! `team.toml`'s player half: `[players.NN]` and its `stats`, `positions`,
//! `skills`, `edit_flags` and `appearance` subtables. The scalar keys run
//! through `player_keys`' table; the non-scalar keys (names, `shirt_number`,
//! `playable`, `playing_style`, the skill arrays and `appearance`) are
//! handled here.

use std::collections::{BTreeMap, HashSet};

use pes_version::PesVersion;
use toml_edit::{Item, TableLike, Value};

use crate::codec::{TextMisfit, text_max, text_misfit};
use crate::interchange::players_key;
use crate::interchange::team_toml::labels;
use crate::interchange::team_toml::player_keys::PlayerKey;
use crate::interchange::team_toml::{
    ImportNote, PlayerSection, PositionsSection, SkillsSection, TeamTomlError,
};
use crate::model::names::{crop_player_text, single_byte};
use crate::model::player::PlayerEntry;
use crate::model::playstyle::PlayStyle;
use crate::model::team::{TeamEntry, roster_order_player_id};
use crate::schema::fields::{PlayerField, PlayerText, RosterField};
use crate::schema::ingame_face::INGAME_FACE_FIELDS;
use crate::schema::limits::{face_type_cap, motion_top};
use crate::schema::{bit_width, playstyle, portable_text_max, schema_for};
use crate::settings_toml::document::{
    AppearanceDocument, emit_appearance, file_number, leaf_path, padded, parse_appearance,
    toml_form,
};
use crate::settings_toml::keys::{SettingKey, Source};
use crate::settings_toml::{
    AppearanceSettings, appearance_from, apply_appearance, get_appearance, held_on, set_appearance,
};

use super::items::{
    as_table, check_text, check_width, emit, gated, gated_flag, label_position, opt, reject, text,
    u16_val,
};

// ---------------------------------------------------------------------------
// From the model

/// The `[players.NN]` map of `team`'s rostered players, keyed by 1-based
/// roster slot. An empty `players` is a team and tactics dump, no sections. A
/// non-empty pool that lacks a rostered id is `PlayerMissing`: a partial pool
/// is a caller bug, and silently dropping players is the loss this crate
/// exists to avoid.
pub(super) fn players_from(
    version: PesVersion,
    team: &TeamEntry,
    players: &[&PlayerEntry],
) -> Result<BTreeMap<u8, PlayerSection>, TeamTomlError> {
    let mut out = BTreeMap::new();
    if players.is_empty() {
        return Ok(out);
    }
    // The gate is a set membership, not a schema scan per key per player.
    let fields = schema_for(version).player_field_set();
    for (i, slot) in team.roster.iter().enumerate() {
        if slot.player_id == 0 {
            continue;
        }
        let player = players
            .iter()
            .find(|player| player.id == slot.player_id)
            .ok_or(TeamTomlError::PlayerMissing { id: slot.player_id })?;
        let index = u8::try_from(i).expect("a roster slot index fits u8");
        let mut section = player_from(version, slot.number, player, &fields)?;
        // A look of his own is spelled by his slot, as `apply` reads it: in a roster out of
        // order, his id is the one that `apply` would take for a teammate's.
        if section.base_copy_id == Some(player.id) {
            section.base_copy_id = Some(roster_order_player_id(team.id, index));
        }
        out.insert(index + 1, section);
    }
    Ok(out)
}

/// One roster slot's `PlayerSection`: every field `Some` where the model
/// carries it (a version-gated `Option` stays `None` and emits commented).
fn player_from(
    version: PesVersion,
    number: u16,
    player: &PlayerEntry,
    fields: &HashSet<PlayerField>,
) -> Result<PlayerSection, TeamTomlError> {
    let appearance = appearance_from(player)?;
    let mut section = PlayerSection {
        name: Some(player.name.clone()),
        shirt_name: Some(player.shirt_name.clone()),
        shirt_number: Some(number),
        positions: PositionsSection {
            playable: Some(player.positions.playable),
            playing_style: Some(playstyle::decode(version, player.positions.playing_style)?),
            ..PositionsSection::default()
        },
        skills: SkillsSection {
            skills: Some(player.skills.skills),
            com_styles: Some(player.skills.com_styles),
        },
        appearance,
        ..PlayerSection::default()
    };
    for key in PlayerKey::ALL {
        if !fields.contains(&key.spec().field) {
            continue;
        }
        if let Some(value) = key.get(player) {
            key.set_section(&mut section, value)?;
        }
    }
    Ok(section)
}

// ---------------------------------------------------------------------------
// Emit

/// Every `PlayerSection`, in slot order. `team_id` and `roster_breaks`
/// feed the breaking slots' header note (`roster_note`).
pub(super) fn emit_players(
    out: &mut String,
    players: &BTreeMap<u8, PlayerSection>,
    team_id: Option<u32>,
    roster_breaks: &[(u8, u32)],
) -> Result<(), TeamTomlError> {
    for (slot, section) in players {
        emit_player(out, *slot, section, team_id, roster_breaks)?;
    }
    Ok(())
}

/// One scalar key's line through the table.
fn emit_key(
    out: &mut String,
    section: &PlayerSection,
    key: PlayerKey,
) -> Result<(), TeamTomlError> {
    let spec = key.spec();
    let value = key.get_section(section).map(|v| key.text(v)).transpose()?;
    emit(out, key.name(), value, &key.neutral(), spec.comment);
    Ok(())
}

/// `path` with a `%02d` slot substituted for `NN`.
fn player_path(slot: u8) -> String {
    format!("players.{slot:02}")
}

fn emit_player(
    out: &mut String,
    slot: u8,
    section: &PlayerSection,
    team_id: Option<u32>,
    roster_breaks: &[(u8, u32)],
) -> Result<(), TeamTomlError> {
    let path = player_path(slot);
    out.push('\n');
    out.push_str(&padded(
        &format!("[{path}]"),
        &format!(
            "roster slot 01 to 40 (01 to 32 on PES 15 to 18){}",
            roster_note(slot, team_id, roster_breaks)
        ),
    ));
    out.push('\n');
    emit(
        out,
        "name",
        section
            .name
            .as_ref()
            .map(|n| Value::from(n.as_str()).to_string()),
        "\"\"",
        &portable_note(PlayerText::Name, section.name.as_deref()),
    );
    emit(
        out,
        "shirt_name",
        section
            .shirt_name
            .as_ref()
            .map(|n| Value::from(n.as_str()).to_string()),
        "\"\"",
        &portable_note(PlayerText::ShirtName, section.shirt_name.as_deref()),
    );
    emit(
        out,
        "shirt_number",
        section.shirt_number.map(|v| v.to_string()),
        "1",
        "",
    );
    for key in PlayerKey::ALL {
        if key.table().is_empty() {
            emit_key(out, section, key)?;
        }
    }

    out.push('\n');
    out.push_str(&format!("[{path}.stats]\n"));
    for key in PlayerKey::ALL {
        if key.table() == "stats" {
            emit_key(out, section, key)?;
        }
    }

    out.push_str(&format!("\n[{path}.positions]\n"));
    emit_key(out, section, PlayerKey::Registered)?;
    emit(
        out,
        "playable",
        section.positions.playable.map(playable_text),
        &playable_text([0; 13]),
        "\"C\" | \"B\" | \"A\"",
    );
    emit(
        out,
        "playing_style",
        section.positions.playing_style.map(play_style_text),
        "\"none\"",
        "the playing style's name, or \"none\"",
    );
    emit_key(out, section, PlayerKey::StrongerFoot)?;
    emit_key(out, section, PlayerKey::StrongerHand)?;

    out.push_str(&format!("\n[{path}.skills]\n"));
    emit(
        out,
        "skills",
        section
            .skills
            .skills
            .map(|flags| flag_list(flags, &labels::SKILLS)),
        "[]",
        "the player's skills: lowercase names, _ between words",
    );
    emit(
        out,
        "com_styles",
        section
            .skills
            .com_styles
            .map(|flags| flag_list(flags, &labels::COM_STYLES)),
        "[]",
        "\"trickster\" \"mazing_run\" \"speeding_bullet\" \"incisive_run\" \"long_ball_expert\" \"early_cross\" \"long_ranger\"",
    );

    out.push_str(&format!(
        "\n[{path}.edit_flags]         # the parts the game marked as edited, true or false\n"
    ));
    for key in PlayerKey::ALL {
        if key.table() == "edit_flags" {
            emit_key(out, section, key)?;
        }
    }

    emit_appearance(
        out,
        &format!("{path}.appearance"),
        &section.appearance,
        AppearanceDocument::Team,
        false,
    )?;
    Ok(())
}

/// The `;`-joined addition to a `[players.NN]` header's comment when the
/// slot breaks the roster order: the player the slot holds and the one the
/// rule puts there. A Team TOML lands players by slot, so the record would
/// no longer match the aesthetics export that names it by id; the note is
/// how a member learns that before applying the file. Empty when the slot
/// keeps the order or the document carries no ids to check (a parsed or
/// hand-built one).
fn roster_note(slot: u8, team_id: Option<u32>, roster_breaks: &[(u8, u32)]) -> String {
    let Some(team_id) = team_id else {
        return String::new();
    };
    // A `players` map can carry 0 (`parse` refuses it, a built document
    // need not), as `apply_player` guards too.
    let Some(index) = slot.checked_sub(1) else {
        return String::new();
    };
    let Some(&(_, held)) = roster_breaks.iter().find(|(i, _)| *i == index) else {
        return String::new();
    };
    format!(
        "; holds player {held}, not {}: an import writes this record to slot \
         {slot:02}, so it may no longer match {held}'s aesthetics export",
        roster_order_player_id(team_id, index)
    )
}

/// The note a `name`/`shirt_name` line carries when the text is past the
/// portable limit (`spec/pes_savefile/operations.md` "Team TOML"): which
/// versions would crop it. Empty when it fits.
fn portable_note(which: PlayerText, text: Option<&str>) -> String {
    let Some(text) = text else {
        return String::new();
    };
    let (len, note) = match which {
        PlayerText::Name => (
            text.len(),
            format!(
                "name past {} bytes: cut on PES 15 to 19",
                portable_text_max(PlayerText::Name)
            ),
        ),
        PlayerText::ShirtName => (
            text.chars().count(),
            format!(
                "shirt name past {} letters: cut on PES 15 to 19 (on PES 16, past 16)",
                portable_text_max(PlayerText::ShirtName)
            ),
        ),
    };
    if len > portable_text_max(which) {
        note
    } else {
        String::new()
    }
}

/// `{ CF = "A", SS = "B", …, GK = "C" }` — `playable`'s order
/// (`labels::PLAYABLE_POSITIONS`).
fn playable_text(playable: [u8; 13]) -> String {
    let entries: Vec<String> = (0..13)
        .map(|i| {
            let position = labels::POSITIONS[labels::PLAYABLE_POSITIONS[i]];
            let rating = labels::RATINGS[usize::from(playable[i])];
            format!("{position} = \"{rating}\"")
        })
        .collect();
    format!("{{ {} }}", entries.join(", "))
}

/// `"goal_poacher"` — the canonical label.
fn play_style_text(style: PlayStyle) -> String {
    let index = PlayStyle::ALL
        .iter()
        .position(|s| *s == style)
        .expect("a canonical style is in ALL");
    format!("\"{}\"", labels::PLAY_STYLES[index])
}

/// `["a", "b"]` of the set flags' names, canonical order.
fn flag_list<const N: usize>(flags: [bool; N], labels: &[&'static str]) -> String {
    let names: Vec<String> = labels
        .iter()
        .enumerate()
        .filter(|(i, _)| flags[*i])
        .map(|(_, name)| format!("\"{name}\""))
        .collect();
    format!("[{}]", names.join(", "))
}

// ---------------------------------------------------------------------------
// Parse

/// The `[players]` table: keys are exactly two digits `01` to `40`, anything
/// else is `UnknownKey` ("players.7", "players.41", "players.bob").
pub(super) fn parse_players(item: &Item) -> Result<BTreeMap<u8, PlayerSection>, TeamTomlError> {
    let table = as_table(item, "players")?;
    let mut out = BTreeMap::new();
    for (name, item) in table.iter() {
        if !players_key(name, 1..=40) {
            return Err(TeamTomlError::UnknownKey {
                key: format!("players.{name}"),
            });
        }
        let slot = name.parse::<u8>().expect("checked above");
        out.insert(slot, parse_player(item, &player_path(slot))?);
    }
    Ok(out)
}

fn parse_player(item: &Item, path: &str) -> Result<PlayerSection, TeamTomlError> {
    let table = as_table(item, path)?;
    let stats = sub_table(table, path, "stats")?;
    let positions = sub_table(table, path, "positions")?;
    let skills = sub_table(table, path, "skills")?;
    let edit_flags = sub_table(table, path, "edit_flags")?;
    let mut section = PlayerSection {
        name: opt(table, path, "name", text)?,
        shirt_name: opt(table, path, "shirt_name", text)?,
        shirt_number: opt(table, path, "shirt_number", u16_val)?,
        ..PlayerSection::default()
    };
    for key in PlayerKey::ALL {
        let (sub, subpath) = match key.table() {
            "" => (Some(table), path.to_string()),
            "stats" => (stats, format!("{path}.stats")),
            "positions" => (positions, format!("{path}.positions")),
            "edit_flags" => (edit_flags, format!("{path}.edit_flags")),
            other => unreachable!("the key table only names known tables: {other}"),
        };
        let Some(sub) = sub else { continue };
        if let Some(value) = opt(sub, &subpath, key.name(), |i, k| key.parse(i, k))? {
            key.set_section(&mut section, value)?;
        }
    }
    if let Some(t) = positions {
        let positions_path = format!("{path}.positions");
        section.positions.playable = opt(t, &positions_path, "playable", playable)?;
        section.positions.playing_style = opt(t, &positions_path, "playing_style", play_style)?;
        reject(
            t,
            &positions_path,
            &[
                "registered",
                "playable",
                "playing_style",
                "stronger_foot",
                "stronger_hand",
            ],
        )?;
    }
    if let Some(t) = skills {
        let skills_path = format!("{path}.skills");
        section.skills.skills = opt(t, &skills_path, "skills", |i, k| {
            flag_array(i, k, &labels::SKILLS)
        })?;
        section.skills.com_styles = opt(t, &skills_path, "com_styles", |i, k| {
            flag_array(i, k, &labels::COM_STYLES)
        })?;
        reject(t, &skills_path, &["skills", "com_styles"])?;
    }
    if let Some(t) = stats {
        reject(t, &format!("{path}.stats"), &stats_names())?;
    }
    if let Some(t) = edit_flags {
        reject(t, &format!("{path}.edit_flags"), &flag_names())?;
    }
    if let Some(item) = table.get("appearance") {
        section.appearance = parse_appearance(
            item,
            &format!("{path}.appearance"),
            AppearanceDocument::Team,
        )?;
    }
    reject(
        table,
        path,
        &[
            "name",
            "shirt_name",
            "shirt_number",
            "nationality",
            "age",
            "height",
            "weight",
            "boots_id",
            "gloves_id",
            "base_copy_id",
            "stats",
            "positions",
            "skills",
            "edit_flags",
            "appearance",
        ],
    )?;
    Ok(section)
}

/// `table.name` as a table-like, `None` when absent, `WrongType` when not a
/// table.
fn sub_table<'a>(
    table: &'a dyn TableLike,
    path: &str,
    name: &str,
) -> Result<Option<&'a dyn TableLike>, TeamTomlError> {
    let Some(item) = table.get(name) else {
        return Ok(None);
    };
    item.as_table_like()
        .map(Some)
        .ok_or_else(|| TeamTomlError::WrongType {
            key: format!("{path}.{name}"),
            expected: "a table",
        })
}

/// The `[players.NN.stats]` key names.
fn stats_names() -> Vec<&'static str> {
    PlayerKey::ALL
        .iter()
        .filter(|key| key.table() == "stats")
        .map(|key| key.name())
        .collect()
}

/// The `[players.NN.edit_flags]` key names.
fn flag_names() -> Vec<&'static str> {
    PlayerKey::ALL
        .iter()
        .filter(|key| key.table() == "edit_flags")
        .map(|key| key.name())
        .collect()
}

/// `playable = { GK = "C", …, CF = "A" }`: every position required, each a
/// rating label; `GK`'s value is `playable[12]` (`labels::PLAYABLE_POSITIONS`).
fn playable(item: &Item, key: &str) -> Result<[u8; 13], TeamTomlError> {
    let table = item
        .as_table_like()
        .ok_or_else(|| TeamTomlError::WrongType {
            key: key.to_string(),
            expected: "an inline table of thirteen position ratings",
        })?;
    let mut out = [0u8; 13];
    for (index, position) in labels::POSITIONS.iter().enumerate() {
        let Some(item) = table.get(position) else {
            return Err(TeamTomlError::MissingKey {
                key: format!("{key}.{position}"),
            });
        };
        let rating = label_index(item, &format!("{key}.{position}"), &labels::RATINGS)?;
        let i = labels::PLAYABLE_POSITIONS
            .iter()
            .position(|&entry| entry == index)
            .expect("PLAYABLE_POSITIONS is a permutation");
        out[i] = rating;
    }
    reject(table, key, &labels::POSITIONS)?;
    Ok(out)
}

/// A string that is one of `labels`, as its index; a stranger is
/// `UnknownLabel`.
fn label_index(item: &Item, key: &str, labels: &[&str]) -> Result<u8, TeamTomlError> {
    let text =
        item.as_value()
            .and_then(|v| v.as_str())
            .ok_or_else(|| TeamTomlError::WrongType {
                key: key.to_string(),
                expected: "a string",
            })?;
    label_position(text, key, labels)
        .map(|index| u8::try_from(index).expect("a label index fits u8"))
}

/// `playing_style = "goal_poacher"`: a canonical `PlayStyle` label.
fn play_style(item: &Item, key: &str) -> Result<PlayStyle, TeamTomlError> {
    let index = label_index(item, key, &labels::PLAY_STYLES)?;
    Ok(PlayStyle::ALL[usize::from(index)])
}

/// An array of unique label names → the flag array with those slots set. A
/// duplicate is `DuplicateLabel`, a name the list lacks `UnknownLabel`.
fn flag_array<const N: usize>(
    item: &Item,
    key: &str,
    labels: &[&'static str],
) -> Result<[bool; N], TeamTomlError> {
    let array =
        item.as_value()
            .and_then(|v| v.as_array())
            .ok_or_else(|| TeamTomlError::WrongType {
                key: key.to_string(),
                expected: "an array of names",
            })?;
    let mut out = [false; N];
    for value in array.iter() {
        let index = usize::from(label_index(&Item::Value(value.clone()), key, labels)?);
        let slot = out
            .get_mut(index)
            .expect("the label table and the flag array share a length");
        if *slot {
            return Err(TeamTomlError::DuplicateLabel {
                key: key.to_string(),
                label: labels[index].to_string(),
            });
        }
        *slot = true;
    }
    Ok(out)
}

// ---------------------------------------------------------------------------
// Apply

/// One `apply` call's immutable context: the target version, whether the
/// document is foreign, its schema, and `[team] id`.
struct Context {
    to: PesVersion,
    foreign: bool,
    /// The target's stored `PlayerField`s, built once per `apply`.
    fields: HashSet<PlayerField>,
    /// The source document's stored `PlayerField`s: a key the source version
    /// cannot store says nothing about the target's value.
    from_fields: HashSet<PlayerField>,
    team_id: Option<u32>,
}

/// The context plus the things being mutated.
struct Target<'a> {
    context: Context,
    team: &'a mut TeamEntry,
    players: &'a mut [PlayerEntry],
    notes: &'a mut Vec<ImportNote>,
}

/// Applies every `[players.NN]`: `NN` addresses `team`'s roster slot; an
/// empty slot is an `EmptySlot` note, a slot past the roster's width is
/// `NoSuchSlot`, a rostered id missing from `players` is `PlayerMissing`.
/// `team_id` is `[team] id` for the base-copy own-id rule.
pub(super) fn apply_players(
    sections: &BTreeMap<u8, PlayerSection>,
    team_id: Option<u32>,
    from: PesVersion,
    to: PesVersion,
    team: &mut TeamEntry,
    players: &mut [PlayerEntry],
    notes: &mut Vec<ImportNote>,
) -> Result<(), TeamTomlError> {
    let foreign = from != to;
    let mut target = Target {
        context: Context {
            to,
            foreign,
            fields: schema_for(to).player_field_set(),
            from_fields: schema_for(from).player_field_set(),
            team_id,
        },
        team,
        players,
        notes,
    };
    for (slot, section) in sections {
        apply_player(section, *slot, &mut target)?;
    }
    Ok(())
}

fn apply_player(
    section: &PlayerSection,
    slot: u8,
    target: &mut Target,
) -> Result<(), TeamTomlError> {
    let path = player_path(slot);
    // `slot` is the document's key, 1-based; a `players` map can carry 0
    // (`parse` refuses it, a built document need not).
    let Some(index) = slot.checked_sub(1).map(usize::from) else {
        return Err(TeamTomlError::NoSuchSlot { slot });
    };
    if index >= target.team.roster.len() {
        return Err(TeamTomlError::NoSuchSlot { slot });
    }
    let player_id = target.team.roster[index].player_id;
    if player_id == 0 {
        target.notes.push(ImportNote::EmptySlot { slot });
        return Ok(());
    }
    // Checks first: a stored value the target's field cannot hold would fail
    // `write_player` after `apply` returned Ok, so it is refused up front.
    for key in PlayerKey::ALL {
        let Some(value) = key.get_section(section) else {
            continue;
        };
        let Some(width) = bit_width(target.context.to, key.spec().field) else {
            continue;
        };
        check_width(&format!("{path}.{}", key.spec().path), value, width)?;
    }
    let Some(player) = target.players.iter_mut().find(|p| p.id == player_id) else {
        return Err(TeamTomlError::PlayerMissing { id: player_id });
    };
    if let Some(number) = section.shirt_number {
        // The roster's number field is 8 bits on the ≤ 18 schemas, and one
        // number past it is no reason to refuse the rest of the document.
        let max = schema_for(target.context.to)
            .roster
            .max_value(RosterField::Number(0))
            .and_then(|max| u16::try_from(max).ok())
            .expect("every version's roster stores a shirt number of at most 16 bits");
        if number > max {
            target.notes.push(ImportNote::Capped {
                path: format!("{path}.shirt_number"),
                from: number.to_string(),
                to: max.to_string(),
            });
        }
        target.team.roster[index].number = number.min(max);
    }
    let mut renamed = false;
    if let Some(name) = &section.name {
        let text = apply_text(
            &format!("{path}.name"),
            PlayerText::Name,
            name,
            target.context.to,
            target.notes,
        )?;
        renamed |= player.name != text;
        player.name = text;
    }
    if let Some(shirt_name) = &section.shirt_name {
        let text = apply_text(
            &format!("{path}.shirt_name"),
            PlayerText::ShirtName,
            shirt_name,
            target.context.to,
            target.notes,
        )?;
        renamed |= player.shirt_name != text;
        player.shirt_name = text;
    }
    // A name shows in game only with the edited-player flag set, and the
    // flag in a file describes the save it came from: a `name` or
    // `shirt_name` key keeps the file's `player` flag out of the key loop,
    // and a changed name sets the flag after it.
    let named = section.name.is_some() || section.shirt_name.is_some();
    for key in PlayerKey::ALL {
        if named && key == PlayerKey::EditedPlayer {
            continue;
        }
        let Some(value) = key.get_section(section) else {
            continue;
        };
        let spec = key.spec();
        let path = format!("{path}.{}", spec.path);
        let applies = if key.table() == "edit_flags" {
            gated_flag(
                target.notes,
                target.context.foreign,
                target.context.fields.contains(&spec.field),
                &path,
                value != 0,
            )?
        } else {
            gated(
                target.notes,
                target.context.foreign,
                target.context.fields.contains(&spec.field),
                &path,
            )?
        };
        if !applies {
            continue;
        }
        let value = if key == PlayerKey::BaseCopyId
            && target.context.team_id.is_some_and(|id| {
                id.checked_mul(100)
                    .and_then(|base| base.checked_add(u32::from(slot)))
                    == Some(value)
            }) {
            // The file's own-id convention: equal to team id x 100 + slot
            // means "unset" — the target's own id stands in.
            player.id
        } else {
            value
        };
        key.set(player, value)?;
    }
    if renamed && target.context.fields.contains(&PlayerField::EditedPlayer) {
        player.edit_flags.player = true;
    }
    if let Some(playable) = section.positions.playable {
        player.positions.playable = playable;
    }
    if let Some(style) = section.positions.playing_style {
        player.positions.playing_style = match playstyle::encode(target.context.to, style) {
            Some(stored) => stored,
            None => {
                let index = PlayStyle::ALL
                    .iter()
                    .position(|s| *s == style)
                    .expect("a canonical style is in ALL");
                target.notes.push(ImportNote::NotEncodable {
                    path: format!("{path}.positions.playing_style"),
                    label: labels::PLAY_STYLES[index].to_string(),
                });
                playstyle::encode(target.context.to, PlayStyle::None)
                    .expect("every version's style list holds PlayStyle::None")
            }
        };
    }
    if let Some(skills) = section.skills.skills {
        for (i, set) in skills.iter().enumerate() {
            let field = PlayerField::Skill(u8::try_from(i).expect("41 skills fit u8"));
            // A skill a converted document's source version cannot store
            // says nothing: the target's value stands, note-free (a
            // pair-wide rule). In a same-version document it is a mistake,
            // refused below as any key the version lacks.
            if target.context.foreign && !target.context.from_fields.contains(&field) {
                continue;
            }
            if *set {
                if gated(
                    target.notes,
                    target.context.foreign,
                    target.context.fields.contains(&field),
                    &format!("{path}.skills.skills.{}", labels::SKILLS[i]),
                )? {
                    player.skills.skills[i] = true;
                }
            } else if target.context.fields.contains(&field) {
                player.skills.skills[i] = false;
            }
        }
    }
    if let Some(com_styles) = section.skills.com_styles {
        for (i, set) in com_styles.iter().enumerate() {
            let field = PlayerField::ComStyle(u8::try_from(i).expect("7 com styles fit u8"));
            if target.context.foreign && !target.context.from_fields.contains(&field) {
                continue;
            }
            if *set {
                if gated(
                    target.notes,
                    target.context.foreign,
                    target.context.fields.contains(&field),
                    &format!("{path}.skills.com_styles.{}", labels::COM_STYLES[i]),
                )? {
                    player.skills.com_styles[i] = true;
                }
            } else if target.context.fields.contains(&field) {
                player.skills.com_styles[i] = false;
            }
        }
    }
    let context = &target.context;
    apply_appearance_table(&section.appearance, player, context, target.notes, &path)?;
    Ok(())
}

/// `apply`'s `name`/`shirt_name` rule (`spec/pes_savefile/operations.md`
/// "Team TOML"): a text longer than `version`'s `which` field writes its
/// `crop_player_text` result (whole characters and colour codes) with a
/// `TextCropped` note naming the path and the text as cut, never a refusal;
/// a text the field refuses for content is the `check_text` error. Returns
/// the text to store.
fn apply_text(
    path: &str,
    which: PlayerText,
    text: &str,
    version: PesVersion,
    notes: &mut Vec<ImportNote>,
) -> Result<String, TeamTomlError> {
    let max = text_max(schema_for(version).player.texts, which);
    if matches!(
        text_misfit(text, max, single_byte(which)),
        Some(TextMisfit::TooLong { .. })
    ) {
        let cropped = crop_player_text(version, which, text).into_owned();
        notes.push(ImportNote::TextCropped {
            path: path.to_string(),
            cropped: cropped.clone(),
        });
        return Ok(cropped);
    }
    check_text(path, text, max, single_byte(which))?;
    Ok(text.to_string())
}

/// The `[players.NN.appearance]` keys onto `player`. A foreign document's
/// keys the target cannot hold are pre-adjusted on a clone: a `PlayerField`
/// the version lacks, or a face or hair key of the other layout (`held_on`),
/// is dropped with a `NotInThisVersion` note, a motion over `motion_top`
/// takes the target's last, a face type
/// over `face_type_cap` resets to 0, and a skin colour
/// the target lacks becomes `light`, each with a `Capped` note.
/// Same-version documents write the values as stored, and a key the version
/// lacks is the error `NotInThisVersion`.
fn apply_appearance_table(
    section: &AppearanceSettings,
    player: &mut PlayerEntry,
    context: &Context,
    notes: &mut Vec<ImportNote>,
    path: &str,
) -> Result<(), TeamTomlError> {
    let mut appearance = section.clone();
    if context.foreign {
        for key in SettingKey::ALL {
            let Some(value) = get_appearance(&appearance, key) else {
                continue;
            };
            let leaf = leaf_path(&format!("{path}.appearance"), &key.spec());
            match key.source() {
                Source::Player(field) => {
                    if !context.fields.contains(&field) {
                        set_appearance(&mut appearance, key, None);
                        notes.push(ImportNote::NotInThisVersion { path: leaf });
                    } else if let Some(top) = motion_top(context.to, field)
                        && value > top
                    {
                        // A motion past the target's top is capped, stored
                        // value against the stored top (`motion_top`'s
                        // units); the note reports the document's numbers
                        // (`toml_form` adds the one a 1-based key shows).
                        set_appearance(&mut appearance, key, Some(top));
                        notes.push(ImportNote::Capped {
                            path: leaf,
                            from: capped_form(key, value),
                            to: capped_form(key, top),
                        });
                    }
                }
                Source::Face(_) | Source::NoseAngle if !held_on(key, context.to) => {
                    set_appearance(&mut appearance, key, None);
                    notes.push(ImportNote::NotInThisVersion { path: leaf });
                }
                Source::NoseAngle => {}
                Source::Face(field) => {
                    if let Some(cap) = face_type_cap(context.to, field)
                        && value > cap
                    {
                        // An unencodable face type resets to 0; it is not
                        // clamped to the target's cap.
                        set_appearance(&mut appearance, key, Some(0));
                        notes.push(ImportNote::Capped {
                            path: leaf,
                            from: capped_form(key, value),
                            to: capped_form(key, 0),
                        });
                    }
                }
            }
        }
        let skins = SettingKey::SkinColor
            .version_kind(context.to)
            .expect("every version stores a skin colour");
        if let Some(skin) = appearance.skin_color
            && !skins.accepts_stored(skin)
        {
            set_appearance(&mut appearance, SettingKey::SkinColor, Some(1));
            notes.push(ImportNote::Capped {
                path: format!("{path}.appearance.skin_color"),
                from: capped_form(SettingKey::SkinColor, skin),
                to: capped_form(SettingKey::SkinColor, 1),
            });
        }
    }
    // The same check on the post-adjustment values: a key the target lacks,
    // or a value its field cannot hold, is refused before any write.
    for key in SettingKey::ALL {
        let Some(value) = get_appearance(&appearance, key) else {
            continue;
        };
        if !held_on(key, context.to) {
            return Err(TeamTomlError::NotInThisVersion {
                path: leaf_path(&format!("{path}.appearance"), &key.spec()),
            });
        }
        let width = match key.source() {
            Source::Player(field) => bit_width(context.to, field),
            Source::Face(field) => INGAME_FACE_FIELDS
                .iter()
                .find(|spec| spec.field == field)
                .map(|spec| spec.bit_width),
            // No field of its own: `set_nose` checks the coded value.
            Source::NoseAngle => None,
        };
        let Some(width) = width else {
            continue;
        };
        if u32::from(value) >> width != 0 {
            // The file's numbers, which some keys shift from the stored
            // ones. A field that refuses a `u8` is under 8 bits wide.
            let number = |stored| file_number(key.spec().kind, stored);
            return Err(TeamTomlError::OutOfRange {
                key: leaf_path(&format!("{path}.appearance"), &key.spec()),
                value: number(value),
                range: format!("{} to {}", number(0), number((1 << width) - 1)),
            });
        }
    }
    // Absent = untouched: no `write_unused`, unlike a settings apply.
    apply_appearance(&appearance, player)?;
    Ok(())
}

/// The `Capped` note's form of a stored value: the TOML text an export writes
/// for it (`toml_form`), or the bare number for a stored value no document
/// can write, which only a hand-built section can hold.
fn capped_form(key: SettingKey, value: u8) -> String {
    toml_form(key, value, true).map_or_else(|_| value.to_string(), |form| form.to_string())
}

// ---------------------------------------------------------------------------
// Tests

/// How many of `section`'s keys are `Some` — the document's density, for the
/// tests' "densest team" text-pass sample.
#[cfg(test)]
pub(super) fn some_keys(section: &PlayerSection) -> usize {
    let scalars = PlayerKey::ALL
        .iter()
        .filter(|key| key.get_section(section).is_some())
        .count();
    let named = [
        section.name.is_some(),
        section.shirt_name.is_some(),
        section.shirt_number.is_some(),
        section.positions.playable.is_some(),
        section.positions.playing_style.is_some(),
        section.skills.skills.is_some(),
        section.skills.com_styles.is_some(),
    ];
    let appearance = SettingKey::ALL
        .iter()
        .filter(|key| get_appearance(&section.appearance, **key).is_some())
        .count();
    scalars + named.iter().filter(|set| **set).count() + appearance
}

#[cfg(test)]
mod tests;
